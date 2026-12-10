//! `SimExecutor` (PLAN.md §4.1, ADR 0015): a deterministic model of a
//! container runtime on `Env`. Nothing runs; containers only have times.
//!
//! - A sandbox is ready after a seeded 100-1000 ms.
//! - A started container is `ContainerCreating` for 1 ms, then running.
//! - Containers that exit do so after a seeded run time: regular init
//!   containers after 100-1000 ms with code 0; the app containers of a
//!   pod whose `restartPolicy` is not `Always` after 1-5 s with the code in
//!   [`SIM_EXIT_CODE`] (0 by default). Other containers (`Always` pods'
//!   app containers, sidecars) run until stopped.
//! - [`SIM_EXIT_PREFIX`]`<container>` (`kubemu.dev/sim-exit.web: "1"`)
//!   makes that container exit with that code after its run time (1-5 s;
//!   100-1000 ms for an init container) on every attempt, whatever the
//!   restart policy: a crash loop.
//! - A stop ends the container after 1 ms with exit code 143 (SIGTERM),
//!   or, with [`SIM_IGNORE_SIGTERM`] `"true"`, at the end of its grace
//!   period with 137 (SIGKILL).
//! - An injected kill (ADR 0034) ends the container after 1 ms with 137;
//!   an injected pause has no effect (nothing runs to freeze).
//! - Handlers (probes, hooks) finish after 1 ms and succeed, unless
//!   [`SIM_FAIL_HANDLERS`] lists them as `<container>:<kind>`
//!   (`"web:readiness,web:postStart"`; kinds as in
//!   [`HandlerKind::as_str`]).
//!
//! - Images on [`SIM_PRIVATE_REGISTRY`] need a pull secret: a start
//!   whose pull secrets have no entry for that host waits with
//!   `ErrImagePull` after 1 ms (starting the attempt again retries). Other
//!   images always pull.
//! - Resolved volume files and containers (ADR 0020) are kept in a
//!   [`SimRecord`], which DST reads to check that updates reach files.
//!
//! Every effect takes at least 1 ms, so a command is always followed by a
//! [`WorkloadExecutor::next_change`] in the future.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use kubemu_env::{Env, MonoTime};
use serde_json::Value;

use super::executor::{
    ContainerRuntime, ContainerState, HandlerId, HandlerKind, HandlerOutcome, PodRuntime,
    RuntimeState, SandboxState, VolumeFiles, Volumes, WorkloadExecutor,
};

/// The exit code of a run-to-completion pod's app containers (an
/// integer; `0` when absent or not one).
pub const SIM_EXIT_CODE: &str = "kubemu.dev/sim-exit-code";
/// Prefix of the per-container exit annotation.
pub const SIM_EXIT_PREFIX: &str = "kubemu.dev/sim-exit.";
/// Containers that ignore SIGTERM and are killed at the end of their grace.
pub const SIM_IGNORE_SIGTERM: &str = "kubemu.dev/sim-ignore-sigterm";
/// Handlers that fail, as `<container>:<kind>`, comma-separated.
pub const SIM_FAIL_HANDLERS: &str = "kubemu.dev/sim-fail-handlers";
/// The registry whose images pull only with a pull secret for it.
pub const SIM_PRIVATE_REGISTRY: &str = "private.kubemu.test";

/// Whether a Docker config (`.dockerconfigjson`, or `.dockercfg` without
/// the `auths` wrapper) has an entry for `host`, its keys read as URLs or
/// hosts as the real executor does.
pub fn docker_config_has(config: &[u8], host: &str) -> bool {
    let Ok(v) = serde_json::from_slice::<Value>(config) else {
        return false;
    };
    let auths = v.get("auths").unwrap_or(&v);
    auths.as_object().into_iter().flatten().any(|(k, _)| {
        let k = k
            .strip_prefix("https://")
            .or_else(|| k.strip_prefix("http://"))
            .unwrap_or(k);
        k.split('/').next() == Some(host)
    })
}

const TICK: Duration = Duration::from_millis(1);

fn after(t: MonoTime, d: Duration) -> MonoTime {
    MonoTime(t.0 + d.as_nanos() as u64)
}

#[derive(Debug)]
struct SimContainer {
    id: String,
    attempt: u32,
    running_at: MonoTime,
    /// When it exits, with code and reason.
    exit: Option<(MonoTime, i64)>,
    /// Its image pull fails (at `running_at`) with this message.
    pull_error: Option<String>,
}

impl SimContainer {
    fn state(&self, now: MonoTime) -> ContainerState {
        match self.exit {
            Some((at, code)) if now >= at => ContainerState::Exited {
                started_at: (at >= self.running_at && self.pull_error.is_none())
                    .then_some(self.running_at),
                finished_at: at,
                exit_code: code,
                reason: if code == 0 { "Completed" } else { "Error" }.to_owned(),
                message: String::new(),
            },
            _ if now < self.running_at => ContainerState::Waiting {
                reason: "ContainerCreating".into(),
                message: String::new(),
            },
            _ if self.pull_error.is_some() => ContainerState::Waiting {
                reason: "ErrImagePull".into(),
                message: self.pull_error.clone().unwrap_or_default(),
            },
            _ => ContainerState::Running {
                started_at: self.running_at,
            },
        }
    }
}

#[derive(Debug)]
struct SimPod {
    annotations: serde_json::Map<String, Value>,
    run_to_completion: bool,
    /// Names of init containers that are not sidecars.
    init: Vec<String>,
    ready_at: MonoTime,
    containers: BTreeMap<String, SimContainer>,
}

impl SimPod {
    fn annotation(&self, key: &str) -> Option<&str> {
        self.annotations.get(key).and_then(Value::as_str)
    }

    fn fails(&self, container: &str, kind: HandlerKind) -> bool {
        self.annotation(SIM_FAIL_HANDLERS).is_some_and(|s| {
            s.split(',')
                .any(|h| h.trim() == format!("{container}:{}", kind.as_str()))
        })
    }
}

/// What a [`SimExecutor`] was handed, by pod UID: the files of each live
/// sandbox's resolved volumes, and the spec each container was last
/// started with.
#[derive(Clone, Debug, Default)]
pub struct Recorded {
    pub volumes: BTreeMap<String, Volumes>,
    pub containers: BTreeMap<String, BTreeMap<String, Value>>,
}

/// A shared view of a [`SimExecutor`]'s [`Recorded`].
#[derive(Clone, Debug, Default)]
pub struct SimRecord(Arc<Mutex<Recorded>>);

impl SimRecord {
    pub fn lock(&self) -> MutexGuard<'_, Recorded> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }
}

#[derive(Debug)]
pub struct SimExecutor {
    env: Env,
    record: SimRecord,
    pods: BTreeMap<String, SimPod>,
    next_handler: HandlerId,
    handlers: Vec<(HandlerId, MonoTime, HandlerOutcome)>,
}

impl SimExecutor {
    pub fn new(env: Env) -> Self {
        Self {
            env,
            record: SimRecord::default(),
            pods: BTreeMap::new(),
            next_handler: 0,
            handlers: Vec::new(),
        }
    }

    /// A handle on what this executor was handed.
    pub fn record(&self) -> SimRecord {
        self.record.clone()
    }

    fn now(&self) -> MonoTime {
        self.env.clock.now()
    }

    /// A seeded duration in `lo..hi` milliseconds.
    fn draw_ms(&self, lo: u64, hi: u64) -> Duration {
        Duration::from_millis(lo + self.env.rng.below(hi - lo))
    }
}

impl WorkloadExecutor for SimExecutor {
    fn create_sandbox(&mut self, pod: &Value, _ip: &str, volumes: &Volumes) {
        let Some(uid) = pod["metadata"]["uid"].as_str() else {
            return;
        };
        if self.pods.contains_key(uid) {
            return;
        }
        self.record
            .lock()
            .volumes
            .insert(uid.to_owned(), volumes.clone());
        let init = pod["spec"]["initContainers"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|c| c["restartPolicy"] != "Always")
            .filter_map(|c| c["name"].as_str().map(str::to_owned))
            .collect();
        let ready_at = after(self.now(), self.draw_ms(100, 1000));
        let p = SimPod {
            annotations: pod["metadata"]["annotations"]
                .as_object()
                .cloned()
                .unwrap_or_default(),
            run_to_completion: !matches!(
                pod["spec"]["restartPolicy"].as_str(),
                None | Some("Always")
            ),
            init,
            ready_at,
            containers: BTreeMap::new(),
        };
        self.pods.insert(uid.to_owned(), p);
    }

    fn start_container(
        &mut self,
        pod_uid: &str,
        container: &Value,
        attempt: u32,
        pull_secrets: &[Vec<u8>],
    ) {
        let now = self.now();
        let name = container["name"].as_str().unwrap_or("").to_owned();
        let Some(p) = self.pods.get(pod_uid) else {
            return;
        };
        let retry = |c: &SimContainer| {
            c.attempt == attempt
                && c.exit.is_none()
                && c.pull_error.is_some()
                && now >= c.running_at
        };
        if now < p.ready_at
            || p.containers
                .get(&name)
                .is_some_and(|c| c.attempt >= attempt && !retry(c))
        {
            return;
        }
        let image = container["image"].as_str().unwrap_or("");
        let private = image
            .strip_prefix(SIM_PRIVATE_REGISTRY)
            .is_some_and(|rest| rest.starts_with('/'));
        if private
            && !pull_secrets
                .iter()
                .any(|c| docker_config_has(c, SIM_PRIVATE_REGISTRY))
        {
            let c = SimContainer {
                id: format!("{}-{name}-{attempt}", &pod_uid[..pod_uid.len().min(8)]),
                attempt,
                running_at: after(now, TICK),
                exit: None,
                pull_error: Some(format!(
                    "failed to pull image {image:?}: {SIM_PRIVATE_REGISTRY}: unauthorized"
                )),
            };
            if let Some(p) = self.pods.get_mut(pod_uid) {
                p.containers.insert(name, c);
            }
            return;
        }
        let is_init = p.init.contains(&name);
        let code = p
            .annotation(&format!("{SIM_EXIT_PREFIX}{name}"))
            .and_then(|s| s.trim().parse::<i64>().ok());
        let sidecar = container["restartPolicy"] == "Always";
        let code = match code {
            Some(c) => Some(c),
            None if is_init => Some(0),
            None if p.run_to_completion && !sidecar => Some(
                p.annotation(SIM_EXIT_CODE)
                    .and_then(|s| s.trim().parse().ok())
                    .unwrap_or(0),
            ),
            None => None,
        };
        let running_at = after(now, TICK);
        let exit = code.map(|code| {
            let run = if is_init {
                self.draw_ms(100, 1000)
            } else {
                self.draw_ms(1000, 5000)
            };
            (after(running_at, run), code)
        });
        let id = format!("{}-{name}-{attempt}", &pod_uid[..pod_uid.len().min(8)]);
        let c = SimContainer {
            id,
            attempt,
            running_at,
            exit,
            pull_error: None,
        };
        if let Some(p) = self.pods.get_mut(pod_uid) {
            p.containers.insert(name.clone(), c);
        }
        let mut r = self.record.lock();
        let cs = r.containers.entry(pod_uid.to_owned()).or_default();
        cs.insert(name, container.clone());
    }

    fn update_volume(&mut self, pod_uid: &str, volume: &str, files: &VolumeFiles) {
        if !self.pods.contains_key(pod_uid) {
            return;
        }
        let mut r = self.record.lock();
        if let Some(vs) = r.volumes.get_mut(pod_uid) {
            vs.insert(volume.to_owned(), files.clone());
        }
    }

    fn stop_container(&mut self, pod_uid: &str, name: &str, grace: Duration) {
        let now = self.now();
        let Some(p) = self.pods.get_mut(pod_uid) else {
            return;
        };
        let ignore = p.annotation(SIM_IGNORE_SIGTERM) == Some("true");
        let Some(c) = p.containers.get_mut(name) else {
            return;
        };
        if matches!(c.exit, Some((at, _)) if at <= now) {
            return;
        }
        let stop = if ignore {
            (after(now, grace.max(TICK)), 137)
        } else {
            (after(now, TICK), 143)
        };
        if c.exit.is_none_or(|(at, _)| stop.0 < at) {
            c.exit = Some(stop);
        }
    }

    fn kill_container(&mut self, pod_uid: &str, name: &str) {
        let now = self.now();
        let Some(c) = self
            .pods
            .get_mut(pod_uid)
            .and_then(|p| p.containers.get_mut(name))
        else {
            return;
        };
        let kill = (after(now, TICK), 137);
        if c.exit.is_none_or(|(at, _)| kill.0 < at) {
            c.exit = Some(kill);
        }
    }

    fn run_handler(
        &mut self,
        pod_uid: &str,
        container: &str,
        kind: HandlerKind,
        _handler: &Value,
        _timeout: Duration,
    ) -> HandlerId {
        self.next_handler += 1;
        let id = self.next_handler;
        let outcome = match self.pods.get(pod_uid) {
            Some(p) if !p.fails(container, kind) => HandlerOutcome::Success,
            Some(_) => HandlerOutcome::Failure(format!("sim: {} handler failed", kind.as_str())),
            None => HandlerOutcome::Failure("sim: no sandbox".into()),
        };
        self.handlers.push((id, after(self.now(), TICK), outcome));
        id
    }

    fn remove_sandbox(&mut self, pod_uid: &str) {
        self.pods.remove(pod_uid);
        let mut r = self.record.lock();
        r.volumes.remove(pod_uid);
        r.containers.remove(pod_uid);
    }

    fn observe(&mut self, now: MonoTime) -> RuntimeState {
        let pods = self
            .pods
            .iter()
            .map(|(uid, p)| {
                let sandbox = if now >= p.ready_at {
                    SandboxState::Ready
                } else {
                    SandboxState::Creating
                };
                let containers = p
                    .containers
                    .iter()
                    .map(|(n, c)| {
                        let rt = ContainerRuntime {
                            id: c.id.clone(),
                            attempt: c.attempt,
                            state: c.state(now),
                            image_id: String::new(),
                            pull: None,
                        };
                        (n.clone(), rt)
                    })
                    .collect();
                (
                    uid.clone(),
                    PodRuntime {
                        sandbox,
                        containers,
                    },
                )
            })
            .collect();
        let (done, pending) = std::mem::take(&mut self.handlers)
            .into_iter()
            .partition::<Vec<_>, _>(|(_, at, _)| *at <= now);
        self.handlers = pending;
        RuntimeState {
            pods,
            handlers: done.into_iter().map(|(id, _, o)| (id, o)).collect(),
        }
    }

    fn next_change(&self) -> Option<MonoTime> {
        let now = self.now();
        let mut times = Vec::new();
        for p in self.pods.values() {
            times.push(p.ready_at);
            for c in p.containers.values() {
                times.push(c.running_at);
                times.extend(c.exit.map(|(at, _)| at));
            }
        }
        times.extend(self.handlers.iter().map(|(_, at, _)| *at));
        times.into_iter().filter(|t| *t > now).min()
    }
}
