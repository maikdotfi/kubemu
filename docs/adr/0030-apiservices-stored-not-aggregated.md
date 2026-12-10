# 0030: APIService objects stored, not aggregated

- Status: Accepted (signed off by the project owner, 2026-12-04)
- Date: 2026-12-04

## Context

PLAN.md §12.3 step 4's corpus case runs cert-manager v1.19.1's chart under `kubemu up --executor real`. With admission webhooks in (ADR 0028) and seccomp settled (ADR 0029), cainjector exits at startup: `error making injectable indexable by inject-ca-from-secret annotation: no matches for kind "APIService" in version "apiregistration.k8s.io/v1"`. It registers a reconciler for `apiregistration.k8s.io/v1` APIServices next to the webhook configurations and CRDs, and controller-runtime needs the kind in discovery to index it, even when no APIService exists. Without cainjector the webhook configurations' `caBundle` stays empty, so every webhook call fails verification (`UnknownIssuer`) and `helm install` times out in startupapicheck. CloudNativePG 1.27.1 does not use APIServices.

Upstream: kube-apiserver serves APIServices through kube-aggregator. It creates a `Local` APIService for every built-in group version (the autoregister controller), proxies groups whose APIService names a Service, and sets `Available` from an availability controller.

Constraints: loud deviations (§1.6); every new resource needs a corpus case (§13), which this one has.

## Options

1. **Served as stored objects, not aggregated.** `apiregistration.k8s.io/v1` `APIService` (cluster-scoped, `/status`) with upstream's defaults and validation (checked by the oracle's validate op), served in discovery and OpenAPI like the RBAC kinds (stored, not acted on, ADR 0027). Requests are never proxied to an APIService's Service. A small controller sets its `Available` condition: `True` for one without a Service (`Local`), `False` with reason `ServiceNotFound`/`MissingEndpoints` as upstream when the Service is missing, and otherwise `False` with a message saying kubemu does not proxy aggregated APIs, logged at startup and in the compatibility report. No `Local` APIServices are created for built-in groups (`kubectl get apiservices` lists none, where kind lists one per served group version).
2. **1 plus autoregistered `Local` APIServices** for every served group version, as kube-apiserver does. More faithful listings; a few dozen extra objects per cluster, and they must follow CRDs coming and going.
3. **Configure the corpus around it** (cainjector's `--enable-apiservices-injectable=false` through the chart's `extraArgs`). Passes the test, but every user's cert-manager install would still fail with the chart's defaults.

## Decision

**Option 1**: the smallest thing that serves the kind cainjector needs; option 2 can follow if a corpus case lists APIServices.

- Kind, defaults and validation in `kubemu-api-types`/`kubemu-validation` (oracle `validate` and `default` ops), strategy (status reset on update, spec reset on `/status`) checked by the `strategy` op.
- The availability controller in `kubemu-controllers` (DST: the settled check that every APIService has a condition matching its Service).
- Not served: proxying to aggregated APIs, `Local` APIServices for built-in groups, discovery of groups an APIService names.


## Consequences

- cainjector runs with the chart's defaults, so cert-manager's webhooks get their CA.
- APIServices with a Service report `Available: False`; anything waiting on an aggregated API (metrics-server, custom aggregated apiservers) still does not work, now with an explicit condition rather than a missing kind.
