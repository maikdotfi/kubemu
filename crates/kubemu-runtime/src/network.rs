//! Pod networking on the host (ADR 0003): the
//! cluster bridge, the egress masquerade, the startup sweep of leftover
//! links, and the shell of the Service proxy and cluster DNS. What they
//! serve is decided in the core (`kubemu_net::proxy`, `kubemu_net::dns`,
//! `kubemu_controllers::network`); this module binds sockets and copies
//! bytes.
//!
//! Every host object is named after this process's PID
//! (`kubemu_net::links`): bridge `kmu<pid>`, veths `kmu<pid>v<n>`,
//! nftables table `kubemu-<pid>`. The sweep removes only names whose owner
//! is this PID or no longer a running kubemu process, so concurrent
//! `kubemu up`s on one host leave each other alone. The zygote removes
//! this process's objects when it exits (`worker::close`).

use std::collections::BTreeMap;
use std::collections::BTreeSet;
use std::io;
use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4};
use std::sync::{Arc, RwLock};
use std::time::Duration;

use kubemu_controllers::network::Dataplane;
use kubemu_env::Env;
use kubemu_env_real::fs;
use kubemu_env_real::netlink::{self, Rtnl};
use kubemu_net::dns::{self, Answer};
use kubemu_net::proxy::{Listener, Plan, Route};
use kubemu_net::{ClusterNetwork, links};
use serde_json::Value;
use tokio::runtime::Handle;
use tokio::sync::watch;

/// One cluster's network on this host.
#[derive(Clone, Debug)]
pub struct Network {
    pub bridge: String,
    pub bridge_index: u32,
    /// The bridge's address: the pods' default gateway and nameserver.
    pub gateway: Ipv4Addr,
    pub cluster: ClusterNetwork,
    pub domain: String,
    /// The host's `resolv.conf`, for `dnsPolicy: Default` and upstreams.
    pub host_resolv: String,
}

/// Removes the links and nftables tables of `pid`.
pub fn remove_owned(pid: u32) -> io::Result<()> {
    let mut rtnl = Rtnl::open()?;
    for l in rtnl.links()? {
        if links::link_owner(&l.name) == Some(pid) {
            rtnl.delete_link(l.index)?;
        }
    }
    netlink::delete_nft_table(&links::nft_table(pid))
}

/// Removes kubemu links and tables whose owner is `own` (a reused PID) or
/// is not a running kubemu process. Returns what it removed.
pub fn sweep(own: u32) -> io::Result<Vec<String>> {
    let stale = |pid: u32| pid == own || !netlink::is_kubemu_process(pid);
    let mut rtnl = Rtnl::open()?;
    let mut removed = Vec::new();
    for l in rtnl.links()? {
        if links::link_owner(&l.name).is_some_and(stale) {
            rtnl.delete_link(l.index)?;
            removed.push(l.name);
        }
    }
    for t in netlink::nft_tables()? {
        if links::nft_table_owner(&t).is_some_and(stale) {
            netlink::delete_nft_table(&t)?;
            removed.push(format!("nftables table {t}"));
        }
    }
    Ok(removed)
}

/// Serializes picking CIDRs and creating bridges across the host's
/// kubemus. Not under `--state-dir`: kubemus with different state
/// directories share the host's addresses.
const LOCK: &str = "/run/kubemu/network.lock";

/// Sweeps leftovers, then creates this process's bridge for the first of
/// `candidates` (in order of preference) with no address on the host
/// inside its CIDRs, and its egress masquerade. Two bridges on one subnet
/// break routing, so the bridge's address is what marks a pair as taken;
/// a host-wide lock held until the bridge is addressed keeps concurrent
/// kubemus from taking the same pair. Fails when every candidate is in
/// use.
pub fn setup(candidates: &[ClusterNetwork], domain: &str) -> Result<Network, String> {
    let pid = std::process::id();
    fn e(what: &'static str) -> impl Fn(io::Error) -> String {
        move |err| format!("pod networking: {what}: {err}")
    }
    let _lock = fs::lock(std::path::Path::new(LOCK)).map_err(e(LOCK))?;
    let removed = sweep(pid).map_err(e("removing leftover links"))?;
    if !removed.is_empty() {
        eprintln!(
            "kubemu: removed leftovers of exited kubemu processes: {}",
            removed.join(", ")
        );
    }
    let mut rtnl = Rtnl::open().map_err(e("netlink"))?;
    let names: BTreeMap<u32, String> = rtnl
        .links()
        .map_err(e("listing links"))?
        .into_iter()
        .map(|l| (l.index, l.name))
        .collect();
    let addrs = rtnl.addrs().map_err(e("listing addresses"))?;
    let in_use = |c: &ClusterNetwork| {
        addrs.iter().find_map(|&(idx, ip, prefix)| {
            let cidr = [c.pod_cidr, c.service_cidr]
                .into_iter()
                .find(|cidr| cidr.contains(ip))?;
            let link = names.get(&idx).map_or("?", String::as_str);
            Some(format!(
                "{cidr} is in use on this host ({ip}/{prefix} on {link}, perhaps another kubemu up)"
            ))
        })
    };
    let Some(&cluster) = candidates.iter().find(|c| in_use(c).is_none()) else {
        let first = candidates.first().and_then(in_use).unwrap_or_default();
        let all = match candidates.len() {
            1 => String::new(),
            n => format!(", and so are the other {} default pairs", n - 1),
        };
        return Err(format!(
            "{first}{all}; pass --pod-cidr and --service-cidr ranges of their own"
        ));
    };
    let bridge = links::bridge(pid);
    let gateway = cluster.pod_cidr.first_host();
    let bridge_index = rtnl
        .add_bridge(&bridge, links::bridge_mac(cluster.pod_cidr))
        .map_err(e("creating the bridge"))?;
    rtnl.add_addr(bridge_index, gateway, cluster.pod_cidr.prefix())
        .map_err(e("addressing the bridge"))?;
    rtnl.set_up(bridge_index, None)
        .map_err(e("bringing the bridge up"))?;
    netlink::enable_ip_forward().map_err(e("enabling IP forwarding"))?;
    let pod = (cluster.pod_cidr.network(), cluster.pod_cidr.prefix());
    if let Err(err) = netlink::add_masquerade(&links::nft_table(pid), pod, &bridge) {
        eprintln!(
            "kubemu: WARNING: no egress masquerade, pods cannot reach outside the host: {err}"
        );
    }
    let host_resolv = String::from_utf8_lossy(
        &fs::read(std::path::Path::new("/etc/resolv.conf")).unwrap_or_default(),
    )
    .into_owned();
    Ok(Network {
        bridge,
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

/// Starts cluster DNS on `gateway:53` and the proxy task on `rt`.
pub fn start(env: Env, net: &Network, rt: &Handle) -> Result<Proxy, String> {
    let _g = rt.enter();
    let dns_addr = SocketAddr::from((net.gateway, 53));
    let sock = kubemu_env_real::net::bind_udp(dns_addr)
        .and_then(tokio::net::UdpSocket::from_std)
        .map_err(|e| format!("cluster DNS on {dns_addr}: {e}"))?;
    let rtnl = Rtnl::open().map_err(|e| format!("netlink: {e}"))?;
    let (tx, rx) = watch::channel(Arc::new(Snapshot::default()));
    let upstreams = dns::nameservers(&net.host_resolv);
    rt.spawn(serve_dns(
        Arc::new(sock),
        rx.clone(),
        net.domain.clone(),
        upstreams,
    ));
    rt.spawn(run_proxy(env, rtnl, net.bridge_index, rx));
    Ok(Proxy { tx })
}

type Backends = Arc<RwLock<Route>>;

async fn run_proxy(env: Env, mut rtnl: Rtnl, bridge: u32, mut rx: watch::Receiver<Arc<Snapshot>>) {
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
            if let Some((b, _)) = listeners.get(l) {
                *b.write().expect("routes poisoned") = route.clone();
                continue;
            }
            let addr = SocketAddr::from((l.ip.unwrap_or(Ipv4Addr::UNSPECIFIED), l.port));
            let bound = kubemu_env_real::net::bind_tcp(&addr.to_string())
                .and_then(|s| tokio::net::TcpListener::from_std(s.into_std()));
            match bound {
                Ok(sock) => {
                    let b = Arc::new(RwLock::new(route.clone()));
                    let task = tokio::spawn(serve_tcp(sock, Arc::clone(&b), env.clone()));
                    listeners.insert(*l, (b, task));
                }
                // Retried on the next change.
                Err(e) => eprintln!("kubemu: Service {} on {addr}: {e}", route.service),
            }
        }
    }
}

const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);

async fn serve_tcp(sock: tokio::net::TcpListener, route: Backends, env: Env) {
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
        tokio::spawn(async move {
            let up = tokio::task::spawn_blocking(move || {
                kubemu_env_real::net::connect_tcp_timeout(backend.into(), CONNECT_TIMEOUT)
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
    loop {
        let Ok((n, from)) = sock.recv_from(&mut buf).await else {
            continue;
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

/// Sends `query` to `upstream` and waits for its reply.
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
