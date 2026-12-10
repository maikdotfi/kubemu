# 0041: `shareProcessNamespace` stays unsupported, said with an Event

- Status: Accepted (signed off by the project owner, 2026-12-08)
- Date: 2026-12-08

## Context

Issue #53. The official NATS chart (2.15.3) sets `shareProcessNamespace: true` by default, because its config-reloader sidecar sends `SIGHUP` to the server process, whose PID it reads from a file in a shared `emptyDir`. ADR 0017 fails every container of such a pod with `CreateContainerConfigError`, so a default NATS install waits forever; with `reloader.enabled=false` it works (the workload bench installs it that way). The reloader only applies config changes without a restart.

The failure was also silent: the kubelet recorded no Event for a `CreateContainerConfigError` the executor reported, so `kubectl get events` showed nothing and the reason was visible only in the container's status.

Sharing a PID namespace is uncommon. Most reloaders call an HTTP reload endpoint (the Prometheus config reloader posts to `/-/reload`) and need only the pod's shared network. Separate PID namespaces per container have been Kubernetes' default nearly throughout; the field is an opt-in (GA in 1.17).

ADR 0017's sandbox is pinned namespaces with no pause process: network, IPC and UTS namespaces are kept alive by bind mounts. A PID namespace cannot be kept alive that way. It needs a PID 1, and when that process exits the kernel kills every other process in it. Upstream's pause container is that PID 1.

## Options

1. **A minimal init per pod that asks.** `create_sandbox` forks a tiny init into a new PID namespace for pods with the field (PID 1, reaps orphans as pause does), bind-mounts it as `ns/pid`, and containers join it by path. Faithful, but a second sandbox shape to create, clean up on shutdown and sweep at startup, and a pod whose init is killed cannot restart its containers, since kubemu does not recreate sandboxes.
2. **The first container's init as PID 1** of the shared namespace. No extra process, but when that container exits, the kernel kills the pod's other containers, which upstream never does.
3. **Ignore the field with a warning**, as `RuntimeDefault` seccomp (ADR 0029). Silently different PID numbering breaks the pattern the field exists for: the reloader would signal whatever has that PID in its own namespace.
4. **Keep refusing it, and say so with an Event.**

## Decision

**Option 4.** Another sandbox shape is not worth it for one chart's default, which a values override avoids. Reconsider if more workloads need the field.

- The real executor keeps failing such containers with `CreateContainerConfigError: shareProcessNamespace is not supported by kubemu yet`, and `kubemu up --executor real` keeps listing it in its startup notice.
- The kubelet records upstream's `Warning` Event `Failed` (`Error: <message>`) once per attempt for every `CreateContainerConfigError` the executor reports, as it already did for the ones the core finds. Every gap the executor refuses is then visible in `kubectl get events` and `describe`, so users can find the workaround (PLAN.md §1.6).

## Consequences

- A default NATS install still fails on kubemu; the Event names the reason, and `reloader.enabled=false` works around it.
- ADR 0017's sandbox stays one shape with no extra process.
- Other unsupported features the executor refuses (`subPathExpr`, `Localhost` seccomp, unsupported volume types) get the same Event.
