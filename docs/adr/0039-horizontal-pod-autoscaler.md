# 0039: HorizontalPodAutoscaler: served, kept within its bounds, no metrics (as kind)

- Status: Accepted (signed off by the project owner, 2026-12-07)
- Date: 2026-12-07

## Context

M5 (PLAN.md §12) is T3. RBAC (ADR 0036), NetworkPolicy (ADR 0037) and the minimal PVC scope (ADR 0018's M5 amendment) are done; PLAN.md §5 lists "HPA (no-op or fake metrics)" next. (0038, a dynamic provisioning proposal, was withdrawn; its number is not reused.)

Today `autoscaling` is not served at all: `/apis/autoscaling/v1/.../horizontalpodautoscalers` is a 404 and only the `autoscaling/v1` `Scale` view of the scale subresource exists. Many charts ship an HPA behind a value (`autoscaling.enabled`, `hpa.enabled`), and `helm create`'s template hard-codes `autoscaling/v2` while Bitnami's common chart picks it from `.Capabilities.APIVersions`. With it on, `helm install` fails with "no matches for kind HorizontalPodAutoscaler". kubemu is an emulator for BDD-style suites, not a real Kubernetes: the aim is that such charts install and that what a suite can observe of an HPA behaves as on kind, without metrics machinery.

The reference point is kind, which ships no metrics-server. On kind an HPA is accepted, defaulted and validated; the controller (`pkg/controller/podautoscaler/horizontal.go`, `reconcileAutoscaler`) reads the target's scale subresource every 15 s and:
- sets `AbleToScale` (`SucceededGetScale`, or `FailedGetScale` with a warning event when the target or its scale is missing);
- when the target has 0 replicas and `minReplicas` is not 0, does nothing and sets `ScalingActive: False` (`ScalingDisabled`);
- when the target has more than `maxReplicas` or fewer than `minReplicas`, writes the bound through the scale subresource without looking at metrics, with a `SuccessfulRescale` event (`New size: 3; reason: Current number of replicas below Spec.MinReplicas`) and `status.lastScaleTime`;
- otherwise asks the resource metrics API, which does not exist, so it sets `ScalingActive: False` (`FailedGetResourceMetric`), emits `FailedGetResourceMetric` and `FailedComputeMetricsReplicas` warnings, records `currentReplicas` and leaves `desiredReplicas` as it was. `kubectl get hpa` shows `cpu: <unknown>/80%`.

So on kind an HPA never scales on load, but it does move a target into `[minReplicas, maxReplicas]`, and that is what suites see: a chart with `replicaCount: 1` and an HPA with `minReplicas: 2` runs two pods.

What exists in kubemu: built-in kinds are served from the vendored 1.37 OpenAPI (ADR 0012, `served.rs`), each in one version (no built-in kind is served in two versions, so there is no built-in conversion); defaulting and validation are ported per kind and fuzzed against `k8s.io/kubernetes` v1.37.3 (ADR 0013, `testing/oracle-fuzz`); the scale subresource serves Deployments, ReplicaSets, StatefulSets and custom resources with a `scale` subresource; controllers are `reconcile(view, now) -> Vec<Action>` and write through the API (ADR 0001); events go through the recorder (ADR 0023). APIServices are stored, not aggregated (ADR 0030), so `metrics.k8s.io` cannot be served by a metrics-server workload either.

## Options

**A. What is served**

1. **`autoscaling/v2` only.** The version charts select on 1.23+, the storage version upstream, and the only one with `behavior` and multiple metrics. One version, so no conversion.
2. **`autoscaling/v1` and `v2`.** Upstream serves both. Needs v1↔v2 conversion (v1's `targetCPUUtilizationPercentage` round-trips through an annotation upstream) and a second set of defaults and validation, for charts old enough to hard-code v1.

**B. What the controller does**

1. **kind without metrics-server: a port of `reconcileAutoscaler`'s paths that do not need metrics.** Clamping to the bounds, the zero-replica rule, conditions, events and status as above; a target within its bounds is left alone with `FailedGetResourceMetric`. Deterministic, small, and exactly what kind shows.
2. **Store only, no controller** (like APIServices). Charts install, but `minReplicas` and `maxReplicas` have no effect, `status` stays empty and `kubectl get hpa` shows nothing useful; a suite that relies on the HPA raising a chart's single replica sees one pod where kind runs several.
3. **B1 plus test-set metrics.** A control-API object (like fault schedules, ADR 0034) or `kubemu metrics set` that gives pods' CPU and memory utilization, and a port of the replica calculator (tolerance, readiness, stabilization windows, `behavior` policies), so a suite can say "given CPU at 90%, web scales to 4". More than kind can do, and the bulk of the work: the calculator, `behavior` and the recommendation history are most of `horizontal.go`. Can be added on top of B1 later without changing it.
4. **Real metrics** from the real executor's cgroups through a served `metrics.k8s.io`. Nondeterministic, needs aggregation (ADR 0030 says no) or a special case, and only works with real pods.

## Decision

A1 and B1.

- **Served:** `autoscaling/v2` `horizontalpodautoscalers` (short name `hpa`, category `all`) with its `status` subresource, from the vendored spec. Upstream's v2 defaulting (no metrics means CPU utilization 80%; `behavior` policies filled in when `behavior` is set) and `ValidateHorizontalPodAutoscaler(Update)` and the status update validation are ported, and checked against v1.37.3 by an oracle fuzz op like the other kinds. kubectl's table columns (`REFERENCE`, `TARGETS`, `MINPODS`, `MAXPODS`, `REPLICAS`, `AGE`) are ported. `autoscaling/v1` HorizontalPodAutoscaler is not served and is listed in the known gaps; the `autoscaling/v1` `Scale` view stays as it is.
- **Controller:** `kubemu-controllers::hpa`, a port of `reconcileAutoscaler` for the cases above, reading the target through the same scale lookup the API's scale subresource uses (so Deployments, ReplicaSets, StatefulSets and scalable custom resources), writing the scale subresource and the HPA's status through the API, with upstream's reasons, messages and events. It wakes every 15 s per HPA (upstream's sync period) and on changes. A target within its bounds is never scaled. The `ScaledToZero` alpha feature gate and the `behavior` rate limits on the clamp path are not ported (upstream applies neither when clamping).
- **Checks:** unit tests of the controller (bounds both ways, zero replicas, missing target, custom resource target), the fuzz op for defaulting and validation, a DST invariant (once the controller has run, every HPA whose target exists and has replicas outside 0 sits within its bounds), and the BDD reference app scenario extended with an HPA whose `minReplicas` is above the Deployment's replicas.

## Consequences

- Charts with their HPA enabled install, and their HPA behaves as on kind: bounds are enforced, `kubectl describe hpa` explains why it does not scale on load. Suites written against kind see the same pods.
- A suite cannot test load-driven scaling. It can still scale the target itself (`kubectl scale`) and see the HPA pull it back into its bounds. Test-set metrics (B3) is the follow-up if that is wanted; it would need its own ADR or an amendment.
- Charts that hard-code `autoscaling/v1` still fail; the known-gaps issue says so.
- `kubectl top` and anything else reading `metrics.k8s.io` stay unsupported (ADR 0030).
- Follow-ups: Gateway API gets its own ADR, the last T3 item.
