//! The `WorkloadExecutor` boundary (ADR 0015): what the kubelet asks a
//! container runtime to do, and what it reads back.
//!
//! Commands return at once; their effects show up in later
//! [`WorkloadExecutor::observe`] calls, the way the real kubelet talks to
//! CRI (commands, then a relist). Commands are idempotent: starting an
//! attempt that already exists, stopping a container that is not running,
//! or removing a sandbox that is gone does nothing. Failures are reported
//! as states (a waiting reason, a failed sandbox), never as errors.
//!
//! Secret, ConfigMap, downward API and projected volumes, and env, are
//! resolved by the kubelet (ADR 0020): `create_sandbox` receives their
//! files, [`WorkloadExecutor::update_volume`] later content, and
//! `start_container` a container whose `env` is literal and expanded (no
//! `valueFrom`, no `envFrom`) and whose `command`/`args` are expanded. The
//! executor writes the files as upstream's atomic writer does and expands
//! nothing.
//!
//! Image pull secrets are resolved by the kubelet too: `start_container`
//! gets the Docker configs of the pod's `imagePullSecrets` that exist and
//! have the right type, in order; the executor picks the credentials for
//! the image's registry (all matches are tried in turn, none means an
//! anonymous pull). A pull that failed is retried by starting the same
//! attempt again (the kubelet's `ImagePullBackOff`).
//!
//! Implementations: [`super::sim::SimExecutor`] (DST and `kubemu up`'s
//! default) and `kubemu-runtime`'s real executor (ADR 0017).

use std::collections::BTreeMap;
use std::fmt;
use std::time::Duration;

use kubemu_env::MonoTime;
use serde_json::Value;

/// Names a [`WorkloadExecutor::run_handler`] call; its outcome is
/// reported once, by the next `observe` after it finishes.
pub type HandlerId = u64;

/// What a handler is run for. Executors run them all the same way; the
/// kind exists so a simulated runtime can pick outcomes per kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum HandlerKind {
    Startup,
    Liveness,
    Readiness,
    PostStart,
    PreStop,
}

impl HandlerKind {
    /// The kind's name as used in probe fields and sim annotations
    /// (`startup`, `liveness`, `readiness`, `postStart`, `preStop`).
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Startup => "startup",
            Self::Liveness => "liveness",
            Self::Readiness => "readiness",
            Self::PostStart => "postStart",
            Self::PreStop => "preStop",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SandboxState {
    Creating,
    Ready,
    Failed { message: String },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ContainerState {
    /// Being created, or failed to (`ErrImagePull`, `CreateContainerError`).
    Waiting {
        reason: String,
        message: String,
    },
    Running {
        started_at: MonoTime,
    },
    Exited {
        started_at: Option<MonoTime>,
        finished_at: MonoTime,
        exit_code: i64,
        reason: String,
        /// Why it could not start (`StartError`), as the runtime said;
        /// otherwise empty.
        message: String,
    },
}

/// The latest attempt of one container.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ContainerRuntime {
    /// Unique per attempt, without a runtime prefix.
    pub id: String,
    pub attempt: u32,
    pub state: ContainerState,
    /// The image it runs, as the kubelet's `imageID` reports it
    /// (`<registry>/<repository>@<digest>`); empty until the image is
    /// present, and always under the sim, which pulls nothing.
    pub image_id: String,
    /// The image pull of the latest start of this attempt (a retried pull
    /// is a new one); `None` when it found the image present, and always
    /// under the sim.
    pub pull: Option<Pull>,
}

/// An image download.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pull {
    pub started_at: MonoTime,
    /// When it finished, and the image's size in bytes; `None` while it
    /// runs or once it failed.
    pub done: Option<(MonoTime, u64)>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PodRuntime {
    pub sandbox: SandboxState,
    /// By container name.
    pub containers: BTreeMap<String, ContainerRuntime>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HandlerOutcome {
    Success,
    Failure(String),
}

/// One relist.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RuntimeState {
    /// Sandboxes by pod UID.
    pub pods: BTreeMap<String, PodRuntime>,
    /// Handlers that finished since the last `observe`.
    pub handlers: Vec<(HandlerId, HandlerOutcome)>,
}

/// One file of a resolved volume.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VolumeFile {
    pub data: Vec<u8>,
    /// Permission bits.
    pub mode: u32,
}

/// The content of a Secret, ConfigMap, downward API or projected volume.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct VolumeFiles {
    /// By relative path (no `..`, not absolute).
    pub files: BTreeMap<String, VolumeFile>,
    /// The pod's `fsGroup`: files and directories belong to this group
    /// (the modes already include its read bits).
    pub fs_group: Option<u32>,
}

/// A pod's resolved volumes, by volume name.
pub type Volumes = BTreeMap<String, VolumeFiles>;

/// A container runtime as the kubelet sees it.
pub trait WorkloadExecutor: Send + fmt::Debug {
    /// Creates the pod's sandbox (its namespaces, with IP `ip` on the
    /// cluster bridge, ADR 0003) and its volumes, `volumes` holding the
    /// files of those the kubelet resolved (ADR 0020).
    fn create_sandbox(&mut self, pod: &Value, ip: &str, volumes: &Volumes);
    /// Replaces the files of one of the sandbox's resolved volumes, in one
    /// atomic step for containers that mount it (not through `subPath`).
    fn update_volume(&mut self, pod_uid: &str, volume: &str, files: &VolumeFiles);
    /// Starts attempt `attempt` (from 1) of `container` (its spec, with
    /// env and arguments resolved) in the pod's sandbox, pulling its image
    /// with `pull_secrets` (Docker config JSON, `.dockerconfigjson` or
    /// `.dockercfg`). Starting an attempt again whose state is `Waiting`
    /// with `ErrImagePull` retries the pull.
    fn start_container(
        &mut self,
        pod_uid: &str,
        container: &Value,
        attempt: u32,
        pull_secrets: &[Vec<u8>],
    );
    /// Asks the container to stop (SIGTERM), killing it after `grace`.
    fn stop_container(&mut self, pod_uid: &str, name: &str, grace: Duration);
    /// Runs a probe or lifecycle handler (`exec`, `httpGet`, `tcpSocket`,
    /// `grpc`) against `container`, failing it after `timeout`.
    fn run_handler(
        &mut self,
        pod_uid: &str,
        container: &str,
        kind: HandlerKind,
        handler: &Value,
        timeout: Duration,
    ) -> HandlerId;
    /// Kills the container at once (SIGKILL): an injected fault (ADR 0034).
    /// The kubelet sees it exit and restarts it per policy.
    fn kill_container(&mut self, pod_uid: &str, name: &str) {
        self.stop_container(pod_uid, name, Duration::ZERO);
    }
    /// Freezes the pod's processes (every pod's, for `None`) for `length`:
    /// an injected pause (ADR 0034). Executors that cannot freeze ignore it.
    fn pause(&mut self, _pod_uid: Option<&str>, _length: Duration) {}
    /// Kills whatever still runs in the sandbox and removes it.
    fn remove_sandbox(&mut self, pod_uid: &str);
    /// The runtime's state at `now`.
    fn observe(&mut self, now: MonoTime) -> RuntimeState;
    /// The earliest time `observe` may report something new, if known.
    fn next_change(&self) -> Option<MonoTime>;
    /// The node's `containerRuntimeVersion`.
    fn version(&self) -> &'static str {
        "kubemu://sim"
    }
}
