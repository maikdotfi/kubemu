# 0023: Events: emitted as controller actions, correlated by one recorder per cluster in the `Manager`

- Status: Accepted (signed off by the project owner, 2026-12-01)
- Date: 2026-12-01

## Context

See PLAN.md §12.1 ("No Events, from any controller or the kubelet") and issue #23. `kubectl describe` ends with `Events: <none>`, so a bad image or a crash loop shows up only in status. `describe`, `kubectl events` and `helm --wait`/`rollout status` failures send users to Events first.

Constraints:

1. **Upstream's reasons and messages.** Minimum set: kubelet `Pulling`/`Pulled`/`Failed`/`BackOff`/`Created`/`Started`/`Killing`/`Unhealthy`; scheduler `Scheduled`/`FailedScheduling`; Deployment/ReplicaSet `ScalingReplicaSet`/`SuccessfulCreate`/`SuccessfulDelete`; Job `Completed`/`BackoffLimitExceeded`. Texts are copied from Kubernetes v1.37.3 (ADR 0007).
2. **Aggregation.** A back-off loop emits the same event every sync; without correlation it writes one object each time. Upstream has two correlators, both in client-go v0.37.3:
   - `tools/record` (kubelet and kube-controller-manager), the `EventCorrelator`: a spam filter (token bucket per source and object, burst 25, refill 1 per 300 s, which drops events), an aggregator (more than 10 events within 600 s that differ only in message become one event with message `(combined from similar events): <latest>`), and a logger that dedups identical events: `count++`, `lastTimestamp` updated by a strategic merge PATCH of the existing event. New events are named `<involvedObject.name>.<hex UnixNano>`. State is an in-memory LRU of 4096 entries per process.
   - `tools/events` (kube-scheduler): events.k8s.io/v1 events keyed by type, action, reason, reporting controller and instance, regarding and related object. A repeat starts `series` (`count: 2`) and PATCHes it once; later repeats only bump the cached series, which is written every 30 minutes and when the series ends (6 minutes without a repeat).
3. **Determinism (ADR 0001).** Controllers are `reconcile(view, now) -> Vec<Action>` and never write themselves. Times come from `Env`'s clock, no `HashMap`, order that leaks into behavior uses `BTreeMap`. Under the sim clock time often stands still for a whole round, so several events for one object can get the same nanosecond, and upstream's naming would collide.
4. Only core/v1 `Event` is served (no events.k8s.io/v1). `kubectl describe` and `kubectl events` read core/v1 with field selectors, which kubemu already supports.

## Options

Where events are produced and written:

- a. **A new `Action::Event` that controllers return; the `Manager` owns one `Recorder` per cluster that correlates and writes them** through `Api` like any other request. Controllers stay pure; the correlation state and the event clock live in one place, so names can be made unique per cluster. Recommended.
- b. **A recorder inside each controller** (as upstream: one broadcaster per component). Mirrors upstream's process boundaries, but every controller then carries a correlator, the kubelet and scheduler can still collide on names for the same pod at the same sim instant, and the `Action` model gains a second write path.
- c. **Stateless correlation from the store**: before writing, find an existing Event with the same key in the view and PUT `count + 1`. Survives forks and restarts, but upstream does not look at the store (a restarted component starts new series), and the spam filter and aggregator need time windows that the store does not hold.

How to aggregate:

- i. **Port both upstream correlators**: `record`'s spam filter, aggregator and dedup for kubelet and controllers, `events`' series for the scheduler (written as core/v1 objects shaped like upstream's events.k8s.io/v1 events read through core/v1: `eventTime`, `action`, `reportingComponent`, `reportingInstance`, `series`, no `count`/`firstTimestamp`). Counts and drops then match upstream's rules. Recommended.
- ii. **Dedup only** (`count`/`lastTimestamp`), one shape for every source. Simpler, and enough to keep loops from flooding the store, but counts diverge from upstream once the spam filter would drop events, messages are never combined, and scheduler events look unlike upstream's to anything that reads `series` or `eventTime`.

## Decision

**Options a and i.**

- **`kubemu_controllers::events`** holds the event type (involved object reference, type, reason, message, and the source: component and host for `record`, reporting controller and instance plus action for `events`), the upstream reason and message constructors used by more than one controller, and the `Recorder`.
- **Controllers** return `Action::Event(..)` at upstream's emission points, in the same round as the write that causes it (the kubelet's `BackOff` on each sync it refuses a restart, `Unhealthy` on each failed probe, `Failed` with the pull error). Sources: kubelet `kubelet`/node name; `deployment-controller`, `replicaset-controller`, `job-controller`; scheduler `default-scheduler`, instance `default-scheduler-kubemu` (upstream uses the hostname, which the core does not have). The scheduler emits `FailedScheduling` when the `PodScheduled` message changes rather than on every retry, and the kubelet reports a started image as `Pulled ... already present on machine`, since the `WorkloadExecutor` does not say whether it downloaded it (a failed pull gets upstream's full `Pulling`/`Failed`/`BackOff` sequence).
- **`Recorder`** (one per cluster, owned by the `Manager`) ports `EventCorrelator` and `tools/events`' cache with upstream's constants. It turns an event into a POST, a strategic merge PATCH, or nothing (filtered, or a series bump held for the refresh), and falls back from a PATCH that gets 404 to a create, as upstream does. It asks the `Manager` to wake it for the 30-minute series refresh and the 6-minute series end.
- **Determinism.** Timestamps (`firstTimestamp`, `lastTimestamp`, `eventTime`, `series.lastObservedTime`) come from `Env`'s wall clock; windows (spam bucket, aggregation interval, series refresh and end) from its monotonic clock. Caches are `BTreeMap`s keyed by upstream's key strings, and LRU eviction at 4096 entries uses a recency counter. The name suffix is the wall time in nanoseconds, bumped to one more than the last name the recorder issued when the clock has not moved, so names are unique per cluster and identical across runs of a seed. No RNG is used.
- **The `Manager`'s round accounting** does not count event writes as `succeeded`, so `settle` is not kept busy by a back-off loop's events.

## Consequences

- `kubectl describe pod` shows `Pulling`, `Failed ... ErrImagePull`, `BackOff` with a rising count, and probe failures; `describe deploy` and `describe job` show scaling and completion. A crash loop costs a handful of Event objects, not one per sync.
- The `Recorder`'s state is process memory, not store state: a fork (M4) or a restart starts with an empty cache, so the next occurrence starts a new event, as after a component restart upstream. Store snapshots keep the events already written.
- Event counts and drops follow upstream's rules, but when the kubelet syncs is kubemu's (PLAN.md §12.1), so `BackOff` counts are a reading, not a match. The trace differential against kind should compare them.
- Not in scope: events.k8s.io/v1 serving, upstream's 1 h event TTL (events stay until their namespace is deleted; the correlators bound how many there are), and events from other controllers (StatefulSet, DaemonSet, CronJob, volumes, endpoints). Each is listed in PLAN.md §12.1.
