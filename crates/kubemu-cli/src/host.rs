//! The clusters of one `kubemu up` process (ADR 0033): the first, started
//! with the process, and forks of snapshots, started and stopped through
//! the control API (`/kubemu/v1alpha1/...`) that the `kubemu snapshot`,
//! `kubemu down`, `kubemu faults` and `kubemu replay` commands call.
//!
//! Each cluster's fault schedule lives in the `Api` (ADR 0034); its fired
//! faults are appended to `<state-dir>/clusters/<cluster>/faults.jsonl`,
//! which starts empty with the cluster.
//!
//! Every cluster shares the process's `Api`, environment, tokio runtime,
//! image store and zygote; each has its own controllers, executor (with a
//! zygote of its own, spawned from the process's), network namespace,
//! cgroup, volume root and host ports.

use std::collections::{BTreeMap, BTreeSet};
use std::io::Write as _;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use kubemu_api::{ClusterNetwork, HttpRequest, HttpResponse};
use kubemu_apiserver::{Control, Shared};
use kubemu_env::Env;
use kubemu_snapshot::Snapshot;
use serde_json::{Value, json};
use tokio::runtime::Handle;
use tokio::sync::watch;

/// What every cluster of the process shares.
#[derive(Debug)]
pub struct Host {
    pub env: Env,
    pub rt: Handle,
    pub real: bool,
    /// The address host listeners bind (`--host`).
    pub bind: String,
    pub state_dir: PathBuf,
    /// Volume roots are `<volume_dir>/<cluster>`.
    pub volume_dir: PathBuf,
    pub domain: String,
    /// The process's zygote, which spawns each cluster's (real mode).
    pub zygote: Option<Mutex<kubemu_env_real::zygote::Zygote>>,
    /// The `Api` the clusters share, through the first cluster's handle.
    pub api: Arc<Shared>,
    state: Mutex<State>,
    /// Each cluster's open `faults.jsonl`.
    fault_logs: Arc<Mutex<BTreeMap<String, FaultLog>>>,
}

/// A cluster's `faults.jsonl`, or why it could not be written.
enum FaultLog {
    Open(Box<dyn std::io::Write + Send>),
    Failed,
}

impl std::fmt::Debug for FaultLog {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Open(_) => "Open",
            Self::Failed => "Failed",
        })
    }
}

/// Where a cluster's fired faults are logged.
pub fn fault_log_path(state_dir: &std::path::Path, cluster: &str) -> PathBuf {
    state_dir
        .join("clusters")
        .join(cluster)
        .join("faults.jsonl")
}

#[derive(Debug, Default)]
struct State {
    clusters: BTreeMap<String, Running>,
    snapshots: BTreeMap<String, Saved>,
    next_index: u64,
}

/// A cluster being served.
#[derive(Debug)]
pub struct Running {
    index: u64,
    node: String,
    volume_root: PathBuf,
    pub server: SocketAddr,
    pub ingress: Option<SocketAddr>,
    /// The pod network (real mode), for the startup banner.
    pub pod_net: Option<kubemu_runtime::network::Network>,
    /// The snapshot it was forked from.
    from: Option<String>,
    stop: watch::Sender<bool>,
    controllers: tokio::task::JoinHandle<()>,
    closer: Option<kubemu_runtime::Closer>,
}

#[derive(Debug)]
struct Saved {
    snap: Snapshot,
    /// Its volumes' copies (real mode).
    dir: Option<PathBuf>,
    /// Whether its cluster served an ingress, so forks do.
    ingress: bool,
    /// Taken by a fork of a live cluster: deleted with its last fork.
    anonymous: bool,
}

/// How to start a cluster whose objects are already in the `Api`.
#[derive(Debug)]
pub struct Start {
    pub name: String,
    pub node: String,
    pub net: ClusterNetwork,
    pub port: u16,
    pub ingress_port: Option<u16>,
    /// The first cluster serves the control API; forks do not.
    pub control: Option<Arc<dyn Control>>,
    /// A fork: the snapshot it comes from.
    pub from: Option<String>,
    /// The snapshot's volume copies, which the fork's volumes overlay.
    pub lower: Option<PathBuf>,
}

fn err(status: u16, msg: impl Into<String>) -> HttpResponse {
    let reason = match status {
        404 => "NotFound",
        409 => "Conflict",
        422 => "Invalid",
        _ => "InternalError",
    };
    HttpResponse::error(&kubemu_api::ApiError::new(status, reason, msg.into()))
}

impl Host {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        env: Env,
        rt: Handle,
        real: bool,
        bind: String,
        state_dir: PathBuf,
        volume_dir: PathBuf,
        zygote: Option<kubemu_env_real::zygote::Zygote>,
        api: Arc<Shared>,
    ) -> Arc<Self> {
        let fault_logs: Arc<Mutex<BTreeMap<String, FaultLog>>> = Arc::default();
        let (logs, dir) = (Arc::clone(&fault_logs), state_dir.clone());
        api.with_api(|a| {
            a.set_fault_sink(kubemu_api::FaultSink(Arc::new(move |cluster, inj| {
                let mut logs = logs.lock().expect("fault logs poisoned");
                let log = logs.entry(cluster.to_owned()).or_insert_with(|| {
                    let path = fault_log_path(&dir, cluster);
                    let opened = path
                        .parent()
                        .map_or(Ok(()), kubemu_env_real::fs::create_dir_all)
                        .and_then(|()| kubemu_env_real::fs::open_append(&path));
                    match opened {
                        Ok(f) => FaultLog::Open(Box::new(f)),
                        Err(e) => {
                            eprintln!(
                                "kubemu: cannot log faults to {}: {e}; `kubemu faults log` still shows them",
                                path.display()
                            );
                            FaultLog::Failed
                        }
                    }
                });
                if let FaultLog::Open(w) = log {
                    let _ = writeln!(w, "{}", inj.to_json());
                }
            })));
        });
        Arc::new(Self {
            env,
            rt,
            real,
            bind,
            state_dir,
            volume_dir,
            domain: "cluster.local".into(),
            zygote: zygote.map(Mutex::new),
            api,
            state: Mutex::default(),
            fault_logs,
        })
    }

    fn state(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().expect("host state poisoned")
    }

    fn runtime_cfg(&self, name: &str, index: u64, fork: bool) -> kubemu_runtime::Config {
        kubemu_runtime::Config {
            state_dir: self.state_dir.clone(),
            cluster: name.to_owned(),
            volume_root: self.volume_dir.join(name),
            index,
            fork,
        }
    }

    /// Starts serving cluster `s.name`, already in the `Api`. On an error,
    /// what was started is stopped again; the `Api` keeps the cluster.
    pub fn start(&self, s: Start) -> Result<(), String> {
        let index = {
            let mut st = self.state();
            st.next_index += 1;
            st.next_index - 1
        };
        let cfg = self.runtime_cfg(&s.name, index, s.from.is_some());
        let volume_root = cfg.volume_root.clone();
        if !volume_root.is_absolute() {
            return Err("--volume-dir must be absolute".into());
        }
        // A cluster's fault log starts empty, a fork's too (ADR 0034).
        self.fault_logs
            .lock()
            .expect("fault logs poisoned")
            .remove(&s.name);
        let _ = kubemu_env_real::fs::remove_file(&fault_log_path(&self.state_dir, &s.name));
        let mut closer = None;
        let result = self.start_inner(&s, &cfg, &mut closer);
        match result {
            Ok((server, ingress, pod_net, stop, controllers)) => {
                self.state().clusters.insert(
                    s.name.clone(),
                    Running {
                        index,
                        node: s.node,
                        volume_root,
                        server,
                        ingress,
                        pod_net,
                        from: s.from,
                        stop,
                        controllers,
                        closer,
                    },
                );
                Ok(())
            }
            Err(e) => {
                if let Some(c) = closer {
                    c.close();
                } else if self.real {
                    // Nothing else removes what was set up.
                    let _ =
                        kubemu_runtime::network::remove_cluster(std::process::id(), index, &s.name);
                    if cfg.fork {
                        kubemu_runtime::volumes::remove_root(&volume_root);
                    }
                }
                Err(e)
            }
        }
    }

    #[allow(clippy::type_complexity)]
    fn start_inner(
        &self,
        s: &Start,
        cfg: &kubemu_runtime::Config,
        closer: &mut Option<kubemu_runtime::Closer>,
    ) -> Result<
        (
            SocketAddr,
            Option<SocketAddr>,
            Option<kubemu_runtime::network::Network>,
            watch::Sender<bool>,
            tokio::task::JoinHandle<()>,
        ),
        String,
    > {
        let env = &self.env;
        let rt = &self.rt;
        let volume_root = &cfg.volume_root;
        let faults = self
            .api
            .with_api(|api| api.faults(&s.name).cloned())
            .ok_or_else(|| format!("no cluster {:?} in the API", s.name))?;
        let mut pod_net = None;
        let mut dataplane = None;
        if self.real {
            kubemu_runtime::claim_cluster_dir(cfg)?;
            if let Some(lower) = &s.lower {
                kubemu_runtime::volumes::mount_overlays(lower, volume_root)
                    .map_err(|e| format!("mounting the fork's volumes: {e}"))?;
            }
            let n = kubemu_runtime::network::setup(s.net, &s.name, cfg.index, &self.domain)?;
            dataplane = Some(kubemu_runtime::network::start(
                env.clone(),
                &n,
                s.from.is_none(),
                faults.clone(),
                rt,
            )?);
            pod_net = Some(n);
        }
        let changed = Arc::new(tokio::sync::Notify::new());
        let mut streams: Arc<dyn kubemu_apiserver::PodStreams> =
            Arc::new(kubemu_apiserver::SimStreams);
        let executor: Box<dyn kubemu_controllers::kubelet::executor::WorkloadExecutor> =
            match (&self.zygote, &pod_net) {
                (Some(z), Some(n)) => {
                    let x = kubemu_runtime::RealExecutor::new(
                        &mut z.lock().expect("zygote poisoned"),
                        cfg.clone(),
                        n.clone(),
                        env.clone(),
                        rt.clone(),
                        changed.clone(),
                    )
                    .map_err(|e| format!("cannot start the real executor: {e}"))?;
                    streams = x.streams();
                    *closer = Some(x.closer());
                    Box::new(x)
                }
                _ => Box::new(kubemu_controllers::kubelet::SimExecutor::new(env.clone())),
            };
        let mut controllers = kubemu_controllers::standard_with(
            env,
            &s.node,
            s.net,
            &volume_root.to_string_lossy(),
            executor,
        );
        controllers.push(Box::new(kubemu_scheduler::Scheduler::new(env.clone())));
        // Only real pods create volume directories; removing those no
        // PersistentVolume references is the shell's (ADR 0018).
        if self.real {
            controllers.push(Box::new(
                kubemu_controllers::volume::VolumeSweepController::new(Box::new(
                    kubemu_runtime::volumes::DirSweeper::new(volume_root.clone()),
                )),
            ));
        }
        if let Some(d) = dataplane {
            let mut c = kubemu_controllers::network::ServiceProxyController::new(Box::new(d));
            if let Some(from) = &s.from {
                c = c.without_node_ports(format!(
                    "cluster {} is a fork of snapshot {from}, whose cluster holds the same NodePorts on this host, so they are not served on the host; use the cluster's ingress port or kubectl port-forward",
                    s.name
                ));
            }
            controllers.push(Box::new(c));
        }
        let dialer: Arc<dyn kubemu_env_real::net::Dialer> = match &pod_net {
            Some(n) => n.ns.clone(),
            None => Arc::new(kubemu_env_real::net::Host),
        };
        // The built-in ingress (ADR 0022): one port per cluster, under either
        // executor; simulated pods are routed to but not dialled.
        let mut ingress = None;
        if let Some(port) = s.ingress_port {
            let at = format!("{}:{port}", self.bind);
            let l = kubemu_env_real::net::bind_tcp(&at)
                .map_err(|e| format!("cannot listen for ingress on {at}: {e}"))?;
            let addr = l.local_addr().map_err(|e| e.to_string())?;
            let d = pod_net.as_ref().map(|_| dialer.clone());
            let proxy = kubemu_runtime::ingress::start(env.clone(), l, d, faults.clone(), rt)?;
            // What Ingress status reports: a wildcard bind is reached on loopback.
            let shown = if addr.ip().is_unspecified() {
                "127.0.0.1".to_owned()
            } else {
                addr.ip().to_string()
            };
            controllers.push(Box::new(
                kubemu_controllers::ingress::IngressController::new(Box::new(proxy), &shown),
            ));
            ingress = Some(addr);
        }
        let at = format!("{}:{}", self.bind, s.port);
        let listener = kubemu_env_real::net::bind_tcp(&at)
            .map_err(|e| format!("cannot listen on {at}: {e}"))?;
        let addr = listener.local_addr().map_err(|e| e.to_string())?;
        // Clients on the host use the listener's address, loopback for a
        // wildcard bind; pods use the bridge gateway (ADR 0027), in the
        // cluster's network namespace (ADR 0032).
        let shown = if addr.ip().is_unspecified() {
            SocketAddr::new(std::net::Ipv4Addr::LOCALHOST.into(), addr.port())
        } else {
            addr
        };
        let mut pod_listener = None;
        let mut advertised = shown;
        if let Some(n) = &pod_net {
            let gw = SocketAddr::from((n.gateway, 6443));
            pod_listener = Some(
                n.ns.bind_tcp(gw)
                    .map_err(|e| format!("cannot listen on the bridge gateway {gw}: {e}"))?,
            );
            advertised = gw;
        }
        let mut manager = kubemu_controllers::Manager::new(controllers);
        self.api.with_api(|api| {
            api.cover_addresses(&s.name, &[shown.ip(), advertised.ip()]);
            api.advertise(&s.name, advertised);
            // Ready before serving: the node and default ServiceAccounts
            // exist by the first request (README §4.4); a fork's pods are
            // restarting.
            manager.settle(api, &s.name, 100);
        });
        let shared = self.api.sibling(&s.name, streams, dialer);
        let (stop, stopped) = watch::channel(false);
        let until = |mut rx: watch::Receiver<bool>| async move {
            let _ = rx.wait_for(|v| *v).await;
        };
        let host_shared = match &s.control {
            Some(c) => shared.with_control(Arc::clone(c)),
            None => Arc::clone(&shared),
        };
        let _g = rt.enter();
        rt.spawn(kubemu_apiserver::serve(
            vec![listener],
            host_shared,
            until(stopped.clone()),
        ));
        if let Some(l) = pod_listener {
            rt.spawn(kubemu_apiserver::serve(
                vec![l],
                Arc::clone(&shared),
                until(stopped),
            ));
        }
        let controllers = rt.spawn(kubemu_apiserver::run_controllers(shared, manager, changed));
        Ok((shown, ingress, pod_net, stop, controllers))
    }

    /// Shutdown: abandons every real executor's image pulls and closes
    /// its zygote, which removes what the cluster set up.
    pub fn close_all(&self) {
        for r in self.state().clusters.values() {
            if let Some(c) = &r.closer {
                c.close();
            }
        }
    }

    /// The cluster's state, for the banner and kubeconfigs.
    pub fn with_running<T>(&self, name: &str, f: impl FnOnce(&Running) -> T) -> Option<T> {
        self.state().clusters.get(name).map(f)
    }

    /// Stops cluster `name`: its listeners, controllers and pods, its
    /// network and a fork's volumes; then removes it from the `Api`.
    fn down(&self, name: &str) -> Result<(), String> {
        let r = self
            .state()
            .clusters
            .remove(name)
            .ok_or_else(|| format!("no cluster {name:?}"))?;
        let _ = r.stop.send(true);
        r.controllers.abort();
        match &r.closer {
            // The cluster's zygote kills its containers and removes its
            // pods, cgroup, network and a fork's volumes.
            Some(c) => c.close(),
            None if self.real => {
                let _ = kubemu_runtime::network::remove_cluster(std::process::id(), r.index, name);
            }
            None => {}
        }
        self.api.with_api(|api| api.remove_cluster(name));
        if let Some(from) = &r.from {
            let mut st = self.state();
            let used = st.clusters.values().any(|c| c.from.as_ref() == Some(from));
            if !used && st.snapshots.get(from).is_some_and(|s| s.anonymous) {
                let s = st.snapshots.remove(from).expect("checked");
                drop(st);
                remove_snapshot_dir(&s);
            }
        }
        Ok(())
    }

    /// Saves cluster `cluster` as snapshot `name`: its pods frozen while
    /// the store is captured and its volumes copied (real mode).
    fn save(&self, name: &str, cluster: &str, anonymous: bool) -> Result<Value, String> {
        if self.state().snapshots.contains_key(name) {
            return Err(format!("snapshot {name:?} exists"));
        }
        let (index, node, root, ingress) = self
            .with_running(cluster, |r| {
                (
                    r.index,
                    r.node.clone(),
                    r.volume_root.clone(),
                    r.ingress.is_some(),
                )
            })
            .ok_or_else(|| format!("no cluster {cluster:?}"))?;
        let t0 = self.env.clock.now();
        let mut dir = None;
        let snap = if self.real {
            let cfg = self.runtime_cfg(cluster, index, false);
            kubemu_runtime::freeze(&cfg, true, Duration::from_secs(10))?;
            let snap = self
                .api
                .with_api(|api| Snapshot::save(api, cluster, vec![node], &root.to_string_lossy()));
            let d = cfg.snapshots_dir().join(name);
            let copied = snap.as_ref().map_err(|e| e.message.clone()).and_then(|_| {
                kubemu_runtime::volumes::copy_volumes(&root, &d)
                    .map_err(|e| format!("copying the volumes: {e}"))
            });
            let thawed = kubemu_runtime::freeze(&cfg, false, Duration::from_secs(10));
            if let Err(e) = copied {
                let _ = kubemu_env_real::fs::remove_dir_all(&d);
                return Err(e);
            }
            thawed?;
            dir = Some(d);
            snap.expect("checked above")
        } else {
            self.api
                .with_api(|api| Snapshot::save(api, cluster, vec![node], &root.to_string_lossy()))
                .map_err(|e| e.message.clone())?
        };
        let paused = self.env.clock.now().saturating_since(t0);
        self.state().snapshots.insert(
            name.to_owned(),
            Saved {
                snap,
                dir,
                ingress,
                anonymous,
            },
        );
        Ok(json!({"name": name, "cluster": cluster, "pausedMs": paused.as_millis() as u64}))
    }

    /// Forks snapshot `from` (or a fresh one of cluster `live`) into a
    /// new cluster `to`, served once its controllers settled.
    fn fork(
        &self,
        to: &str,
        from: Option<&str>,
        live: Option<&str>,
        port: u16,
        ingress_port: Option<u16>,
    ) -> Result<Value, String> {
        if self.state().clusters.contains_key(to) {
            return Err(format!("cluster {to:?} exists"));
        }
        let from = match (from, live) {
            (Some(f), None) => f.to_owned(),
            (None, Some(c)) => {
                let name = format!("{c}-for-{to}");
                self.save(&name, c, true)?;
                name
            }
            _ => return Err("give exactly one of snapshot and from".into()),
        };
        let t0 = self.env.clock.now();
        let (snap, lower, ingress) = {
            let st = self.state();
            let s = st
                .snapshots
                .get(&from)
                .ok_or_else(|| format!("no snapshot {from:?}"))?;
            (s.snap.clone(), s.dir.clone(), s.ingress)
        };
        let root = self.volume_dir.join(to);
        self.api
            .with_api(|api| snap.fork(api, to, &root.to_string_lossy()))
            .map_err(|e| e.message.clone())?;
        let started = self.start(Start {
            name: to.to_owned(),
            node: snap.nodes().first().cloned().unwrap_or_default(),
            net: *snap.network(),
            port,
            ingress_port: ingress_port.or(ingress.then_some(0)),
            control: None,
            from: Some(from.clone()),
            lower,
        });
        if let Err(e) = started {
            self.api.with_api(|api| api.remove_cluster(to));
            return Err(e);
        }
        let ms = self.env.clock.now().saturating_since(t0).as_millis() as u64;
        let ready = ready_pods(snap.state().store());
        Ok(self.describe(
            to,
            json!({"snapshot": from, "forkMs": ms, "readyPods": ready}),
        ))
    }

    /// A cluster as the control API shows it, with `extra` merged in.
    fn describe(&self, name: &str, extra: Value) -> Value {
        let (server, ingress, from) = self
            .with_running(name, |r| (r.server, r.ingress, r.from.clone()))
            .unwrap_or((SocketAddr::from(([0, 0, 0, 0], 0)), None, None));
        let url = kubemu_apiserver::server_url(server);
        let ca = self.api.with_api(|api| {
            api.pki(name)
                .map(|p| p.ca_pem().to_owned())
                .unwrap_or_default()
        });
        let mut v = json!({
            "name": name,
            "server": url,
            "ingress": ingress.map(|a| a.to_string()),
            "snapshot": from,
            "kubeconfig": kubemu_apiserver::kubeconfig(name, &url, &ca),
        });
        if let (Some(m), Value::Object(e)) = (v.as_object_mut(), extra) {
            for (k, x) in e {
                if !x.is_null() {
                    m.insert(k, x);
                }
            }
        }
        v
    }

    /// `/clusters/<cluster>/<sub>`: the cluster's fault schedule, log and
    /// replay (ADR 0034).
    fn faults(&self, method: &str, cluster: &str, sub: &str, body: &Value) -> HttpResponse {
        if self.with_running(cluster, |_| ()).is_none() {
            return err(404, format!("no cluster {cluster:?}"));
        }
        let Some(f) = self.api.with_api(|api| api.faults(cluster).cloned()) else {
            return err(404, format!("no cluster {cluster:?}"));
        };
        let parse = |v: &Value| {
            self.api
                .with_api(|api| api.parse_faults(v))
                .map_err(|e| err(422, e.message))
        };
        match (method, sub) {
            ("GET", "faultschedule") => match f.describe() {
                Some(v) => HttpResponse::json(200, v),
                None => err(404, format!("cluster {cluster:?} has no FaultSchedule")),
            },
            ("PUT" | "POST", "faultschedule") => match parse(body) {
                Ok(s) => {
                    f.apply(s);
                    HttpResponse::json(200, f.describe().unwrap_or_default())
                }
                Err(r) => r,
            },
            ("DELETE", "faultschedule") => {
                let had = f.clear();
                HttpResponse::json(200, json!({"cluster": cluster, "cleared": had}))
            }
            ("GET", "faults") => {
                let items: Vec<Value> = f.log().iter().map(|i| i.to_json()).collect();
                HttpResponse::json(200, json!({"items": items}))
            }
            ("POST", "replay") => {
                let log = match kubemu_faults::Logged::parse_log(body["log"].as_str().unwrap_or(""))
                {
                    Ok(l) => l,
                    Err(e) => return err(422, format!("log: {e}")),
                };
                match parse(&body["schedule"]) {
                    Ok(s) => {
                        f.replay(s, &log);
                        HttpResponse::json(201, replay_json(&f))
                    }
                    Err(r) => r,
                }
            }
            ("GET", "replay") => match f.replay_status() {
                Some(_) => HttpResponse::json(200, replay_json(&f)),
                None => err(404, format!("cluster {cluster:?} is not replaying")),
            },
            _ => err(
                404,
                format!("{method} clusters/{cluster}/{sub} is not served"),
            ),
        }
    }

    fn delete_snapshot(&self, name: &str) -> Result<(), String> {
        let mut st = self.state();
        if !st.snapshots.contains_key(name) {
            return Err(format!("no snapshot {name:?}"));
        }
        let users: Vec<&str> = st
            .clusters
            .iter()
            .filter(|(_, c)| c.from.as_deref() == Some(name))
            .map(|(n, _)| n.as_str())
            .collect();
        if !users.is_empty() {
            return Err(format!(
                "snapshot {name:?} is in use by {}; stop them first (kubemu down)",
                users.join(", ")
            ));
        }
        let s = st.snapshots.remove(name).expect("checked");
        drop(st);
        remove_snapshot_dir(&s);
        Ok(())
    }
}

fn remove_snapshot_dir(s: &Saved) {
    if let Some(d) = &s.dir {
        let _ = kubemu_env_real::fs::remove_dir_all(d);
    }
}

/// `namespace/name` of the pods Ready in `store`.
fn ready_pods(store: &kubemu_store::ClusterStore<kubemu_api::Obj>) -> Vec<String> {
    let r = kubemu_controllers::res("", "pods");
    store
        .list(&kubemu_api::object::storage_resource(r), None)
        .0
        .into_iter()
        .filter(|(_, o)| {
            o.value["status"]["conditions"]
                .as_array()
                .into_iter()
                .flatten()
                .any(|c| c["type"] == "Ready" && c["status"] == "True")
        })
        .map(|(k, _)| format!("{}/{}", k.namespace, k.name))
        .collect()
}

/// Wraps the [`Host`] as the process's [`Control`].
#[derive(Debug)]
pub struct HostControl(pub Arc<Host>);

const PREFIX: &str = "/kubemu/v1alpha1/";

impl Control for HostControl {
    fn call(&self, req: &HttpRequest) -> HttpResponse {
        let h = &self.0;
        let Some(rest) = req.path.strip_prefix(PREFIX) else {
            return err(404, format!("{} is not served", req.path));
        };
        let body: Value = serde_json::from_slice(&req.body).unwrap_or(Value::Null);
        let s = |k: &str| body[k].as_str().filter(|v| !v.is_empty());
        let port = |k: &str| body[k].as_u64().and_then(|p| u16::try_from(p).ok());
        let (kind, name) = rest.split_once('/').unwrap_or((rest, ""));
        let created = |r: Result<Value, String>| match r {
            Ok(v) => HttpResponse::json(201, v),
            Err(e) => err(409, e),
        };
        if kind == "clusters"
            && let Some((c, sub)) = name.split_once('/')
        {
            return h.faults(&req.method, c, sub, &body);
        }
        match (req.method.as_str(), kind, name) {
            ("GET", "clusters", "") => {
                let names: Vec<String> = h.state().clusters.keys().cloned().collect();
                let items: Vec<Value> = names
                    .iter()
                    .map(|n| {
                        let mut v = h.describe(n, Value::Null);
                        v.as_object_mut().map(|m| m.remove("kubeconfig"));
                        v
                    })
                    .collect();
                HttpResponse::json(200, json!({"items": items}))
            }
            ("POST", "clusters", "") => match s("name") {
                None => err(422, "name is required"),
                Some(to) => created(h.fork(
                    to,
                    s("snapshot"),
                    s("from"),
                    port("port").unwrap_or(0),
                    port("ingressPort"),
                )),
            },
            ("DELETE", "clusters", n) if !n.is_empty() => {
                if h.with_running(n, |r| r.from.is_none()) == Some(true) {
                    return err(
                        409,
                        format!("cluster {n:?} is the one kubemu up started; stop it with Ctrl-C"),
                    );
                }
                match h.down(n) {
                    Ok(()) => HttpResponse::json(200, json!({"name": n})),
                    Err(e) => err(404, e),
                }
            }
            ("GET", "snapshots", "") => {
                let items: Vec<Value> = h
                    .state()
                    .snapshots
                    .iter()
                    .map(|(n, s)| json!({"name": n, "cluster": s.snap.source()}))
                    .collect();
                HttpResponse::json(200, json!({"items": items}))
            }
            ("POST", "snapshots", "") => match (s("name"), s("cluster")) {
                (Some(n), Some(c)) => created(h.save(n, c, false)),
                _ => err(422, "name and cluster are required"),
            },
            ("DELETE", "snapshots", n) if !n.is_empty() => match h.delete_snapshot(n) {
                Ok(()) => HttpResponse::json(200, json!({"name": n})),
                Err(e) => err(409, e),
            },
            _ => err(404, format!("{} {} is not served", req.method, req.path)),
        }
    }
}

fn replay_json(f: &kubemu_faults::Faults) -> Value {
    let st = f.replay_status();
    json!({
        "total": st.as_ref().map(|s| s.total),
        "matched": st.as_ref().map(|s| s.matched),
        "divergence": st.and_then(|s| s.divergence),
    })
}

/// Names a fork's pods restart under, from a reply's `readyPods`.
pub fn ready_names(reply: &Value) -> BTreeSet<String> {
    reply["readyPods"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(str::to_owned)
        .collect()
}
