//! The kubelet (ADR 0015): it registers a logical
//! Node and runs the pods bound to it through a [`WorkloadExecutor`].
//! Every decision is made here, in the core, following upstream
//! `pkg/kubelet` at v1.37.3; the executor only carries out commands and
//! reports what its containers are doing.
//!
//! Per pod, each round:
//! - **Sandbox.** A pod IP from the node's `spec.podCIDR`, the slice of
//!   the cluster's pod CIDR [`crate::nodeipam`] gave it (ADR 0003; its
//!   first host is the node's IP, [`node_ip`], and the bridge gateway;
//!   `hostNetwork` pods get it), then the executor's sandbox. A node
//!   without a podCIDR yet, or a full one, leaves the pod Pending and
//!   retries every second.
//! - **Init containers** one at a time; a sidecar (an init container with
//!   `restartPolicy: Always`) only has to be started (startup probe and
//!   `postStart` done) before the next one runs, and keeps running. A
//!   failed init container fails the pod under `restartPolicy: Never` and
//!   is restarted otherwise.
//! - **App containers** start together once the pod is initialized, and
//!   are restarted as `restartPolicy` says, with CrashLoopBackOff: no delay
//!   before the first restart, then 10 s doubling to 5 min, reset once a
//!   container ran 10 min (upstream's `flowcontrol.Backoff` as the kubelet
//!   uses it; my reading of it, not checked against an oracle).
//! - **Probes**: startup first, then liveness and readiness, each after
//!   `initialDelaySeconds` and every `periodSeconds`, run by the executor
//!   with `timeoutSeconds`, with success and failure thresholds. A failed
//!   startup or liveness probe stops the container, which then restarts as
//!   any exit would. Upstream's per-worker random start offset is not
//!   modelled.
//! - **Hooks**: `postStart` must finish before a container counts as
//!   started (a failure stops it); `preStop` runs when the pod is deleted,
//!   inside its grace period. `sleep` handlers wait in the core.
//! - **Termination**: on `deletionTimestamp`, `preStop` hooks, then stop
//!   every container with the rest of the grace period (at least 2 s
//!   after a `preStop`), and once none runs, remove the sandbox and
//!   confirm the deletion with a forced delete. `activeDeadlineSeconds`
//!   fails the pod (`DeadlineExceeded`) and stops its containers. Once a
//!   pod is Succeeded or Failed, what still runs (sidecars) is stopped and
//!   the sandbox removed.
//! - **Status**: phase as upstream's `getPhase`, the
//!   `PodReadyToStartContainers`, `Initialized`, `ContainersReady` and
//!   `Ready` conditions (readiness gates included), container statuses,
//!   IPs, `startTime` and QoS class. Written only when it changes.
//!
//! The kubelet keeps per-pod state (attempts, back-off, probe counters)
//! in memory. A kubelet that meets a pod it has not run before (a fork,
//! M4) treats its containers as a node reboot does: they ran before
//! (`restartCount` carries on, `lastState` says `Unknown`), and are
//! started again; init containers of an initialized pod are not rerun.
//!
//! - **Events** (ADR 0023), with upstream's reasons and messages:
//!   `Pulling` when the executor reports a pull, `Pulled` (`Successfully
//!   pulled` after one, otherwise `already present on machine`), and for
//!   a failed pull `Pulling`, `Failed`
//!   with the error, `BackOff` and `Failed` (`ImagePullBackOff`) once per
//!   back-off; `Created` and `Started` per attempt, `Failed` for
//!   `CreateContainerConfigError` (the core's or the executor's),
//!   `BackOff` once per crash-loop wait, `Unhealthy` per failed probe,
//!   `FailedPostStartHook`, and `Killing`.
//!
//! Not modelled: ephemeral containers, in-place resize, pod-level
//! resources, `restartPolicyRules`, image pull policies (the executor's
//! business).

pub mod config;
pub mod executor;
pub mod sim;

use std::collections::{BTreeMap, BTreeSet};
use std::net::Ipv4Addr;
use std::time::Duration;

use kubemu_api::{Cidr, object, token};
use kubemu_env::{Env, MonoTime};
use kubemu_faults::{Due, Fault, Faults, PodTarget, Point};
use serde_json::{Value, json};

use crate::events::{self, Event, NORMAL, WARNING};
use crate::{Action, Controller, View, res};
use config::{PodContext, TokenSource};
use executor::{
    ContainerRuntime, ContainerState, HandlerId, HandlerKind, HandlerOutcome, PodRuntime, Pull,
    SandboxState, Volumes, WorkloadExecutor,
};
pub use sim::{
    SIM_EXIT_CODE, SIM_EXIT_PREFIX, SIM_FAIL_HANDLERS, SIM_IGNORE_SIGTERM, SIM_PRIVATE_REGISTRY,
    SimExecutor, SimRecord,
};

/// A node's IP (its `InternalIP`, pods' `hostIP`): the first host of its
/// `spec.podCIDR`, so every node, in every cluster, has its own. Under
/// the real executor it is the bridge's address on the host.
pub fn node_ip(node: &Value) -> Option<Ipv4Addr> {
    Some(crate::nodeipam::node_pod_cidr(node)?.first_host())
}

const BACKOFF_INITIAL: Duration = Duration::from_secs(10);
const BACKOFF_MAX: Duration = Duration::from_secs(300);
/// The least grace a container gets after its `preStop` hook.
const MIN_GRACE_AFTER_PRESTOP: Duration = Duration::from_secs(2);

fn after(t: MonoTime, d: Duration) -> MonoTime {
    MonoTime(t.0 + d.as_nanos() as u64)
}

fn secs(v: &Value, default: u64) -> Duration {
    Duration::from_secs(v.as_i64().map_or(default, |s| s.max(0) as u64))
}

/// Whether a pod holds its pod IP: it has one of its own and has not
/// finished.
pub fn holds_pod_ip(pod: &Value) -> bool {
    pod["spec"]["hostNetwork"] != true && !is_terminal(pod)
}

fn is_terminal(pod: &Value) -> bool {
    matches!(
        pod["status"]["phase"].as_str(),
        Some("Succeeded" | "Failed")
    )
}

/// The pod IPs held by `pods`.
pub fn pod_ips<'a>(pods: impl Iterator<Item = &'a Value>) -> BTreeSet<Ipv4Addr> {
    pods.filter(|p| holds_pod_ip(p))
        .flat_map(|p| p["status"]["podIPs"].as_array().into_iter().flatten())
        .filter_map(|ip| ip["ip"].as_str()?.parse().ok())
        .collect()
}

/// A lifecycle hook's progress.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Hook {
    #[default]
    Pending,
    Running(HandlerId),
    /// A `sleep` handler, done at this time.
    Until(MonoTime),
    Done(bool),
}

/// Upstream's back-off entry for one container.
#[derive(Clone, Copy, Debug)]
struct Backoff {
    delay: Duration,
    last_update: MonoTime,
}

#[derive(Clone, Copy, Debug, Default)]
struct Probe {
    next_at: Option<MonoTime>,
    successes: u32,
    failures: u32,
    inflight: bool,
}

const STARTUP: usize = 0;
const LIVENESS: usize = 1;
const READINESS: usize = 2;
const PROBES: [(&str, HandlerKind); 3] = [
    ("startupProbe", HandlerKind::Startup),
    ("livenessProbe", HandlerKind::Liveness),
    ("readinessProbe", HandlerKind::Readiness),
];

/// The kubelet's state for one container.
#[derive(Clone, Debug, Default)]
struct Ctr {
    /// The attempt this kubelet started last (0: none yet).
    attempt: u32,
    /// `restartCount` when this kubelet first saw the pod.
    base: i64,
    /// Instances that ended before this kubelet's first attempt.
    prior: i64,
    /// `lastState` of the current attempt: how the previous one ended.
    last_terminated: Value,
    backoff: Option<Backoff>,
    /// In CrashLoopBackOff for this long.
    crash_wait: Option<Duration>,
    // Per attempt:
    started: bool,
    ready: bool,
    post_start: Hook,
    probes: [Probe; 3],
    /// A stop was asked for (failed probe or hook).
    killing: bool,
    /// Why the next attempt cannot be created (`CreateContainerConfigError`).
    config_error: Option<String>,
    /// Upstream's image pull back-off for this container's image.
    pull_backoff: Option<Backoff>,
    /// The current attempt's pull failed: when the kubelet saw it, when
    /// it retries, and the error (`ImagePullBackOff`).
    pull_wait: Option<(MonoTime, MonoTime, String)>,
    /// The current pull back-off's events were emitted.
    pull_backoff_reported: bool,
    /// When the last pull whose `Pulling` was emitted started.
    pulling_reported: Option<MonoTime>,
    /// The last attempt whose `Created`/`Started` were emitted.
    started_reported: u32,
    /// The last attempt whose crash-loop `BackOff` was emitted.
    crash_reported: u32,
    /// The last attempt whose executor-reported
    /// `CreateContainerConfigError` was emitted as `Failed`.
    config_error_reported: u32,
}

impl Ctr {
    fn restart_count(&self) -> i64 {
        if self.attempt == 0 {
            self.base
        } else {
            self.prior + i64::from(self.attempt) - 1
        }
    }
}

#[derive(Clone, Debug)]
struct Termination {
    deadline: MonoTime,
    pre_stop: BTreeMap<String, Hook>,
    /// Containers whose `Killing` was emitted.
    stopping: BTreeSet<String>,
}

#[derive(Clone, Debug, Default)]
struct PodState {
    sandbox: bool,
    ip: Option<String>,
    initialized: bool,
    init_failed: bool,
    deadline_exceeded: bool,
    ctrs: BTreeMap<String, Ctr>,
    terminating: Option<Termination>,
    /// The resolved volumes the executor has (ADR 0020).
    volumes: Option<Volumes>,
    /// Projected tokens by `<volume>|<audience>|<expirationSeconds>`, with
    /// when to refresh them.
    tokens: BTreeMap<String, (String, MonoTime)>,
}

impl PodState {
    /// What a kubelet that never ran `pod` knows from its status.
    fn from_status(pod: &Value) -> Self {
        let st = &pod["status"];
        let mut s = Self {
            ip: st["podIP"]
                .as_str()
                .filter(|_| holds_pod_ip(pod))
                .map(str::to_owned),
            initialized: condition(st, "Initialized").is_some_and(|c| c["status"] == "True"),
            ..Self::default()
        };
        for key in ["initContainerStatuses", "containerStatuses"] {
            for cs in st[key].as_array().into_iter().flatten() {
                let Some(name) = cs["name"].as_str() else {
                    continue;
                };
                let ran = !cs["state"]["running"].is_null() || !cs["state"]["terminated"].is_null();
                let restarts = cs["restartCount"].as_i64().unwrap_or(0);
                let last = if !cs["state"]["terminated"].is_null() {
                    json!({"terminated": cs["state"]["terminated"]})
                } else if ran {
                    json!({"terminated": {"exitCode": 255, "reason": "Unknown",
                        "startedAt": cs["state"]["running"]["startedAt"]}})
                } else {
                    cs["lastState"].clone()
                };
                let ctr = Ctr {
                    base: restarts,
                    prior: restarts + i64::from(ran),
                    last_terminated: last,
                    ..Ctr::default()
                };
                s.ctrs.insert(name.to_owned(), ctr);
            }
        }
        s
    }
}

fn condition<'a>(status: &'a Value, t: &str) -> Option<&'a Value> {
    status["conditions"]
        .as_array()?
        .iter()
        .find(|c| c["type"] == t)
}

/// The container of a pod a handler ran for.
#[derive(Clone, Debug)]
struct HandlerRef {
    pod: String,
    container: String,
    kind: HandlerKind,
    attempt: u32,
}

#[derive(Debug)]
pub struct Kubelet {
    env: Env,
    node: String,
    executor: Box<dyn WorkloadExecutor>,
    pods: BTreeMap<String, PodState>,
    handlers: BTreeMap<HandlerId, HandlerRef>,
}

/// Commands to the executor, wake-ups and Events, for one round.
struct Round<'a> {
    env: &'a Env,
    node: &'a str,
    /// The pod being synced, for event references.
    pod: &'a Value,
    events: Vec<Event>,
    exec: &'a mut dyn WorkloadExecutor,
    handlers: &'a mut BTreeMap<HandlerId, HandlerRef>,
    now: MonoTime,
    wake: Option<MonoTime>,
    /// The node's `spec.podCIDR`, once node IPAM set it.
    pod_cidr: Option<Cidr>,
    /// The current pod's containers with env and arguments resolved, or
    /// why not (ADR 0020).
    resolved: BTreeMap<String, Result<Value, String>>,
    /// The current pod's image pull secrets' Docker configs.
    pull_secrets: Vec<Vec<u8>>,
}

impl Round<'_> {
    fn wake_at(&mut self, t: MonoTime) {
        self.wake = Some(self.wake.map_or(t, |w| w.min(t)));
    }

    /// An Event about container `c` of the current pod.
    fn event(&mut self, c: &str, type_: &'static str, reason: &str, message: String) {
        let source = events::Source::Record {
            component: "kubelet",
            host: self.node.to_owned(),
        };
        let involved = events::container_reference(self.pod, c);
        self.events
            .push(Event::new(source, involved, type_, reason, message));
    }

    /// `format.Pod`: `name_namespace(uid)`.
    fn pod_id(&self) -> String {
        let p = self.pod;
        let uid = object::uid(p).unwrap_or("");
        format!("{}_{}({uid})", object::name(p), object::namespace(p))
    }

    /// `c` with env and arguments resolved, or `None` with
    /// `ctr.config_error` set and a retry in a second, as the kubelet's
    /// pod worker does.
    fn spec(&mut self, c: &Value, ctr: &mut Ctr) -> Option<Value> {
        let name = c["name"].as_str().unwrap_or("");
        let spec = match self.resolved.get(name).cloned() {
            Some(Ok(v)) => v,
            Some(Err(e)) => {
                if ctr.config_error.as_ref() != Some(&e) {
                    self.event(name, WARNING, "Failed", format!("Error: {e}"));
                }
                ctr.config_error = Some(e);
                self.wake_at(after(self.now, Duration::from_secs(1)));
                return None;
            }
            None => c.clone(),
        };
        ctr.config_error = None;
        Some(spec)
    }

    /// Starts the next attempt of `c`, remembering how the last one ended.
    fn start(&mut self, uid: &str, c: &Value, ctr: &mut Ctr, last: Option<&ContainerRuntime>) {
        let Some(spec) = self.spec(c, ctr) else {
            return;
        };
        if let Some(rt) = last.filter(|rt| rt.attempt == ctr.attempt && ctr.attempt > 0) {
            ctr.last_terminated = json!({"terminated": self.terminated(&rt.state, &rt.id)});
        }
        ctr.attempt += 1;
        ctr.crash_wait = None;
        ctr.started = false;
        ctr.ready = false;
        ctr.post_start = Hook::Pending;
        ctr.probes = [Probe::default(); 3];
        ctr.killing = false;
        ctr.pull_wait = None;
        self.exec
            .start_container(uid, &spec, ctr.attempt, &self.pull_secrets);
    }

    /// Retries the current attempt of `c` if its image pull failed, once
    /// upstream's image back-off (10 s doubling to 5 min, per container
    /// here, per image and pod upstream) has passed.
    fn retry_pull(&mut self, uid: &str, c: &Value, ctr: &mut Ctr, rt: &ContainerRuntime) {
        let ContainerState::Waiting { reason, message } = &rt.state else {
            return;
        };
        if reason != "ErrImagePull" {
            return;
        }
        let name = c["name"].as_str().unwrap_or("").to_owned();
        let image = c["image"].as_str().unwrap_or("").to_owned();
        let until = match &ctr.pull_wait {
            Some((seen, until, _)) => {
                // The round after the failure shows the back-off.
                let shown = after(*seen, Duration::from_secs(1));
                if self.now < shown {
                    self.wake_at(shown);
                } else if !ctr.pull_backoff_reported && self.now < *until {
                    ctr.pull_backoff_reported = true;
                    let msg = format!("Back-off pulling image {image:?}");
                    self.event(&name, NORMAL, "BackOff", msg);
                    let msg = "Error: ImagePullBackOff".to_owned();
                    self.event(&name, WARNING, "Failed", msg);
                }
                *until
            }
            None => {
                let live = ctr
                    .pull_backoff
                    .filter(|b| self.now.saturating_since(b.last_update) <= 2 * BACKOFF_MAX);
                let delay = live.map_or(BACKOFF_INITIAL, |b| (2 * b.delay).min(BACKOFF_MAX));
                ctr.pull_backoff = Some(Backoff {
                    delay,
                    last_update: self.now,
                });
                let until = after(self.now, delay);
                ctr.pull_wait = Some((self.now, until, message.clone()));
                ctr.pull_backoff_reported = false;
                match rt.pull {
                    Some(p) => self.pulling(&name, &image, ctr, p),
                    None => {
                        let msg = format!("Pulling image {image:?}");
                        self.event(&name, NORMAL, "Pulling", msg);
                    }
                }
                let msg = format!("Failed to pull image {image:?}: {message}");
                self.event(&name, WARNING, "Failed", msg);
                let msg = "Error: ErrImagePull".to_owned();
                self.event(&name, WARNING, "Failed", msg);
                self.wake_at(after(self.now, Duration::from_secs(1)));
                until
            }
        };
        if self.now < until {
            self.wake_at(until);
            return;
        }
        let Some(spec) = self.spec(c, ctr) else {
            return;
        };
        ctr.pull_wait = None;
        self.exec
            .start_container(uid, &spec, ctr.attempt, &self.pull_secrets);
    }

    /// `Pulling` for a pull the executor reports, once.
    fn pulling(&mut self, name: &str, image: &str, ctr: &mut Ctr, pull: Pull) {
        if ctr.pulling_reported != Some(pull.started_at) {
            ctr.pulling_reported = Some(pull.started_at);
            self.event(name, NORMAL, "Pulling", format!("Pulling image {image:?}"));
        }
    }

    /// Stops `name` because `why` (`Killing`'s message).
    fn kill(&mut self, uid: &str, name: &str, ctr: &mut Ctr, grace: Duration, why: String) {
        if !ctr.killing {
            self.event(name, NORMAL, "Killing", why);
            ctr.killing = true;
            ctr.ready = false;
            self.exec.stop_container(uid, name, grace);
        }
    }

    /// Runs `handler` for `c`, or starts its `sleep` in the core.
    fn hook(
        &mut self,
        uid: &str,
        c: &str,
        attempt: u32,
        kind: HandlerKind,
        handler: &Value,
        timeout: Duration,
    ) -> Hook {
        if let Some(s) = handler["sleep"]["seconds"].as_i64() {
            let t = after(self.now, Duration::from_secs(s.max(0) as u64));
            self.wake_at(t);
            return Hook::Until(t);
        }
        Hook::Running(self.run(uid, c, attempt, kind, handler, timeout))
    }

    fn run(
        &mut self,
        uid: &str,
        c: &str,
        attempt: u32,
        kind: HandlerKind,
        handler: &Value,
        timeout: Duration,
    ) -> HandlerId {
        let id = self.exec.run_handler(uid, c, kind, handler, timeout);
        let r = HandlerRef {
            pod: uid.to_owned(),
            container: c.to_owned(),
            kind,
            attempt,
        };
        self.handlers.insert(id, r);
        id
    }

    /// `Until` hooks whose time has come are done.
    fn settle_hook(&self, h: &mut Hook) {
        if matches!(*h, Hook::Until(t) if self.now >= t) {
            *h = Hook::Done(true);
        }
    }
}

impl Round<'_> {
    /// Wall-clock RFC 3339 for monotonic time `t`. Both clocks are read
    /// together: measured from the round's start, the result moves with
    /// the time the round has taken, and a start near a second boundary
    /// flips between seconds, rewriting the pod's status every round (#54).
    fn wall(&self, t: MonoTime) -> String {
        let wall = self.env.clock.wall().0;
        let back = self.env.clock.now().0.saturating_sub(t.0);
        object::rfc3339(wall.saturating_sub(back) / 1_000_000_000)
    }

    /// A container's `state` (or `lastState`) object.
    fn state(&self, state: &ContainerState, id: &str) -> Value {
        match state {
            ContainerState::Waiting { reason, message } => waiting(reason, message),
            ContainerState::Running { started_at } => {
                json!({"running": {"startedAt": self.wall(*started_at)}})
            }
            ContainerState::Exited { .. } => json!({"terminated": self.terminated(state, id)}),
        }
    }

    fn terminated(&self, state: &ContainerState, id: &str) -> Value {
        let ContainerState::Exited {
            started_at,
            finished_at,
            exit_code,
            reason,
            message,
        } = state
        else {
            return json!({"exitCode": 255, "reason": "Unknown", "containerID": format!("kubemu://{id}")});
        };
        let mut t = json!({
            "exitCode": exit_code,
            "reason": reason,
            "finishedAt": self.wall(*finished_at),
            "containerID": format!("kubemu://{id}"),
        });
        if let Some(s) = started_at {
            t["startedAt"] = json!(self.wall(*s));
        }
        if !message.is_empty() {
            t["message"] = json!(message);
        }
        t
    }
}

fn waiting(reason: &str, message: &str) -> Value {
    let mut w = json!({"reason": reason});
    if !message.is_empty() {
        w["message"] = json!(message);
    }
    json!({"waiting": w})
}

impl Kubelet {
    pub fn new(env: Env, node: &str, executor: Box<dyn WorkloadExecutor>) -> Self {
        Self {
            env,
            node: node.to_owned(),
            executor,
            pods: BTreeMap::new(),
            handlers: BTreeMap::new(),
        }
    }

    /// A kubelet on a [`SimExecutor`].
    pub fn sim(env: Env, node: &str) -> Self {
        let exec = Box::new(SimExecutor::new(env.clone()));
        Self::new(env, node, exec)
    }

    pub fn node_name(&self) -> &str {
        &self.node
    }

    fn now_rfc3339(&self) -> String {
        kubemu_api::object::rfc3339_now(&self.env)
    }

    fn node_object(&self) -> Value {
        let now = self.now_rfc3339();
        let cond = |t: &str, s: &str, reason: &str, msg: &str| json!({"type": t, "status": s, "lastHeartbeatTime": now, "lastTransitionTime": now, "reason": reason, "message": msg});
        let resources = allocatable();
        json!({
            "apiVersion": "v1",
            "kind": "Node",
            "metadata": {
                "name": self.node,
                "labels": {
                    "kubernetes.io/hostname": self.node,
                    "kubernetes.io/os": "linux",
                    "kubernetes.io/arch": "amd64",
                    "beta.kubernetes.io/os": "linux",
                    "beta.kubernetes.io/arch": "amd64",
                },
            },
            "spec": {},
            "status": {
                "capacity": resources,
                "allocatable": resources,
                "conditions": [
                    cond("MemoryPressure", "False", "KubeletHasSufficientMemory", "kubelet has sufficient memory available"),
                    cond("DiskPressure", "False", "KubeletHasNoDiskPressure", "kubelet has no disk pressure"),
                    cond("PIDPressure", "False", "KubeletHasSufficientPID", "kubelet has sufficient PID available"),
                    cond("Ready", "True", "KubeletReady", "kubelet is posting ready status (kubemu)"),
                ],
                "addresses": addresses(None, &self.node),
                "daemonEndpoints": {"kubeletEndpoint": {"Port": 10250}},
                "nodeInfo": {
                    "machineID": "kubemu",
                    "systemUUID": "kubemu",
                    "bootID": "kubemu",
                    "kernelVersion": "kubemu",
                    "osImage": "kubemu",
                    "containerRuntimeVersion": self.executor.version(),
                    "kubeletVersion": kubemu_api_types::KUBERNETES_VERSION,
                    "kubeProxyVersion": "",
                    "operatingSystem": "linux",
                    "architecture": "amd64",
                },
            },
        })
    }
}

/// A node's `status.addresses`: its IP once it has a podCIDR.
fn addresses(ip: Option<Ipv4Addr>, node: &str) -> Value {
    let mut a: Vec<Value> = ip
        .map(|ip| json!({"type": "InternalIP", "address": ip.to_string()}))
        .into_iter()
        .collect();
    a.push(json!({"type": "Hostname", "address": node}));
    json!(a)
}

/// The node's capacity and allocatable resources.
fn allocatable() -> Value {
    json!({"cpu": "8", "memory": "16Gi", "pods": "110", "ephemeral-storage": "100Gi"})
}

/// A projected ServiceAccount token for volume `vol`, minted as the API
/// server's TokenRequest would (ADR 0020) and refreshed at 80% of its
/// lifetime (at most a day), as upstream's token manager.
fn token(
    r: &mut Round<'_>,
    tokens: &mut BTreeMap<String, (String, MonoTime)>,
    cx: &PodContext<'_>,
    vol: &str,
    (aud, exp): TokenSource<'_>,
) -> Result<String, String> {
    let key = format!("{vol}|{aud}|{exp}");
    if let Some((t, at)) = tokens.get(&key)
        && r.now < *at
    {
        r.wake_at(*at);
        return Ok(t.clone());
    }
    let pod = cx.pod;
    let ns = object::namespace(pod);
    let sa_name = pod["spec"]["serviceAccountName"]
        .as_str()
        .unwrap_or("default");
    let sa = cx
        .view
        .get(res("", "serviceaccounts"), ns, sa_name)
        .ok_or_else(|| format!("failed to fetch token: serviceaccounts {sa_name:?} not found"))?;
    let node = pod["spec"]["nodeName"].as_str().unwrap_or("");
    let node_uid = cx
        .view
        .get(res("", "nodes"), "", node)
        .and_then(object::uid)
        .unwrap_or("");
    let default_aud = aud.is_empty();
    let auds = vec![
        if default_aud {
            token::API_AUDIENCE
        } else {
            aud
        }
        .to_owned(),
    ];
    let extend = default_aud && exp == token::WARN_ONLY_EXPIRATION;
    let pki = cx
        .view
        .pki()
        .ok_or_else(|| "failed to fetch token: the cluster has no signing key".to_owned())?;
    let jwt = token::mint(
        r.env,
        pki,
        &token::Claims {
            namespace: ns,
            service_account: (sa_name, object::uid(sa).unwrap_or("")),
            audiences: &auds,
            pod: Some((object::name(pod), object::uid(pod).unwrap_or(""))),
            node: Some((node, node_uid)),
            expiration: if extend {
                token::EXTENDED_EXPIRATION
            } else {
                exp
            },
            warn_after: extend.then_some(exp),
            ..token::Claims::default()
        },
    );
    let ttl = Duration::from_secs(exp * 8 / 10).min(Duration::from_secs(24 * 3600));
    let refresh = after(r.now, ttl.max(Duration::from_secs(1)));
    tokens.insert(key, (jwt.clone(), refresh));
    r.wake_at(refresh);
    Ok(jwt)
}

/// The files of the pod's Secret, ConfigMap, downward API and projected
/// volumes, or why one cannot be set up.
fn resolve_volumes(
    r: &mut Round<'_>,
    tokens: &mut BTreeMap<String, (String, MonoTime)>,
    cx: &PodContext<'_>,
) -> Result<Volumes, String> {
    let mut out = Volumes::new();
    let vols = cx.pod["spec"]["volumes"].as_array().into_iter().flatten();
    for v in vols.filter(|v| config::is_resolved_volume(v)) {
        let name = v["name"].as_str().unwrap_or("");
        let files = config::volume_files(cx, v, &mut |src| token(r, tokens, cx, name, src))?;
        out.insert(name.to_owned(), files);
    }
    Ok(out)
}

fn threshold(probe: &Value, field: &str, default: u32) -> u32 {
    probe[field].as_u64().map_or(default, |v| v.max(1) as u32)
}

/// The containers of a pod in `spec` order: init containers, then app
/// containers.
fn containers<'a>(spec: &'a Value, key: &str) -> impl Iterator<Item = &'a Value> {
    spec[key].as_array().into_iter().flatten()
}

fn is_sidecar(c: &Value) -> bool {
    c["restartPolicy"] == "Always"
}

/// The current attempt's runtime state, if the executor has it yet.
fn current<'a>(prt: &'a PodRuntime, name: &str, ctr: &Ctr) -> Option<&'a ContainerRuntime> {
    prt.containers
        .get(name)
        .filter(|rt| ctr.attempt > 0 && rt.attempt == ctr.attempt)
}

/// Restarts an exited container unless it is in CrashLoopBackOff.
fn restart(r: &mut Round<'_>, uid: &str, c: &Value, ctr: &mut Ctr, rt: &ContainerRuntime) {
    let ContainerState::Exited { finished_at, .. } = rt.state else {
        return;
    };
    let live = ctr
        .backoff
        .filter(|b| finished_at.saturating_since(b.last_update) <= 2 * BACKOFF_MAX);
    if let Some(b) = live
        && r.now.saturating_since(finished_at) < b.delay
    {
        ctr.crash_wait = Some(b.delay);
        r.wake_at(after(finished_at, b.delay));
        if ctr.crash_reported != ctr.attempt {
            ctr.crash_reported = ctr.attempt;
            let name = c["name"].as_str().unwrap_or("");
            let msg = format!(
                "Back-off restarting failed container {name} in pod {}",
                r.pod_id()
            );
            r.event(name, WARNING, "BackOff", msg);
        }
        return;
    }
    let delay = live.map_or(BACKOFF_INITIAL, |b| (2 * b.delay).min(BACKOFF_MAX));
    ctr.backoff = Some(Backoff {
        delay,
        last_update: r.now,
    });
    r.start(uid, c, ctr, Some(rt));
}

/// Schedules probe `i` of a running container.
fn schedule(
    r: &mut Round<'_>,
    uid: &str,
    name: &str,
    ctr: &mut Ctr,
    i: usize,
    probe: &Value,
    started_at: MonoTime,
) {
    let attempt = ctr.attempt;
    let pr = &mut ctr.probes[i];
    if pr.inflight {
        return;
    }
    let first = after(started_at, secs(&probe["initialDelaySeconds"], 0));
    let next = *pr.next_at.get_or_insert(first.max(r.now));
    if r.now < next {
        r.wake_at(next);
        return;
    }
    pr.inflight = true;
    pr.next_at = Some(after(r.now, secs(&probe["periodSeconds"], 10)));
    let timeout = secs(&probe["timeoutSeconds"], 1);
    r.run(uid, name, attempt, PROBES[i].1, probe, timeout);
}

/// Hooks and probes of a running container.
fn manage_running(
    r: &mut Round<'_>,
    uid: &str,
    c: &Value,
    ctr: &mut Ctr,
    started_at: MonoTime,
    pod_grace: Duration,
) {
    let name = c["name"].as_str().unwrap_or("");
    r.settle_hook(&mut ctr.post_start);
    match ctr.post_start {
        Hook::Pending => {
            let h = &c["lifecycle"]["postStart"];
            if h.is_object() {
                ctr.post_start =
                    r.hook(uid, name, ctr.attempt, HandlerKind::PostStart, h, pod_grace);
                return;
            }
            ctr.post_start = Hook::Done(true);
        }
        Hook::Running(_) | Hook::Until(_) => return,
        Hook::Done(false) => {
            if !ctr.killing {
                r.event(
                    name,
                    WARNING,
                    "FailedPostStartHook",
                    "PostStartHook failed".into(),
                );
            }
            r.kill(uid, name, ctr, pod_grace, "FailedPostStartHook".into());
            return;
        }
        Hook::Done(true) => {}
    }
    if ctr.killing {
        return;
    }
    let probe_grace = |p: &Value| secs(&p["terminationGracePeriodSeconds"], pod_grace.as_secs());
    let restarts = is_sidecar(c) || r.pod["spec"]["restartPolicy"] != "Never";
    let failed = |probe: &str| {
        let m = format!("Container {name} failed {probe} probe");
        if restarts {
            format!("{m}, will be restarted")
        } else {
            m
        }
    };
    if !ctr.started {
        let sp = &c[PROBES[STARTUP].0];
        if !sp.is_object() || ctr.probes[STARTUP].successes >= 1 {
            ctr.started = true;
        } else if ctr.probes[STARTUP].failures >= threshold(sp, "failureThreshold", 3) {
            r.kill(uid, name, ctr, probe_grace(sp), failed("startup"));
            return;
        } else {
            schedule(r, uid, name, ctr, STARTUP, sp, started_at);
            return;
        }
    }
    let lp = &c[PROBES[LIVENESS].0];
    if lp.is_object() {
        if ctr.probes[LIVENESS].failures >= threshold(lp, "failureThreshold", 3) {
            r.kill(uid, name, ctr, probe_grace(lp), failed("liveness"));
            return;
        }
        schedule(r, uid, name, ctr, LIVENESS, lp, started_at);
    }
    let rp = &c[PROBES[READINESS].0];
    if rp.is_object() {
        let pr = ctr.probes[READINESS];
        if pr.successes >= threshold(rp, "successThreshold", 1) {
            ctr.ready = true;
        } else if pr.failures >= threshold(rp, "failureThreshold", 3) {
            ctr.ready = false;
        }
        schedule(r, uid, name, ctr, READINESS, rp, started_at);
    } else {
        ctr.ready = true;
    }
}

/// Starts, restarts and probes containers in a ready sandbox.
fn run_containers(r: &mut Round<'_>, state: &mut PodState, pod: &Value, prt: &PodRuntime) {
    let uid = object::uid(pod).unwrap_or("");
    let spec = &pod["spec"];
    let policy = spec["restartPolicy"].as_str().unwrap_or("Always");
    let pod_grace = secs(&spec["terminationGracePeriodSeconds"], 30);
    if !state.initialized {
        for c in containers(spec, "initContainers") {
            let name = c["name"].as_str().unwrap_or("");
            let ctr = state.ctrs.entry(name.to_owned()).or_default();
            ctr.crash_wait = None;
            let rt = current(prt, name, ctr);
            match rt.map(|rt| &rt.state) {
                None if ctr.attempt == 0 => r.start(uid, c, ctr, None),
                None => {}
                Some(ContainerState::Waiting { .. }) => {
                    if let Some(rt) = rt {
                        r.retry_pull(uid, c, ctr, rt);
                    }
                }
                Some(ContainerState::Running { started_at }) => {
                    if is_sidecar(c) {
                        manage_running(r, uid, c, ctr, *started_at, pod_grace);
                        if ctr.started && ctr.post_start == Hook::Done(true) {
                            continue;
                        }
                    }
                }
                Some(ContainerState::Exited { exit_code, .. }) => {
                    if !is_sidecar(c) && *exit_code == 0 {
                        continue;
                    }
                    if !is_sidecar(c) && policy == "Never" {
                        state.init_failed = true;
                    } else if let Some(rt) = rt {
                        restart(r, uid, c, ctr, rt);
                    }
                }
            }
            return;
        }
        state.initialized = true;
    }
    // App containers start together once the pod is initialized.
    let mut finished = true;
    for c in containers(spec, "containers") {
        let name = c["name"].as_str().unwrap_or("");
        let ctr = state.ctrs.entry(name.to_owned()).or_default();
        ctr.crash_wait = None;
        let rt = current(prt, name, ctr);
        match rt.map(|rt| &rt.state) {
            None if ctr.attempt == 0 => {
                r.start(uid, c, ctr, None);
                finished = false;
            }
            None => finished = false,
            Some(ContainerState::Waiting { .. }) => {
                if let Some(rt) = rt {
                    r.retry_pull(uid, c, ctr, rt);
                }
                finished = false;
            }
            Some(ContainerState::Running { started_at }) => {
                manage_running(r, uid, c, ctr, *started_at, pod_grace);
                finished = false;
            }
            Some(ContainerState::Exited { exit_code, .. }) => {
                let again = match policy {
                    "Never" => false,
                    "OnFailure" => *exit_code != 0,
                    _ => true,
                };
                if again && let Some(rt) = rt {
                    restart(r, uid, c, ctr, rt);
                    finished = false;
                }
            }
        }
    }
    // Sidecars run (and restart) until the app containers are done for
    // good; then the pod is terminal and the next round stops them.
    if finished {
        return;
    }
    for c in containers(spec, "initContainers").filter(|c| is_sidecar(c)) {
        let name = c["name"].as_str().unwrap_or("");
        let ctr = state.ctrs.entry(name.to_owned()).or_default();
        ctr.crash_wait = None;
        let rt = current(prt, name, ctr);
        match rt.map(|rt| &rt.state) {
            None if ctr.attempt == 0 => r.start(uid, c, ctr, None),
            Some(ContainerState::Running { started_at }) => {
                manage_running(r, uid, c, ctr, *started_at, pod_grace);
            }
            Some(ContainerState::Exited { .. }) => {
                if let Some(rt) = rt {
                    restart(r, uid, c, ctr, rt);
                }
            }
            Some(ContainerState::Waiting { .. }) => {
                if let Some(rt) = rt {
                    r.retry_pull(uid, c, ctr, rt);
                }
            }
            None => {}
        }
    }
}

/// `Pulling` for pulls under way, `Failed` for attempts the executor could
/// not configure, and `Pulled`, `Created` and `Started` for attempts that
/// have started.
fn report_started(r: &mut Round<'_>, state: &mut PodState, pod: &Value, prt: &PodRuntime) {
    let spec = &pod["spec"];
    for c in containers(spec, "initContainers").chain(containers(spec, "containers")) {
        let name = c["name"].as_str().unwrap_or("");
        let Some(ctr) = state.ctrs.get_mut(name) else {
            continue;
        };
        let image = c["image"].as_str().unwrap_or("");
        let rt = current(prt, name, ctr);
        let pull = rt.and_then(|rt| rt.pull);
        if let Some(p) = pull {
            r.pulling(name, image, ctr, p);
        }
        // An unsupported pod feature the executor refused (issue #53).
        if let Some(rt) = rt
            && let ContainerState::Waiting { reason, message } = &rt.state
            && reason == "CreateContainerConfigError"
            && ctr.config_error_reported != rt.attempt
        {
            ctr.config_error_reported = rt.attempt;
            r.event(name, WARNING, "Failed", format!("Error: {message}"));
        }
        let started = match rt.map(|rt| &rt.state) {
            Some(ContainerState::Running { .. }) => true,
            Some(ContainerState::Exited { started_at, .. }) => started_at.is_some(),
            _ => false,
        };
        if !started || ctr.started_reported == ctr.attempt {
            continue;
        }
        ctr.started_reported = ctr.attempt;
        // Upstream's own pull timer includes waiting for a pull slot; the
        // executor's pulls do not wait, so both durations are the same.
        let msg = match pull.map(|p| (p.started_at, p.done)) {
            Some((start, Some((end, size)))) => {
                let d = events::go_duration(end.saturating_since(start));
                format!(
                    "Successfully pulled image {image:?} in {d} ({d} including waiting). Image size: {size} bytes."
                )
            }
            _ => format!("Container image {image:?} already present on machine"),
        };
        r.event(name, NORMAL, "Pulled", msg);
        r.event(name, NORMAL, "Created", "Container created".into());
        r.event(name, NORMAL, "Started", "Container started".into());
        // Loud, not silent (PLAN.md §1.6): the profile is not applied (ADR 0029).
        let profile = |sc: &Value| sc["seccompProfile"]["type"].as_str().map(str::to_owned);
        let effective = profile(
            &r.pod["spec"]["containers"]
                .as_array()
                .into_iter()
                .chain(r.pod["spec"]["initContainers"].as_array())
                .flatten()
                .find(|c| c["name"] == *name)
                .map_or(Value::Null, |c| c["securityContext"].clone()),
        )
        .or_else(|| profile(&r.pod["spec"]["securityContext"]));
        if effective.as_deref() == Some("RuntimeDefault") {
            r.event(
                name,
                WARNING,
                "SeccompNotApplied",
                "seccompProfile RuntimeDefault is not applied: kubemu runs containers unconfined"
                    .into(),
            );
        }
    }
}

/// Graceful termination of a deleting pod: `preStop`, stop, then the
/// forced delete once nothing runs.
fn terminate(
    r: &mut Round<'_>,
    state: &mut PodState,
    pod: &Value,
    prt: Option<&PodRuntime>,
) -> Option<Action> {
    let uid = object::uid(pod).unwrap_or("");
    let grace = secs(&pod["metadata"]["deletionGracePeriodSeconds"], 0);
    let confirm = || {
        (grace > Duration::ZERO)
            .then(|| Action::delete(res("", "pods"), pod, "Background", Some(0)))
    };
    let Some(prt) = prt else {
        return confirm();
    };
    let now = r.now;
    let t = state.terminating.get_or_insert_with(|| Termination {
        deadline: after(now, grace),
        pre_stop: BTreeMap::new(),
        stopping: BTreeSet::new(),
    });
    let remaining = t.deadline.saturating_since(now);
    let spec = &pod["spec"];
    let mut running = false;
    for c in containers(spec, "initContainers").chain(containers(spec, "containers")) {
        let name = c["name"].as_str().unwrap_or("");
        let Some(rt) = prt.containers.get(name) else {
            continue;
        };
        if matches!(rt.state, ContainerState::Exited { .. }) {
            continue;
        }
        running = true;
        let pre = &c["lifecycle"]["preStop"];
        let hook = t.pre_stop.entry(name.to_owned()).or_default();
        r.settle_hook(hook);
        if remaining > Duration::ZERO {
            if *hook == Hook::Pending
                && pre.is_object()
                && matches!(rt.state, ContainerState::Running { .. })
            {
                *hook = r.hook(uid, name, rt.attempt, HandlerKind::PreStop, pre, remaining);
            }
            if matches!(*hook, Hook::Running(_) | Hook::Until(_)) {
                r.wake_at(t.deadline);
                continue;
            }
        }
        let g = if pre.is_object() {
            remaining.max(MIN_GRACE_AFTER_PRESTOP)
        } else {
            remaining
        };
        r.exec.stop_container(uid, name, g);
        if t.stopping.insert(name.to_owned()) {
            r.event(
                name,
                NORMAL,
                "Killing",
                format!("Stopping container {name}"),
            );
        }
    }
    if running {
        return None;
    }
    r.exec.remove_sandbox(uid);
    confirm()
}

/// Upstream `getPhase` over the app containers of an initialized pod.
fn phase(statuses: &[Value], policy: &str) -> &'static str {
    let (mut waiting, mut running, mut stopped, mut succeeded) = (0, 0, 0, 0);
    for s in statuses {
        let st = &s["state"];
        if st["running"].is_object() {
            running += 1;
        } else if st["terminated"].is_object() {
            stopped += 1;
            if st["terminated"]["exitCode"] == 0 {
                succeeded += 1;
            }
        } else if s["lastState"]["terminated"].is_object() {
            stopped += 1;
        } else {
            waiting += 1;
        }
    }
    match () {
        () if waiting > 0 => "Pending",
        () if running > 0 => "Running",
        () if stopped > 0 => match policy {
            "Never" if stopped != succeeded => "Failed",
            "OnFailure" | "Never" if stopped == succeeded => "Succeeded",
            "OnFailure" => "Running",
            _ => "Running",
        },
        () => "Pending",
    }
}

impl Kubelet {
    /// The status of a pod in a sandbox: phase, conditions, containers.
    fn status(r: &Round<'_>, state: &PodState, pod: &Value, prt: Option<&PodRuntime>) -> Value {
        let spec = &pod["spec"];
        let old = &pod["status"];
        let mut st = if old.is_object() {
            old.clone()
        } else {
            json!({})
        };
        let now = r.wall(r.now);
        let initialized = state.initialized || containers(spec, "initContainers").next().is_none();
        let status_of = |c: &Value, init: bool| -> Value {
            let name = c["name"].as_str().unwrap_or("");
            let ctr = state.ctrs.get(name).cloned().unwrap_or_default();
            let sidecar = init && is_sidecar(c);
            if init && !sidecar && ctr.attempt == 0 && state.initialized {
                // Finished before this kubelet saw the pod; not rerun.
                let old = old["initContainerStatuses"]
                    .as_array()
                    .and_then(|a| a.iter().find(|s| s["name"] == name));
                if let Some(old) = old {
                    return old.clone();
                }
            }
            let rt = prt.and_then(|p| current(p, name, &ctr));
            let (s, last) = match (ctr.crash_wait, rt) {
                (Some(d), Some(rt)) => {
                    let msg = format!(
                        "back-off {}s restarting failed container={name} pod={}_{}({})",
                        d.as_secs(),
                        object::name(pod),
                        object::namespace(pod),
                        object::uid(pod).unwrap_or("")
                    );
                    (
                        waiting("CrashLoopBackOff", &msg),
                        r.state(&rt.state, &rt.id),
                    )
                }
                (None, rt) if ctr.config_error.is_some() => {
                    let msg = ctr.config_error.as_deref().unwrap_or("");
                    let last = match rt {
                        Some(rt) if matches!(rt.state, ContainerState::Exited { .. }) => {
                            r.state(&rt.state, &rt.id)
                        }
                        _ => ctr.last_terminated.clone(),
                    };
                    (waiting("CreateContainerConfigError", msg), last)
                }
                (_, Some(rt)) => match &ctr.pull_wait {
                    // The failure shows as `ErrImagePull` once, then as
                    // back-off until the retry.
                    Some((seen, _, err)) if r.now > *seen => {
                        let msg =
                            format!("Back-off pulling image {}: ErrImagePull: {err}", c["image"]);
                        (
                            waiting("ImagePullBackOff", &msg),
                            ctr.last_terminated.clone(),
                        )
                    }
                    _ => (r.state(&rt.state, &rt.id), ctr.last_terminated.clone()),
                },
                (_, None) => {
                    let reason = if initialized || (init && ctr.attempt > 0) {
                        "ContainerCreating"
                    } else {
                        "PodInitializing"
                    };
                    (waiting(reason, ""), ctr.last_terminated.clone())
                }
            };
            let running = s["running"].is_object();
            let ready = if init && !sidecar {
                s["terminated"]["exitCode"] == 0
            } else {
                running && ctr.started && ctr.ready && !ctr.killing
            };
            let mut v = json!({
                "name": name,
                "image": c["image"],
                "imageID": rt.map_or("", |rt| rt.image_id.as_str()),
                "ready": ready,
                "started": running && (ctr.started || (init && !sidecar)),
                "restartCount": ctr.restart_count(),
                "state": s,
                "lastState": if last.is_object() { last } else { json!({}) },
            });
            if let Some(rt) = rt {
                v["containerID"] = json!(format!("kubemu://{}", rt.id));
            }
            v
        };
        let inits: Vec<Value> = containers(spec, "initContainers")
            .map(|c| status_of(c, true))
            .collect();
        let apps: Vec<Value> = containers(spec, "containers")
            .map(|c| status_of(c, false))
            .collect();
        let policy = spec["restartPolicy"].as_str().unwrap_or("Always");
        let phase = if state.deadline_exceeded || state.init_failed {
            "Failed"
        } else if !initialized {
            "Pending"
        } else {
            phase(&apps, policy)
        };
        let terminal = matches!(phase, "Succeeded" | "Failed");
        st["phase"] = json!(phase);
        if state.deadline_exceeded {
            st["reason"] = json!("DeadlineExceeded");
            st["message"] = json!("Pod was active on the node longer than the specified deadline");
        }

        // Conditions, keeping lastTransitionTime while a status holds.
        let names = |v: &[Value], pick: &dyn Fn(&Value) -> bool| -> String {
            v.iter()
                .filter(|s| pick(s))
                .filter_map(|s| s["name"].as_str())
                .collect::<Vec<_>>()
                .join(" ")
        };
        let incomplete = names(&inits, &|s| {
            s["ready"] != true && !s["started"].as_bool().unwrap_or(false)
        });
        let sidecar_names: BTreeSet<&str> = containers(spec, "initContainers")
            .filter(|c| is_sidecar(c))
            .filter_map(|c| c["name"].as_str())
            .collect();
        let mut tracked: Vec<Value> = apps.clone();
        tracked.extend(
            inits
                .iter()
                .filter(|s| sidecar_names.contains(s["name"].as_str().unwrap_or("")))
                .cloned(),
        );
        let unready = names(&tracked, &|s| s["ready"] != true);
        let containers_ready = if terminal {
            (false, "PodCompleted", String::new())
        } else if unready.is_empty() {
            (true, "", String::new())
        } else {
            (
                false,
                "ContainersNotReady",
                format!("containers with unready status: [{unready}]"),
            )
        };
        let missing_gate = containers(spec, "readinessGates")
            .filter_map(|g| g["conditionType"].as_str())
            .find(|t| condition(old, t).is_none_or(|c| c["status"] != "True"));
        let ready = match (&containers_ready, missing_gate) {
            ((true, _, _), Some(gate)) => (
                false,
                "ReadinessGatesNotReady",
                format!("corresponding condition of pod readiness gate \"{gate}\" does not exist."),
            ),
            (c, _) => c.clone(),
        };
        let cond = |t: &str, (ok, reason, message): (bool, &str, String)| {
            let status = if ok { "True" } else { "False" };
            let since = condition(old, t)
                .filter(|c| c["status"] == status)
                .map_or(json!(now), |c| c["lastTransitionTime"].clone());
            let mut c = json!({"type": t, "status": status, "lastTransitionTime": since});
            if !reason.is_empty() {
                c["reason"] = json!(reason);
            }
            if !message.is_empty() {
                c["message"] = json!(message);
            }
            c
        };
        let sandbox_ready = prt.is_some_and(|p| p.sandbox == SandboxState::Ready);
        let initialized = if initialized {
            (true, "", String::new())
        } else {
            (
                false,
                "ContainersNotInitialized",
                format!("containers with incomplete status: [{incomplete}]"),
            )
        };
        let mut conds = vec![
            cond(
                "PodReadyToStartContainers",
                (sandbox_ready, "", String::new()),
            ),
            cond("Initialized", initialized),
            cond("Ready", ready),
            cond("ContainersReady", containers_ready),
        ];
        let managed = [
            "PodReadyToStartContainers",
            "Initialized",
            "Ready",
            "ContainersReady",
        ];
        conds.extend(
            old["conditions"]
                .as_array()
                .into_iter()
                .flatten()
                .filter(|c| !managed.contains(&c["type"].as_str().unwrap_or("")))
                .cloned(),
        );
        st["conditions"] = json!(conds);
        if let Some(ip) = r.pod_cidr.map(|c| c.first_host().to_string()) {
            st["hostIP"] = json!(ip);
            st["hostIPs"] = json!([{"ip": ip}]);
        }
        if let Some(ip) = &state.ip {
            st["podIP"] = json!(ip);
            st["podIPs"] = json!([{"ip": ip}]);
        }
        if !st["startTime"].is_string() {
            st["startTime"] = json!(now);
        }
        if !inits.is_empty() {
            st["initContainerStatuses"] = json!(inits);
        }
        st["containerStatuses"] = json!(apps);
        st["qosClass"] = json!(qos_class(pod));
        st
    }

    /// One pod's round. Returns the API request it needs, if any.
    fn sync_pod(
        r: &mut Round<'_>,
        state: &mut PodState,
        mut cx: PodContext<'_>,
        prt: Option<&PodRuntime>,
        used: &mut BTreeSet<Ipv4Addr>,
        sandbox_pod: Option<&Value>,
    ) -> Option<Action> {
        let pod = cx.pod;
        let uid = object::uid(pod).unwrap_or("");
        let spec = &pod["spec"];
        let pod_grace = secs(&spec["terminationGracePeriodSeconds"], 30);
        if object::is_deleting(pod) {
            return terminate(r, state, pod, prt);
        }
        if is_terminal(pod) {
            // Stop what still runs (sidecars), then drop the sandbox.
            state.ip = None;
            if let Some(prt) = prt {
                let running: Vec<&String> = prt
                    .containers
                    .iter()
                    .filter(|(_, c)| !matches!(c.state, ContainerState::Exited { .. }))
                    .map(|(n, _)| n)
                    .collect();
                for n in &running {
                    r.exec.stop_container(uid, n, pod_grace);
                }
                if running.is_empty() {
                    r.exec.remove_sandbox(uid);
                }
            }
            return None;
        }
        match prt.map(|p| &p.sandbox) {
            None => {
                // Claims first: the sandbox gets their volumes (ADR 0018).
                let sandbox_pod = sandbox_pod?;
                // Secrets, ConfigMaps and tokens too (ADR 0020): a missing
                // source keeps the sandbox from being set up, retried.
                let volumes = match resolve_volumes(r, &mut state.tokens, &cx) {
                    Ok(v) => v,
                    Err(_) => {
                        r.wake_at(after(r.now, Duration::from_secs(1)));
                        return None;
                    }
                };
                if let (None, Some(pod_cidr)) = (&state.ip, r.pod_cidr) {
                    state.ip = if spec["hostNetwork"] == true {
                        Some(pod_cidr.first_host().to_string())
                    } else {
                        let first = Ipv4Addr::from(u32::from(pod_cidr.first_host()) + 1);
                        kubemu_net::allocate(first, pod_cidr.last_host(), used, r.env.rng.as_ref())
                            .map(|ip| {
                                used.insert(ip);
                                ip.to_string()
                            })
                    };
                }
                let Some(ip) = &state.ip else {
                    // No podCIDR yet, or it is full: the pod waits, as a
                    // real kubelet's sandbox would.
                    r.wake_at(after(r.now, Duration::from_secs(1)));
                    return None;
                };
                r.exec.create_sandbox(sandbox_pod, ip, &volumes);
                state.volumes = Some(volumes);
                state.sandbox = true;
            }
            Some(SandboxState::Failed { .. }) => {
                r.exec.remove_sandbox(uid);
                state.sandbox = false;
                r.wake_at(after(r.now, Duration::from_secs(1)));
            }
            Some(SandboxState::Creating) => {}
            Some(SandboxState::Ready) => {
                if let Some(ads) = spec["activeDeadlineSeconds"].as_u64() {
                    let wall = r.env.clock.wall().0 / 1_000_000_000;
                    let start = pod["status"]["startTime"]
                        .as_str()
                        .and_then(object::parse_rfc3339)
                        .unwrap_or(wall);
                    if wall >= start + ads {
                        state.deadline_exceeded = true;
                    } else {
                        r.wake_at(after(r.now, Duration::from_secs(start + ads - wall)));
                    }
                }
                if state.deadline_exceeded {
                    for (n, c) in prt.map(|p| &p.containers).into_iter().flatten() {
                        if !matches!(c.state, ContainerState::Exited { .. }) {
                            r.exec.stop_container(uid, n, pod_grace);
                        }
                    }
                } else if let Some(prt) = prt {
                    // Updated sources reach the files (a failed resolution
                    // keeps the last content, as upstream).
                    if let Ok(v) = resolve_volumes(r, &mut state.tokens, &cx) {
                        let old = state.volumes.take().unwrap_or_default();
                        for (name, files) in &v {
                            if old.get(name) != Some(files) {
                                r.exec.update_volume(uid, name, files);
                            }
                        }
                        state.volumes = Some(v);
                    }
                    cx.pod_ip.clone_from(&state.ip);
                    r.resolved = containers(spec, "initContainers")
                        .chain(containers(spec, "containers"))
                        .map(|c| {
                            let name = c["name"].as_str().unwrap_or("").to_owned();
                            (name, config::resolve_container(&cx, c))
                        })
                        .collect();
                    r.pull_secrets = config::pull_secrets(&cx);
                    run_containers(r, state, pod, prt);
                    report_started(r, state, pod, prt);
                    r.resolved.clear();
                    r.pull_secrets.clear();
                }
            }
        }
        let status = Self::status(r, state, pod, prt);
        if status == pod["status"] {
            return None;
        }
        let mut p = pod.clone();
        p["status"] = status;
        Some(Action::update(res("", "pods"), &p, Some("status")))
    }
}

/// The pod's QoS class from its containers' requests and limits.
/// Whether a scripted fault's target names `pod`.
fn targets(t: &PodTarget, pod: &Value) -> bool {
    t.namespace
        .as_deref()
        .is_none_or(|n| n == object::namespace(pod))
        && t.name
            .as_deref()
            .is_none_or(|n| kubemu_faults::spec::glob(n, object::name(pod)))
        && t.label_selector.as_deref().is_none_or(|s| {
            kubemu_api::LabelSelector::parse(s)
                .is_ok_and(|sel| sel.matches(pod["metadata"].get("labels")))
        })
}

/// Carries out the scripted faults due for this node (ADR 0034): kills and
/// pauses of the pods they target, or of every pod for a node fault. A
/// node kill removes every sandbox and forgets every pod, so they start
/// again as after a reboot (as on a fork, ADR 0033). Returns a warning
/// Event per pod hit.
fn inject_faults(
    faults: Option<&Faults>,
    node: &str,
    mine: &[&Value],
    exec: &mut dyn WorkloadExecutor,
    states: &mut BTreeMap<String, PodState>,
    handlers: &mut BTreeMap<HandlerId, HandlerRef>,
) -> Vec<Action> {
    let Some(f) = faults else {
        return Vec::new();
    };
    let mut events = Vec::new();
    let mut event = |pod: &Value, due: &Due| {
        let source = events::Source::Record {
            component: "kubelet",
            host: node.to_owned(),
        };
        let msg = format!(
            "kubemu fault injected: {} (FaultSchedule scripted[{}])",
            due.fault, due.index
        );
        events.push(Action::Event(Event::new(
            source,
            events::reference(pod),
            WARNING,
            "FaultInjected",
            msg,
        )));
    };
    let key = |p: &Value| format!("{}/{}", object::namespace(p), object::name(p));
    let running = |p: &&&Value| !is_terminal(p) && !object::is_deleting(p);
    for due in f.take_due(node) {
        match due.fault {
            Fault::PodKill | Fault::PodPause { .. } => {
                for p in mine
                    .iter()
                    .filter(running)
                    .filter(|p| targets(&due.target, p))
                {
                    let uid = object::uid(p).unwrap_or("");
                    if let Fault::PodPause { length } = due.fault {
                        exec.pause(Some(uid), length);
                    } else {
                        for c in containers(&p["spec"], "initContainers")
                            .chain(containers(&p["spec"], "containers"))
                        {
                            exec.kill_container(uid, c["name"].as_str().unwrap_or(""));
                        }
                    }
                    f.record(&due, Point::Pod, &key(p));
                    event(p, &due);
                }
            }
            Fault::NodeKill => {
                let uids: BTreeSet<String> = states
                    .keys()
                    .cloned()
                    .chain(
                        mine.iter()
                            .filter_map(|p| object::uid(p).map(str::to_owned)),
                    )
                    .collect();
                for uid in &uids {
                    exec.remove_sandbox(uid);
                }
                states.clear();
                handlers.clear();
                f.record(&due, Point::Node, node);
                for p in mine.iter().filter(running) {
                    event(p, &due);
                }
            }
            Fault::NodePause { length } => {
                exec.pause(None, length);
                f.record(&due, Point::Node, node);
                for p in mine.iter().filter(running) {
                    event(p, &due);
                }
            }
            _ => {}
        }
    }
    events
}

pub fn qos_class(pod: &Value) -> &'static str {
    let all: Vec<&Value> = ["initContainers", "containers"]
        .iter()
        .flat_map(|k| pod["spec"][*k].as_array().into_iter().flatten())
        .collect();
    let mut any = false;
    let mut guaranteed = true;
    for c in &all {
        let req = c["resources"]["requests"].as_object();
        let lim = c["resources"]["limits"].as_object();
        if req.is_some_and(|r| !r.is_empty()) || lim.is_some_and(|l| !l.is_empty()) {
            any = true;
        }
        for res in ["cpu", "memory"] {
            let l = lim.and_then(|l| l.get(res));
            let r = req.and_then(|r| r.get(res)).or(l);
            if l.is_none() || r != l {
                guaranteed = false;
            }
        }
    }
    match (any, guaranteed) {
        (false, _) => "BestEffort",
        (true, true) => "Guaranteed",
        (true, false) => "Burstable",
    }
}

impl Controller for Kubelet {
    fn name(&self) -> &'static str {
        "kubelet"
    }

    fn user_agent(&self) -> &'static str {
        crate::KUBELET_UA
    }

    fn reconcile(&mut self, view: View<'_>, now: MonoTime) -> Vec<Action> {
        let nodes = res("", "nodes");
        let pods = res("", "pods");
        let mut actions = Vec::new();
        let node = view.get(nodes, "", &self.node);
        match node {
            None => actions.push(Action::create(nodes, "", &self.node_object())),
            Some(n) => {
                let want = addresses(node_ip(n), &self.node);
                if n["status"]["addresses"] != want {
                    let mut n = n.clone();
                    n["status"]["addresses"] = want;
                    actions.push(Action::update(nodes, &n, Some("status")));
                }
            }
        }
        let node_cidr = node.and_then(crate::nodeipam::node_pod_cidr);
        let all = view.list(pods, None);
        let mine: Vec<&Value> = all
            .iter()
            .copied()
            .filter(|p| p["spec"]["nodeName"] == self.node.as_str())
            .collect();
        let live: BTreeSet<&str> = mine.iter().filter_map(|p| object::uid(p)).collect();
        let Self {
            env,
            node: node_name,
            executor,
            pods: states,
            handlers,
        } = self;
        let mut fault_events = inject_faults(
            view.faults(),
            node_name,
            &mine,
            executor.as_mut(),
            states,
            handlers,
        );
        let rt = executor.observe(now);
        // Failed probes, as (pod UID, container, `Unhealthy` message).
        let mut unhealthy = Vec::new();

        for (id, outcome) in rt.handlers {
            let Some(h) = handlers.remove(&id) else {
                continue;
            };
            let Some(st) = states.get_mut(&h.pod) else {
                continue;
            };
            let ok = outcome == HandlerOutcome::Success;
            if h.kind == HandlerKind::PreStop {
                if let Some(t) = st.terminating.as_mut() {
                    t.pre_stop.insert(h.container, Hook::Done(ok));
                }
                continue;
            }
            let Some(ctr) = st
                .ctrs
                .get_mut(&h.container)
                .filter(|c| c.attempt == h.attempt)
            else {
                continue;
            };
            if h.kind == HandlerKind::PostStart {
                ctr.post_start = Hook::Done(ok);
                continue;
            }
            if let HandlerOutcome::Failure(out) = &outcome {
                let kind = match h.kind {
                    HandlerKind::Startup => "Startup",
                    HandlerKind::Liveness => "Liveness",
                    _ => "Readiness",
                };
                let msg = format!("{kind} probe failed: {out}");
                unhealthy.push((h.pod.clone(), h.container.clone(), msg));
            }
            let i = PROBES.iter().position(|(_, k)| *k == h.kind).unwrap_or(0);
            let pr = &mut ctr.probes[i];
            pr.inflight = false;
            if ok {
                pr.successes += 1;
                pr.failures = 0;
            } else {
                pr.failures += 1;
                pr.successes = 0;
            }
        }

        // Pods gone from the store (deleted with no grace, or moved away).
        for uid in rt.pods.keys() {
            if !live.contains(uid.as_str()) {
                executor.remove_sandbox(uid);
            }
        }
        states.retain(|u, _| live.contains(u.as_str()));
        handlers.retain(|_, h| live.contains(h.pod.as_str()));

        let mut used = pod_ips(all.iter().copied());
        used.extend(
            states
                .values()
                .filter_map(|s| s.ip.as_deref()?.parse::<Ipv4Addr>().ok()),
        );
        let mut r = Round {
            env,
            node: node_name,
            pod: &Value::Null,
            events: Vec::new(),
            exec: executor.as_mut(),
            handlers,
            now,
            wake: None,
            pod_cidr: node_cidr,
            resolved: BTreeMap::new(),
            pull_secrets: Vec::new(),
        };
        for (uid, c, msg) in unhealthy {
            if let Some(p) = mine.iter().find(|p| object::uid(p) == Some(uid.as_str())) {
                r.pod = p;
                r.event(&c, WARNING, "Unhealthy", msg);
            }
        }
        let alloc = allocatable();
        for p in mine {
            let uid = object::uid(p).unwrap_or("");
            r.pod = p;
            let state = states
                .entry(uid.to_owned())
                .or_insert_with(|| PodState::from_status(p));
            let prt = rt.pods.get(uid);
            let sandbox_pod = if prt.is_none() && !object::is_deleting(p) && !is_terminal(p) {
                crate::volume::resolve_claims(view, p)
            } else {
                None
            };
            let cx = PodContext {
                view,
                pod: p,
                pod_ip: None,
                host_ip: node_cidr.map(|c| c.first_host().to_string()),
                allocatable: &alloc,
            };
            actions.extend(Self::sync_pod(
                &mut r,
                state,
                cx,
                prt,
                &mut used,
                sandbox_pod.as_ref(),
            ));
        }
        if let Some(t) = r.exec.next_change() {
            r.wake_at(t);
        }
        if let Some(t) = view.faults().and_then(|f| f.next_due(node_name)) {
            r.wake_at(t);
        }
        actions.append(&mut fault_events);
        actions.extend(r.events.drain(..).map(Action::Event));
        actions.extend(r.wake.map(Action::RequeueAt));
        actions
    }
}

#[cfg(test)]
mod tests;
