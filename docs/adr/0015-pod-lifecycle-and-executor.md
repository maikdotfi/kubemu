# 0015: Pod lifecycle in the core, `WorkloadExecutor` as a non-blocking effect trait

- Status: Accepted (signed off by the project owner, 2026-11-29)
- Amended by: [ADR 0020](0020-config-volumes-and-env.md) (resolved env and volume files in the trait, `update_volume`)
- Date: 2026-11-28

## Context

See PLAN.md §4.1 and §12.3 step 3. Today `SimKubelet` (`kubemu-controllers/src/kubelet.rs`) fakes a pod's whole life in one place: after a seeded delay a pod jumps to Running and Ready; run-to-completion pods exit after a seeded time; deletion is confirmed with an immediate forced delete. There are no init containers that actually run in order, no restart back-off, no probes, and no graceful termination.

M2 step 5 brings a real executor (youki, ADR 0004) and step 7 brings `logs`/`exec`. Before that, the lifecycle has to be split into the decisions (which container starts next, when to restart, whether a probe result flips Ready, when termination is done) and the effects (start a process, signal it, run a probe). The README says the decisions live in the core and run under DST, and that `SimExecutor` and the real executor are interchangeable behind a `WorkloadExecutor` trait. What that trait looks like, and where it lives, is not decided.

Constraints:
- ADR 0001: core crates are synchronous, never block, take effects only through injected narrow traits or returned actions, and must not depend on tokio. `kubemu-runtime` is a shell crate (tokio, youki), so a core crate can't depend on it.
- ADR 0003: IPAM is in the core; the executor creates the netns and veth for an IP the core picked.
- Real container operations take time (image pull, rootfs, process start, a probe's HTTP request). The core must not wait for them.
- Kubelet behaviour has no exported, pure Go entry point for most of it (`generateAPIPodStatus`, `getPhase` and the back-off are unexported in package `kubelet`), so a Go oracle op can only cover parts.

## Options

1. **Core state machine plus a non-blocking, CRI-like effect trait, called from `reconcile`.** The kubelet controller (core) owns per-pod state and decides everything. It holds a `Box<dyn WorkloadExecutor>` (injected like `Env`) and issues commands that return at once: create a pod sandbox with a given IP, start a container, stop a container with a grace period, run a handler (exec, HTTP GET, TCP, gRPC) with a timeout, remove the sandbox. Results come back by **relisting**: each round the kubelet reads the executor's current state (containers created / running since T / exited with code and reason at T; finished handler results) and the earliest time it expects a change, which becomes a requeue. This is how the real kubelet talks to CRI (commands plus PLEG relist).
2. **Executor commands as `Action`s through the `Manager`.** The kubelet returns `Action::Runtime(cmd)`; the driver (DST harness, `kubemu up`) carries them out and feeds results back into the next `View`. Purer "actions only", but `Manager`, `View`, the DST harness and the CLI all grow a runtime channel, for the same determinism option 1 gets from a deterministic `SimExecutor`.
3. **The executor owns the lifecycle.** Each executor implements init ordering, restarts, back-off and probes itself; the core only writes the status it reports. The logic would live in the shell, outside DST, and be written twice (sim and youki).
4. **A real CRI boundary (gRPC to containerd or CRI-O).** Brings a second daemon and its own state; contradicts §1.1 (one binary) and ADR 0004/0005's own runtime and image store.

## Decision

**Option 1.**

- **Where things live.** The trait, its types and `SimExecutor` live in the core, in `kubemu-controllers` (module `kubelet::executor`). `kubemu-runtime` (shell) depends on it and implements the trait with youki in step 5. The README's crate table is updated to match.
- **Trait shape** (names indicative, settled in code review):
  - commands, all returning immediately: `create_sandbox(pod_uid, ip, spec)`, `start_container(pod_uid, container_spec)`, `stop_container(pod_uid, name, grace)`, `run_handler(pod_uid, container, handler, timeout) -> HandlerId`, `remove_sandbox(pod_uid)`;
  - observation: `observe() -> RuntimeState` (per pod: sandbox ready or failed; per container: created, running since, exited with code, reason and time, plus a restart-independent container ID; finished handler results), and `next_change() -> Option<MonoTime>`, turned into a requeue.
  - Failures (image pull, sandbox, start) are reported through `observe`, as `waiting` reasons (`ErrImagePull`, `CreateContainerError`, ...), never as panics or blocking errors.
  - The real executor must wake the kubelet when something changes; in step 5 the shell's controller loop also waits on the executor's notifier. Until then, `next_change` is enough for `SimExecutor`.
- **The kubelet (core) decides, following upstream `pkg/kubelet` at v1.37.3:**
  - sandbox, then init containers one at a time (restartable "sidecar" init containers keep running and gate the next one on their startup), then all app containers;
  - `restartPolicy` per pod (and per sidecar), CrashLoopBackOff with upstream's back-off at the pinned version and its reset after a long enough run;
  - startup, liveness and readiness probes: the core schedules them (`initialDelaySeconds`, `periodSeconds`, thresholds) and asks the executor to run each one with `timeoutSeconds`; a failed liveness or startup probe restarts the container;
  - `postStart` and `preStop` hooks through the same handler command (the `sleep` action is handled in the core);
  - graceful termination: on `deletionTimestamp`, run `preStop`, stop containers within the remaining grace period, then confirm with a forced delete only once every container has exited; `activeDeadlineSeconds`;
  - the pod status the kubelet reports: phase, conditions (`PodReadyToStartContainers`, `Initialized`, `ContainersReady`, `Ready`), container statuses with `state`/`lastState`/`restartCount`/`started`/`ready`, `startTime`, IPs, QoS class.
  - Pod IPs stay allocated in the core (ADR 0003) and are passed to `create_sandbox`.
- **`SimExecutor`** is a deterministic model of a container runtime on `Env`: seeded start latency, seeded run time for containers that exit, exit codes and probe outcomes from annotations (`kubemu.dev/sim-exit-code` stays; probe and start-failure annotations are added as tests need them), and containers that stop at once on a stop command unless an annotation says they ignore SIGTERM. Seeded runtime faults (crash, slow start, probe failure) are an L1 feature (M4) and plug in here.
- **Fidelity.** No end-to-end oracle exists for the kubelet. Pure pieces that are exported upstream (for example `pkg/kubelet/status`'s condition generators) get a Go oracle op; the rest is ported with upstream's table tests turned into fixtures (§10, "Go codebase as a test source"), and checked against kind later by the trace differential (§12.4). Where kubemu's reading of upstream is unverified, the code says so.
- **DST.** `testing/sim` gets pods with init containers, probes, crash loops and grace periods; invariants: a container never runs before its init containers finished, a pod is never Ready while a readiness probe is failing, a deleting pod is removed only after its containers exited or its grace period ran out, restart counts never decrease.

## Consequences

- Every lifecycle decision runs under DST and replays from a seed; the youki executor in step 5 only has to implement a handful of non-blocking commands and report state. Nothing in the lifecycle changes when it arrives (§12.3 step 3's goal).
- `reconcile` now has a side effect through an injected trait, as it already has through `Env::rng`. Because commands are idempotent per (pod, container, attempt) and state is relisted each round, a lost or repeated command is corrected by the next round, the same level-triggered model the controllers use.
- The kubelet gains per-pod state (attempt counters, back-off timers, probe counters). Like the current `ready_at` map, it is rebuilt or dropped when a pod disappears; a kubelet restart (or a fork, M4) starts probes and back-off afresh, as a real kubelet restart does.
- `SimKubelet`'s existing seeds change outcome: start and run times are drawn differently. DST invariants still hold; no saved regression seeds exist yet to break.
- `kubemu-runtime` depends on `kubemu-controllers` (shell on core), which the core-deps check allows.
- Follow-ups: step 5 implements the trait with youki and adds the executor wake-up to `kubemu up`'s loop; step 7 adds log and exec streams, which are executor features outside this trait's lifecycle commands.
