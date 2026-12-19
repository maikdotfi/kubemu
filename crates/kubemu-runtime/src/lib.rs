//! The real `WorkloadExecutor` (ADR 0016, 0017).
//!
//! The kubelet core (`kubemu_controllers::kubelet`) decides everything;
//! this crate carries its commands out. Every command returns at once and
//! starts a tokio task; tasks that fork, mount or create namespaces send a
//! request to the zygote, whose single-threaded workers run [`worker`].
//! Results land in shared state that [`RealExecutor::observe`] reads, and
//! every change wakes `kubemu up`'s controller loop through a `Notify`.
//!
//! - **Sandbox**: the pod's network, IPC and UTS namespaces pinned under
//!   `<state>/clusters/<cluster>/pods/<uid>/ns`, with `lo` up; its
//!   `/etc/hosts`, `hostname`, `resolv.conf` (cluster DNS on the bridge
//!   gateway, by `dnsPolicy`); `emptyDir` and `DirectoryOrCreate` hostPath
//!   directories; a tmpfs per Secret, ConfigMap, downward API and
//!   projected volume, whose files (resolved by the kubelet core, ADR 0020)
//!   [`atomic`] writes and swaps in on updates; `eth0` with the pod IP, one end of a veth whose other end
//!   is on the cluster bridge in the cluster's network namespace
//!   ([`network`]), default route via the gateway.
//! - **Containers**: image from [`kubemu_image`] (anonymous pulls), an
//!   overlay rootfs, a config from [`spec`], run by libcontainer as a child
//!   of the zygote, which reports its exit. Stops are SIGTERM, then
//!   SIGKILL after the grace period, through a pidfd.
//! - **Faults** (ADR 0034): a kill is SIGKILL through the pidfd; a pause
//!   freezes the pod's cgroup (the cluster's, for a node pause) and thaws
//!   it after its length. A sandbox removed and created again under the
//!   same UID (a node kill) is created once the removal finished.
//! - **Logs**: stdout and stderr in the kubelet's CRI format under
//!   `<state>/clusters/<cluster>/logs/<ns>_<pod>_<uid>/<container>/<restartCount>.log`.
//! - **Handlers**: `exec` in the container; `httpGet` and `tcpSocket` from
//!   the cluster's network namespace (the node's, ADR 0032) to the pod IP
//!   unless a host is given, as the kubelet does;
//!   `grpc` fails as unsupported.
//! - **Services and DNS**: [`network`] (ADR 0003).
//! - **Volume directories**: [`volumes`] removes those no PersistentVolume
//!   references (ADR 0018).

pub mod atomic;
pub mod ingress;
pub mod network;
pub mod spec;
pub mod streams;
pub mod volumes;
pub mod worker;

use std::collections::BTreeMap;
use std::io::{self, Write};
use std::os::fd::{AsFd, OwnedFd};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use kubemu_controllers::kubelet::executor::{
    ContainerRuntime, ContainerState, HandlerId, HandlerKind, HandlerOutcome, PodRuntime, Pull,
    RuntimeState, SandboxState, VolumeFiles, Volumes, WorkloadExecutor,
};
use kubemu_env::{Env, MonoTime};
use kubemu_env_real::zygote::{self, Message, Zygote};
use kubemu_env_real::{fs, linux};
use kubemu_image::{ImageStore, OverlayStore, PullPolicy};
use serde_json::{Value, json};
use tokio::io::AsyncBufReadExt;
use tokio::io::unix::AsyncFd;
use tokio::runtime::Handle;
use tokio::sync::{Notify, oneshot};

/// Where the real executor keeps its state.
#[derive(Clone, Debug)]
pub struct Config {
    /// `--state-dir`: images under `images/`, clusters under `clusters/`.
    pub state_dir: PathBuf,
    pub cluster: String,
    /// The cluster's volume root (`--volume-dir`/`<cluster>`): `pvc-*`
    /// directories under it are provisioned volumes (ADR 0018).
    pub volume_root: PathBuf,
    /// The cluster's number in this process (ADR 0033): its cgroup,
    /// uplink and nftables table carry it.
    pub index: u64,
    /// A fork's volume root holds overlays on its snapshot's copies (ADR
    /// 0033), removed with the cluster.
    pub fork: bool,
    /// Registries pulled over plain HTTP (`--insecure-registry`, ADR 0043).
    pub insecure_registries: Vec<kubemu_image::hosts::Insecure>,
}

impl Config {
    pub fn cluster_dir(&self) -> PathBuf {
        self.state_dir.join("clusters").join(&self.cluster)
    }
    pub fn pods_dir(&self) -> PathBuf {
        self.cluster_dir().join("pods")
    }
    pub fn logs_dir(&self) -> PathBuf {
        self.cluster_dir().join("logs")
    }
    /// libcontainer's state root.
    fn containers_dir(&self) -> PathBuf {
        self.cluster_dir().join("containers")
    }
    pub fn images_dir(&self) -> PathBuf {
        self.state_dir.join("images")
    }
    /// Where this process keeps its snapshots' volume copies.
    pub fn snapshots_dir(&self) -> PathBuf {
        snapshots_dir(&self.state_dir, std::process::id())
    }
    /// The cluster's cgroup, relative to the cgroup root: under the
    /// process's, numbered.
    fn cgroup(&self) -> String {
        format!("{}/{}", process_cgroup(), self.index)
    }
}

fn snapshots_dir(state_dir: &Path, pid: u32) -> PathBuf {
    state_dir.join("snapshots").join(pid.to_string())
}

/// This process's cgroup, relative to the cgroup root.
fn process_cgroup() -> String {
    format!("/kubemu-{}", std::process::id())
}

const CGROUP_ROOT: &str = "/sys/fs/cgroup";

/// Checks what the real executor needs before anything starts (ADR 0004:
/// a clear error at startup, not per pod): root, and a state directory
/// that is not on overlayfs.
pub fn check_host(cfg: &Config) -> Result<(), String> {
    if !kubemu_env_real::process::is_root() {
        return Err("the real executor needs root (ADR 0004); run `sudo kubemu up --executor real`, or drop the flag for simulated pods".into());
    }
    for d in [
        cfg.images_dir(),
        cfg.pods_dir(),
        cfg.logs_dir(),
        cfg.containers_dir(),
    ] {
        fs::create_dir_all(&d).map_err(|e| format!("cannot create {}: {e}", d.display()))?;
    }
    if linux::is_overlayfs(&cfg.state_dir)
        .map_err(|e| format!("{}: {e}", cfg.state_dir.display()))?
    {
        return Err(format!(
            "the state directory {} is on overlayfs, which cannot hold image layers or container upper dirs; pass --state-dir on another filesystem",
            cfg.state_dir.display()
        ));
    }
    Ok(())
}

/// Removes the cgroups `kubemu-<pid>` that killed kubemu processes left,
/// as `network::sweep` does for links: those whose PID is this process's
/// (reused) or not a running kubemu process, after SIGKILLing what still
/// runs in them. The zygote's close request cleans up after a normal exit,
/// or after the main process alone was killed; this covers both being
/// killed. Also their snapshots under `state_dir` (ADR 0033). Call once,
/// before the zygote starts. Returns what it removed.
pub fn sweep(state_dir: &Path, own: u32) -> Result<Vec<String>, String> {
    let stale = |pid: u32| pid == own || !kubemu_env_real::netlink::is_kubemu_process(pid);
    let mut removed = Vec::new();
    let root = Path::new(CGROUP_ROOT);
    for name in fs::read_dir_names(root).unwrap_or_default() {
        let name = name.to_string_lossy();
        let Some(pid) = name.strip_prefix("kubemu-").and_then(|p| p.parse().ok()) else {
            continue;
        };
        if !stale(pid) {
            continue;
        }
        let dir = root.join(&*name);
        if !linux::kill_cgroup_tree(&dir, Duration::from_secs(5)) {
            return Err(format!(
                "cannot kill the processes left in {}",
                dir.display()
            ));
        }
        worker::remove_cgroups(&dir);
        removed.push(format!("cgroup {name}"));
    }
    let snaps = state_dir.join("snapshots");
    for name in fs::read_dir_names(&snaps).unwrap_or_default() {
        let name = name.to_string_lossy();
        if name.parse().is_ok_and(stale) && fs::remove_dir_all(&snaps.join(&*name)).is_ok() {
            removed.push(format!("snapshots of kubemu {name}"));
        }
    }
    Ok(removed)
}

/// Takes the cluster directory for this process: removes its pod dirs
/// (unmounting what is mounted under them) and libcontainer state, unless
/// the kubemu that owns the directory still runs, which is an error: two
/// processes cannot share one. Then marks the directory as this
/// process's. Returns what it removed.
pub fn claim_cluster_dir(cfg: &Config) -> Result<Vec<String>, String> {
    let own = std::process::id();
    let stale = |pid: u32| pid == own || !kubemu_env_real::netlink::is_kubemu_process(pid);
    let mut removed = Vec::new();
    let owner_file = cfg.cluster_dir().join("owner");
    let owner = fs::read(&owner_file)
        .ok()
        .and_then(|b| String::from_utf8(b).ok()?.trim().parse::<u32>().ok());
    if let Some(pid) = owner.filter(|p| !stale(*p)) {
        return Err(format!(
            "{} belongs to a running kubemu (pid {pid}); pass another --cluster or --state-dir",
            cfg.cluster_dir().display()
        ));
    }
    let pods = cfg.pods_dir();
    // Best effort, as the zygote's close: a zygote that outlived its main
    // process may be removing the same files.
    for m in linux::mounts_under(&pods) {
        let _ = linux::unmount(&m);
    }
    for (what, dir) in [("pod", pods), ("container", cfg.containers_dir())] {
        for n in fs::read_dir_names(&dir).unwrap_or_default() {
            if fs::remove_dir_all(&dir.join(&n)).is_ok() {
                removed.push(format!("{what} {}", n.to_string_lossy()));
            }
        }
    }
    for d in [cfg.pods_dir(), cfg.logs_dir(), cfg.containers_dir()] {
        fs::create_dir_all(&d).map_err(|e| format!("cannot create {}: {e}", d.display()))?;
    }
    fs::write(&owner_file, own.to_string().as_bytes())
        .map_err(|e| format!("cannot write {}: {e}", owner_file.display()))?;
    Ok(removed)
}

/// Forks the zygote (ADR 0016). Call before any thread starts. Each
/// cluster's executor spawns a zygote of its own from it (ADR 0033); when
/// this process goes, it removes what is left of the process's cgroups
/// and network objects, and its snapshots under `state_dir`.
pub fn start_zygote(state_dir: &Path) -> io::Result<Zygote> {
    let close = json!({
        "op": "close-process",
        "cgroup": Path::new(CGROUP_ROOT).join(process_cgroup().trim_start_matches('/')),
        "pid": std::process::id(),
        "snapshots": snapshots_dir(state_dir, std::process::id()),
    });
    zygote::start(worker::handle, close.to_string().into_bytes())
}

/// What a cluster's zygote does when its executor closes, or the process
/// goes: removes the cluster's pods, containers, cgroup and network.
fn cluster_close(cfg: &Config) -> Vec<u8> {
    json!({
        "op": "close",
        "pods": cfg.pods_dir(),
        "containers": cfg.containers_dir(),
        "cgroup": Path::new(CGROUP_ROOT).join(cfg.cgroup().trim_start_matches('/')),
        "pid": std::process::id(),
        "index": cfg.index,
        "cluster": cfg.cluster,
        "fork_volumes": cfg.fork.then(|| cfg.volume_root.clone()),
    })
    .to_string()
    .into_bytes()
}

/// Freezes (or thaws) every process of the cluster's pods (cgroup v2
/// `cgroup.freeze`) and waits until the kernel says they are, at most
/// `timeout`. A cluster with no pods has nothing to freeze.
pub fn freeze(cfg: &Config, frozen: bool, timeout: Duration) -> Result<(), String> {
    let dir = Path::new(CGROUP_ROOT).join(cfg.cgroup().trim_start_matches('/'));
    freeze_dir(&dir, frozen, timeout)
}

/// [`freeze`] for the cgroup at `dir`.
fn freeze_dir(dir: &Path, frozen: bool, timeout: Duration) -> Result<(), String> {
    if fs::symlink_metadata(dir).is_err() {
        return Ok(());
    }
    let what = if frozen { "freezing" } else { "thawing" };
    fs::write(&dir.join("cgroup.freeze"), if frozen { b"1" } else { b"0" })
        .map_err(|e| format!("{what} {}: {e}", dir.display()))?;
    let want = if frozen { "frozen 1" } else { "frozen 0" };
    let step = Duration::from_millis(1);
    let mut waited = Duration::ZERO;
    loop {
        let events = fs::read(&dir.join("cgroup.events")).unwrap_or_default();
        if String::from_utf8_lossy(&events).lines().any(|l| l == want) {
            return Ok(());
        }
        if waited >= timeout {
            return Err(format!("{what} {}: timed out", dir.display()));
        }
        kubemu_env_real::process::sleep(step);
        waited += step;
    }
}

type ReplyTx = oneshot::Sender<Result<(Vec<u8>, Vec<OwnedFd>), String>>;

#[derive(Debug)]
struct Ctr {
    id: String,
    attempt: u32,
    state: ContainerState,
    pidfd: Option<Arc<OwnedFd>>,
    /// `imageID`, once the image is present.
    image_id: String,
    /// This start's image download, if it needed one.
    pull: Option<Pull>,
    /// Image pull and start still in flight.
    creating: bool,
    /// A stop that arrived while creating.
    stop: Option<Duration>,
    stopping: bool,
    /// Output and stdin for `kubectl attach`, while it runs (ADR 0021).
    attach: Option<streams::Attach>,
}

#[derive(Debug)]
struct Pod {
    pod: Value,
    ip: String,
    /// The host end of its veth, when it has a pod IP on the bridge.
    veth: Option<String>,
    sandbox: SandboxState,
    containers: BTreeMap<String, Ctr>,
    /// Every libcontainer ID of this pod, for cleanup.
    ids: Vec<String>,
    /// The latest files of its resolved volumes (ADR 0020).
    volumes: Volumes,
}

#[derive(Debug, Default)]
struct State {
    pods: BTreeMap<String, Pod>,
    handlers: Vec<(HandlerId, HandlerOutcome)>,
    next_handler: HandlerId,
    pending: BTreeMap<u64, ReplyTx>,
    /// Container init pids: (pod UID, container, attempt).
    owners: BTreeMap<i32, (String, String, u32)>,
    /// Exits of pids not (yet) known as containers, in reap order.
    early: BTreeMap<i32, i32>,
    /// `kubectl exec` processes waiting for their exit status.
    execs: BTreeMap<i32, oneshot::Sender<i32>>,
    /// Sandboxes being removed, by UID: `true` once they are gone.
    removing: BTreeMap<String, tokio::sync::watch::Receiver<bool>>,
    zygote_gone: bool,
}

struct Inner {
    env: Env,
    cfg: Config,
    net: network::Network,
    next_veth: AtomicU64,
    store: OverlayStore,
    sock: AsyncFd<OwnedFd>,
    state: Mutex<State>,
    changed: Arc<Notify>,
    next_request: AtomicU64,
    /// Serializes volume writes; each writes the latest content.
    writes: Mutex<()>,
    next_ts: AtomicU64,
}

impl std::fmt::Debug for Inner {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RealExecutor")
            .field("cfg", &self.cfg)
            .field("store", &self.store)
            .finish_non_exhaustive()
    }
}

/// The youki-based executor.
#[derive(Debug)]
pub struct RealExecutor {
    inner: Arc<Inner>,
    rt: Handle,
}

fn after(t: MonoTime, d: Duration) -> MonoTime {
    MonoTime(t.0 + d.as_nanos() as u64)
}

impl Inner {
    fn lock(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().expect("executor state poisoned")
    }

    fn now(&self) -> MonoTime {
        self.env.clock.now()
    }

    /// Writes the latest files of `volume` into its tmpfs, atomically
    /// (blocking). Writes run one at a time, so the last one wins.
    fn write_volume(&self, uid: &str, volume: &str) -> io::Result<()> {
        let _w = self.writes.lock().expect("volume writes poisoned");
        let Some(files) = self
            .lock()
            .pods
            .get(uid)
            .and_then(|p| p.volumes.get(volume).cloned())
        else {
            return Ok(());
        };
        let dir = self.cfg.pods_dir().join(uid).join("volumes").join(volume);
        let n = self.next_ts.fetch_add(1, Ordering::Relaxed);
        let ts = atomic::ts_dir_name(self.env.clock.wall().0 / 1_000_000_000, n);
        atomic::write(&dir, &ts, &files)
    }

    /// Runs `req` in a zygote worker.
    async fn call(&self, req: Value) -> Result<(Value, Vec<OwnedFd>), String> {
        let id = self.next_request.fetch_add(1, Ordering::Relaxed) + 1;
        let (tx, rx) = oneshot::channel();
        {
            let mut s = self.lock();
            if s.zygote_gone {
                return Err("the zygote is gone".into());
            }
            s.pending.insert(id, tx);
        }
        let bytes = req.to_string().into_bytes();
        loop {
            let mut g = self.sock.writable().await.map_err(|e| e.to_string())?;
            match g.try_io(|fd| zygote::send_request(fd.get_ref().as_fd(), id, &bytes, &[])) {
                Ok(r) => {
                    r.map_err(|e| format!("zygote: {e}"))?;
                    break;
                }
                Err(_) => continue,
            }
        }
        let (payload, fds) = rx.await.map_err(|_| "the zygote is gone".to_owned())??;
        let v: Value = serde_json::from_slice(&payload).map_err(|e| e.to_string())?;
        match v.get("error") {
            Some(e) => Err(e.as_str().unwrap_or("worker failed").to_owned()),
            None => Ok((v["ok"].clone(), fds)),
        }
    }

    /// Marks container init `pid` exited.
    fn exited(&self, s: &mut State, (uid, name, attempt): (String, String, u32), status: i32) {
        let now = self.now();
        let Some(c) = s
            .pods
            .get_mut(&uid)
            .and_then(|p| p.containers.get_mut(&name))
            .filter(|c| c.attempt == attempt)
        else {
            return;
        };
        let started_at = match c.state {
            ContainerState::Running { started_at } => Some(started_at),
            _ => None,
        };
        let code = zygote::exit_code(status);
        c.state = ContainerState::Exited {
            started_at,
            finished_at: now,
            exit_code: code,
            reason: if code == 0 { "Completed" } else { "Error" }.into(),
            message: String::new(),
        };
        c.pidfd = None;
        // Attached clients see the output end once the log copiers finish.
        c.attach = None;
    }

    async fn read_loop(self: Arc<Self>) {
        loop {
            let Ok(mut g) = self.sock.readable().await else {
                break;
            };
            let m = match g.try_io(|fd| zygote::recv_message(fd.get_ref().as_fd())) {
                Err(_) => continue,
                Ok(Ok(Some(m))) => m,
                Ok(Ok(None) | Err(_)) => break,
            };
            let mut s = self.lock();
            match m {
                Message::Reply { id, payload, fds } => {
                    if let Some(tx) = s.pending.remove(&id) {
                        let _ = tx.send(Ok((payload, fds)));
                    }
                }
                Message::WorkerFailed { id, status } => {
                    if let Some(tx) = s.pending.remove(&id) {
                        let _ = tx.send(Err(format!(
                            "worker exited without replying (code {})",
                            zygote::exit_code(status)
                        )));
                    }
                }
                Message::Exited { pid, status } => match s.owners.remove(&pid) {
                    Some(owner) => {
                        self.exited(&mut s, owner, status);
                        drop(s);
                        self.changed.notify_one();
                    }
                    None if s.execs.contains_key(&pid) => {
                        if let Some(tx) = s.execs.remove(&pid) {
                            let _ = tx.send(status);
                        }
                    }
                    None => {
                        s.early.insert(pid, status);
                        while s.early.len() > 4096 {
                            s.early.pop_first();
                        }
                    }
                },
            }
        }
        // The zygote died: nothing it ran can be trusted to be alive.
        // Unless the executor was closed (`kubemu down`, shutdown).
        if !self
            .store
            .cancel_flag()
            .load(std::sync::atomic::Ordering::Relaxed)
        {
            eprintln!(
                "kubemu: ERROR: the zygote exited; real pods' containers are reported as exited"
            );
        }
        let mut s = self.lock();
        s.zygote_gone = true;
        s.pending.clear();
        s.execs.clear();
        let owners = std::mem::take(&mut s.owners);
        for owner in owners.into_values() {
            self.exited(&mut s, owner, 255 << 8);
        }
        drop(s);
        self.changed.notify_one();
    }

    fn set_waiting(&self, uid: &str, name: &str, attempt: u32, reason: &str, message: String) {
        let mut s = self.lock();
        let Some(c) = ctr(&mut s, uid, name, attempt) else {
            return;
        };
        c.creating = false;
        c.state = if c.stop.is_some() {
            never_started(self.now())
        } else {
            ContainerState::Waiting {
                reason: reason.into(),
                message,
            }
        };
        drop(s);
        self.changed.notify_one();
    }

    fn set_pull(&self, uid: &str, name: &str, attempt: u32, pull: Pull) {
        if let Some(c) = ctr(&mut self.lock(), uid, name, attempt) {
            c.pull = Some(pull);
        }
        self.changed.notify_one();
    }

    /// Pulls (with `pull_secrets`' credentials for the image's registry),
    /// mounts and starts attempt `attempt` of container `c`.
    async fn start(
        self: Arc<Self>,
        uid: String,
        c: Value,
        attempt: u32,
        id: String,
        prev: Option<String>,
        pull_secrets: Vec<Vec<u8>>,
    ) {
        let name = c["name"].as_str().unwrap_or("").to_owned();
        let Some(pod) = self.lock().pods.get(&uid).map(|p| p.pod.clone()) else {
            return;
        };
        let pod_dir = self.cfg.pods_dir().join(&uid);
        if let Some(prev) = prev {
            // The previous attempt's state and rootfs go before the next starts.
            let dir = pod_dir.join("containers").join(&prev);
            let _ = self.call(self.remove_request(&uid, &dir, &[prev])).await;
        }
        let image = c["image"].as_str().unwrap_or("").to_owned();
        let policy = c["imagePullPolicy"]
            .as_str()
            .and_then(PullPolicy::parse)
            .unwrap_or(PullPolicy::IfNotPresent);
        let cdir = pod_dir.join("containers").join(&id);
        let me = Arc::clone(&self);
        let dir = cdir.clone();
        let (u, n) = (uid.clone(), name.clone());
        let pulled = tokio::task::spawn_blocking(move || {
            // Whether `ensure` will download: the kubelet reports `Pulling`
            // while it does and `Successfully pulled` after.
            let downloads = match policy {
                PullPolicy::Always => true,
                PullPolicy::IfNotPresent => kubemu_image::Reference::parse(&image)
                    .is_ok_and(|r| matches!(me.store.lookup(&r), Ok(None))),
                PullPolicy::Never => false,
            };
            let started_at = me.now();
            if downloads {
                me.set_pull(
                    &u,
                    &n,
                    attempt,
                    Pull {
                        started_at,
                        done: None,
                    },
                );
            }
            let img = pull(&me.store, &image, policy, &pull_secrets)?;
            if downloads {
                let done = Some((me.now(), img.size));
                me.set_pull(&u, &n, attempt, Pull { started_at, done });
            }
            let rootfs = me.store.rootfs(&img, &dir)?;
            Ok::<_, kubemu_image::Error>((img, rootfs))
        })
        .await;
        let (img, rootfs) = match pulled {
            Ok(Ok(v)) => v,
            Ok(Err(e)) => {
                let reason = match e {
                    kubemu_image::Error::InvalidReference(_) => "InvalidImageName",
                    kubemu_image::Error::NotPresent(_) => "ErrImageNeverPull",
                    _ => "ErrImagePull",
                };
                return self.set_waiting(&uid, &name, attempt, reason, e.to_string());
            }
            Err(e) => {
                return self.set_waiting(&uid, &name, attempt, "ErrImagePull", e.to_string());
            }
        };
        if let Some(c) = ctr(&mut self.lock(), &uid, &name, attempt) {
            c.image_id = img.image_id();
        }
        let tlog = cdir.join("termination-log");
        let _ = fs::write(&tlog, b"");
        let paths = spec::Paths {
            rootfs: rootfs.target.clone(),
            ns_dir: pod_dir.join("ns"),
            etc_dir: pod_dir.join("etc"),
            volumes_dir: pod_dir.join("volumes"),
            termination_log: tlog,
            cgroup: format!("{}/{uid}/{id}", self.cfg.cgroup()),
        };
        let config = match spec::oci_config(&pod, &c, &img.config, &spec::User::default(), &paths) {
            Ok(mut v) => {
                // A subPath into a resolved volume binds the file inside the
                // current `..<ts>` directory, so it keeps that content, as
                // upstream (ADR 0020).
                for m in v["mounts"].as_array_mut().into_iter().flatten() {
                    let src = PathBuf::from(m["source"].as_str().unwrap_or(""));
                    if src.starts_with(&paths.volumes_dir)
                        && let Ok(real) = fs::canonicalize(&src)
                    {
                        m["source"] = json!(real);
                    }
                }
                v
            }
            Err(e) => {
                return self.set_waiting(&uid, &name, attempt, "CreateContainerConfigError", e);
            }
        };
        let (uid_n, gid_n, user, group) = spec::wanted_user(&pod, &c, &img.config);
        let req = json!({
            "op": "start",
            "id": id,
            "root": self.cfg.containers_dir(),
            "bundle": cdir,
            "rootfs": {
                "lower": rootfs.lower,
                "upper": rootfs.upper,
                "work": rootfs.work,
                "target": rootfs.target,
                "userxattr": rootfs.userxattr,
            },
            "config": config,
            "stdin": c["stdin"] == true,
            "user": {
                "uid": uid_n, "gid": gid_n, "user": user, "group": group,
                "supplemental": pod["spec"]["securityContext"]["supplementalGroups"],
            },
        });
        let reply = self.call(req).await;
        let now = self.now();
        let mut s = self.lock();
        let (pid, fds) = match reply {
            Ok((v, fds)) if fds.len() >= 3 => (v["pid"].as_i64().unwrap_or(0) as i32, fds),
            Ok(_) | Err(_) => {
                let msg = reply.err().unwrap_or_else(|| "bad start reply".into());
                if let Some(c) = ctr(&mut s, &uid, &name, attempt) {
                    eprintln!("kubemu: container {name} of pod {uid}: {msg}");
                    c.creating = false;
                    c.state = ContainerState::Exited {
                        started_at: None,
                        finished_at: now,
                        exit_code: 128,
                        reason: "StartError".into(),
                        message: msg,
                    };
                }
                drop(s);
                self.changed.notify_one();
                return;
            }
        };
        let mut fds = fds.into_iter();
        let pidfd = Arc::new(fds.next().expect("three fds"));
        let (out, err) = (
            fds.next().expect("three fds"),
            fds.next().expect("three fds"),
        );
        let stdin = fds.next();
        let log = self.log_path(&pod, &name, attempt);
        let attach = streams::Attach::new(stdin, c["stdinOnce"] == true);
        spawn_log(
            &self.env,
            out,
            "stdout",
            log.clone(),
            Arc::clone(&attach.out),
        );
        spawn_log(&self.env, err, "stderr", log, Arc::clone(&attach.out));
        let early = s.early.remove(&pid);
        let Some(c) = ctr(&mut s, &uid, &name, attempt) else {
            // The sandbox went away while this started.
            let _ = linux::pidfd_signal(pidfd.as_fd(), true);
            return;
        };
        c.creating = false;
        c.state = ContainerState::Running { started_at: now };
        c.pidfd = Some(Arc::clone(&pidfd));
        c.attach = Some(attach);
        let stop = c.stop;
        match early {
            Some(status) => self.exited(&mut s, (uid.clone(), name.clone(), attempt), status),
            None => {
                s.owners.insert(pid, (uid.clone(), name.clone(), attempt));
            }
        }
        drop(s);
        if let Some(grace) = stop {
            self.stop(&uid, &name, grace);
        }
        self.changed.notify_one();
    }

    fn log_path(&self, pod: &Value, name: &str, attempt: u32) -> PathBuf {
        let m = &pod["metadata"];
        let s = |v: &Value| v.as_str().unwrap_or("").to_owned();
        self.cfg
            .logs_dir()
            .join(format!(
                "{}_{}_{}",
                s(&m["namespace"]),
                s(&m["name"]),
                s(&m["uid"])
            ))
            .join(name)
            .join(format!("{}.log", attempt.saturating_sub(1)))
    }

    fn remove_request(&self, uid: &str, dir: &Path, ids: &[String]) -> Value {
        let cg = Path::new(CGROUP_ROOT)
            .join(self.cfg.cgroup().trim_start_matches('/'))
            .join(uid);
        let cg = match ids {
            [one] if dir.starts_with(self.cfg.pods_dir().join(uid).join("containers")) => {
                cg.join(one)
            }
            _ => cg,
        };
        json!({"op": "remove", "dir": dir, "containers": self.cfg.containers_dir(), "ids": ids, "cgroup": cg})
    }

    /// SIGTERM now, SIGKILL after `grace`, unless it exits first.
    fn stop(self: &Arc<Self>, uid: &str, name: &str, grace: Duration) {
        let now = self.now();
        let mut s = self.lock();
        let Some(c) = s.pods.get_mut(uid).and_then(|p| p.containers.get_mut(name)) else {
            return;
        };
        match &c.state {
            ContainerState::Exited { .. } => {}
            ContainerState::Waiting { .. } if c.creating => c.stop = Some(grace),
            ContainerState::Waiting { .. } => c.state = never_started(now),
            ContainerState::Running { .. } => {
                let Some(pidfd) = c.pidfd.clone().filter(|_| !c.stopping) else {
                    return;
                };
                c.stopping = true;
                let _ = linux::pidfd_signal(pidfd.as_fd(), false);
                tokio::spawn(async move {
                    tokio::time::sleep(grace).await;
                    let _ = linux::pidfd_signal(pidfd.as_fd(), true);
                });
            }
        }
        drop(s);
        self.changed.notify_one();
    }

    async fn handler(
        self: Arc<Self>,
        uid: String,
        container: String,
        handler: Value,
        timeout: Duration,
    ) -> HandlerOutcome {
        let (id, spec, pod_ip) = {
            let s = self.lock();
            let Some(p) = s.pods.get(&uid) else {
                return HandlerOutcome::Failure("no sandbox".into());
            };
            // Probes go from the node, the cluster's netns, to the pod IP,
            // as the kubelet's; a pod without one on the bridge is probed
            // inside its own netns.
            let pod_ip = p.veth.as_ref().map(|_| p.ip.clone());
            let Some(c) = p
                .containers
                .get(&container)
                .filter(|c| matches!(c.state, ContainerState::Running { .. }))
            else {
                return HandlerOutcome::Failure(format!("container {container} is not running"));
            };
            let spec = ["containers", "initContainers"]
                .iter()
                .flat_map(|k| p.pod["spec"][k].as_array().into_iter().flatten())
                .find(|c| c["name"] == container.as_str())
                .cloned()
                .unwrap_or(Value::Null);
            (c.id.clone(), spec, pod_ip)
        };
        let ms = timeout.as_millis().max(1) as u64;
        let (netns, default_host) = match pod_ip {
            Some(ip) => (json!(self.net.ns.path()), ip),
            None => (
                json!(self.cfg.pods_dir().join(&uid).join("ns").join("net")),
                "127.0.0.1".to_owned(),
            ),
        };
        let host_of = |h: &Value| {
            h["host"]
                .as_str()
                .filter(|h| !h.is_empty())
                .unwrap_or(&default_host)
                .to_owned()
        };
        let req = if let Some(cmd) = handler["exec"]["command"].as_array() {
            json!({"op": "exec", "root": self.cfg.containers_dir(), "id": id, "args": cmd, "timeoutMs": ms})
        } else if let Some(h) = handler.get("httpGet") {
            let tls = h["scheme"]
                .as_str()
                .is_some_and(|s| s.eq_ignore_ascii_case("HTTPS"));
            let Some(port) = port(&h["port"], &spec) else {
                return HandlerOutcome::Failure(format!("unknown port {}", h["port"]));
            };
            json!({"op": "probe", "netns": netns, "host": host_of(h),
                   "port": port, "path": h["path"].as_str().unwrap_or("/"), "headers": h["httpHeaders"], "timeoutMs": ms,
                   "tls": tls})
        } else if let Some(t) = handler.get("tcpSocket") {
            let Some(port) = port(&t["port"], &spec) else {
                return HandlerOutcome::Failure(format!("unknown port {}", t["port"]));
            };
            json!({"op": "probe", "netns": netns, "host": host_of(t),
                   "port": port, "timeoutMs": ms})
        } else if handler.get("grpc").is_some() {
            return HandlerOutcome::Failure("gRPC handlers are not supported by kubemu yet".into());
        } else {
            return HandlerOutcome::Failure("handler has no action".into());
        };
        let is_exec = req["op"] == "exec";
        let is_http = req.get("path").is_some();
        let call = tokio::time::timeout(timeout + Duration::from_secs(1), self.call(req)).await;
        match call {
            Err(_) => HandlerOutcome::Failure(format!("timed out after {timeout:?}")),
            Ok(Err(e)) => HandlerOutcome::Failure(e),
            Ok(Ok((v, _))) => {
                let code = v.as_i64().unwrap_or(-1);
                match () {
                    () if is_exec && code == 0 => HandlerOutcome::Success,
                    () if is_exec => HandlerOutcome::Failure(format!("command exited with {code}")),
                    () if is_http && (200..400).contains(&code) => HandlerOutcome::Success,
                    () if is_http => HandlerOutcome::Failure(format!(
                        "HTTP probe failed with statuscode: {code}"
                    )),
                    () => HandlerOutcome::Success,
                }
            }
        }
    }
}

/// Makes `image` present with the pull secrets' credentials for its
/// registry, trying each in turn as the kubelet does (the last error
/// wins), or anonymously when none matches.
fn pull(
    store: &OverlayStore,
    image: &str,
    policy: PullPolicy,
    secrets: &[Vec<u8>],
) -> Result<kubemu_image::Image, kubemu_image::Error> {
    let creds = match kubemu_image::auth::pull_credentials(image, secrets) {
        Ok(c) => c,
        // An invalid name is reported by `ensure` as such.
        Err(_) if kubemu_image::Reference::parse(image).is_err() => Vec::new(),
        Err(e) => return Err(kubemu_image::Error::Pull(e)),
    };
    let mut last = None;
    for c in &creds {
        match store.ensure(image, policy, Some(c)) {
            Ok(img) => return Ok(img),
            Err(e) => last = Some(e),
        }
    }
    match last {
        Some(e) => Err(e),
        None => store.ensure(image, policy, None),
    }
}

fn never_started(now: MonoTime) -> ContainerState {
    ContainerState::Exited {
        started_at: None,
        finished_at: now,
        exit_code: 137,
        reason: "ContainerStatusUnknown".into(),
        message: String::new(),
    }
}

fn ctr<'a>(s: &'a mut State, uid: &str, name: &str, attempt: u32) -> Option<&'a mut Ctr> {
    s.pods
        .get_mut(uid)?
        .containers
        .get_mut(name)
        .filter(|c| c.attempt == attempt)
}

/// A handler's port: a number, or a named port of the container.
fn port(p: &Value, container: &Value) -> Option<u64> {
    if let Some(n) = p.as_u64() {
        return Some(n);
    }
    let name = p.as_str()?;
    if let Ok(n) = name.parse() {
        return Some(n);
    }
    container["ports"]
        .as_array()?
        .iter()
        .find(|cp| cp["name"] == name)?["containerPort"]
        .as_u64()
}

/// Longest log line before it is split into partial (`P`) lines.
const MAX_LOG_LINE: usize = 16 << 10;

/// `<RFC 3339 nano> <stream> <P|F> <line>`, the kubelet's CRI log format.
fn cri_lines(wall_ns: u64, stream: &str, line: &[u8]) -> Vec<u8> {
    let t = kubemu_api::object::rfc3339(wall_ns / 1_000_000_000);
    let t = format!(
        "{}.{:09}Z",
        t.trim_end_matches('Z'),
        wall_ns % 1_000_000_000
    );
    let body = line.strip_suffix(b"\n").unwrap_or(line);
    let chunks: Vec<&[u8]> = if body.is_empty() {
        vec![body]
    } else {
        body.chunks(MAX_LOG_LINE).collect()
    };
    let mut out = Vec::new();
    for (i, c) in chunks.iter().enumerate() {
        let tag = if i + 1 == chunks.len() { "F" } else { "P" };
        out.extend_from_slice(format!("{t} {stream} {tag} ").as_bytes());
        out.extend_from_slice(c);
        out.push(b'\n');
    }
    out
}

/// Copies one stream of a container into its log file, and to attached
/// clients. The file exists once this returns, so logs can be read at once.
/// The pipe is read on the runtime's reactor, not a thread of its own, so
/// threads do not grow with the number of containers (#55).
fn spawn_log(
    env: &Env,
    pipe: OwnedFd,
    stream: &'static str,
    path: PathBuf,
    attached: streams::Attached,
) {
    let clock = Arc::clone(&env.clock);
    let channel = if stream == "stdout" { 1 } else { 2 };
    let Some(dir) = path.parent() else { return };
    if fs::create_dir_all(dir).is_err() {
        return;
    }
    let Ok(mut out) = fs::open_append(&path) else {
        return;
    };
    let Ok(pipe) = tokio::net::unix::pipe::Receiver::from_owned_fd(pipe) else {
        return;
    };
    tokio::spawn(async move {
        let mut r = tokio::io::BufReader::new(pipe);
        let mut line = Vec::new();
        while r.read_until(b'\n', &mut line).await.is_ok_and(|n| n > 0) {
            if let Some(tx) = attached.get() {
                let _ = tx.send((channel, Arc::from(line.as_slice())));
            }
            if out
                .write_all(&cri_lines(clock.wall().0, stream, &line))
                .is_err()
            {
                return;
            }
            line.clear();
        }
    });
}

impl RealExecutor {
    /// The executor of cluster `cfg`, over a zygote of its own spawned
    /// from `zygote` (the process's, [`start_zygote`]), running its tasks
    /// on `rt` and waking `changed` on every change.
    pub fn new(
        zygote: &mut Zygote,
        cfg: Config,
        net: network::Network,
        env: Env,
        rt: Handle,
        changed: Arc<Notify>,
    ) -> io::Result<Self> {
        let store = OverlayStore::open(
            cfg.images_dir(),
            kubemu_image::Mode::Rootful,
            kubemu_image::Platform::host(),
            env.clone(),
            // Pulls reach registries at pod and Service IPs as a node
            // with kube-proxy does (ADR 0043).
            Box::new(kubemu_image::Registry::in_cluster(
                net.ns.clone(),
                [net.cluster.pod_cidr, net.cluster.service_cidr]
                    .iter()
                    .map(|c| kubemu_image::hosts::Cidr::new(c.network(), c.prefix()))
                    .collect(),
                cfg.insecure_registries.clone(),
            )),
        )
        .map_err(io::Error::other)?;
        let (_, sock) = zygote.spawn(&cluster_close(&cfg))?.into_socket()?;
        let _guard = rt.enter();
        // SAFETY: `sock` is an open OwnedFd that the AsyncFd owns until it
        // drops, so its raw fd stays valid and the same.
        let sock = unsafe { AsyncFd::register(sock) }?;
        let inner = Arc::new(Inner {
            env,
            cfg,
            net,
            next_veth: AtomicU64::new(0),
            store,
            sock,
            state: Mutex::default(),
            changed,
            next_request: AtomicU64::new(0),
            writes: Mutex::new(()),
            next_ts: AtomicU64::new(0),
        });
        rt.spawn(Arc::clone(&inner).read_loop());
        Ok(Self { inner, rt })
    }

    /// `kubectl logs|exec|attach|port-forward` for this executor's pods
    /// (ADR 0021).
    pub fn streams(&self) -> Arc<dyn kubemu_apiserver::PodStreams> {
        Arc::new(streams::RealStreams {
            inner: Arc::clone(&self.inner),
        })
    }

    /// Setting it abandons image pulls, in progress and later, so a
    /// shutdown need not wait for a download to finish.
    pub fn pull_cancel_flag(&self) -> Arc<std::sync::atomic::AtomicBool> {
        self.inner.store.cancel_flag()
    }

    /// Closes the executor's zygote, which kills the cluster's containers
    /// and removes its pods, cgroup and network (`kubemu down`, ADR 0033).
    /// Image pulls are abandoned.
    pub fn closer(&self) -> Closer {
        Closer(Arc::clone(&self.inner))
    }
}

/// Closes a [`RealExecutor`] that the kubelet owns.
#[derive(Debug)]
pub struct Closer(Arc<Inner>);

impl Closer {
    pub fn close(&self) {
        self.0
            .store
            .cancel_flag()
            .store(true, std::sync::atomic::Ordering::Relaxed);
        let _ = zygote::close(self.0.sock.get_ref().as_fd());
    }
}

/// Marks a sandbox's removal done when dropped, however its task ends.
struct Removed(tokio::sync::watch::Sender<bool>, Arc<Inner>, String);

impl Drop for Removed {
    fn drop(&mut self) {
        self.1.lock().removing.remove(&self.2);
        let _ = self.0.send(true);
    }
}

impl WorkloadExecutor for RealExecutor {
    fn create_sandbox(&mut self, pod: &Value, ip: &str, volumes: &Volumes) {
        let Some(uid) = pod["metadata"]["uid"].as_str().map(str::to_owned) else {
            return;
        };
        let inner = &self.inner;
        let dir = inner.cfg.pods_dir().join(&uid);
        let net = &inner.net;
        // A `hostNetwork` pod's IP is the node's, the bridge's own address.
        let veth = ip
            .parse()
            .ok()
            .filter(|ip| net.cluster.pod_cidr.contains(*ip) && pod["spec"]["hostNetwork"] != true)
            .map(|_| {
                let n = inner.next_veth.fetch_add(1, Ordering::Relaxed);
                kubemu_net::links::veth(std::process::id(), n)
            });
        {
            let mut s = inner.lock();
            if s.pods.contains_key(&uid) {
                return;
            }
            s.pods.insert(
                uid.clone(),
                Pod {
                    pod: pod.clone(),
                    ip: ip.to_owned(),
                    veth: veth.clone(),
                    sandbox: SandboxState::Creating,
                    containers: BTreeMap::new(),
                    ids: Vec::new(),
                    volumes: volumes.clone(),
                },
            );
        }
        let tmpfs: Vec<PathBuf> = volumes
            .keys()
            .map(|n| dir.join("volumes").join(n))
            .collect();
        let names: Vec<String> = volumes.keys().cloned().collect();
        // Created with the kubelet's modes (ADR 0031): emptyDirs 0777 (with
        // an fsGroup, group-owned and setgid); provisioned volumes 0777 as
        // local-path-provisioner makes them; other hostPaths 0755.
        let (mut dirs, mut empty_dirs, mut provisioned) = (Vec::new(), Vec::new(), Vec::new());
        for v in pod["spec"]["volumes"].as_array().into_iter().flatten() {
            if v["emptyDir"].is_object() {
                empty_dirs.push(dir.join("volumes").join(v["name"].as_str().unwrap_or("")));
            } else if v["hostPath"]["type"] == "DirectoryOrCreate"
                && let Some(p) = v["hostPath"]["path"].as_str()
            {
                let p = PathBuf::from(p);
                let is_provisioned = p.parent() == Some(self.inner.cfg.volume_root.as_path())
                    && p.file_name()
                        .is_some_and(|n| n.to_string_lossy().starts_with("pvc-"));
                match is_provisioned {
                    true => provisioned.push(p),
                    false => dirs.push(p),
                }
            }
        }
        let fs_group = pod["spec"]["securityContext"]["fsGroup"].as_u64();
        let resolv =
            kubemu_net::dns::pod_resolv_conf(pod, net.gateway, &net.domain, &net.host_resolv);
        let link = veth.map(|v| {
            json!({"netns": net.ns.path(), "bridge": kubemu_net::links::BRIDGE, "veth": v,
                   "gateway": net.gateway.to_string(), "prefix": net.cluster.pod_cidr.prefix()})
        });
        // A `hostNetwork` pod shares the cluster's netns, the node's
        // network (ADR 0042).
        let host_net = net.ns.path().filter(|_| pod["spec"]["hostNetwork"] == true);
        let req = json!({"op": "sandbox", "dir": dir, "hostname": spec::hostname(pod), "ip": ip,
                         "dirs": dirs, "emptyDirs": empty_dirs, "provisioned": provisioned,
                         "fsGroup": fs_group, "tmpfs": tmpfs, "resolv": resolv, "network": link,
                         "hostNetNs": host_net});
        let inner = Arc::clone(inner);
        let removing = inner.lock().removing.get(&uid).cloned();
        self.rt.spawn(async move {
            // The same pod's earlier sandbox (a node kill, ADR 0034) goes
            // first: its removal deletes the directory this one uses.
            if let Some(mut gone) = removing {
                let _ = gone.wait_for(|g| *g).await;
            }
            let mut r = inner.call(req).await.map(|_| ());
            if r.is_ok() {
                // The files are in place before the sandbox is ready.
                let me = Arc::clone(&inner);
                let u = uid.clone();
                r = tokio::task::spawn_blocking(move || {
                    for n in &names {
                        me.write_volume(&u, n)
                            .map_err(|e| format!("volume {n:?}: {e}"))?;
                    }
                    Ok(())
                })
                .await
                .unwrap_or_else(|e| Err(e.to_string()));
            }
            if let Some(p) = inner.lock().pods.get_mut(&uid) {
                p.sandbox = match r {
                    Ok(_) => SandboxState::Ready,
                    Err(message) => SandboxState::Failed { message },
                };
            }
            inner.changed.notify_one();
        });
    }

    fn start_container(
        &mut self,
        pod_uid: &str,
        container: &Value,
        attempt: u32,
        pull_secrets: &[Vec<u8>],
    ) {
        let name = container["name"].as_str().unwrap_or("").to_owned();
        let id = format!("{pod_uid}-{name}-{attempt}");
        let prev = {
            let mut s = self.inner.lock();
            let Some(p) = s
                .pods
                .get_mut(pod_uid)
                .filter(|p| p.sandbox == SandboxState::Ready)
            else {
                return;
            };
            // A failed pull of this attempt is retried; nothing else.
            let retry = |c: &Ctr| {
                c.attempt == attempt
                    && !c.creating
                    && c.stop.is_none()
                    && matches!(&c.state, ContainerState::Waiting { reason, .. } if reason == "ErrImagePull")
            };
            if p.containers
                .get(&name)
                .is_some_and(|c| c.attempt >= attempt && !retry(c))
            {
                return;
            }
            if !p.ids.contains(&id) {
                p.ids.push(id.clone());
            }
            let c = Ctr {
                id: id.clone(),
                attempt,
                state: ContainerState::Waiting {
                    reason: "ContainerCreating".into(),
                    message: String::new(),
                },
                pidfd: None,
                image_id: String::new(),
                pull: None,
                creating: true,
                stop: None,
                stopping: false,
                attach: None,
            };
            p.containers
                .insert(name, c)
                .map(|old| old.id)
                .filter(|old| *old != id)
        };
        let inner = Arc::clone(&self.inner);
        self.rt.spawn(inner.start(
            pod_uid.to_owned(),
            container.clone(),
            attempt,
            id,
            prev,
            pull_secrets.to_vec(),
        ));
    }

    fn update_volume(&mut self, pod_uid: &str, volume: &str, files: &VolumeFiles) {
        {
            let mut s = self.inner.lock();
            let Some(p) = s.pods.get_mut(pod_uid) else {
                return;
            };
            p.volumes.insert(volume.to_owned(), files.clone());
        }
        let inner = Arc::clone(&self.inner);
        let (uid, v) = (pod_uid.to_owned(), volume.to_owned());
        self.rt.spawn(async move {
            let r = tokio::task::spawn_blocking(move || inner.write_volume(&uid, &v)).await;
            if let Ok(Err(e)) = r {
                eprintln!("kubemu: updating a volume: {e}");
            }
        });
    }

    fn stop_container(&mut self, pod_uid: &str, name: &str, grace: Duration) {
        let _guard = self.rt.enter();
        self.inner.stop(pod_uid, name, grace);
    }

    fn run_handler(
        &mut self,
        pod_uid: &str,
        container: &str,
        _kind: HandlerKind,
        handler: &Value,
        timeout: Duration,
    ) -> HandlerId {
        let id = {
            let mut s = self.inner.lock();
            s.next_handler += 1;
            s.next_handler
        };
        let inner = Arc::clone(&self.inner);
        let (uid, c, h) = (pod_uid.to_owned(), container.to_owned(), handler.clone());
        self.rt.spawn(async move {
            let outcome = Arc::clone(&inner).handler(uid, c, h, timeout).await;
            inner.lock().handlers.push((id, outcome));
            inner.changed.notify_one();
        });
        id
    }

    fn remove_sandbox(&mut self, pod_uid: &str) {
        let Some(p) = self.inner.lock().pods.remove(pod_uid) else {
            return;
        };
        let pidfds: Vec<Arc<OwnedFd>> = p
            .containers
            .values()
            .filter_map(|c| c.pidfd.clone())
            .collect();
        for fd in &pidfds {
            let _ = linux::pidfd_signal(fd.as_fd(), true);
        }
        let inner = Arc::clone(&self.inner);
        let dir = inner.cfg.pods_dir().join(pod_uid);
        let req = inner.remove_request(pod_uid, &dir, &p.ids);
        let (done, gone) = tokio::sync::watch::channel(false);
        inner.lock().removing.insert(pod_uid.to_owned(), gone);
        let uid = pod_uid.to_owned();
        self.rt.spawn(async move {
            let _done = Removed(done, Arc::clone(&inner), uid);
            let _ = tokio::task::spawn_blocking(move || {
                for fd in pidfds {
                    let _ = linux::pidfd_wait(fd.as_fd(), Duration::from_secs(5));
                }
            })
            .await;
            if let Err(e) = inner.call(req).await {
                eprintln!("kubemu: removing a sandbox: {e}");
            }
            // The veth goes with the pod's netns; this is for a netns some
            // process still holds.
            if let Some(v) = p.veth {
                let ns = Arc::clone(&inner.net.ns);
                let _ = tokio::task::spawn_blocking(move || {
                    ns.run(move || {
                        let mut rtnl = kubemu_env_real::netlink::Rtnl::open()?;
                        match rtnl.link_index(&v)? {
                            Some(i) => rtnl.delete_link(i),
                            None => Ok(()),
                        }
                    })
                })
                .await;
            }
        });
        self.inner.changed.notify_one();
    }

    fn kill_container(&mut self, pod_uid: &str, name: &str) {
        let s = self.inner.lock();
        let Some(c) = s.pods.get(pod_uid).and_then(|p| p.containers.get(name)) else {
            return;
        };
        if let (ContainerState::Running { .. }, Some(fd)) = (&c.state, &c.pidfd) {
            let _ = linux::pidfd_signal(fd.as_fd(), true);
        }
    }

    fn pause(&mut self, pod_uid: Option<&str>, length: Duration) {
        let mut dir = Path::new(CGROUP_ROOT).join(self.inner.cfg.cgroup().trim_start_matches('/'));
        if let Some(uid) = pod_uid {
            dir.push(uid);
        }
        self.rt.spawn(async move {
            let d = dir.clone();
            let frozen =
                tokio::task::spawn_blocking(move || freeze_dir(&d, true, Duration::from_secs(10)))
                    .await;
            if !matches!(frozen, Ok(Ok(()))) {
                eprintln!("kubemu: fault pause of {}: {frozen:?}", dir.display());
            }
            tokio::time::sleep(length).await;
            let _ = tokio::task::spawn_blocking(move || {
                freeze_dir(&dir, false, Duration::from_secs(10))
            })
            .await;
        });
    }

    fn observe(&mut self, _now: MonoTime) -> RuntimeState {
        let mut s = self.inner.lock();
        let pods = s
            .pods
            .iter()
            .map(|(uid, p)| {
                let containers = p
                    .containers
                    .iter()
                    .map(|(n, c)| {
                        let rt = ContainerRuntime {
                            id: c.id.clone(),
                            attempt: c.attempt,
                            state: c.state.clone(),
                            image_id: c.image_id.clone(),
                            pull: c.pull,
                        };
                        (n.clone(), rt)
                    })
                    .collect();
                let rt = PodRuntime {
                    sandbox: p.sandbox.clone(),
                    containers,
                };
                (uid.clone(), rt)
            })
            .collect();
        RuntimeState {
            pods,
            handlers: std::mem::take(&mut s.handlers),
        }
    }

    fn next_change(&self) -> Option<MonoTime> {
        // Changes arrive through the notifier; a slow safety net in case one
        // is missed.
        let busy = !self.inner.lock().pods.is_empty();
        busy.then(|| after(self.inner.now(), Duration::from_secs(5)))
    }

    fn version(&self) -> &'static str {
        "kubemu://real"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cri_log_lines() {
        let t = 1_764_417_600_123_456_789;
        assert_eq!(
            String::from_utf8(cri_lines(t, "stdout", b"hello\n")).unwrap(),
            "2025-11-29T12:00:00.123456789Z stdout F hello\n"
        );
        let long = vec![b'x'; MAX_LOG_LINE + 3];
        let out = String::from_utf8(cri_lines(t, "stderr", &long)).unwrap();
        let lines: Vec<&str> = out.lines().collect();
        assert_eq!(lines.len(), 2);
        assert!(lines[0].starts_with("2025-11-29T12:00:00.123456789Z stderr P xxx"));
        assert_eq!(lines[1], "2025-11-29T12:00:00.123456789Z stderr F xxx");
    }

    #[test]
    fn named_ports() {
        let c = json!({"ports": [{"name": "http", "containerPort": 8080}]});
        assert_eq!(port(&json!(80), &c), Some(80));
        assert_eq!(port(&json!("http"), &c), Some(8080));
        assert_eq!(port(&json!("9090"), &c), Some(9090));
        assert_eq!(port(&json!("grpc"), &c), None);
    }
}
