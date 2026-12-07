//! Pod networking (ADR 0003, 0032): each cluster's network namespace
//! with its bridge, uplink and egress masquerade, the startup sweep of
//! leftovers, and the shell of the Service proxy and cluster DNS. What
//! they serve is decided in the core (`kubemu_net::proxy`,
//! `kubemu_net::dns`, `kubemu_controllers::network`); this module binds
//! sockets and copies bytes.
//!
//! Faults (ADR 0034): the proxy asks the cluster's [`Faults`] once per
//! accepted connection, by Service and port, and DNS once per query, by
//! name and type, and carries the answer out here.
//!
//! NetworkPolicy (ADR 0037): the table `kubemu-netpol` queues the first
//! packet of each new connection a pod opens to NFQUEUE, the verdict
//! drops or accepts it, and conntrack keeps that verdict for the
//! connection's later packets. A pod's connection to a Service is decided
//! on its SYN (ADR 0037, amended): the reader picks the backend and asks
//! `kubemu_net::policy` about the client and that backend; denied, the
//! SYN is dropped and the client times out at connect, as on kind;
//! allowed, the proxy connects to that backend when it accepts the
//! connection. Connections the proxy accepts without a pick (NodePorts
//! from the host, the node, `--network-policy off`) are picked and
//! decided at accept, the denied ones held without data for the connect
//! timeout, then closed. DNS asks once per query, as egress to the
//! virtual `kube-system/kube-dns` pod; a denied query gets no answer.
//!
//! A cluster's bridge (`kmu0`), gateway, Service addresses, DNS, the API
//! server's pod listener and the host ends of pod veths live in its own
//! network namespace, pinned at `/run/kubemu/netns/<pid>-<cluster>`, so
//! clusters on one host may share addresses (a fork and its parent). The
//! namespace reaches the host through a veth, the uplink `kmu<pid>u<n>`,
//! on a /30 of `100.64.0.0/10`; pod egress is masqueraded to the uplink's
//! cluster end inside the namespace, and the /30 out of the host by the
//! host's table `kubemu-<pid>-<n>`. NodePorts listen on the host.
//!
//! Host objects carry this process's PID (`kubemu_net::links`). The sweep
//! removes only those whose owner is this PID or no longer a running
//! kubemu process, so concurrent `kubemu up`s on one host leave each
//! other alone. The zygote removes this process's objects when it exits
//! (`worker::close`).

use std::collections::BTreeMap;
use std::collections::BTreeSet;
use std::io;
use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4};
use std::os::fd::AsFd;
use std::path::Path;
use std::sync::{Arc, Mutex, RwLock};
use std::time::Duration;

use kubemu_controllers::network::{Dataplane, Objects};
use kubemu_env::{Env, MonoTime};
use kubemu_env_real::fs;
use kubemu_env_real::linux::{self, NetNs};
use kubemu_env_real::net::Dialer;
use kubemu_env_real::netlink::{self, NfQueue, Rtnl};
use kubemu_faults::{Direction, Fault, Faults};
use kubemu_net::dns::{self, Answer};
use kubemu_net::policy::{self, Conn, Protocol, Verdict};
use kubemu_net::proxy::{Listener, Plan, Route};
use kubemu_net::{Cidr, ClusterNetwork, links};
use serde_json::Value;
use tokio::io::unix::AsyncFd;
use tokio::runtime::Handle;
use tokio::sync::watch;

/// One cluster's network.
#[derive(Clone, Debug)]
pub struct Network {
    /// The cluster's network namespace: the bridge, Service addresses and
    /// every pod-facing socket are in it.
    pub ns: Arc<NetNs>,
    /// The bridge's index, in `ns`.
    pub bridge_index: u32,
    /// The bridge's address: the pods' default gateway and nameserver.
    pub gateway: Ipv4Addr,
    pub cluster: ClusterNetwork,
    pub domain: String,
    /// The host's `resolv.conf`, for `dnsPolicy: Default` and upstreams.
    pub host_resolv: String,
}

/// Where cluster network namespaces are pinned.
pub const NETNS_DIR: &str = "/run/kubemu/netns";

/// Removes the network namespaces, links and nftables tables of `pid`.
pub fn remove_owned(pid: u32) -> io::Result<()> {
    remove_where(|p| p == pid).map(drop)
}

/// Removes the network of process `pid`'s cluster number `n`, named
/// `cluster`: its namespace (with its bridge, pod veths and uplink) and
/// its host nftables table.
pub fn remove_cluster(pid: u32, n: u64, cluster: &str) -> io::Result<()> {
    linux::remove_pinned_netns(&Path::new(NETNS_DIR).join(links::netns(pid, cluster)));
    let mut rtnl = Rtnl::open()?;
    if let Some(i) = rtnl.link_index(&links::uplink(pid, n))? {
        rtnl.delete_link(i)?;
    }
    let table = links::nft_table(pid, n);
    if netlink::nft_tables()?.contains(&table) {
        netlink::delete_nft_table(&table)?;
    }
    Ok(())
}

/// Removes kubemu namespaces, links and tables whose owner is `own` (a
/// reused PID) or is not a running kubemu process. Returns what it
/// removed.
pub fn sweep(own: u32) -> io::Result<Vec<String>> {
    remove_where(|pid| pid == own || !netlink::is_kubemu_process(pid))
}

fn remove_where(stale: impl Fn(u32) -> bool) -> io::Result<Vec<String>> {
    let mut removed = Vec::new();
    // Unpinning a namespace removes its bridge, pod veths and uplink.
    let dir = Path::new(NETNS_DIR);
    for n in fs::read_dir_names(dir).unwrap_or_default() {
        let n = n.to_string_lossy();
        if links::netns_owner(&n).is_some_and(&stale) {
            linux::remove_pinned_netns(&dir.join(&*n));
            removed.push(format!("network namespace {n}"));
        }
    }
    let mut rtnl = Rtnl::open()?;
    for l in rtnl.links()? {
        if links::link_owner(&l.name).is_some_and(&stale) {
            rtnl.delete_link(l.index)?;
            removed.push(l.name);
        }
    }
    for t in netlink::nft_tables()? {
        if links::nft_table_owner(&t).is_some_and(&stale) {
            netlink::delete_nft_table(&t)?;
            removed.push(format!("nftables table {t}"));
        }
    }
    Ok(removed)
}

/// Serializes picking uplink addresses across the host's kubemus. Not
/// under `--state-dir`: kubemus with different state directories share
/// the host's addresses.
const LOCK: &str = "/run/kubemu/network.lock";

/// Creates network namespace `name` for this process's cluster number
/// `n`, with its bridge for `cluster`, the uplink to the host on the first
/// /30 of the transit range with no address on the host, and both
/// masquerades. A host-wide lock held until the uplink is addressed keeps
/// concurrent kubemus from taking the same /30. Before a process's first
/// cluster, [`sweep`] what dead kubemus left.
pub fn setup(cluster: ClusterNetwork, name: &str, n: u64, domain: &str) -> Result<Network, String> {
    let pid = std::process::id();
    fn e(what: &'static str) -> impl Fn(io::Error) -> String {
        move |err| format!("pod networking: {what}: {err}")
    }
    let _lock = fs::lock(Path::new(LOCK)).map_err(e(LOCK))?;
    let mut host = Rtnl::open().map_err(e("netlink"))?;
    let used: Vec<Cidr> = host
        .addrs()
        .map_err(e("listing addresses"))?
        .into_iter()
        .map(|(_, ip, prefix)| Cidr::containing(ip, prefix))
        .collect();
    let transit = kubemu_net::uplink_subnet(&used).ok_or_else(|| {
        format!(
            "pod networking: no /30 of {} is free on this host for the cluster's uplink",
            kubemu_net::TRANSIT
        )
    })?;
    let path = Path::new(NETNS_DIR).join(links::netns(pid, name));
    let ns = Arc::new(NetNs::create(&path).map_err(e("creating the network namespace"))?);
    let uplink = links::uplink(pid, n);
    let (host_end, cluster_end) = (transit.first_host(), transit.last_host());
    host.add_veth(&uplink, links::UPLINK_PEER, ns.as_fd())
        .map_err(e("creating the uplink"))?;
    let up = host
        .link_index(&uplink)
        .map_err(e("listing links"))?
        .ok_or_else(|| format!("pod networking: the uplink {uplink} vanished"))?;
    host.add_addr(up, host_end, transit.prefix())
        .and_then(|()| host.set_up(up, None))
        .map_err(e("addressing the uplink"))?;
    let gateway = cluster.pod_cidr.first_host();
    let bridge_index = ns
        .run(move || -> io::Result<u32> {
            let mut r = Rtnl::open()?;
            let b = r.add_bridge(links::BRIDGE, links::bridge_mac(cluster.pod_cidr))?;
            r.add_addr(b, gateway, cluster.pod_cidr.prefix())?;
            r.set_up(b, None)?;
            let u = r
                .link_index(links::UPLINK_PEER)?
                .ok_or_else(|| io::Error::other("the uplink's cluster end vanished"))?;
            r.add_addr(u, cluster_end, transit.prefix())?;
            r.set_up(u, None)?;
            r.add_default_route(host_end)?;
            netlink::enable_ip_forward()?;
            Ok(b)
        })
        .and_then(|r| r)
        .map_err(e("the cluster's bridge and uplink"))?;
    netlink::enable_ip_forward().map_err(e("enabling IP forwarding"))?;
    let pod = (cluster.pod_cidr.network(), cluster.pod_cidr.prefix());
    let egress = ns
        .run(move || netlink::add_masquerade("kubemu", pod, links::BRIDGE))
        .and_then(|r| r)
        .and_then(|()| {
            netlink::add_masquerade(
                &links::nft_table(pid, n),
                (transit.network(), transit.prefix()),
                &uplink,
            )
        });
    if let Err(err) = egress {
        eprintln!(
            "kubemu: WARNING: no egress masquerade, pods cannot reach outside the host: {err}"
        );
    }
    let host_resolv =
        String::from_utf8_lossy(&fs::read(Path::new("/etc/resolv.conf")).unwrap_or_default())
            .into_owned();
    Ok(Network {
        ns,
        bridge_index,
        gateway,
        cluster,
        domain: domain.to_owned(),
        host_resolv,
    })
}

/// What the proxy and DNS serve from.
#[derive(Debug, Default)]
struct Snapshot {
    plan: Plan,
    objects: Objects,
}

/// Whether and how NetworkPolicies are enforced, for the proxy and DNS.
#[derive(Clone, Copy, Debug)]
struct Policy {
    enforce: bool,
    gateway: Ipv4Addr,
}

impl Policy {
    /// Whether `snap`'s policies allow what `decide` asks; logs denials.
    fn allows(
        &self,
        snap: &Snapshot,
        what: impl FnOnce() -> String,
        decide: impl FnOnce(&policy::View<'_>) -> Verdict,
    ) -> bool {
        if !self.enforce {
            return true;
        }
        let v = snap.objects.decide(self.gateway, decide);
        if !v.allowed {
            eprintln!("kubemu: NetworkPolicy {v}: {}", what());
        }
        v.allowed
    }
}

/// The [`Dataplane`] of `kubemu up --executor real`: hands each plan to
/// the proxy task, which keeps the bridge addresses and listeners in step.
#[derive(Debug)]
pub struct Proxy {
    tx: watch::Sender<Arc<Snapshot>>,
}

impl Dataplane for Proxy {
    fn apply(&mut self, plan: &Plan, objects: Objects) {
        self.tx.send_replace(Arc::new(Snapshot {
            plan: plan.clone(),
            objects,
        }));
    }
}

/// Starts cluster DNS on `gateway:53` and the proxy task on `rt`, both in
/// the cluster's namespace; NodePorts on the host if `node_ports`. Both
/// stop when the [`Proxy`] drops. `faults` are the cluster's (ADR 0034).
/// `network_policy`: whether they enforce NetworkPolicies (ADR 0037).
pub fn start(
    env: Env,
    net: &Network,
    node_ports: bool,
    network_policy: bool,
    faults: Faults,
    rt: &Handle,
) -> Result<Proxy, String> {
    let _g = rt.enter();
    let dns_addr = SocketAddr::from((net.gateway, 53));
    let sock = net
        .ns
        .bind_udp(dns_addr)
        .and_then(tokio::net::UdpSocket::from_std)
        .map_err(|e| format!("cluster DNS on {dns_addr}: {e}"))?;
    let rtnl = net
        .ns
        .run(Rtnl::open)
        .and_then(|r| r)
        .map_err(|e| format!("netlink: {e}"))?;
    let (tx, rx) = watch::channel(Arc::new(Snapshot::default()));
    let upstreams = dns::nameservers(&net.host_resolv);
    let policy = Policy {
        enforce: network_policy,
        gateway: net.gateway,
    };
    let picks = Picks::default();
    if network_policy {
        // The reader first: the rules drop what no reader takes.
        let queue = net
            .ns
            .run(move || -> io::Result<NfQueue> {
                let q = NfQueue::open(QUEUE)
                    .map_err(|e| io::Error::other(format!("NFQUEUE (nfnetlink_queue): {e}")))?;
                netlink::add_netpol_queue(links::BRIDGE, QUEUE).map_err(|e| {
                    io::Error::other(format!(
                        "nftables queue and bridge conntrack (nft_queue, nf_conntrack_bridge): {e}"
                    ))
                })?;
                Ok(q)
            })
            .and_then(|r| r)
            // SAFETY: the NfQueue owns its socket until the AsyncFd drops
            // it, so its raw fd stays valid and the same.
            .and_then(|q| Ok(unsafe { AsyncFd::register(q) }?))
            .map_err(|e| {
                format!(
                    "NetworkPolicy enforcement needs kernel support this host lacks: {e}; \
                     run with --network-policy off to store NetworkPolicies without enforcing them (ADR 0037)"
                )
            })?;
        rt.spawn(serve_queue(
            queue,
            rx.clone(),
            policy,
            env.clone(),
            Arc::clone(&picks),
        ));
    }
    rt.spawn(serve_dns(
        Arc::new(sock),
        rx.clone(),
        net.domain.clone(),
        upstreams,
        faults.clone(),
        policy,
    ));
    rt.spawn(run_proxy(
        Ctx {
            env,
            ns: Arc::clone(&net.ns),
            faults,
            policy,
            snap: rx.clone(),
            picks,
        },
        rtnl,
        net.bridge_index,
        node_ports,
        rx,
    ));
    Ok(Proxy { tx })
}

type Backends = Arc<RwLock<Route>>;

/// Backends the NFQUEUE reader picked and allowed on a connection's SYN,
/// by the client's and the Service's addresses, until the proxy accepts
/// the connection (ADR 0037, amended).
type Picks = Arc<Mutex<BTreeMap<(SocketAddrV4, SocketAddrV4), (SocketAddrV4, MonoTime)>>>;

/// How long a pick waits for its connection; one whose handshake never
/// completes is dropped after it.
const PICK_TTL: Duration = Duration::from_secs(60);

/// What every connection of a cluster's proxy needs.
#[derive(Clone, Debug)]
struct Ctx {
    env: Env,
    ns: Arc<NetNs>,
    faults: Faults,
    policy: Policy,
    /// The latest objects, for NetworkPolicy decisions.
    snap: watch::Receiver<Arc<Snapshot>>,
    picks: Picks,
}

async fn run_proxy(
    ctx: Ctx,
    mut rtnl: Rtnl,
    bridge: u32,
    node_ports: bool,
    mut rx: watch::Receiver<Arc<Snapshot>>,
) {
    let mut addrs: BTreeSet<Ipv4Addr> = BTreeSet::new();
    let mut listeners: BTreeMap<Listener, (Backends, tokio::task::JoinHandle<()>)> =
        BTreeMap::new();
    while rx.changed().await.is_ok() {
        let snap = Arc::clone(&rx.borrow_and_update());
        let plan = &snap.plan;
        for ip in plan.service_ips.difference(&addrs.clone()) {
            match rtnl.add_addr(bridge, *ip, 32) {
                Ok(()) => {
                    addrs.insert(*ip);
                }
                Err(e) => eprintln!("kubemu: Service IP {ip} on the bridge: {e}"),
            }
        }
        listeners.retain(|l, (_, task)| {
            let keep = plan.listeners.contains_key(l);
            if !keep {
                task.abort();
            }
            keep
        });
        for ip in addrs.clone().difference(&plan.service_ips) {
            if rtnl.del_addr(bridge, *ip, 32).is_ok() {
                addrs.remove(ip);
            }
        }
        for (l, route) in &plan.listeners {
            if l.ip.is_none() && !node_ports {
                continue;
            }
            if let Some((b, _)) = listeners.get(l) {
                *b.write().expect("routes poisoned") = route.clone();
                continue;
            }
            // Cluster IPs in the cluster's namespace, NodePorts on the host.
            let addr = SocketAddr::from((l.ip.unwrap_or(Ipv4Addr::UNSPECIFIED), l.port));
            let bound = match l.ip {
                Some(_) => ctx.ns.bind_tcp(addr),
                None => kubemu_env_real::net::bind_tcp(&addr.to_string()),
            }
            .and_then(|s| tokio::net::TcpListener::from_std(s.into_std()));
            match bound {
                Ok(sock) => {
                    let b = Arc::new(RwLock::new(route.clone()));
                    let task = tokio::spawn(serve_tcp(sock, Arc::clone(&b), ctx.clone()));
                    listeners.insert(*l, (b, task));
                }
                // Retried on the next change.
                Err(e) => eprintln!("kubemu: Service {} on {addr}: {e}", route.service),
            }
        }
    }
    // The cluster is gone (`kubemu down`).
    for (_, task) in listeners.into_values() {
        task.abort();
    }
}

const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);

/// How long a stalled connection is held before it is closed.
const STALL: Duration = Duration::from_secs(600);

async fn serve_tcp(sock: tokio::net::TcpListener, route: Backends, ctx: Ctx) {
    let local = sock.local_addr().ok();
    loop {
        let Ok((client, from)) = sock.accept().await else {
            tokio::time::sleep(Duration::from_millis(100)).await;
            continue;
        };
        // Picked and allowed on the SYN (ADR 0037, amended).
        let picked = match (from, local) {
            (SocketAddr::V4(from), Some(SocketAddr::V4(svc))) => ctx
                .picks
                .lock()
                .expect("picks poisoned")
                .remove(&(from, svc))
                .map(|(b, _)| b),
            _ => None,
        };
        let (backend, fault, service) = {
            let r = route.read().expect("routes poisoned");
            let fault = ctx.faults.on_connection(&r.name, r.port);
            (
                picked.or_else(|| kubemu_net::proxy::pick(&r.backends, ctx.env.rng.as_ref())),
                fault,
                r.service.clone(),
            )
        };
        // ADR 0037 B1: the backend is picked first, as kube-proxy's DNAT,
        // then the client to that backend is decided.
        let denied = match (backend, from) {
            _ if picked.is_some() => false,
            (Some(b), SocketAddr::V4(from)) => !ctx.policy.allows(
                &ctx.snap.borrow(),
                || format!("{from} -> {b} (Service {service})"),
                |v| v.decide(&Conn::proxied(*from.ip(), b)),
            ),
            _ => false,
        };
        tokio::spawn(proxy_conn(
            client,
            backend,
            fault,
            denied,
            Arc::clone(&ctx.ns),
        ));
    }
}

/// Closes `s` with a reset (RST) rather than a FIN.
fn reset(s: &tokio::net::TcpStream) {
    let _ = s.set_zero_linger();
}

async fn proxy_conn(
    mut client: tokio::net::TcpStream,
    backend: Option<SocketAddrV4>,
    fault: Option<Fault>,
    denied: bool,
    ns: Arc<NetNs>,
) {
    if denied {
        // A NetworkPolicy dropped it: no data, then closed after the
        // time a connect to the backend would have waited.
        let _ = tokio::time::timeout(CONNECT_TIMEOUT, discard(&mut client)).await;
        return;
    }
    let mut budget = None;
    match fault {
        Some(Fault::Refuse) => return reset(&client),
        Some(Fault::Stall) => {
            let _ = tokio::time::timeout(STALL, discard(&mut client)).await;
            return;
        }
        Some(Fault::Latency { delay }) => tokio::time::sleep(delay).await,
        Some(Fault::Reset {
            after_bytes,
            direction,
        }) => budget = Some((after_bytes, direction)),
        _ => {}
    }
    // No ready endpoint: the connection is closed, as kube-proxy rejects it.
    let Some(backend) = backend else { return };
    let up = tokio::task::spawn_blocking(move || {
        ns.connect_tcp_timeout(backend.into(), CONNECT_TIMEOUT)
    })
    .await;
    let Ok(Ok(up)) = up else { return };
    let Ok(mut up) = tokio::net::TcpStream::from_std(up) else {
        return;
    };
    match budget {
        None => {
            let _ = tokio::io::copy_bidirectional(&mut client, &mut up).await;
        }
        Some((after, direction)) => {
            if copy_until(&mut client, &mut up, after, direction).await {
                reset(&client);
                reset(&up);
            }
        }
    }
}

/// Reads and drops what `client` sends until it closes.
async fn discard(client: &mut tokio::net::TcpStream) {
    let mut buf = [0u8; 4096];
    while matches!(tokio::io::AsyncReadExt::read(client, &mut buf).await, Ok(n) if n > 0) {}
}

/// Copies both ways until both sides are done, or until `after` bytes
/// went in `direction` (an injected reset); returns whether it reset.
async fn copy_until(
    client: &mut tokio::net::TcpStream,
    up: &mut tokio::net::TcpStream,
    after: u64,
    direction: Direction,
) -> bool {
    use std::sync::atomic::{AtomicU64, Ordering};
    use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
    if after == 0 {
        return true;
    }
    let left = AtomicU64::new(after);
    // Copies `r` to `w`; counts against `left` if `counted`. Returns
    // whether the budget ran out.
    async fn pump<R: AsyncRead + Unpin, W: AsyncWrite + Unpin>(
        mut r: R,
        mut w: W,
        left: &AtomicU64,
        counted: bool,
    ) -> bool {
        let mut buf = vec![0u8; 16 * 1024];
        loop {
            let n = match r.read(&mut buf).await {
                Ok(0) | Err(_) => {
                    let _ = w.shutdown().await;
                    return false;
                }
                Ok(n) => n,
            };
            let mut take = n;
            if counted {
                let l = left.load(Ordering::SeqCst);
                take = n.min(usize::try_from(l).unwrap_or(usize::MAX));
                left.fetch_sub(take as u64, Ordering::SeqCst);
            }
            if w.write_all(&buf[..take]).await.is_err() {
                return false;
            }
            if counted && left.load(Ordering::SeqCst) == 0 {
                return true;
            }
        }
    }
    let (cr, cw) = client.split();
    let (ur, uw) = up.split();
    let req = matches!(direction, Direction::Any | Direction::Request);
    let resp = matches!(direction, Direction::Any | Direction::Response);
    let mut a = std::pin::pin!(pump(cr, uw, &left, req));
    let mut b = std::pin::pin!(pump(ur, cw, &left, resp));
    let (mut a_done, mut b_done) = (false, false);
    while !(a_done && b_done) {
        tokio::select! {
            r = &mut a, if !a_done => { if r { return true; } a_done = true; }
            r = &mut b, if !b_done => { if r { return true; } b_done = true; }
        }
    }
    false
}

/// The NFQUEUE queue of a cluster's namespace (queues are per namespace).
const QUEUE: u16 = 100;

/// ADR 0037's kernel path: decides each new connection a pod opens (to
/// pods by IP, the node, a Service, out of the cluster) from the latest
/// objects; DNS queries pass, since DNS decides per query.
async fn serve_queue(
    mut q: AsyncFd<NfQueue>,
    rx: watch::Receiver<Arc<Snapshot>>,
    policy: Policy,
    env: Env,
    picks: Picks,
) {
    let mut gone = rx.clone();
    loop {
        tokio::select! {
            r = q.readable_mut() => {
                let Ok(mut ready) = r else { return };
                let packets = match ready.try_io(|q| q.get_mut().recv()) {
                    Ok(Ok(p)) => p,
                    Ok(Err(e)) => {
                        eprintln!("kubemu: NetworkPolicy queue: {e}");
                        continue;
                    }
                    Err(_would_block) => continue,
                };
                let snap = Arc::clone(&rx.borrow());
                for p in packets {
                    let accept = match Conn::of_packet(&p.packet) {
                        Some(c) if snap.plan.service_ips.contains(&c.dst) => {
                            Conn::source_port(&p.packet).is_none_or(|port| {
                                to_service(&snap, policy, &env, &picks, c, port)
                            })
                        }
                        Some(c) => policy.allows(
                            &snap,
                            || format!("{} -> {}:{}/{}", c.src, c.dst, c.port, c.protocol.as_str()),
                            |v| v.decide_from_pod(&c),
                        ),
                        None => true,
                    };
                    if let Err(e) = q.get_mut().verdict(p.id, accept) {
                        eprintln!("kubemu: NetworkPolicy verdict: {e}");
                    }
                }
            }
            // The cluster is gone (`kubemu down`).
            r = gone.changed() => if r.is_err() { return },
        }
    }
}

/// The SYN of `c` from `c.src:port` to a Service IP (ADR 0037 B1,
/// amended): picks the backend as the proxy would, decides the client to
/// it, and keeps an allowed pick for the proxy. A retransmitted SYN keeps
/// its connection's pick. Ports the proxy does not serve, and Services
/// without ready endpoints (the proxy closes those), pass.
fn to_service(
    snap: &Snapshot,
    policy: Policy,
    env: &Env,
    picks: &Picks,
    c: Conn,
    port: u16,
) -> bool {
    let route = snap.plan.listeners.get(&Listener {
        ip: Some(c.dst),
        port: c.port,
    });
    let (Some(r), Protocol::Tcp) = (route, c.protocol) else {
        return true;
    };
    let key = (
        SocketAddrV4::new(c.src, port),
        SocketAddrV4::new(c.dst, c.port),
    );
    let now = env.clock.now();
    let mut picks = picks.lock().expect("picks poisoned");
    picks.retain(|_, (_, at)| now.saturating_since(*at) < PICK_TTL);
    if picks.contains_key(&key) {
        return true;
    }
    let Some(b) = kubemu_net::proxy::pick(&r.backends, env.rng.as_ref()) else {
        return true;
    };
    let allowed = policy.allows(
        snap,
        || format!("{} -> {b} (Service {})", key.0, r.service),
        |v| v.decide(&Conn::proxied(c.src, b)),
    );
    if allowed {
        picks.insert(key, (b, now));
    }
    allowed
}

const UPSTREAM_TIMEOUT: Duration = Duration::from_secs(5);

async fn serve_dns(
    sock: Arc<tokio::net::UdpSocket>,
    rx: watch::Receiver<Arc<Snapshot>>,
    domain: String,
    upstreams: Vec<Ipv4Addr>,
    faults: Faults,
    policy: Policy,
) {
    let mut buf = vec![0u8; 4096];
    let mut gone = rx.clone();
    loop {
        let (n, from) = tokio::select! {
            r = sock.recv_from(&mut buf) => match r {
                Ok(r) => r,
                Err(_) => continue,
            },
            // The cluster is gone (`kubemu down`).
            r = gone.changed() => match r {
                Ok(()) => continue,
                Err(_) => return,
            },
        };
        let query = buf[..n].to_vec();
        // ADR 0037 C1: a query the pod's egress (or kube-system's
        // ingress) does not allow gets no answer, as a dropped packet.
        if let SocketAddr::V4(src) = from
            && !policy.allows(
                &rx.borrow(),
                || format!("DNS query from {src}"),
                |v| v.decide_dns(*src.ip(), Protocol::Udp),
            )
        {
            continue;
        }
        let fault = dns::question(&query).and_then(|(name, t)| faults.on_dns(&name, &t));
        let mut delay = None;
        match fault {
            Some(Fault::DnsServFail | Fault::DnsNxDomain) => {
                if let Answer::Reply(r) = dns::failure(&query, fault == Some(Fault::DnsNxDomain)) {
                    let _ = sock.send_to(&r, from).await;
                }
                continue;
            }
            Some(Fault::DnsNoAnswer) => continue,
            Some(Fault::DnsDelay { delay: d }) => delay = Some(d),
            _ => {}
        }
        let answer = {
            let snap = rx.borrow();
            let s: Vec<&Value> = snap.objects.services.iter().collect();
            let sl: Vec<&Value> = snap.objects.slices.iter().collect();
            dns::answer(&query, &domain, &s, &sl)
        };
        let sock = Arc::clone(&sock);
        let up = upstreams.first().copied();
        // Answered on a task of its own, so a delayed answer holds up no
        // other query.
        tokio::spawn(async move {
            if let Some(d) = delay {
                tokio::time::sleep(d).await;
            }
            let reply = match answer {
                Answer::Reply(r) => Some(r),
                Answer::Forward => match up {
                    Some(up) => forward(&query, SocketAddrV4::new(up, 53))
                        .await
                        .ok()
                        .flatten(),
                    None => None,
                },
                Answer::Drop => None,
            };
            if let Some(r) = reply {
                let _ = sock.send_to(&r, from).await;
            }
        });
    }
}

/// Sends `query` to `upstream` from the host, whose resolvers (such as
/// `127.0.0.53`) may answer only there, and waits for its reply.
async fn forward(query: &[u8], upstream: SocketAddrV4) -> io::Result<Option<Vec<u8>>> {
    let s = kubemu_env_real::net::bind_udp(SocketAddr::from((Ipv4Addr::UNSPECIFIED, 0)))
        .and_then(tokio::net::UdpSocket::from_std)?;
    s.connect(SocketAddr::V4(upstream)).await?;
    s.send(query).await?;
    let mut buf = vec![0u8; 65535];
    match tokio::time::timeout(UPSTREAM_TIMEOUT, s.recv(&mut buf)).await {
        Ok(Ok(n)) => Ok(Some(buf[..n].to_vec())),
        Ok(Err(e)) => Err(e),
        Err(_) => Ok(None),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpStream;

    /// Two connected sockets on loopback.
    async fn pair() -> (TcpStream, TcpStream) {
        let l = kubemu_env_real::net::bind_tcp("127.0.0.1:0").unwrap();
        let addr = l.local_addr().unwrap();
        let l = tokio::net::TcpListener::from_std(l.into_std()).unwrap();
        let a = TcpStream::from_std(kubemu_env_real::net::connect_tcp(addr).unwrap()).unwrap();
        let (b, _) = l.accept().await.unwrap();
        (a, b)
    }

    /// ADR 0034: a reset after N bytes in one direction passes exactly N
    /// of them, while the other direction flows freely.
    #[tokio::test]
    async fn resets_after_the_byte_budget() {
        for (direction, want_req, want_resp) in [
            (Direction::Request, 10, 100),
            (Direction::Response, 100, 10),
        ] {
            let (mut client, mut proxy_client) = pair().await;
            let (mut proxy_up, mut backend) = pair().await;
            let task = tokio::spawn(async move {
                let r = copy_until(&mut proxy_client, &mut proxy_up, 10, direction).await;
                if r {
                    reset(&proxy_client);
                    reset(&proxy_up);
                }
                r
            });
            // The free direction first: a reset loses what is still in
            // flight, as a real one does.
            let mut buf = [0u8; 100];
            if direction == Direction::Request {
                backend.write_all(&[2; 100]).await.unwrap();
                client.read_exact(&mut buf).await.unwrap();
                client.write_all(&[1; 100]).await.unwrap();
            } else {
                client.write_all(&[1; 100]).await.unwrap();
                backend.read_exact(&mut buf).await.unwrap();
                backend.write_all(&[2; 100]).await.unwrap();
            }
            let read_all = |mut s: TcpStream| async move {
                let mut got = Vec::new();
                let mut buf = [0u8; 256];
                loop {
                    match tokio::time::timeout(Duration::from_millis(500), s.read(&mut buf)).await {
                        Ok(Ok(n)) if n > 0 => got.extend_from_slice(&buf[..n]),
                        _ => return got.len(),
                    }
                }
            };
            let (b, c) = tokio::join!(read_all(backend), read_all(client));
            let (at_backend, at_client) = match direction {
                Direction::Request => (b, 100 + c),
                _ => (100 + b, c),
            };
            assert_eq!(
                (at_backend, at_client),
                (want_req, want_resp),
                "{direction:?}"
            );
            assert!(task.await.unwrap(), "{direction:?} reset");
        }
    }
}
