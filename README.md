# kubemu: foundation plan

> **kubemu** (pronounced *kube emu*) is a single Rust binary that emulates enough of Kubernetes to deploy and test real workloads (app, database, ingress, operators) across multiple clusters, in CI or locally. It uses a fraction of the resources of kind/k3s, and seeded fault injection is a first-class feature.

> **Status: M0–M5 are done.** Real workloads (M2), operators such as cert-manager and CloudNativePG (M3), and snapshots, forks and seeded fault injection (M4) work and are checked in CI. T3 (§5) is M5: RBAC is enforced and passes its exit criterion, upstream's `[sig-auth]` conformance tests minus a skip list ([`testing/conformance`](testing/conformance/README.md)); NetworkPolicy ([ADR 0037](docs/adr/0037-network-policy.md)) is done: enforced on every connection a pod opens (through Services, cluster DNS, and through NFQUEUE pod to pod by IP, to the node and out of the cluster), checked by a DST invariant, and it passes its exit criterion, upstream's NetworkPolicy e2e tests minus UDP and SCTP ones (`mise run conformance-netpol`). Dynamic provisioning is kept to the PVC behaviour charts and operators observe ([ADR 0018](docs/adr/0018-dir-backed-volumes.md)'s M5 amendment): generic ephemeral volumes and claim resize work, and cloning or restoring a claim is refused with an event. HPA works as on kind without metrics-server ([ADR 0039](docs/adr/0039-horizontal-pod-autoscaler.md)): `autoscaling/v2` is served, defaulted and validated, and its controller keeps targets within `minReplicas` and `maxReplicas` but never scales on load, reporting the missing metrics APIs as kind does. Gateway API works ([ADR 0040](docs/adr/0040-gateway-api.md)): the upstream bundle (v1.7.0) applies (admission policies are stored, never enforced; CEL's IP and CIDR library is bound); kubemu's gateway controller creates GatewayClass `kubemu` and writes Gateway, listener and HTTPRoute status; the ingress port serves HTTP and HTTPS HTTPRoutes next to Ingresses, with the four core filters and `X-Kubemu-Gateway` and `X-Kubemu-Route` headers, checked by a DST invariant, the privileged ingress check and a BDD scenario (the reference chart's `httpRoute.enabled`). With that, M5 is done. Multi-cluster is M6. Turso for Postgres is postponed to the distant future ([ADR 0006](docs/adr/0006-turso-boundary.md), #51). Known gaps are [GitHub issues labelled `known-gap`](https://github.com/maikdotfi/kubemu/issues?q=is%3Aissue+is%3Aopen+label%3Aknown-gap).

**Kubernetes API supported today** (Kubernetes v1 APIs; details in §5):
- **API machinery:** discovery, OpenAPI v2/v3, CRUD, list/watch with resourceVersions, bookmarks and watch-list, label and field selectors, strategic merge / JSON merge / JSON patch, server-side apply with managed fields, finalizers, ownerReferences and garbage collection, `kubectl` table output, protobuf request bodies.
- **Core:** Namespace, Pod (logs, exec, attach, port-forward, eviction, probes, init containers), Service (ClusterIP, NodePort, headless), Endpoints and EndpointSlice, ConfigMap, Secret, ServiceAccount (tokens and in-cluster API access), Event, Node (logical).
- **Workloads:** Deployment, ReplicaSet, StatefulSet, DaemonSet, Job, CronJob, ControllerRevision, with `scale` subresources.
- **Networking:** Ingress and IngressClass, served by a built-in ingress with TLS from Secrets; cluster DNS; NetworkPolicy, enforced on every connection a pod opens ([ADR 0037](docs/adr/0037-network-policy.md); `kubemu up --network-policy off` stores without enforcing).
- **Storage:** PersistentVolumeClaim, PersistentVolume and a default StorageClass, backed by directories.
- **Extensions:** CRDs (structural schemas, validation including CEL, defaulting, status subresource), validating and mutating admission webhooks, ValidatingAdmissionPolicy and its bindings (stored, never enforced; ADR 0040), APIService (stored, not aggregated).
- **Coordination and policy:** Lease, PodDisruptionBudget.
- **Auth:** RBAC enforced on every request, with upstream's escalation checks ([ADR 0036](docs/adr/0036-rbac-enforcement.md)); impersonation (`kubectl --as`, `--as-group`) with v1.37's constrained modes; requests without credentials and the kubeconfig's token are cluster-admin; TokenReview and access reviews answer for real; ServiceAccount issuer discovery (`/.well-known/openid-configuration`, `/openid/v1/jwks`); `kubemu up --authorization allow-all` turns RBAC off.
- **Not yet:** load-driven HPA scaling and `autoscaling/v1` HPAs (ADR 0039), Gateway API (ADR 0040, in progress), `certificates.k8s.io` (CSRs, ClusterTrustBundles), conversion webhooks, API aggregation.

**Using it:** [`docs/quickstart.md`](docs/quickstart.md) goes from nothing to `curl`ing a web app through an Ingress.
On a MacBook, follow the [Podman Machine guide](docs/macos-podman.md) to build and run kubemu inside a Linux VM and connect to it from macOS.

**Developing**
```sh
mise install            # Go (oracle), kubectl, helm, kind. Rust comes from rust-toolchain.toml via rustup.
mise run ci             # fmt, clippy (incl. determinism lints), tests, k8s pins, core-deps, Go oracle, differential fuzz, kubectl smoke, 1000-seed DST sweep
mise run sim -- --seed 42                 # replay a single seed
mise run fuzz -- --op smp --seed 7 --cases 1   # replay one differential-fuzz case (merge|jsonpatch|smp)
mise run smoke                            # kubectl + helm smoke test against `kubemu up`
mise run image                            # image store tests incl. real pulls and rootful extraction (network, sudo)
mise run reference-app                    # M2's reference chart under --executor real: helm install, ingress, uninstall (network, sudo)
mise run bench-reference                  # its budgets: install to Ready, ten clusters (network, sudo)
mise run openapi                          # re-vendor upstream OpenAPI at the kubectl pin (ADR 0012)
mise run openapi-v2-pb                    # then: regenerate the served OpenAPI v2 as protobuf (ADR 0014)
mise run wiretable                        # regenerate kubemu-proto's wire table from the Go types (ADR 0014)
cargo run -p kubemu-cli -- help           # the kubemu binary
cargo run -p kubemu-cli -- up --port 6443 --kubeconfig /tmp/kc   # serve one cluster; KUBECONFIG=/tmp/kc kubectl get ns
```
Design decisions go in [`docs/adr/`](docs/adr/).

---

## 0. Vision, scope, non-goals

**Goals**
- Run real `kubectl apply` / `helm install` payloads against one or more emulated clusters, then run high-level tests (BDD or anything else) against them.
- Use far fewer resources than kind/k3s. Many clusters per CI runner should be normal.
- Make determinism and fault injection *possible everywhere*: fully deterministic for kubemu's own logic, seeded and replayable for faults hitting workloads.
- Run real databases as ordinary workloads: Postgres from its image, SQLite as a file on a PVC (§7).
- Snapshot and fork whole clusters, so every test scenario can start from a known state in milliseconds.

**Non-goals (explicit, written in the README)**
- Linux only, period. No macOS or Windows host support. On a Mac you run it in a Linux VM.
- No production use. It's not a distribution.
- No etcd, no HA, no leader election, no separate control-plane processes.
- Resource requests and limits are accepted and stored but **not enforced**. Scheduling ignores capacity.
- No kubelet fidelity beyond what tests observe: probes, restarts, logs, exec, port-forward.
- No full conformance. Conformance is a tracked metric, not a target.

---

## 1. Core principles (hard constraints)

1. **One binary, one store.** Every cluster is a tenant in one in-process store. A "node" is a logical object plus, optionally, a forked worker process. It is never a separate control plane.
2. **The determinism boundary is enforced by the compiler and linters, not by discipline.** All nondeterminism goes through an injected `Env`: clock, RNG, network, filesystem, process spawning, task scheduling. Code outside `kubemu-env-real` can't touch the real world.
3. **Faults are data.** Every fault is a typed, serializable event in a seeded schedule. The same seed and inputs produce the same fault schedule.
4. **Compatibility is proven against oracles.** Wherever possible we compare against real Kubernetes Go code or a real apiserver instead of guessing at semantics.
5. **Efficiency is measured on every merge.** Resource budgets are CI gates. A regression fails the build.
6. **Fidelity is opt-out, never silently degraded.** Wherever kubemu substitutes or emulates something (ignored limits, `--authorization allow-all`), it says so loudly in logs, events and test reports.

---

## 2. Architecture

### 2.1 Process model
- **Zygote first.** At startup, before any async runtime or thread exists, the main binary forks a single-threaded zygote. Every later fork (node workers, pod init helpers) comes from the zygote, never from the multi-threaded main process.
- **Main process.** Hosts the API server, store, controllers, scheduler, service proxy, DNS, and ingress.
- **Pod processes.** Created through the `WorkloadExecutor` trait (see 4.1).
- **Node workers are optional.** Start with nodes as purely logical objects. Add per-node worker processes only if fault isolation needs them (for example, "kill node" means killing a worker and its pods).

### 2.2 Components
| Component | Responsibility |
|---|---|
| **Store** | Versioned in-memory object store per cluster: resourceVersion, watch fan-out, bookmarks, compaction, field/label indexes, finalizers, ownerReferences |
| **API server** | HTTP/2 + TLS, discovery, OpenAPI, CRUD, list/watch, SMP, JSON merge patch, JSON patch, server-side apply, validation, defaulting, admission (built-in + webhooks), streaming (logs/exec/attach/port-forward) |
| **Controllers** | Deployment, ReplicaSet, StatefulSet, DaemonSet, Job, CronJob, EndpointSlice, GC, Namespace lifecycle, ServiceAccount/token |
| **Scheduler** | Trivial placement: node selectors, affinity/taints at a basic level, no capacity |
| **Pod runtime** | Image fetch, rootfs assembly, namespaces, process lifecycle, probes, restart policy, logs |
| **Network** | Pod IPs, Service VIPs, userspace service proxy, cluster DNS, NetworkPolicy (Services and DNS; pod-to-pod by IP next) |
| **Ingress** | Built-in Ingress controller and proxy (Gateway API later) |
| **Fault engine** | Seeded fault schedules applied across API, network, process, clock and DNS |
| **Snapshot engine** | Snapshot and fork of store state, databases and volumes |
| **Control API** | kubemu's own API (CRDs plus CLI) for clusters, snapshots, faults and reports |

---

## 3. Determinism and fault injection

### 3.1 The `Env` abstraction
Design: a **synchronous deterministic core plus a tokio shell**, modelled on Turso ([ADR 0001](docs/adr/0001-sim-executor.md)).
- **Core** crates (store, patch, controllers, scheduler, faults, snapshot) are plain synchronous state machines. They have no async runtime, take time and randomness only through `Env` (`Clock`, `Rng`), and return actions for a driver to carry out.
- **Shell** crates (API server HTTP layer, proxies, DNS, pod runtime, images, data) run on **tokio**. They stay thin: parse, call the core, carry out its actions.
- Narrow effect traits (files, ...) are added to `Env` only when a core crate needs them. There is no `Tasks`/executor trait.
- **Sim mode** is the DST harness driving the core directly: a seeded loop picks which actor steps next, which faults fire and how far virtual time moves. No simulated runtime is needed.
- **Enforcement:**
  - `clippy.toml` `disallowed-methods`/`disallowed-types` bans `Instant::now`, `SystemTime::now`, `std::thread::spawn`, `std::net::*`, `std::fs::*`, `std::process::Command` and `HashMap` with random state outside `kubemu-env-real`. When tokio arrives, creating sockets, files and processes through tokio is banned the same way.
  - Core crates must not depend on tokio or any async runtime (checked in CI).
  - Use deterministic hashers and ordered collections where iteration order leaks into behaviour.
  - CI runs a **determinism check**: the same seed run twice must produce byte-identical event traces.

### 3.2 The determinism ladder for workloads
| Level | What | When |
|---|---|---|
| **L0** | kubemu control plane fully deterministic under sim (fake pods) | From M0 |
| **L1** | Seeded **fault schedule** against real workloads: pod/node kill, network partition, latency, packet loss, connection resets, DNS failure, watch delay/drop, API errors (409/429/500/timeouts), disk full | M4 |
| **L2** | Controlled inputs for workloads: seeded `getrandom` and `/dev/urandom`, virtual time where feasible (LD_PRELOAD/ptrace experiments; vDSO is the known obstacle), deterministic DNS and connection ordering through the proxy | Research track |
| **L3** | Fully deterministic execution (thread interleavings), Hermit-style | Kept *possible* via `WorkloadExecutor`; not planned |

### 3.3 Fault model
- `FaultSchedule` is an object of kubemu's control API, one per cluster (ADR 0034; a CRD view later): a seed, a set of fault generators (with probabilities, targets and time windows) and explicit scripted faults. Each decision is seeded per injection point, target and count, so the n-th request to a target gets the same fault in every run.
- Every injected fault is logged with its point, target, count, time and source (`kubemu faults log`, `<state-dir>/clusters/<cluster>/faults.jsonl`) and attached to the test report.
- **Replay:** `kubemu replay --schedule S --log faults.jsonl` applies the schedule and reports the first decision that differs from the log; `kubemu faults diff` compares two runs' logs. Fault decisions are reproducible; real workloads' execution is not (ADR 0034).
- **Injection points:**
  - API server middleware
  - service proxy and ingress proxy (network faults happen here, in userspace, so no eBPF is needed)
  - DNS server
  - pod runtime (signals, OOM-kill emulation, restarts)
  - store (watch disconnects, resourceVersion-too-old)

---

## 4. Resource efficiency

### 4.1 Workload runtime
- **`WorkloadExecutor` trait** with three implementations:
  - `YoukiExecutor`: the default, using real OCI containers via youki's `libcontainer` with user/mount/pid/net/ipc/uts namespaces.
  - `SimExecutor`: fake pods inside DST.
  - Experimental executors later (ptrace/seccomp-controlled, WASM).
- Use seccomp-unotify for targeted syscall interception, with fault hooks and L2 experiments built on top.
- **Privileges:** kubemu runs as root to start real pods; protecting the host from workloads is not a goal ([ADR 0004](docs/adr/0004-rootful-first.md)). No rootless mode is planned.
- No cgroup limits by default. Use one cgroup per cluster only for accounting and cleanup.

### 4.2 Images: where the CoW/DAX ideas pay off
- A **content-addressed layer store** shared across all clusters, all runs and all pods on the host.
- Convert layers to **EROFS** (composefs-style) so identical files share page cache across every pod. Use an overlay upper dir per container for writes.
- **Lazy pulling** (nydus/stargz-style) as an optimisation track.
- A pull-through registry cache on the CI server, plus pre-seeded images for the corpus.

### 4.3 Snapshot and fork
- **Store snapshot:** a copy-on-write persistent data structure, so a fork is O(1) and diverging is cheap.
- **Volume snapshot:** reflink or overlay layers.
- **Live processes are not checkpointed.** A forked cluster restarts pods from their specs. CRIU is an explicit non-goal for now.
- Snapshots can be exported to object storage (S3-compatible) for warm CI starts. This is the later home for SlateDB and the NBD-over-S3 ideas.

### 4.4 Resource budgets (initial targets, validated in M1 and gated in CI after)
| Metric | Initial target |
|---|---|
| Idle empty cluster, control-plane RSS | < 20 MB |
| Empty cluster ready | < 100 ms |
| Fork from snapshot | < 50 ms for a reference-app-sized snapshot (two pods, 10k objects); 100 pods < 2 s (#49) |
| `helm install` reference app (app + Postgres + ingress) to Ready, warm image cache | < 10 s (raised from 3 s at M2, most of it Postgres's `initdb`) |
| 10 clusters with the reference app on a 4 vCPU / 8 GB runner | Stable, no OOM |
| cert-manager: `helm install` to its webhook answering, then a Certificate issued, warm image cache | < 30 s, then < 5 s (set at M3's exit, about 3× the measurement) |
| CloudNativePG: operator rolled out, then a three-instance `Cluster` healthy, warm image cache | < 20 s, then < 120 s (likewise) |
| Binary size | Tracked, no hard target |

Every merge runs a benchmark suite that compares results with the previous run. A regression above the threshold fails the build.

---

## 5. Kubernetes API scope (compatibility tiers)

| Tier | Contents | Milestone |
|---|---|---|
| **T0** | Discovery, OpenAPI v2/v3, Namespace, Pod, Service, Endpoints/EndpointSlice, ConfigMap, Secret, Event, ServiceAccount, Node (logical), list/watch with full resourceVersion semantics, SMP, JSON/merge patch, finalizers, ownerRefs + GC | M1 |
| **T1** | Deployment, ReplicaSet, StatefulSet, DaemonSet, Job, CronJob, Ingress + IngressClass, PVC (dir-backed), logs/exec/port-forward, probes, init containers | M2 |
| **T2** | CRDs (structural schemas, validation, defaulting, status subresource), server-side apply with managed fields, admission webhooks (validating and mutating), Leases, PodDisruptionBudget; RBAC objects stored but not enforced (operator charts ship them) | M3 |
| **T3** | RBAC (Roles, ClusterRoles, Bindings, real authz on requests), NetworkPolicy, PV/StorageClass with dynamic provisioning, HPA (no-op or fake metrics), Gateway API (maybe through a dependency, or not at all; needs its own ADR) | M5 |

T0–T2 are done. T2 also serves `APIService`s as stored objects with an `Available` condition, not aggregated ([ADR 0030](docs/adr/0030-apiservices-stored-not-aggregated.md)); conversion webhooks and real RBAC enforcement are not in it. What each tier leaves out is in the `known-gap` issues (§12.1).

Unsupported resources return clear errors and appear in a compatibility report. They never fail silently.

---

## 6. Networking, Services, DNS, Ingress
- **Pod networking:** one netns per pod with a veth to a per-cluster bridge, and kubemu doing IPAM. The loopback-IP plus seccomp mode stays as an experimental, lighter executor option, decided in an ADR.
- **Services:** a userspace proxy owned by kubemu covering ClusterIP, NodePort and headless Services, so all traffic crosses a fault-injectable hop. No kube-proxy or iptables complexity, with nftables as an optional fast path.
- **DNS:** built-in (hickory-dns) for `*.svc.cluster.local`, pod DNS and upstream forwarding. DNS faults are injectable.
- **Ingress:** built in (Pingora or hyper). Supports host/path routing and TLS from Secrets, and exposes the cluster ingress on a host port per cluster for tests. If users deploy their own ingress controller (ingress-nginx and the like), it runs as a normal workload and the built-in one stands aside per IngressClass.
- **Multi-cluster:** each cluster gets its own CIDRs and DNS domain. Optional cross-cluster routing allows testing failover and mesh scenarios. Clusters can be partitioned from each other by faults.

---

## 7. Data
- **Postgres** runs from its real image as a normal workload (the reference app, CloudNativePG). Its data lives on a PVC, which snapshots and forks copy (ADR 0033), and its traffic crosses the fault-injectable Service proxy.
- **SQLite** needs no support from kubemu: the app links its own SQLite and keeps the file on a PVC.
- **Turso for Postgres is postponed to the distant future.** The plan was to let users swap their Postgres for Turso's in-process Postgres frontend with one pod annotation, at a fraction of the cost. A spike at Turso `51568be` showed the reference app's PostgREST does not start on it; [ADR 0006](docs/adr/0006-turso-boundary.md) (Deferred) keeps the design and #51 the compatibility findings, to rerun against a newer Turso.

---

## 8. Storage
- **M2:** PVCs bound to per-cluster directories (reflink-friendly filesystem recommended). Supports access modes in metadata only.
- **M5:** the PVC behaviour charts and operators observe, not upstream's volume machinery (ADR 0018's amendment): generic ephemeral volumes get a claim owned by their pod, a grown request resizes the provisioned volume at once, and claims with a `dataSource` stay `Pending` with a `ProvisioningFailed` event. Every claim still binds at once (`WaitForFirstConsumer` ignored); no CSI kinds.
- **Later:** volume snapshots, then the object-storage-backed block/volume track (SlateDB or NBD over S3) for warm state across runs.

---

## 9. User-facing surface
- **CLI:**
  - `kubemu up` (clusters from a config file)
  - `kubemu down`
  - `kubemu snapshot save|fork|delete` and `kubemu down --cluster` (forks of the running `kubemu up`, ADR 0033); `export|import` later
  - `kubemu kubeconfig`
  - `kubemu faults apply|get|clear|log|diff` (ADR 0034)
  - `kubemu replay`
  - `kubemu report [--junit FILE] [--map CASE=CLUSTER] [--reset]`: every cluster the running `kubemu up` served, forks already down included, joined with the test runner's JUnit by cluster name (ADR 0035)
- **Config file** (`kubemu.yaml`): clusters, images to pre-seed, substitutions, fault defaults, seed.
- **Language-agnostic test integration:** everything is Kubernetes-style API objects (CRDs) plus a kubeconfig, so any test framework works. Ship thin helpers:
  - a Rust crate
  - a Go package (its seed: `testing/bdd/kubemuhelper`, ADR 0035)
  - a GitHub Action
  - an example BDD suite (cucumber-style): `testing/bdd`, godog over plain Gherkin (ADR 0035)
- **Test report:** JSON plus JUnit plus a human summary. Includes the seed, injected faults, compatibility warnings (substitutions, unsupported fields) and resource usage. `kubemu report` (ADR 0035) gives each test case its cluster's schedule, faults, kubemu's warning Events, peak pods and the process's RSS. Compatibility by observable workflow (issue #8), `testing/compat`: a versioned scenario list with a verdict per scenario and the validation gaps of the kinds it uses, as JSON and a short text view.
- **Observability:** structured logs, an event trace (the basis for replay and determinism checks), and an optional Prometheus endpoint.

---

## 10. Testing strategy

| Layer | What | Runs |
|---|---|---|
| **Unit + property tests** | proptest on store, patch and controller logic | Every PR |
| **DST simulation** | Whole multi-cluster scenarios with `SimExecutor`: random API clients, controllers, faults. Invariants are checked continuously: no lost watch events, resourceVersion monotonic, GC eventually consistent, desired replicas reached, no orphaned pods | PR: N seeds (minutes); nightly: large seed sweeps; failing seeds saved to a regression corpus |
| **Determinism check** | Same seed twice gives identical trace hashes | Every PR |
| **Differential fuzzing vs Go oracle** | Go harness (`testing/oracle-go`) wrapping `apimachinery` SMP, `structured-merge-diff` SSA, validation and defaulting. Random objects and patches fed to both, outputs diffed | PR: short run; nightly: long run |
| **Trace differential** | Recorded request sequences (kubectl, Helm, client-go informers, operators) replayed against a real apiserver (kind) and kubemu. Responses and watch streams compared after normalization | Nightly |
| **client-go informer harness** | Go test client hammering list/watch/relist/bookmarks under faults | Nightly |
| **Go codebase as a test source** | Mine `k8s.io/kubernetes` tests for cases (table-driven validation, patch and SSA fixtures) and convert them to data-driven fixtures. No direct porting of Go test code | Ongoing |
| **Conformance** | Upstream e2e conformance with a maintained skip list. Pass rate tracked over time and published | Nightly |
| **Corpus (golden)** | kubectl examples, top Helm charts, operators (cert-manager, CloudNativePG and others). Install, wait for Ready, assert via ingress/DB, uninstall cleanly | PR: small subset; nightly: full |
| **Fault-injection self-tests** | Reference apps with known failure behaviour. Verify faults fire and replay identically | Nightly |
| **Benchmarks** | Resource and latency budgets from 4.4, compared with the previous run | Every merge (gating) + nightly trend |
| **Soak** | Many clusters, hours of churn, leak detection (RSS, fds, mounts, netns, zombies) | Weekly |

Every failure found anywhere (DST, fuzzing, corpus) becomes a permanent regression fixture.

---

## 11. CI and nightly infrastructure

- **Forge and runners:** GitHub Actions ([ADR 0008](docs/adr/0008-ci-forge.md)): GitHub-hosted runners now, self-hosted runners on our server later for root- and namespace-heavy jobs.
- **Job isolation:** kubemu tests need root, namespaces, mounts and network setup, so every CI job runs in a throwaway systemd-nspawn container or a microVM on the server, never directly on the host. Each job gets fresh state and a guaranteed cleanup of netns, mounts and cgroups.
- **Reproducible toolchain:** `mise` and `rust-toolchain.toml` pin the Rust toolchain, the Go oracle toolchain, kind (for the oracle apiserver), Helm, kubectl and the conformance binaries. The server is ideally NixOS-managed.
- **Shared caches on the server:**
  - sccache/cargo cache
  - a pull-through OCI registry for the corpus images
  - pre-converted EROFS layers
  - a seed and regression corpus
  - artifact storage for traces and reports
- **Pipelines:**
  - **PR:** fmt, clippy (including the determinism lints), unit/property tests, short DST sweep, determinism check, short differential fuzz, corpus subset, benchmarks (gating).
  - **Nightly:** long DST sweeps, long fuzzing, trace differential, informer harness, conformance, full corpus, fault self-tests. Failing seeds are auto-filed as issues with replay commands.
  - **Weekly:** soak tests, dependency updates (youki, k8s-openapi, the Go oracle's k8s version), performance trend report.
- **Dashboard:** a static page with the conformance pass rate, the corpus matrix, resource trends and open failing seeds.
- **Security:** the server runs untrusted chart images, so it needs network egress controls and must not hold secrets inside job sandboxes.

---

## 12. Milestones

M0 (skeleton), M1 (API core, T0), M2 (real workloads, T1), M3 (operators, T2; ADRs 0025–0031) and M4 (snapshots, forks and seeded fault schedules with replay and test reports, L1; ADRs 0032–0035) are done.

| Milestone | Scope | Exit criteria |
|---|---|---|
| **M5: T3** | RBAC enforcement (done). NetworkPolicy ([ADR 0037](docs/adr/0037-network-policy.md)) (done): served and validated (done), the evaluator fuzzed against kind's enforcer (done), enforced on Service connections and DNS (done), on pod-to-pod, pod-to-node and egress connections through NFQUEUE (done), a DST invariant (done), the upstream e2e job (done). Dynamic provisioning, kept minimal (ADR 0018's amendment: ephemeral volumes, resize, data sources refused; done). HPA ([ADR 0039](docs/adr/0039-horizontal-pod-autoscaler.md): `autoscaling/v2` served and validated, targets kept within their bounds, no metrics; done). Gateway API ([ADR 0040](docs/adr/0040-gateway-api.md): upstream CRDs install, built-in HTTPRoutes on the ingress port; admission policies stored and the CEL IP library, so the bundle applies (done); the core routing table and controller, with a DST invariant (done); the proxy's headers and filters, the privileged check and the BDD scenario (done)) | RBAC conformance subset: `[sig-auth]` conformance passes in CI, minus `certificates.k8s.io` (`mise run conformance-auth`; met). NetworkPolicy: upstream's NetworkPolicy e2e tests pass in CI minus a skip list (`mise run conformance-netpol`, ADR 0037; met: 44 of 51, 7 skipped for UDP and SCTP Service ports) |
| **M6: Multi-cluster** | Cross-cluster networking, per-cluster CIDRs and DNS domains, partitions between clusters as faults (§6) | Multi-cluster failover example |
| **M7: Public alpha** | Docs, GitHub Action, helpers, published compatibility dashboard | External users run it in CI |
| **Research tracks** | L2 workload determinism, lazy pulling, object-storage-backed snapshots and volumes | Spikes with ADRs |
| **Distant future: Turso** | Turso's Postgres in place of the real image, opted into per pod ([ADR 0006](docs/adr/0006-turso-boundary.md), Deferred) | Reference app on Turso; blocked upstream (#51) |

### 12.1 Known gaps and open items

Deliberate deferrals and emulation gaps are tracked as GitHub issues labelled [`known-gap`](https://github.com/maikdotfi/kubemu/issues?q=is%3Aissue+is%3Aopen+label%3Aknown-gap), one per area (API server, admission webhooks, validation, CRDs, controllers, kubelet, images, networking, streaming, ingress, testing and CI). When a step leaves something out, add it to its area's issue rather than here.

## 13. Risks and mitigations

| Risk | Mitigation |
|---|---|
| Long tail of API semantics (SSA, watch edge cases) | Oracle-driven fuzzing and trace differential from M0; explicit tiers; compatibility report |
| Determinism erosion over time | Lints + determinism check on every PR; any nondeterminism counts as a bug |
| youki/libcontainer API churn | Pin versions; keep the executor trait thin; weekly update job |
| Runtime privilege and security on CI host | Per-job nspawn/microVM sandboxes; rootful only inside sandboxes |
| Scope creep toward "real Kubernetes" | Non-goals list in the README; every new resource needs a corpus case justifying it |
| Resource budgets drifting | Gating benchmarks per merge |

---

## 14. Open ADRs
ADRs live in [`docs/adr/`](docs/adr/); the accepted ones there cover M0–M4 and M5's RBAC, NetworkPolicy, HPA and Gateway API. These aren't written yet and need sign-off before their milestone starts.

| # | Decision | Status | Needed by |
|---|---|---|---|
| [0009](docs/adr/0009-license-and-naming.md) | License and naming (check that "kubemu" is free on crates.io and GitHub) | Proposed, not written | M7 |
| [0036](docs/adr/0036-rbac-enforcement.md) | RBAC enforcement (T3) | Accepted | M5 |
| [0037](docs/adr/0037-network-policy.md) | NetworkPolicy: served and enforced, decided in the core per new connection (T3) | Accepted | M5 |
| [0039](docs/adr/0039-horizontal-pod-autoscaler.md) | HorizontalPodAutoscaler: served, kept within its bounds, no metrics, as kind (T3) | Accepted | M5 |
| [0040](docs/adr/0040-gateway-api.md) | Gateway API: upstream CRDs install, a built-in HTTPRoute implementation on the ingress port (T3) | Accepted | M5 |
---

## 15. Definition of success for v1
- A typical app (web + Postgres + ingress + one operator) goes from `helm install` to passing BDD tests in seconds, on a small runner, alongside other clusters.
- Any failing chaos run reproduces from its seed.
- Conformance pass rate and corpus coverage are published and rising.
- Resource budgets hold on every merge.
