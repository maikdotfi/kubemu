# Architecture decision records

The decisions in PLAN.md §14 are written here first. Copy `0000-template.md`, take the next number, and open a PR. Status moves Proposed → Accepted; superseded ADRs stay, with a pointer.

| ADR | Topic | Status |
|---|---|---|
| [0001](0001-sim-executor.md) | Determinism model: synchronous core, tokio shell | Accepted |
| [0002](0002-store-snapshots-and-watch-cache.md) | Store data structure and watch cache | Accepted |
| [0003](0003-pod-networking.md) | Pod networking default: netns+veth, per-cluster bridge | Accepted |
| [0004](0004-rootful-first.md) | Rootful privilege model | Accepted |
| [0005](0005-image-format.md) | Image format: plain overlay for v1 | Accepted |
| [0006](0006-turso-boundary.md) | Turso integration boundary: Postgres substituted per pod by an annotation, Turso in-process on the pod's address | Deferred: Turso postponed to the distant future (#51) |
| [0007](0007-k8s-version-policy.md) | Kubernetes version policy | Accepted |
| [0008](0008-ci-forge.md) | Forge choice for CI | Accepted; root trigger amended by 0004 |
| [0009](0009-license-and-naming.md) | License (Apache-2.0, as Kubernetes) and naming (kubemu, kept for now) | Accepted |
| [0010](0010-object-model-and-wire-format.md) | Object model and wire format | Accepted; wire format amended by 0014 |
| [0011](0011-api-server-shell.md) | API server layering: synchronous frontend, thin HTTP shell | Accepted; transport and authentication amended by 0027 |
| [0012](0012-schema-source.md) | Source of schemas, discovery and OpenAPI | Accepted |
| [0013](0013-validation-and-defaulting.md) | Validation and defaulting | Accepted |
| [0014](0014-protobuf-request-bodies.md) | Protobuf request bodies for built-in types (amends 0010) | Accepted |
| [0015](0015-pod-lifecycle-and-executor.md) | Pod lifecycle in the core, `WorkloadExecutor` as a non-blocking effect trait | Accepted |
| [0016](0016-zygote.md) | The zygote: a single-threaded fork server and its protocol | Accepted |
| [0017](0017-container-runtime.md) | Containers: youki's libcontainer, a pinned-namespace sandbox, CRI logs | Accepted |
| [0018](0018-dir-backed-volumes.md) | Dir-backed PVCs: built-in provisioner of `hostPath` PVs, directories left to the shell | Accepted; amended for M5 (ephemeral volumes, resize, data sources refused) |
| [0019](0019-self-hosted-orb-go-cache.md) | Persistent Go caches for self-hosted Amp orbs | Accepted |
| [0020](0020-config-volumes-and-env.md) | Config volumes and env: resolved in the kubelet core, files written by the executor (amends 0015's trait) | Accepted |
| [0021](0021-streaming.md) | Streaming: requests resolved in the core, protocols in the shell, a shell-side `PodStreams` trait | Accepted |
| [0022](0022-ingress-proxy-and-tls.md) | Ingress: routing in the core, a hyper and rustls shell on one host port per cluster (amends 0001's crate list) | Accepted |
| [0023](0023-events.md) | Events: emitted as controller actions, correlated by one recorder per cluster in the `Manager` | Accepted |
| [0024](0024-local-image-load.md) | Loading local images without a registry: `kubemu image load`, OCI layouts and `docker save` archives, from a path or stdin | Accepted |
| [0025](0025-server-side-apply.md) | Server-side apply: a port of structured-merge-diff in a new core crate, schemas through a lookup, managed fields in the write path | Accepted |
| [0026](0026-runtime-crd-schemas.md) | Runtime schemas and CEL for custom resources | Accepted |
| [0027](0027-in-cluster-api-access.md) | In-cluster API access: per-cluster PKI in the core, TLS in the shell, signed tokens, allow-all authorization (amends 0011) | Accepted; authorization amended by 0036 |
| [0028](0028-admission-webhooks.md) | Admission webhooks: matching and a resumable pipeline in the core, HTTPS calls in the shell (amends 0011) | Accepted |
| [0029](0029-runtime-default-seccomp.md) | `RuntimeDefault` seccomp is not applied, said loudly (amends 0017) | Accepted |
| [0030](0030-apiservices-stored-not-aggregated.md) | APIService objects stored, not aggregated | Accepted |
| [0031](0031-cloudnative-pg-corpus.md) | CloudNativePG: HTTPS probes, a leaf in `caBundle`, volume permissions, the executable check, the bridge's MAC, and the corpus case | Accepted |
| [0032](0032-cluster-network-namespaces.md) | A network namespace per cluster, so forks keep their addresses (amends 0003) | Accepted |
| [0033](0033-snapshots-and-forks.md) | Snapshots and forks: in-process clusters, pods restart as after a node reboot, volumes as overlays on a frozen copy | Accepted |
| [0034](0034-fault-schedules.md) | Fault schedules: a control-API object per cluster, decisions seeded per injection point and target, faults logged as data | Accepted; amended (ingress per request; pod-to-pod TCP withdrawn) |
| [0035](0035-test-reports-and-bdd-suite.md) | Test reports and the example BDD suite: `kubemu report` joins the runner's JUnit with each fork's faults; a godog suite drives kubemu through its CLI | Accepted |
| [0036](0036-rbac-enforcement.md) | RBAC enforcement: upstream's authorizer ported into the core, on by default, impersonation and escalation checks (amends 0027) | Accepted |
| [0037](0037-network-policy.md) | NetworkPolicy: served and enforced, decided in the core per new connection, kind's model (nfqueue) in the shell | Accepted |
| [0039](0039-horizontal-pod-autoscaler.md) | HorizontalPodAutoscaler: `autoscaling/v2` served, targets kept within their bounds, no metrics (as kind) | Accepted |
| [0040](0040-gateway-api.md) | Gateway API: the upstream CRDs install (admission policies stored, CEL IP library), a built-in HTTPRoute implementation on the ingress port | Accepted |
| [0041](0041-shared-process-namespace.md) | `shareProcessNamespace` stays unsupported, said with an Event | Accepted |
| [0042](0042-host-network-pods.md) | `hostNetwork` pods join their cluster's network namespace, as kind's join the node container's (amends 0017, 0032) | Accepted |
| [0043](0043-pulls-from-in-cluster-registries.md) | Pulls from in-cluster registries: pod and Service IPs dialed from the cluster's network namespace, plain HTTP by `--insecure-registry` (amends 0005, 0032) | Accepted |
