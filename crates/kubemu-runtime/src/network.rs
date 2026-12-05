//! Pod networking (ADR 0003, 0032): each cluster's network namespace
//! with its bridge, uplink and egress masquerade, the startup sweep of
//! leftovers, and the shell of the Service proxy and cluster DNS. What
//! they serve is decided in the core (`kubemu_net::proxy`,
//! `kubemu_net::dns`, `kubemu_controllers::network`); this module binds
//! sockets and copies bytes.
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
use std::sync::{Arc, RwLock};
use std::time::Duration;

use kubemu_controllers::network::Dataplane;
use kubemu_env::Env;
use kubemu_env_real::fs;
use kubemu_env_real::linux::{self, NetNs};
use kubemu_env_real::net::Dialer;
use kubemu_env_real::netlink::{self, Rtnl};
use kubemu_net::dns::{self, Answer};
use kubemu_net::proxy::{Listener, Plan, Route};
use kubemu_net::{Cidr, ClusterNetwork, links};
use serde_json::Value;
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
    services: Vec<Value>,
    slices: Vec<Value>,
}

/// The [`Dataplane`] of `kubemu up --executor real`: hands each plan to
/// the proxy task, which keeps the bridge addresses and listeners in step.
#[derive(Debug)]
pub struct Proxy {
    tx: watch::Sender<Arc<Snapshot>>,
}

impl Dataplane for Proxy {
    fn apply(&mut self, plan: &Plan, services: Vec<Value>, slices: Vec<Value>) {
        self.tx.send_replace(Arc::new(Snapshot {
            plan: plan.clone(),
            services,
            slices,
        }));
    }
}

/// Starts cluster DNS on `gateway:53` and the proxy task on `rt`, both in
/// the cluster's namespace; NodePorts on the host if `node_ports`. Both
/// stop when the [`Proxy`] drops.
pub fn start(env: Env, net: &Network, node_ports: bool, rt: &Handle) -> Result<Proxy, String> {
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
    rt.spawn(serve_dns(
        Arc::new(sock),
        rx.clone(),
        net.domain.clone(),
        upstreams,
    ));
    rt.spawn(run_proxy(
        env,
        Arc::clone(&net.ns),
        rtnl,
        net.bridge_index,
        node_ports,
        rx,
    ));
    Ok(Proxy { tx })
}

type Backends = Arc<RwLock<Route>>;

async fn run_proxy(
    env: Env,
    ns: Arc<NetNs>,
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
                Some(_) => ns.bind_tcp(addr),
                None => kubemu_env_real::net::bind_tcp(&addr.to_string()),
            }
            .and_then(|s| tokio::net::TcpListener::from_std(s.into_std()));
            match bound {
                Ok(sock) => {
                    let b = Arc::new(RwLock::new(route.clone()));
                    let task = tokio::spawn(serve_tcp(
                        sock,
                        Arc::clone(&b),
                        env.clone(),
                        Arc::clone(&ns),
                    ));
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

async fn serve_tcp(sock: tokio::net::TcpListener, route: Backends, env: Env, ns: Arc<NetNs>) {
    loop {
        let Ok((mut client, _)) = sock.accept().await else {
            tokio::time::sleep(Duration::from_millis(100)).await;
            continue;
        };
        let backend = {
            let r = route.read().expect("routes poisoned");
            kubemu_net::proxy::pick(&r.backends, env.rng.as_ref())
        };
        // No ready endpoint: the connection is closed, as kube-proxy rejects it.
        let Some(backend) = backend else { continue };
        let ns = Arc::clone(&ns);
        tokio::spawn(async move {
            let up = tokio::task::spawn_blocking(move || {
                ns.connect_tcp_timeout(backend.into(), CONNECT_TIMEOUT)
            })
            .await;
            let Ok(Ok(up)) = up else { return };
            let Ok(mut up) = tokio::net::TcpStream::from_std(up) else {
                return;
            };
            let _ = tokio::io::copy_bidirectional(&mut client, &mut up).await;
        });
    }
}

const UPSTREAM_TIMEOUT: Duration = Duration::from_secs(5);

async fn serve_dns(
    sock: Arc<tokio::net::UdpSocket>,
    rx: watch::Receiver<Arc<Snapshot>>,
    domain: String,
    upstreams: Vec<Ipv4Addr>,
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
        let answer = {
            let snap = rx.borrow();
            let s: Vec<&Value> = snap.services.iter().collect();
            let sl: Vec<&Value> = snap.slices.iter().collect();
            dns::answer(&query, &domain, &s, &sl)
        };
        match answer {
            Answer::Reply(r) => {
                let _ = sock.send_to(&r, from).await;
            }
            Answer::Forward => {
                let Some(up) = upstreams.first().copied() else {
                    continue;
                };
                let sock = Arc::clone(&sock);
                tokio::spawn(async move {
                    if let Ok(Some(r)) = forward(&query, SocketAddrV4::new(up, 53)).await {
                        let _ = sock.send_to(&r, from).await;
                    }
                });
            }
            Answer::Drop => {}
        }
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
