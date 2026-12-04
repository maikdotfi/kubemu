# kubemu: foundation plan

> **kubemu** (pronounced *kube emu*) is a single Rust binary that emulates enough of Kubernetes to deploy and test real workloads (app, database, ingress, operators) across multiple clusters, in CI or locally. It uses a fraction of the resources of kind/k3s, and seeded fault injection is a first-class feature.

> **Status: M0–M3 are done; M4 (snapshots and faults) is next.** The reference chart (PostgREST, Postgres with a PVC, an Ingress) installs with Helm 4's defaults under `kubemu up --executor real` and serves traffic through its Ingress in CI, within the §4.4 budgets. Operators work (M3, T2): server-side apply, CRDs with CEL rules, in-cluster API access and admission webhooks carry cert-manager and CloudNativePG through install, use and clean removal in CI, within their budgets. Turso is M5, then multi-cluster with T3 is M6. Known gaps are [GitHub issues labelled `known-gap`](https://github.com/maikdotfi/kubemu/issues?q=is%3Aissue+is%3Aopen+label%3Aknown-gap).

**Using it:** [`docs/quickstart.md`](docs/quickstart.md) goes from nothing to `curl`ing a web app through an Ingress.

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
- Provide Postgres and SQLite out of the box via Turso, running in-process.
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
6. **Fidelity is opt-out, never silently degraded.** Wherever kubemu substitutes or emulates something (Turso for Postgres, ignored limits), it says so loudly in logs, events and test reports.

---

## 2. Architecture

### 2.1 Process model
- **Zygote first.** At startup, before any async runtime or thread exists, the main binary forks a single-threaded zygote. Every later fork (node workers, pod init helpers) comes from the zygote, never from the multi-threaded main process.
- **Main process.** Hosts the API server, store, controllers, scheduler, service proxy, DNS, ingress and the Turso engines.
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
| **Network** | Pod IPs, Service VIPs, userspace service proxy, cluster DNS, NetworkPolicy (later) |
| **Ingress** | Built-in Ingress controller and proxy (Gateway API later) |
| **Data** | Turso engines: Postgres wire frontend, SQLite files, snapshots |
| **Fault engine** | Seeded fault schedules applied across API, network, process, clock and DNS |
| **Snapshot engine** | Snapshot and fork of store state, databases and volumes |
| **Control API** | kubemu's own API (CRDs plus CLI) for clusters, snapshots, faults and reports |

---

## 3. Determinism and fault injection

### 3.1 The `Env` abstraction
Design: a **synchronous deterministic core plus a tokio shell**, modelled on Turso ([ADR 0001](docs/adr/0001-sim-executor.md)).
- **Core** crates (store, patch, controllers, scheduler, faults, snapshot) are plain synchronous state machines. They have no async runtime, take time and randomness only through `Env` (`Clock`, `Rng`), and return actions for a driver to carry out.
- **Shell** crates (API server HTTP layer, proxies, DNS, pod runtime, images, data) run on **tokio**. They stay thin: parse, call the core, carry out its actions.
- Narrow effect traits (files, a Turso `IO` adapter, ...) are added to `Env` only when a core crate needs them. There is no `Tasks`/executor trait.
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
| **L1** | Seeded **fault schedule** against real workloads: pod/node kill, network partition, latency, packet loss, connection resets, DNS failure, watch delay/drop, API errors (409/429/500/timeouts), disk full | M4; database errors and latency with Turso (M5) |
| **L2** | Controlled inputs for workloads: seeded `getrandom` and `/dev/urandom`, virtual time where feasible (LD_PRELOAD/ptrace experiments; vDSO is the known obstacle), deterministic DNS and connection ordering through the proxy | Research track |
| **L3** | Fully deterministic execution (thread interleavings), Hermit-style | Kept *possible* via `WorkloadExecutor`; not planned |

### 3.3 Fault model
- `FaultSchedule` is a CRD in the kubemu API group: a seed, a set of fault generators (with probabilities, targets and time windows) and explicit scripted faults.
- Every injected fault is logged as a structured event with its seed, logical time and target, and attached to the test report.
- **Replay:** `kubemu replay --seed X --trace run.json` reproduces the same fault schedule against the same manifests.
- **Injection points:**
  - API server middleware
  - service proxy and ingress proxy (network faults happen here, in userspace, so no eBPF is needed)
  - DNS server
  - pod runtime (signals, OOM-kill emulation, restarts)
  - Turso wrapper (errors, latency, connection drops), with Turso in M5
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
- **Database snapshot:** copy the Turso files via reflink (btrfs/XFS) or plain copy.
- **Volume snapshot:** reflink or overlay layers.
- **Live processes are not checkpointed.** A forked cluster restarts pods from their specs. CRIU is an explicit non-goal for now.
- Snapshots can be exported to object storage (S3-compatible) for warm CI starts. This is the later home for SlateDB and the NBD-over-S3 ideas.

### 4.4 Resource budgets (initial targets, validated in M1 and gated in CI after)
| Metric | Initial target |
|---|---|
| Idle empty cluster, control-plane RSS | < 20 MB |
| Empty cluster ready | < 100 ms |
| Fork from snapshot | < 50 ms |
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
| **T3** | RBAC (Roles, ClusterRoles, Bindings, real authz on requests), NetworkPolicy, PV/StorageClass with dynamic provisioning, HPA (no-op or fake metrics), Gateway API | M6+ |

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

## 7. Data: Turso for Postgres and SQLite
- **Postgres:** Turso's experimental Postgres frontend (dialect + wire protocol) runs in-process, one logical server per database.
- **SQLite:** Turso-backed database files provisioned into a volume and mounted into the pod. Snapshotted with the cluster.
- **Three ways in:**
  1. **`Database` CRD** (kubemu API group): `engine: postgres|sqlite`. Creates a Service plus a credentials Secret, or a mounted file.
  2. **Image substitution** (opt-in per cluster or per workload): a pod or StatefulSet using `postgres:*` is satisfied by Turso instead of running the container. Readiness, the Service and Secrets behave as expected.
  3. **Real Postgres image** always works as a normal workload. That's the fidelity escape hatch.
- **Fidelity guardrails:**
  - Keep a compatibility matrix of supported SQL, types, extensions, LISTEN/NOTIFY, advisory locks and so on.
  - Log unsupported statements loudly and include them in the test report.
  - Corpus tests run the same migrations (Laravel, Rails, Django, Prisma, sqlx) on Turso and on real Postgres, and diff the results.
- Faults: injectable connection drops, latency, serialization failures and disk-full errors.
- Track Turso upstream closely. Contribute fixes upstream rather than forking where possible.

---

## 8. Storage
- **M2:** PVCs bound to per-cluster directories (reflink-friendly filesystem recommended). Supports access modes in metadata only.
- **M6+:** StorageClass/PV dynamic provisioning, volume snapshots, then the object-storage-backed block/volume track (SlateDB or NBD over S3) for warm state across runs.

---

## 9. User-facing surface
- **CLI:**
  - `kubemu up` (clusters from a config file)
  - `kubemu down`
  - `kubemu snapshot save|fork|export|import`
  - `kubemu kubeconfig`
  - `kubemu faults apply`
  - `kubemu replay`
  - `kubemu report`
- **Config file** (`kubemu.yaml`): clusters, images to pre-seed, substitutions, fault defaults, seed.
- **Language-agnostic test integration:** everything is Kubernetes-style API objects (CRDs) plus a kubeconfig, so any test framework works. Ship thin helpers:
  - a Rust crate
  - a Go package
  - a GitHub Action
  - an example BDD suite (cucumber-style)
- **Test report:** JSON plus JUnit plus a human summary. Includes the seed, injected faults, compatibility warnings (substitutions, unsupported fields) and resource usage. First piece: compatibility by observable workflow (issue #8), `testing/compat`: a versioned scenario list with a verdict per scenario and the validation gaps of the kinds it uses, as JSON and a short text view.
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
| **Turso fidelity** | Migration and ORM suites on Turso vs real Postgres, diffed | Nightly |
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
  - **Nightly:** long DST sweeps, long fuzzing, trace differential, informer harness, conformance, full corpus, Turso fidelity, fault self-tests. Failing seeds are auto-filed as issues with replay commands.
  - **Weekly:** soak tests, dependency updates (Turso, youki, k8s-openapi, the Go oracle's k8s version), performance trend report.
- **Dashboard:** a static page with the conformance pass rate, the corpus matrix, Turso compatibility, resource trends and open failing seeds.
- **Security:** the server runs untrusted chart images, so it needs network egress controls and must not hold secrets inside job sandboxes.

---

## 12. Milestones

M0 (skeleton), M1 (API core, T0), M2 (real workloads, T1) and M3 (operators, T2; §12.2) are done.

| Milestone | Scope | Exit criteria |
|---|---|---|
| **M3: Server-side apply + operators (T2)** | SSA with managed fields first, then CRDs, webhooks | Reference chart installs with Helm 4's defaults (no `--server-side=false`); `kubectl apply --server-side` works; cert-manager + CloudNativePG corpus green; SSA fuzz green |
| **M4: Snapshots + faults (L1)** | Snapshot/fork, `FaultSchedule`, all injection points, replay, reports | Scenario fork < budget; fault replay identical across runs; example BDD suite with chaos |
| **M5: Turso** | Turso Postgres + SQLite, `Database` CRD, image substitution, its fault injection point | Reference app on Turso |
| **M6: Multi-cluster + T3** | Cross-cluster networking/partitions, RBAC, NetworkPolicy, StorageClass | Multi-cluster failover example; RBAC conformance subset |
| **M7: Public alpha** | Docs, GitHub Action, helpers, published compatibility dashboard | External users run it in CI |
| **Research tracks** | L2 workload determinism, lazy pulling, object-storage-backed snapshots and volumes | Spikes with ADRs |

### 12.1 Known gaps and open items

Deliberate deferrals and emulation gaps are tracked as GitHub issues labelled [`known-gap`](https://github.com/maikdotfi/kubemu/issues?q=is%3Aissue+is%3Aopen+label%3Aknown-gap), one per area (API server, admission webhooks, validation, CRDs, controllers, kubelet, images, networking, streaming, ingress, testing and CI). When a step leaves something out, add it to its area's issue rather than here.

### 12.2 M3 work plan (done)

M3's exit criteria (§12) in priority order. Each step drafts its ADR (next free number) and gets it signed off before implementing (AGENTS.md), lands with its own DST clients, oracle ops and CI checks, and marks itself done here. What it leaves out goes to the `known-gap` issues. Steps run one at a time.

What the corpus needs, from the release manifests (cert-manager v1.19.1, CloudNativePG 1.27.1):
- **Both:** CRDs with structural schemas and list types; ClusterRoles, Roles and bindings; a validating and a mutating webhook whose CA the operator injects itself; Leases for leader election; controllers running in pods with client-go's in-cluster config (HTTPS to the `kubernetes` Service, a ServiceAccount token, the CA from `kube-root-ca.crt`). Neither uses conversion webhooks.
- **cert-manager:** 6 CRDs, no CEL rules; leader-election Roles in `kube-system`; cainjector patches `caBundle`s and watches `APIService`s; the Helm chart's `startupapicheck` Job creates a Certificate with `dryRun`.
- **CloudNativePG:** 10 CRDs with 29 CEL `x-kubernetes-validations` (including transition rules such as `oldSelf == self`); the operator creates Pods, PVCs, Jobs, Services, Secrets, PDBs, Roles and ServiceAccounts itself, and reaches instance pods by pod IP.

Steps:
1. **Server-side apply with managed fields.** **Done** ([ADR 0025](docs/adr/0025-server-side-apply.md)): `kubemu-ssa` ports structured-merge-diff v6; the reference chart installs with Helm 4's defaults; `kubectl apply --server-side` and `kubectl diff` work; the `ssa` oracle op fuzzes it in CI.
2. **CRDs.** **Done** ([ADR 0026](docs/adr/0026-runtime-crd-schemas.md)): custom resources with validation, defaulting, pruning, SSA and CEL rules (vendored cel-core); cert-manager's and CloudNativePG's CRDs install and `testing/corpus/crds/compare.sh` matches kind on their documented objects.
3. **In-cluster API access.** **Done** ([ADR 0027](docs/adr/0027-in-cluster-api-access.md)): per-cluster CA and HTTPS, signed ServiceAccount tokens, the `kubernetes` Service's endpoints, Leases, PodDisruptionBudgets with evictions, RBAC stored but not enforced; `scripts/real-pod-check.sh` runs a client-go program in a pod.
4. **Admission webhooks and cert-manager.** **Done** ([ADR 0028](docs/adr/0028-admission-webhooks.md)). Done: both configuration kinds with upstream's defaults and validation; matching (rules, selectors, matchConditions); a resumable write pipeline for every operation that suspends on `Reply::Admission` and continues with `Api::resume`; the shell's HTTPS client off the API lock; DST webhook servers that allow, deny, patch, warn, time out and fail; the oracle's `admission` and `webhook-match` ops. `RuntimeDefault` seccomp runs unconfined with a warning ([ADR 0029](docs/adr/0029-runtime-default-seccomp.md)), so cert-manager's pods start.
   APIServices are served as stored objects, not aggregated ([ADR 0030](docs/adr/0030-apiservices-stored-not-aggregated.md)), with an `Available` controller and an `apiservice` oracle op, so cainjector can start.
   The corpus run found and fixed: server-side apply dropped empty structs such as a CRD's `subresources.status: {}` (no `/status`), `PartialObjectMetadata` responses were not served (metadata informers), and the garbage collector deleted objects owned by custom resources. `scripts/cert-manager-check.sh` is the `testing/corpus/cert-manager` case, in CI's `cert-manager` job (`mise run cert-manager`): `helm install` with Helm 4's defaults, startupapicheck passes, a self-signed and a CA issuer issue Certificates whose Secrets verify, a webhook-rejected object is refused, `helm uninstall` leaves nothing of the release.
5. **CloudNativePG and M3's exit.** **Done** ([ADR 0031](docs/adr/0031-cloudnative-pg-corpus.md)). A `testing/corpus/cloudnative-pg` case and CI job: the operator installs, a three-instance `Cluster` becomes ready, `psql` through its `-rw` Service writes a row that a replica reads, a switchover and a deleted primary pod recover, the Cluster's deletion leaves nothing. Fix what it finds (most likely in PDBs, Jobs, pod-level API use and events). Then mark M3 done: README status, §5 and §12 brought up to date, and the cert-manager and CloudNativePG cases' budgets measured in `testing/bench`.
   The first run found, and this step fixed: HTTPS probes (as the kubelet, unverified); the operator's serving certificate as its webhooks' `caBundle` (Go's identical-leaf rule); `emptyDir`s `0777` with `fsGroup`, provisioned volumes `0777`; youki's executable check wanting the others execute bit (runc's rule now), with start errors in `terminated.message`; the bridge's MAC changing as pods came and went, which cut pods off the gateway for about 35 s (now fixed per pod CIDR). `scripts/cloudnative-pg-check.sh` is the `testing/corpus/cloudnative-pg` case, in CI's `cloudnative-pg` job (`mise run cloudnative-pg`). Both corpus cases' budgets are in §4.4 and gated in their CI jobs (`mise run bench-corpus`, [`testing/bench`](testing/bench/README.md)); the reference app's budget bench now installs with Helm 4's defaults too.

## 13. Risks and mitigations

| Risk | Mitigation |
|---|---|
| Long tail of API semantics (SSA, watch edge cases) | Oracle-driven fuzzing and trace differential from M0; explicit tiers; compatibility report |
| Turso Postgres immaturity | Opt-in substitution, real Postgres escape hatch, fidelity suite, upstream contributions |
| Determinism erosion over time | Lints + determinism check on every PR; any nondeterminism counts as a bug |
| youki/libcontainer API churn | Pin versions; keep the executor trait thin; weekly update job |
| Runtime privilege and security on CI host | Per-job nspawn/microVM sandboxes; rootful only inside sandboxes |
| Scope creep toward "real Kubernetes" | Non-goals list in the README; every new resource needs a corpus case justifying it |
| Resource budgets drifting | Gating benchmarks per merge |

---

## 14. Open ADRs
ADRs live in [`docs/adr/`](docs/adr/); the accepted ones there cover M0–M2. These aren't written yet and need sign-off before their milestone starts.

| # | Decision | Status | Needed by |
|---|---|---|---|
| [0006](docs/adr/0006-turso-boundary.md) | Turso integration boundary: in-process API, connection model, how substitution is declared | Proposed, not written | M5 |
| [0009](docs/adr/0009-license-and-naming.md) | License and naming (check that "kubemu" is free on crates.io and GitHub) | Proposed, not written | M7 |
---

## 15. Definition of success for v1
- A typical app (web + Postgres + ingress + one operator) goes from `helm install` to passing BDD tests in seconds, on a small runner, alongside other clusters.
- Any failing chaos run reproduces from its seed.
- Conformance pass rate and corpus coverage are published and rising.
- Resource budgets hold on every merge.
