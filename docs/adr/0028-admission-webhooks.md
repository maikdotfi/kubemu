# 0028: Admission webhooks: matching and a resumable pipeline in the core, HTTPS calls in the shell (amends 0011)

- Status: Accepted (signed off by the project owner, 2026-12-04); amends 0011
- Date: 2026-12-04

## Context

PLAN.md §12.3 step 4. Both M3 operators register a validating and a mutating webhook whose CA they inject themselves. cert-manager v1.19.1's chart renders one `MutatingWebhookConfiguration` (CREATE `certificaterequests`, `/mutate`) and one `ValidatingWebhookConfiguration` (CREATE and UPDATE on `cert-manager.io` and `acme.cert-manager.io` `*/*`, a `namespaceSelector`, `/validate`), both `failurePolicy: Fail`, `sideEffects: None`, `timeoutSeconds: 30`, `matchPolicy: Equivalent`, reached through the Service `cert-manager/<release>-cert-manager-webhook`, with an empty `caBundle` that cainjector fills from the `cert-manager-webhook-ca` Secret. The chart's startupapicheck Job creates a Certificate with `dryRun=All` until the webhook answers. CloudNativePG 1.27.1 (step 5) has the same shape.

Today (ADR 0011, 0027):
- `admissionregistration.k8s.io` is not served; admission is built-in only (namespace lifecycle, storage class, ingress class, ServiceAccount), inline in `kubemu-api`'s write path.
- `Api::handle` runs a request to completion under the shell's single `Mutex`. ADR 0011 forbids holding it across an `.await`, and a webhook call can take up to 30 s.
- Nothing in kubemu makes outbound HTTPS calls except registry pulls (`kubemu-env-real`'s blocking `ureq` client).
- Under `--executor real`, Service cluster IPs are addresses on the cluster bridge with the userspace proxy listening on them (ADR 0003), so the host reaches `<clusterIP>:<port>`. Under the sim executor no pod serves anything.
- matchConditions are CEL. Step 2 chose a vendored, patched cel-core (ADR 0026) with Kubernetes' libraries bound for CRD schemas.

Constraints: decisions worth testing stay in the core and under DST (ADR 0001); the core stays runtime-free; same seed, same trace.

## Options

**A. How the pipeline waits for webhooks**

1. **Continuations.** The core runs a write up to the first point that needs webhook answers and returns them as data: the calls to make (URL or resolved Service address, TLS server name, `caBundle`, timeout, the `AdmissionReview` body) and an owned continuation holding the request's state at that point (the decoded object after defaulting and built-in mutation, the old object's resourceVersion, the attributes, the reinvocation bookkeeping). The shell drops the lock, makes the calls, retakes it and hands the answers back with `Api::resume`. A write may suspend several times (mutating webhooks run one at a time, each seeing the previous one's patch; then the validating ones together). On resume the core re-reads the stored object; if its resourceVersion moved, an update or patch restarts from the top with the new object, as upstream's `GuaranteedUpdate` re-runs admission on conflict; a create carries on (the store's create refuses a duplicate name). UIDs, names from `generateName` and timestamps drawn before the suspension are in the continuation, so they are not drawn twice.
2. **Replay with memoised answers.** `handle` re-runs the whole request each time, given the answers collected so far keyed by webhook and input. Less state to carry, but every rng draw before admission (UIDs, `generateName`, Service IP allocation) is redone on each pass, which changes the next webhook's input and the sim's rng stream, and DST would have to reason about requests that run N times.
3. **Release the lock inside the core.** Give the core a blocking `WebhookCaller` effect and let the shell unlock around it. That breaks ADR 0011's model (a frontend call is one critical section) and puts a real network wait inside DST's step.

**B. The outbound client**

1. **hyper's HTTP/1.1 client with `tokio-rustls` in `kubemu-apiserver`**, already built for the ingress proxy and the shell's listener: a `rustls::ClientConfig` per call whose roots are the `caBundle`'s certificates (cached by bundle), the server name `<service>.<namespace>.svc` for Service references or the URL's host, ALPN `http/1.1`. Sockets come from `kubemu_env_real::net::connect_tcp` (clippy bans tokio's `connect`), so the determinism boundary does not move. The whole call (connect, TLS, request, body) sits under `tokio::time::timeout`.
2. **`ureq` from `kubemu-env-real`, on `spawn_blocking`.** Already a dependency for pulls, but per-call custom roots need its rustls config plumbing, timeouts are coarser, and each in-flight call holds a blocking thread.

**C. Where Service references resolve**

1. **In the core:** `clientConfig.service` resolves to the Service's cluster IP and the port (default 443) as kube-apiserver's default service resolver does (not endpoints routing). A missing Service, or one without a cluster IP, fails the call with upstream's message and the webhook's `failurePolicy` applies. The shell connects to what the core says.
2. **In the shell, by DNS.** The host has no cluster DNS resolver, and the decision would leave the core.

**D. matchConditions**

1. **The CEL engine of ADR 0026**, with upstream's admission bindings: `object`, `oldObject`, `request` (the `AdmissionRequest` as a map) and `authorizer`/`authorizer.requestResource`, typed dynamically as upstream's webhook matcher does (no schema). `authorizer` checks answer allowed, consistent with ADR 0027's allow-all authorization (said in the compatibility report). Compiled at configuration admission, where upstream's validation reports compile errors; an expression that fails to evaluate follows the webhook's `failurePolicy`, as upstream.
2. **Refuse configurations with matchConditions.** Simpler, but CloudNativePG's or later operators' webhooks would be silently different.

## Decision

**A1, B1, C1, D1.**

### Served kinds (core)
- `admissionregistration.k8s.io/v1` `ValidatingWebhookConfiguration` and `MutatingWebhookConfiguration`, with upstream's defaults (`failurePolicy: Fail`, `matchPolicy: Equivalent`, `timeoutSeconds: 10`, `namespaceSelector`/`objectSelector` `{}`, `reinvocationPolicy: Never`, rule `scope: "*"`) and validation (names, rules, `sideEffects`, `admissionReviewVersions` naming `v1` or `v1beta1`, `clientConfig` exactly one of `url`/`service`, `timeoutSeconds` 1–30, matchConditions names and CEL compile errors), checked against the Go oracle's validation op.
- Not served: `ValidatingAdmissionPolicy`, `MutatingAdmissionPolicy` and their bindings, `AdmissionReview` v1beta1 (a configuration listing only `v1beta1` is accepted as upstream, but its calls fail as malformed, §12.1), conversion webhooks (still refused at CRD admission, ADR 0026).

### Which webhooks a request needs (core)
- Ported from `k8s.io/apiserver/pkg/admission/plugin/webhook`: rule matching (operations, groups, versions, resources with `*`, `*/*`, `<resource>/*`, `*/<subresource>`, scope), `matchPolicy: Equivalent` (one served version per kind, so equivalence is the identity plus upstream's equivalent resources table where kubemu serves both), `namespaceSelector` (the request's namespace labels; for a Namespace, the object's own), `objectSelector` (old and new labels), then matchConditions. Requests to webhook configurations themselves are never sent to webhooks, as upstream.
- Operations: `CREATE`, `UPDATE` (including patch, apply and `/status`, `/scale` subresources), `DELETE` (and each object of a deletecollection), `CONNECT` (pod `exec`/`attach`/`portforward`, `pods/eviction` is a `CREATE` of `pods/eviction`).
- `dryRun=All` with a webhook whose `sideEffects` is `Unknown` or `Some`: 400 without calling it, as upstream. `AdmissionReview.request.dryRun` set otherwise.
- Order as upstream: built-in mutating plugins, mutating webhooks in name order of configuration then list order, reinvocation (`IfNeeded`: built-in mutating plugins and webhooks that already ran are run once more if a later one changed the object), then built-in validation, then validating webhooks (all at once). Their `AdmissionReview` bodies are built in the core: `uid` from `Env::rng`, `kind`/`resource`/`requestKind`/`requestResource`, `subResource`, `name`, `namespace`, `operation`, `userInfo` (ADR 0027's user), `object`, `oldObject`, `dryRun`, `options` (Create/Update/Patch/DeleteOptions).
- Answers: `allowed: false` gives upstream's 4xx `Status` (the webhook's `status` code and message, `admission webhook "<name>" denied the request: <message>`); `patchType: JSONPatch` patches are applied with `kubemu-patch`'s JSON patch, then the object is re-decoded and defaulted as upstream does; `warnings` become `Warning` headers; `auditAnnotations` are dropped (no audit log). A call that fails (connect, TLS, timeout, non-200, malformed review, `uid` mismatch) follows `failurePolicy`: `Fail` gives upstream's 500 `failed calling webhook "<name>": ...`, `Ignore` carries on.
- Managed fields: as upstream's handlers (the field manager runs before admission; a webhook that leaves invalid `managedFields` gets them reset, `ManagedFieldsValidatingAdmissionController`), checked by the `ssa` oracle where upstream exports it.

### The resumable pipeline (core, amends 0011)
- `Reply` gains `Admission(Pending)`: `Pending` holds the calls and an opaque continuation; `Api::resume(cluster, pending, answers) -> Reply` continues it and may suspend again. Everything else about `handle` is unchanged: reads, watches and requests that match no webhook never suspend.
- The continuation is owned data (no borrows of the store), so the lock is free while it waits. It is invalidated by a fork or a cluster removal (resume answers 404/409 as the request would against the new state).
- Controllers' writes go through webhooks too, as kube-controller-manager's do: `Manager::step` returns suspended requests in its `Round`; the shell's controller loop makes their calls off the lock and resumes them; the sim does the same with its simulated servers.
- The trace records each suspension and resume, so DST traces stay comparable.

### The shell (`kubemu-apiserver`)
- On `Reply::Admission`, `handle` drops the lock, makes the calls (validating ones concurrently), retakes it and calls `resume`, until a final reply. A call's deadline is its `timeoutSeconds`; the request's overall wait has no extra limit (upstream bounds it by the request timeout, 60 s).
- B1's client: hyper HTTP/1.1 over `tokio-rustls` with the `caBundle` as roots; an empty `caBundle` fails verification (upstream falls back to the host's system roots; no operator in the corpus relies on that, §12.1). POST `application/json`, the URL's path or the Service's `path`, query from the URL.
- Under the sim executor a Service-backed webhook has no server to reach; its calls fail with connection refused and its `failurePolicy` decides.

### Checks
- Unit tests: matching, ordering, reinvocation, denials and failure messages against upstream's dispatchers' tests.
- Oracle: configuration validation and defaulting through the existing validate op; a `webhook-match` op fuzzing rule, selector and matchConditions matching against `k8s.io/apiserver`'s matchers.
- DST: simulated webhook servers (a `WebhookServer` actor per URL in the sim) that allow, deny, patch (labels, annotations, spec fields), warn, time out, fail, or answer malformed, with seeded probability, under `Fail` and `Ignore`; other clients write between a suspension and its resume. Invariants: an object a `Fail` webhook denied or failed on is never stored; a patch a mutating webhook returned is in the stored object; validating webhooks see the final mutated object; reinvocation runs each webhook at most twice; `dryRun` writes never reach a `sideEffects: Some` webhook; an update that resumed after a conflict re-ran admission.
- Shell test: a real HTTPS webhook server on loopback with its own CA, a hung server timing out, a wrong CA failing.
- `testing/corpus/cert-manager` and a CI job (privileged, real executor): `helm install` the published chart v1.19.1 (`--set crds.enabled=true`, Helm 4's defaults, images from `quay.io/jetstack`); startupapicheck succeeds; a self-signed `ClusterIssuer`, a CA `Issuer` from it, and Certificates from each whose Secrets verify with `openssl verify` against their CA; an invalid Certificate refused by the validating webhook; `helm uninstall` and CRD deletion leave nothing of the release.

## Consequences

- **Amends ADR 0011:** a request may span several critical sections. Each is still one frontend call; nothing holds the lock across an `.await`. A write that suspends is not atomic with respect to other clients between its sections, as upstream's isn't.
- The write path (`create_value`, `update_value`, patch, apply, delete, deletecollection) is restructured into resumable phases. Its built-in admission order becomes upstream's (mutating plugins, mutating webhooks, validation, validating webhooks); a behaviour change wherever kubemu's built-ins ran in another order is fixed in the same step.
- `kubemu-apiserver` gains hyper's `client` feature; no new crates.
- The sim and the controller `Manager` learn to carry suspended requests.
- Not now: admission policies (`ValidatingAdmissionPolicy`, `MutatingAdmissionPolicy`), conversion webhooks, audit annotations, system-root fallback for an empty `caBundle`, webhook metrics, and webhooks on the API server's own internal writes that bypass `handle` (there are none today).
