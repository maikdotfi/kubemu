# kubemu: foundation plan

> **kubemu** (pronounced *kube emu*) is a single Rust binary that emulates enough of Kubernetes to deploy and test real workloads (app, database, ingress, operators) across multiple clusters, in CI or locally. It uses a fraction of the resources of kind/k3s, and seeded fault injection is a first-class feature.

> **Status: M2 done (§12.3 steps 1–10).** Done: M0, plus vendored upstream OpenAPI (v1.37.3) with the generated resource table and schema arena (`kubemu-api-types`); JSON patch and strategic merge patch ported from the apiserver's Go code and differentially fuzzed against the Go oracle; the synchronous `kubemu-api` frontend (discovery, OpenAPI, CRUD/patch/watch with resourceVersion semantics, selectors, pagination, `/status`, `/binding`, `/finalize`, finalizers, namespace lifecycle); controllers (GC, namespace, ServiceAccount, Endpoints/EndpointSlice, a simulated kubelet and node) and a trivial scheduler, all under DST with end-state invariants; the HTTP shell plus `kubemu up`/`kubemu kubeconfig`, with a kubectl smoke test in CI; `kubemu-validation` (ADR 0013): quantities, every T0 defaulter, and pod/Service validation for common mistakes, all fuzzed against `k8s.io/kubernetes` itself; and `kubemu-proto` (ADR 0014): protobuf request bodies from typed clients decoded to JSON through a wire table generated from the Go types, fuzzed against Go's own protobuf round trip, so kubectl's typed commands (`create configmap|secret|namespace`, `auth can-i`) and `helm install|upgrade|uninstall --server-side=false` work (smoke-tested in CI); a client-go informer harness (`testing/informer-go`) and budget baselines (`testing/bench`: 4 MiB idle RSS, 4 ms to ready, forks under 1 µs). M2 step 1 (§12.3) is done: per-cluster pod and Service CIDRs (`--pod-cidr`, `--service-cidr`), Service cluster IPs allocated as upstream does (fuzzed against upstream's Service REST storage), the `kubernetes` Service, and pod IPs from the pod CIDR. M2 step 2a is done: `apps/v1` and `batch/v1` are served (Deployment, ReplicaSet, StatefulSet, DaemonSet, ControllerRevision, Job, CronJob) with their registry strategies, the `scale` subresource, every scheme defaulter and the validation people trip over, all fuzzed against `k8s.io/kubernetes`. M2 step 2b is done: the Deployment, ReplicaSet, StatefulSet, DaemonSet, Job and CronJob controllers, under DST and in the smoke test. M2 step 4 is done: the image store (`kubemu-image`, ADR 0005), with real pulls and rootful extraction tested in CI. M2 step 3 is done (ADR 0015): the kubelet is a pod lifecycle state machine in the core (init containers and sidecars, restart policy with CrashLoopBackOff, startup/liveness/readiness probes, `postStart`/`preStop`, graceful termination, `activeDeadlineSeconds`, upstream's pod status) over a non-blocking `WorkloadExecutor` trait, with `SimExecutor` under DST. M2 step 7 is done (ADR 0021): `kubectl logs|exec|attach|port-forward` over WebSocket and SPDY, synthetic under the sim and real under `--executor real`, in the smoke test and the real-pod check. M2 step 9 is done (ADR 0018): dir-backed PVCs (PVC, PV and StorageClass served and oracle-checked, a default StorageClass `standard`, the volume controller binding and provisioning `hostPath` PVs under `kubemu up --volume-dir`, StatefulSet claims and retention policy), under DST and in the smoke test. M2 step 5's follow-ups (c) and (d) are done: image pull secrets (the ServiceAccount's too, with upstream's pull back-off) and a startup sweep of a killed kubemu's containers, pod dirs, mounts and cgroups. M2 step 5's follow-up (a) is done (ADR 0020): env `valueFrom`/`envFrom` and Secret, ConfigMap, downward API and projected volumes, resolved in the kubelet core under DST and written atomically by the real executor, with `kube-root-ca.crt` and `serviceaccounts/token` as placeholders until TLS. M2 step 10 (exit criteria): the reference chart (`testing/corpus/reference-app`: PostgREST, Postgres with a PVC, an Ingress) installs with Helm under `--executor real` and serves traffic through the ingress in CI, `helm uninstall` leaves nothing (provisioned volume directories are now removed), and ten clusters with it fit a 4 vCPU / 8 GB runner; `helm install` to Ready is gated at 10 s (§4.4; 2.4–5.8 s measured, most of it Postgres's `initdb`). **Next agent: M3 needs ADR 0006 (Turso boundary) signed off first (§14); open review findings are in §12.4, M2's leftover gaps in §12.3 step 10.**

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

### 2.3 Cargo workspace (initial)
```
crates/
  kubemu-env            # Env traits: Clock, Rng, plus narrow effect traits as needed
  kubemu-env-real       # real implementations (tokio, syscalls)
  kubemu-env-sim        # deterministic simulation implementations
  kubemu-store          # versioned store + watch
  kubemu-api-types      # wraps k8s-openapi, schema metadata, patch strategies
  kubemu-patch          # SMP, JSON patch, merge patch, SSA (managed fields)
  kubemu-proto          # protobuf request bodies of built-in types -> JSON (ADR 0014)
  kubemu-api            # synchronous API frontend: request pipeline, discovery, admission (ADR 0011)
  kubemu-apiserver      # thin tokio HTTP shell over kubemu-api, streaming
  kubemu-controllers
  kubemu-scheduler
  kubemu-runtime        # real WorkloadExecutor: zygote protocol, youki's libcontainer (ADR 0016, 0017; the trait and SimExecutor live in kubemu-controllers, ADR 0015)
  kubemu-image          # registry client, content-addressed layer store, EROFS/overlay
  kubemu-net            # IPAM, service proxy, DNS, NetworkPolicy
  kubemu-ingress        # Ingress routing table, matching and certificate choice (core; the proxy is in kubemu-runtime, ADR 0022)
  kubemu-data           # Turso Postgres + SQLite integration
  kubemu-faults         # fault schedule model + injectors
  kubemu-snapshot
  kubemu-cli            # the single binary
testing/
  sim/                  # DST harness, seed runners, invariants
  oracle-go/            # Go harness: SMP/SSA/validation oracle, trace recorder
  oracle-fuzz/          # Rust side of differential fuzzing against oracle-go
  corpus/               # Helm charts, operators, golden tests
  conformance/          # skip lists, result tracking
  bench/                # resource and latency benchmarks
```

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
| **L1** | Seeded **fault schedule** against real workloads: pod/node kill, network partition, latency, packet loss, connection resets, DNS failure, watch delay/drop, API errors (409/429/500/timeouts), database errors and latency, disk full | M4 |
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
  - Turso wrapper (errors, latency, connection drops)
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
| Binary size | Tracked, no hard target |

Every merge runs a benchmark suite that compares results with the previous run. A regression above the threshold fails the build.

---

## 5. Kubernetes API scope (compatibility tiers)

| Tier | Contents | Milestone |
|---|---|---|
| **T0** | Discovery, OpenAPI v2/v3, Namespace, Pod, Service, Endpoints/EndpointSlice, ConfigMap, Secret, Event, ServiceAccount, Node (logical), list/watch with full resourceVersion semantics, SMP, JSON/merge patch, finalizers, ownerRefs + GC | M1 |
| **T1** | Deployment, ReplicaSet, StatefulSet, DaemonSet, Job, CronJob, Ingress + IngressClass, PVC (dir-backed), logs/exec/port-forward, probes, init containers | M2 |
| **T2** | CRDs (structural schemas, validation, defaulting, status subresource), server-side apply with managed fields, admission webhooks (validating and mutating), Leases, PodDisruptionBudget | M3 |
| **T3** | RBAC (Roles, ClusterRoles, Bindings, real authz on requests), NetworkPolicy, PV/StorageClass with dynamic provisioning, HPA (no-op or fake metrics), Gateway API | M5+ |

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
- **M5+:** StorageClass/PV dynamic provisioning, volume snapshots, then the object-storage-backed block/volume track (SlateDB or NBD over S3) for warm state across runs.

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

## 11. CI and nightly infrastructure (your server)

- **Forge and runners:** GitHub Actions with self-hosted runners on your server, or Forgejo if you want everything self-hosted. Hosted runners can handle cheap jobs like lint and unit tests.
- **Job isolation:** kubemu tests need root, namespaces, mounts and network setup, so every CI job runs in a throwaway systemd-nspawn container or a microVM on the server, never directly on the host. Each job gets fresh state and a guaranteed cleanup of netns, mounts and cgroups.
- **Reproducible toolchain:** a Nix flake pins the Rust toolchain, the Go oracle toolchain, kind (for the oracle apiserver), Helm, kubectl and the conformance binaries. The server is ideally NixOS-managed.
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

| Milestone | Scope | Exit criteria |
|---|---|---|
| **M0: Skeleton** | Workspace, `Env` traits + real/sim impls, determinism lints, store with watch, DST harness with fake clients, CI on the server, Go oracle harness for SMP | Determinism check green; DST runs 1k seeds; first differential fuzz green |
| **M1: API core (T0)** | API server, discovery/OpenAPI, T0 resources, patching, GC, `SimExecutor` | `kubectl` get/apply/delete/watch work; informer harness green; budget baselines recorded |
| **M2: Real workloads (T1)** | youki executor, image store (EROFS + shared cache), pod networking, Services, DNS, Ingress, logs/exec/port-forward, workload controllers, dir PVCs | Reference app (app + real Postgres + ingress) installs via Helm and serves traffic; within budgets |
| **M3: Turso + operators (T2)** | Turso Postgres + SQLite, `Database` CRD, image substitution, CRDs, SSA, webhooks | Reference app on Turso; cert-manager + CloudNativePG corpus green; SSA fuzz green |
| **M4: Snapshots + faults (L1)** | Snapshot/fork, `FaultSchedule`, all injection points, replay, reports | Scenario fork < budget; fault replay identical across runs; example BDD suite with chaos |
| **M5: Multi-cluster + T3** | Cross-cluster networking/partitions, RBAC, NetworkPolicy, StorageClass | Multi-cluster failover example; RBAC conformance subset |
| **M6: Public alpha** | Docs, GitHub Action, helpers, published compatibility dashboard | External users run it in CI |
| **Research tracks** | L2 workload determinism, lazy pulling, object-storage-backed snapshots and volumes | Spikes with ADRs |

### 12.1 M1 work plan

M1 follows ADRs [0010](docs/adr/0010-object-model-and-wire-format.md) (JSON objects, JSON on the wire; [0014](docs/adr/0014-protobuf-request-bodies.md) adds protobuf request bodies), [0011](docs/adr/0011-api-server-shell.md) (synchronous `kubemu-api` frontend, thin tokio shell, plain HTTP, no auth, one cluster per listener), [0012](docs/adr/0012-schema-source.md) (vendored upstream OpenAPI as the single schema source) and [0013](docs/adr/0013-validation-and-defaulting.md) (validate and default only what users observe, oracle-checked). Read them first. Suggested order, each step landing green on `mise run ci`:

1. *(Done.)* **Schemas (`kubemu-api-types`).** A `mise` task fetches upstream `api/openapi-spec` at the v1.37.x tag and commits it under `crates/kubemu-api-types/openapi/`; extend `scripts/check-k8s-pins.sh` to cover the tag. Expose the T0 resource table (GVK, plural, scope, verbs, short names), the served v2/v3 documents filtered to T0, per-path SMP metadata, and schemas for pruning. Add `k8s-openapi` (feature `v1_37`) only when code uses it.
2. *(Done.)* **Patching (`kubemu-patch`).** JSON patch and SMP in Rust, SMP metadata read from step 1. The oracle already speaks `jsonpatch` and `smp`; extend `testing/oracle-fuzz` to fuzz both.
3. *(Done.)* **Frontend (`kubemu-api`, new core crate).** The store becomes `Store<serde_json::Value>`. Typed request and response, `Status` errors, and the pipeline: decode, built-in admission, defaulting and validation, pruning with `fieldValidation`, patch, store, encode. Plus: discovery (legacy and aggregated v2) and OpenAPI responses, list with label and field selectors, full resourceVersion semantics (`resourceVersion`/`resourceVersionMatch`, `limit`/`continue`), watch cursors with bookmarks and 410, `/status` subresource, finalizers and `deletionTimestamp`, `propagationPolicy`, `generateName`. UIDs (UUIDv4) and timestamps come from `Env`. Every request goes into the event trace.
4. *(Done.)* **DST through the frontend.** `testing/sim` clients call `kubemu-api` instead of the store. Keep the existing invariants and determinism check; add API-level ones (resourceVersion monotonic, no lost watch events, GC eventually consistent).
5. *(Done.)* **Controllers (`kubemu-controllers`)** as `reconcile -> Vec<Action>` (ADR 0001): garbage collector (ownerRefs; foreground, background, orphan), namespace lifecycle, default ServiceAccount per namespace, Endpoints/EndpointSlice from Services and Pods, a logical Node, and **`SimExecutor`**: the fake kubelet that moves scheduled pods to Running/Ready after a seeded delay. All run under DST.
6. *(Done, ahead of step 5, to get real kubectl on the frontend early.)* **HTTP shell (`kubemu-apiserver`) and the binary.** Tokio, hyper and axum arrive here and in `kubemu-cli` only. In the same commit: the tokio bans in `clippy.toml` and the CI check that core crates don't depend on tokio (ADR 0001); listener binding goes through `kubemu-env-real`. Core behind a `Mutex`, called inline; watches wait on a `Notify` and stream chunked JSON. Shell tests drive real HTTP against an in-memory core. CLI: `kubemu up` (one cluster) and `kubemu kubeconfig` (`server: http://127.0.0.1:<port>`).
7. *(Done.)* **Validation and defaulting (ADR 0013).** `testing/oracle-go` imports `k8s.io/kubernetes` v1.37.3 and answers `quantity`, `default`, `validate` (through `rest.BeforeCreate` with the registry strategies) and `strategy`. `kubemu-validation` ports quantities, all T0 defaulters, and the pod and Service rules people trip over; each is fuzzed with messages compared. What is not ported is listed in `kubemu_validation::validation::UNPORTED`, for the compatibility report.
8. **Exit criteria.**
   - *(Done.)* A kubectl smoke test in CI: `get`, `apply`, `delete`, `watch` against `kubemu up` (`scripts/kubectl-smoke.sh`).
   - *(Done.)* An informer harness (client-go 1.37, default settings): `testing/informer-go` (`mise run informer`). It runs shared informers (all ConfigMaps, a label selector, one namespace, pods, namespaces) against `kubemu up --watch-log 200` while writers churn and a seeded injector fails requests, delays watches and cuts streams (both mid-stream and cleanly). It checks that caches converge on the server, that handler state matches the cache, and that resourceVersions never go backwards. The run must include watch-lists (client-go's default since 1.35), resumed watches, 410s with relists, and bookmarks.
   - *(Done.)* Budget baselines in `testing/bench` (`mise run bench`, gating in CI): idle RSS, empty-cluster-ready time, fork time. `kubemu up` now settles its controllers before serving, so "ready" means the node and default ServiceAccounts exist.

### 12.2 Known gaps after M1

For the next agent; each is a deliberate deferral.
- *(Done, ADR 0014.)* **Protobuf request bodies**: decoded by `kubemu-proto`. Still out: protobuf or CBOR *responses* (every typed client also accepts JSON), protobuf-encoded objects embedded in `RawExtension`, and a compatibility report for refused bodies (they get a `Status`, nothing more).
- **`helm install` needs `--server-side=false`**: Helm 4 defaults to server-side apply (M3).
- **kubectl's client-side validation of create-only kinds** (`kubectl create -f` of a SelfSubjectAccessReview) lists CRDs, which aren't served until M3; `--validate=false` works around it.
- *(Done, ADR 0020.)* **`serviceaccounts/token`** answers TokenRequests (`kubectl create token`) with an **unsigned** JWT (`alg: none`) carrying upstream's claims; nothing verifies it until the API server has authentication.
- **Validation is partial by design** (ADR 0013): metadata for every kind, plus the common pod and Service mistakes. Everything else is accepted unchecked and listed in `UNPORTED`. Pod updates follow upstream's `ValidatePodUpdate` (since the §12.4 follow-up); other kinds' update validation mostly reuses the create rules.
- *(Done in step 7.)* **Defaulting**: every scheme defaulter for the T0 kinds (`kubemu-validation`), and quantities canonicalized, both fuzzed against the oracle. Not ported: pod-level resource requests (deferred to `PrepareForCreate` upstream), H2C probe protocol (alpha, off).
- **Go's typed round trip is not emulated**: fields Go drops as omitempty zero values (`hostNetwork: false`, `limits: {}`) stay in kubemu's JSON. Quantities sent as JSON floats in exponent form (`1e3`) canonicalize from serde_json's float text, not the original.
- *(Done in M2 step 1.)* **Services get a `clusterIP`**, IPv4 single-stack only. NodePort and LoadBalancer Services get node ports from 30000–32767 (since the §12.4 follow-up).
- *(Done, §12.4 follow-up.)* **Server-side Table output** (`kubemu_api::table`) for every stored kind, so `kubectl get` prints upstream's columns.
- **No `managedFields`**, no server-side apply (M3; apply requests get 415).
- *(Checked in step 7 against the registry strategies, `strategy` fuzz op.)* Create-on-update is endpoints, events and services (not endpointslices); pods and endpointslices track `metadata.generation`. Still guessed: DELETE response shapes, deletecollection's response.
- **Controllers scan everything each round** (O(objects)); fine at test scale, replace with informers/work queues when benchmarks say so.
- *(Done, ADR 0020.)* **`kube-root-ca.crt`** is in every namespace, holding a fixed placeholder CA (valid, self-signed, key discarded); the API server is still plain HTTP, so in-cluster clients cannot verify or reach it over TLS. The `kubernetes` Service exists in `default` with the Service CIDR's first IP, but has no endpoints until pod networking (§12.3 step 6).
- **Single cluster per `kubemu up`**, plain HTTP, no auth (ADR 0011).
- **Informer harness is not replayable**: faults are seeded, but their interleaving with the real server is not, so a failing seed may not repeat. It runs on every merge for 20 s; long nightly runs wait for the nightly pipeline. Periodic bookmarks (once a minute) are not reached in 20 s; only `initial-events-end` bookmarks are.
- **Benchmarks gate by budget only**; RSS more than 25% over the baseline is reported, not gated, because shared runners differ by more than that. Baseline gates and a per-runner trend report wait for the self-hosted runners (ADR 0008).

---

### 12.3 M2 work plan

M2 follows ADRs [0003](docs/adr/0003-pod-networking.md) (netns+veth, per-cluster bridge, IPAM in the core), [0004](docs/adr/0004-rootful-first.md) (root is expected; only real pods need it) and [0005](docs/adr/0005-image-format.md) (plain overlay over a content-addressed layer store). Read them first. Deterministic steps come first, so they run under DST anywhere; privileged steps run in a CI job with `sudo -E` (ADR 0004). Suggested order, each step landing green on `mise run ci`:

1. *(Done.)* **Service and pod IPs (core).**
   - **CIDRs:** `kubemu up --pod-cidr --service-cidr` (IPv4, must not overlap). `Api::add_cluster` gives the `n`th cluster of a process `10.<64+n>.0.0/16` for pods and `10.<128+n>.0.0/16` for Services (`kubemu_net::ClusterNetwork`); forks keep their parent's. The `kubemu.yaml` of §9 can carry them later.
   - **Allocations are derived from the objects**, with no new resources (no `IPAddress`/`ServiceCIDR`): the IPs in use are stored Services' `clusterIPs` and live pods' `podIPs`, so snapshots and forks carry them and deleting frees them.
   - **Services** (`kubemu-api/src/services.rs`): upstream's `beginCreate`/`beginUpdate` for a single-stack cluster: `clusterIP`/`clusterIPs` normalization, carrying allocated IPs over updates, `ipFamilyPolicy`/`ipFamilies` defaulting, the requested-IP checks with the 1.37 allocator's messages, a random free IP otherwise. `kubemu-validation` ports the cluster-IP and IP-family rules, on create and update.
   - **Oracle:** the `service` op runs a create or update through upstream's Service REST storage (in-memory store, bitmap allocator) and compares status, causes and the IP fields; which free IP gets picked is not compared. The `validate` op covers the IP fields too. Known upstream panic (an update to headless under a dual-stack policy on a single-stack cluster) is tolerated where kubemu refuses it (422 from validation, or 500 from the node port step that follows).
   - **Pods:** node IPAM (`kubemu_controllers::nodeipam`, upstream's range allocator) gives each Node a `spec.podCIDR` slice of the pod CIDR (`/24`, or two bits past a CIDR smaller than `/22`; slices in use read from the Nodes), and the kubelet allocates from its node's slice when a pod starts; the slice's first host is the node's `InternalIP` (pods' `hostIP`, `hostNetwork` pods' IP) and, under the real executor, the bridge gateway. A node without a slice, or a full slice, leaves the pod Pending.
   - **The `kubernetes` Service** is created in `default` with the Service CIDR's first IP, and recreated when deleted (`kubemu_controllers::bootstrap`); its endpoints wait for TLS (§12.4).
   - **DST:** small CIDRs so allocation runs out and IPs are reused; invariant after every step: no two live objects share an IP, and each IP is inside its CIDR. Two nodes per cluster: nodes' podCIDRs are disjoint slices of the pod CIDR, each pod IP is in its node's slice, and every bound pod matches its node's selector and required affinity.
2. **Workload controllers (core).**
   - *(Done, 2a.)* **Serving `apps/v1` and `batch/v1`** from the vendored schemas: Deployment, ReplicaSet, StatefulSet, DaemonSet, ControllerRevision, Job, CronJob, with `/status`, and `/scale` (an `autoscaling/v1` Scale over `spec.replicas`, through the owner's own update) for Deployments, ReplicaSets and StatefulSets. Strategies as upstream: status reset on create, `metadata.generation` bumped by spec changes (and a Deployment's annotations), a DaemonSet's `templateGeneration` in its `deprecated.daemonset.template.generation` annotation, a Job's generated selector and pod labels, and a DELETE of a Job without a propagation policy orphans its pods (batch/v1's default). Every scheme defaulter (pod templates get the pod spec's, without `SetDefaults_Pod`; claim templates the PVC's), fuzzed with the `default` op. Validation in `kubemu_validation::workloads`: selectors (shape, empty, matching the template, immutable), the pod template, replica counts, rollout strategies, StatefulSet policies and service name, Job completion modes, restart policies, replacement policy and generated selectors, CronJob names and job templates, with upstream's update quirks; the `workload` fuzz op compares creates and updates with `rest.BeforeCreate`/`BeforeUpdate`. What is not ported is in `UNPORTED` (notably Job template immutability, and whether a well-formed CronJob `timeZone` exists).
   - *(Done, 2b.)* **Workload controllers** in `kubemu-controllers`, ported from upstream `pkg/controller/` (v1.37.3) as `reconcile -> Vec<Action>`, registered in `standard()`. Shared helpers in `workload` (controller refs and adopt/release claiming, selectors, readiness and availability, `pod_from_template`, `template_hash`: FNV, deliberately not upstream's hash). No upstream "expectations" or slow-start batching: every round reads a consistent view. No Events.
     - **ReplicaSet** and **Deployment**: `<name>-<hash>` ReplicaSets, revision annotations and history, rolling update (maxSurge/maxUnavailable), Recreate, proportional scaling, `revisionHistoryLimit`, Available/Progressing conditions with the deadline requeue. A Deployment `/status` update keeps the request's annotations, so the revision annotation is written without a generation bump (my reading of upstream, not verified against it).
     - **StatefulSet**: ordinal pods with hostname/subdomain, OrderedReady and Parallel, `ordinals.start`, ControllerRevisions with collision count and history, RollingUpdate (partition, maxUnavailable) and OnDelete. Claim templates become pod volumes, their PVCs created before the pods; `persistentVolumeClaimRetentionPolicy` through owner references (step 9).
     - **DaemonSet**: one pod per eligible node (nodeSelector, required node affinity, taints and tolerations, upstream's default tolerations), pods pinned with `matchFields metadata.name`, ControllerRevisions, RollingUpdate (maxUnavailable and maxSurge) and OnDelete, failed pods replaced. *(Fixed: `kubemu-scheduler`'s `misfit()` now checks required node affinity with the DaemonSet controller's `node_matches`, so daemon pods land on their node.)*
     - **Job**: parallelism/completions, NonIndexed and Indexed (index annotation and label, hostname, `JOB_COMPLETION_INDEX`), backoffLimit (OnFailure restarts included) with upstream's backoff delay (10 s doubling, capped at 10 min), activeDeadlineSeconds, suspend/resume, ttlSecondsAfterFinished, `podReplacementPolicy: Failed`, the `job-tracking` finalizer with `uncountedTerminatedPods` (one step per round). Not ported: podFailurePolicy, successPolicy, backoffLimitPerIndex, managedBy. `SimKubelet` now finishes pods whose restartPolicy is not Always after a seeded 1–5 s (Succeeded; `kubemu.dev/sim-exit-code` makes them fail, or crash-loop under OnFailure); Always pods draw nothing new, so old seeds are unchanged.
     - **CronJob**: schedules via `kubemu_validation::cron` (a port of robfig/cron v3's standard parser, checked against it on 10k schedules; validation now reports upstream's schedule and `timeZone` errors, fuzzed with the `workload` op), Allow/Forbid/Replace, suspend, startingDeadlineSeconds and the >100 missed-runs rule, history limits, requeue at the next run. Time zones: UTC only; any other zone is never scheduled, as upstream treats a zone it cannot load.
     - **Tests and DST:** controller unit tests drive a `Manager` with `SimKubelet` on `SimEnv` (rollouts checked step by step: surge, availability, Recreate never overlapping, ordinal order). `testing/sim` clients create, roll, scale, suspend and delete every workload kind with every propagation policy; settled invariants: Deployments, StatefulSets and DaemonSets rolled out, ReplicaSets own exactly their replicas, Jobs finished with nothing active, no template pod without its controller. CronJobs are suspended when clients stop. Smoke test: `rollout status|history|undo`, `set image`, a Job running to completion.
3. *(Done, [ADR 0015](docs/adr/0015-pod-lifecycle-and-executor.md).)* **Pod lifecycle in the core.** `kubemu_controllers::kubelet::Kubelet` decides everything, following upstream `pkg/kubelet` (v1.37.3), and drives a `WorkloadExecutor` (`kubelet::executor`): commands that return at once (create sandbox, start container, stop with grace, run handler, remove sandbox) and a relist (`observe`, `next_change`).
   - **Lifecycle:** init containers one at a time, sidecars (`restartPolicy: Always` init containers) gating the next one on their startup; app containers together; restart policy with CrashLoopBackOff (first restart at once, then 10 s doubling to 5 min, reset after 10 min of running: my reading of `flowcontrol.Backoff`, not oracle-checked); startup, liveness and readiness probes with thresholds; `postStart` and `preStop` (`sleep` in the core); graceful termination within `deletionGracePeriodSeconds` (at least 2 s after a `preStop`), the forced delete only once nothing runs; `activeDeadlineSeconds` (`DeadlineExceeded`); terminal pods' sidecars stopped and sandbox removed.
   - **Status:** upstream `getPhase`, the four kubelet conditions (readiness gates included), container statuses with `state`/`lastState`/`restartCount`/`started`/`ready`, written only on change. A kubelet meeting a pod it never ran (a fork) treats it as a node reboot: containers restart with `lastState` `Unknown`, init containers of initialized pods are not rerun.
   - **`SimExecutor`** (`kubelet::sim`): seeded sandbox start (100–1000 ms) and run times, every effect at least 1 ms later; annotations `kubemu.dev/sim-exit-code`, `kubemu.dev/sim-exit.<container>` (crash loops), `kubemu.dev/sim-fail-handlers` (`web:readiness,...`) and `kubemu.dev/sim-ignore-sigterm`.
   - **DST:** bare pods get init containers and sidecars, readiness probes (half failing), crash loops, short grace periods with `preStop`; invariants after every step and every settle: no app container runs before its init containers finished, restart counts never go down, a pod whose readiness probe fails is never Ready; settled Endpoints list exactly the Ready pods.
   - **Not done:** no oracle op (kubelet logic is unexported upstream; unit tests encode upstream behaviour instead, the trace differential against kind will check it), no Events, no ephemeral containers or in-place resize; the per-probe random start offset is not modelled. Step 5 must wake `kubemu up`'s controller loop when the real executor reports a change.
4. *(Done.)* **Image store (`kubemu-image`, ADR 0005).** Registry client (anonymous and token auth, multi-arch index), content-addressed blob and layer store with a version file, layer extraction with whiteouts. Unit-tested on local OCI-layout fixtures; a real pull runs in CI.
   - **Interface:** `ImageStore::ensure(image, pullPolicy, credentials)` (Always/IfNotPresent/Never) returns an `Image` (repo digest for `imageID`, manifest and config digests, the config's user, env, entrypoint, cmd, workdir); `rootfs(image, dir)` creates `dir/{upper,work,rootfs}` and returns the lower layers (topmost first) and overlay mount options; `remove_rootfs`. Mounting is step 5's. Errors map to the kubelet's `InvalidImageName`, `ErrImageNeverPull` and `ErrImagePull`.
   - **Layout** (`OverlayStore`): `version` (`{"version":1,"layerMode":...}`), `blobs/sha256/`, `layers/sha256/<diffID>/`, `refs/<reference>` (repo and manifest digest), `tmp/`. Every write goes to `tmp/` (names from `Env::rng`) and is renamed into place; blobs are checked against size and digest, layers against the config's diffIDs. Nothing is deleted yet (no prune). A layer used twice in one image is mounted once, at its topmost place.
   - **Sources:** `Registry` (blocking `ureq` with rustls from `kubemu-env-real`'s `http` feature, so callers use `spawn_blocking`; anonymous, Basic and bearer tokens cached per repository and user; redirects drop `Authorization` across hosts; Docker Hub names normalized as Docker does) and `OciLayout` (an OCI image-layout directory: air-gapped preloads and the test fixtures, built in code). `auth::credentials_from_docker_config` reads `.dockerconfigjson`/`.dockercfg` by host; the kubelet's wildcard and path-scoped keys are not supported. Schema 1 manifests, foreign layers and non-image artifacts are refused. Platform matching follows containerd (aliases, `arm64/v8`, older `arm` variants).
   - **Extraction:** gzip (multi-member), zstd (multi-frame) or plain tar, detected by magic bytes. Whiteouts become 0:0 character devices, opaque markers an `overlay.opaque` xattr, aufs `.wh..wh.*` entries are dropped. `..`, and paths through a symlink or non-directory, are refused; symlinks are never followed. Rootful mode (as root, ADR 0004) keeps ownership, device nodes, all `SCHILY.xattr`s and uses `trusted.overlay.opaque`; **unprivileged mode** (tests, non-root hosts) drops ownership and device nodes, keeps `user.*` xattrs and uses `user.overlay.opaque` (mount with `userxattr`, which `Rootfs::overlay_options` adds). A store keeps one mode; opening it in the other is an error.
   - **Host requirements:** the store must not be on overlayfs (it refuses 0:0 character devices for whiteouts, as for Docker's own store), so tests use the system temp dir, not `target/`. Overlay mount data is one page: about 35 layers at the default path; deeper images need `lowerdir+` (Linux 6.8+) in step 5.
   - **Tests:** unit tests for references, manifests, platforms, auth and decompression; `tests/oci_layout.rs` pulls fixtures through the store (multi-arch, policies, corrupt blobs, wrong diffIDs, path escapes, replaced entries, mode mismatch). Ignored tests for root (ownership, devices, `trusted.*` xattrs) and the network (`registry.k8s.io/pause:3.10`: anonymous with a redirect; `ghcr.io/containerd/busybox:1.36`: anonymous bearer token, then by digest) run in CI's `privileged` job with `sudo -E` (`mise run image`).
   - **Not yet:** the deterministic parts (`reference`, `manifest`, `auth`, `digest`) live in this shell crate; move them to a core crate when the kubelet needs them (step 3/5; pull secrets did not: the kubelet hands the executor Docker configs and the executor matches the registry). Basic auth is tested only against a loopback stand-in registry (step 5's follow-up (c)), no token-auth private registry; no pull progress or parallel layer downloads, no `kubemu` prune command.
5. *(Done, ADRs [0016](docs/adr/0016-zygote.md) and [0017](docs/adr/0017-container-runtime.md).)* **Real executor (`kubemu-runtime`).** `kubemu up --executor real [--state-dir DIR]` (default `/var/lib/kubemu`) runs pods as containers; `--executor sim` stays the default. Without root, or with the state dir on overlayfs, it fails at startup (ADR 0004).
   - **Zygote** (`kubemu_env_real::zygote`): forked in `main()` before tokio, only in real mode; refuses to start if the process already has threads. One `SOCK_SEQPACKET` socketpair, fds by `SCM_RIGHTS`, one short-lived worker per request, subreaper reporting every container exit; when the main process goes away it kills its children and runs a cleanup request (pod dirs, mounts, libcontainer state, cgroups). Unprivileged protocol test: `cargo test -p kubemu-env-real --features zygote --test zygote`.
   - **Executor** (`kubemu_runtime::RealExecutor`): commands return at once and run on tokio tasks; forking work goes to the zygote's workers. Sandbox = net, IPC and UTS namespaces pinned under the pod dir, `lo` up, hostname, `/etc/hosts`, `hostname`, `resolv.conf` (cluster DNS since step 6). Containers: `kubemu-image` pull (with the pod's pull secrets, follow-up (c)), overlay rootfs (`lowerdir+` past one page of options), OCI config from `spec` (containerd's defaults: caps, masked and read-only paths, image entrypoint/cmd/env/user/workdir merged with the container's, `$(VAR)` expansion, users from the image's `/etc/passwd`), libcontainer as the zygote's child, own mount and PID namespace, cgroup `kubemu-<pid>/<uid>/<id>` without limits (made `threaded` under a threaded root, as in Amp orbs). Exit codes from the zygote (128 + signal); stop is SIGTERM then SIGKILL after the grace period through a pidfd. Logs in the CRI format under `<state>/clusters/<cluster>/logs/<ns>_<pod>_<uid>/<container>/<restartCount>.log`, split at 16 KiB. Handlers: `exec` (libcontainer tenant), `httpGet` (200–399) and `tcpSocket` from the host to the pod IP (since step 6) or the given host. Volumes: `emptyDir`, and `hostPath` (`DirectoryOrCreate` created), which is how ADR 0018's claim volumes arrive. The node reports `containerRuntimeVersion: kubemu://real`.
   - **Wake-up:** `run_controllers` also waits on the executor's `Notify`, so container exits and probe results reach the kubelet at once (ADR 0015's follow-up); `next_change` is a 5 s safety net.
   - **Fails loudly** with `CreateContainerConfigError`: volume types other than those above and ADR 0020's, `subPathExpr`, non-`Unconfined` seccomp, `shareProcessNamespace`. gRPC and HTTPS handlers fail as unsupported. OOM kills are reported as `Error`.
   - **Privileged CI:** `scripts/real-pod-check.sh` (`mise run real-pods`, the `privileged` job): busybox run to Succeeded with its CRI log, a failing exit code, httpGet/tcpSocket readiness and liveness, a shared emptyDir, SIGKILL after the grace period, `CreateContainerConfigError`, and nothing left (pod dirs, mounts, cgroups, zygote) after deletion and shutdown.
   - **Config from the API (follow-up (a), [ADR 0020](docs/adr/0020-config-volumes-and-env.md)).** The kubelet core (`kubelet::config`) resolves `env` (`value` with `$(VAR)`, `configMapKeyRef`, `secretKeyRef`, `fieldRef`, `resourceFieldRef` with node allocatable as the default limit, `optional`) and `envFrom` (prefix) as upstream's `makeEnvironmentVariables`, expands `command`/`args`, and turns a missing source or key into `CreateContainerConfigError` with upstream's message, retried every second. It resolves the files of `secret`, `configMap`, `downwardAPI` and `projected` (`serviceAccountToken`, `configMap`, `secret`, `downwardAPI`) volumes with `items`, `defaultMode`, `mode`, `optional` and `fsGroup`; a missing source keeps the sandbox from being created. The `WorkloadExecutor` trait (amending ADR 0015) hands `create_sandbox` the files and `update_volume` changed ones; `start_container` gets a literal env. `RealExecutor` mounts a tmpfs per volume and writes it with upstream's atomic writer (`..<ts>` dirs, `..data` swapped by rename, top-level symlinks), mounts it read-only, and binds `subPath`s into the current `..<ts>`, so they keep their content. Projected tokens are minted by the kubelet and refreshed at 80% of their lifetime. The API server mounts `kube-api-access-*` (ServiceAccount admission, opt out with `automountServiceAccountToken`), publishes `kube-root-ca.crt` (`rootca` controller), serves `serviceaccounts/token`, and merges a Secret's `stringData`. **DST:** pods with ConfigMap env (optional or not), `envFrom`, ConfigMap and downward API volumes; once settled, every ConfigMap is changed and the run settles again, then every live sandbox's files must equal what its sources resolve to (with update delivery disabled, 6 of 20 seeds fail), started containers' env is literal and expanded, and a pod stuck in `CreateContainerConfigError` must have its key really missing. **Privileged CI:** env, `..data` layout, modes, read-only mounts, a ConfigMap update reaching the mounted file but not a `subPath`, a missing key's error, `kubectl create token`. **Not yet:** Service env vars (`enableServiceLinks`), `fileKeyRef`, `clusterTrustBundle`/`podCertificate` projections, `subPathExpr`; updates reach files on the next kubelet round, faster than upstream's sync period.
   - **Image pull secrets (follow-up (c)).** The ServiceAccount admission gives a pod without `imagePullSecrets` its ServiceAccount's, as upstream. The kubelet core (`kubelet::config::pull_secrets`) resolves them at each start, as `getPullSecretsForPod` and `MakeDockerKeyring`: a missing Secret is skipped (upstream logs a warning and pulls without it; kubemu has no Events), a Secret counts only with its type's key (`kubernetes.io/dockerconfigjson` and `.dockerconfigjson`, `kubernetes.io/dockercfg` and `.dockercfg`). `start_container` gets their Docker configs (amending ADR 0015's trait); `RealExecutor` reads the credentials for the image's registry with `kubemu_image::auth::pull_credentials`, tries each match in turn and pulls anonymously when none matches; an unreadable config fails the pull. A failed pull (`ErrImagePull`) is now retried, as upstream's image back-off: 10 s doubling to 5 min (per container, upstream per image and pod), `ImagePullBackOff` with `Back-off pulling image "…": ErrImagePull: …` in between, the same attempt restarted so `restartCount` stays. **DST:** `SimExecutor` refuses images on `private.kubemu.test` unless a pull secret has an entry for it; bare pods use it with secret `pull-0` (credentials for it), `pull-1` (another registry) or `pull-2` (never created), all created only once clients stop, so pods sit in back-off and must be retried: once settled, a pod on that registry that is not running must have no credentials for it. **Privileged CI:** a loopback registry needing Basic auth (`scripts/basic-auth-registry.py`, serving busybox's manifest from the store): the pod's pull fails while its secret is missing, and it runs once `kubectl create secret docker-registry` made it. **Not yet:** the kubelet's wildcard and path-scoped config keys, credential provider plugins, `imagePullCredentialsVerificationPolicy`.
   - **Startup sweep (follow-up (d)).** `kubemu_runtime::sweep`, before the zygote starts: cgroups `kubemu-<pid>` whose PID is not a running `kubemu*` process (or is this one, reused) have what still runs in them SIGKILLed and are removed; the cluster directory (`<state>/clusters/<cluster>`) records its owner's PID in `owner`, and when that kubemu is gone its pod dirs (mounts under them unmounted first) and libcontainer state are removed. A cluster directory whose owner still runs is refused with a hint to pass another `--cluster` or `--state-dir`: before, two such processes silently removed each other's pods on exit. The zygote still cleans up after a normal exit or after the main process alone is killed; the sweep covers both being killed. **Privileged CI:** a kubemu and its zygote killed with SIGKILL leave a running container, its pod dir, mounts and cgroup; the next start in that state dir removes them all and its links, and the running first kubemu's cgroup stays. The check's zygote waits now follow this run's zygote by PID, so another kubemu on the host (a concurrent `reference-app` check) no longer fails it.
   - **Follow-ups:** (a) *(done, above)*; (b) *(done in step 10)* sweeping claim-volume directories no PV references (ADR 0018); (c) *(done, above)* image pull secrets; (d) *(done, above)* a startup sweep of a killed kubemu's pod dirs, mounts and cgroups; (e) `RuntimeDefault` seccomp needs the C `libseccomp` (libcontainer's `libseccomp` feature).
6. *(Done.)* **Pod networking (`kubemu-net`, ADR 0003).** Only with `--executor real`; simulated pods keep their allocated IPs without interfaces.
   - **Core** (`kubemu-net`, `kubemu-controllers::network`): `proxy::plan` turns Services and EndpointSlices into bridge addresses (every cluster IP) and TCP listeners (`clusterIP:port`; `0.0.0.0:nodePort` for NodePort and LoadBalancer Services that have `spec.ports[].nodePort`) with their ready backends; `proxy::pick` picks a backend at random per connection. `dns::answer` answers `<svc>.<ns>.svc.cluster.local` (`A` for cluster IPs, headless Services' ready endpoints and `<hostname>.<svc>...`, `CNAME` for ExternalName; NODATA, authoritative NXDOMAIN) with hickory-proto and says *forward* for other names; `dns::pod_resolv_conf` follows `dnsPolicy` (`ClusterFirst`, `Default`, `None`) and `dnsConfig`, with `ndots:5`. `ServiceProxyController` hands a new plan to a `Dataplane` only when a Service or slice changed. `links` names host objects after the process's PID.
   - **Host** (`kubemu-env-real::netlink`, `kubemu-runtime::network`): blocking rtnetlink (`netlink-packet-route`); nftables messages encoded by hand (`rustables` needs libclang to build). Bridge `kmu<pid>` with the pod CIDR's first host; per pod a veth `kmu<pid>v<n>` on the bridge and `eth0` in the pod netns with the pod IP and a default route via the gateway, created by the zygote worker that makes the sandbox. Probes go from the host to the pod IP, as the kubelet's. Table `kubemu-<pid>` masquerades the pod CIDR leaving through other links and accepts forwarding to and from the bridge; `ip_forward` is turned on. DNS on `gateway:53/udp`, forwarding to the host's first `nameserver`.
   - **Cleanup:** the zygote's close request removes this PID's links and table. At startup, links and tables whose owner PID is this one or not a running `kubemu*` process are removed, so concurrent `kubemu up`s leave each other alone. A host address already inside the cluster's CIDRs (another kubemu with the default CIDRs) fails startup with a hint to pass `--pod-cidr`/`--service-cidr`.
   - **Privileged CI** (`scripts/real-pod-check.sh`): a pod reaches another by pod IP, and a Service by cluster IP, FQDN and short name; an unknown name is NXDOMAIN; the pod's `resolv.conf`; a NodePort from the host; a dead kubemu's `kmu*` link swept; a second `kubemu up` with its own CIDRs leaves the first's bridge alone; no `kmu<pid>*` link after shutdown.
   - **Not yet:** UDP/SCTP Service ports, DNS over TCP, `SRV`/`PTR`/pod records, `sessionAffinity`, `externalTrafficPolicy`, `hostPort`, endpoints of the `kubernetes` Service, egress opt-out per cluster, a check that egress reaches the internet. Default CIDRs are still per process, not per host.
7. *(Done, [ADR 0021](docs/adr/0021-streaming.md).)* **Streaming.** `kubectl logs` (`-f`, `--previous`, `--tail`, `--since`, `--timestamps`, `--limit-bytes`, `-c`), `exec`, `attach` and `port-forward` over the protocols kubectl 1.37 uses: WebSocket (`v5.channel.k8s.io`/`v4.channel.k8s.io`; port-forward as SPDY tunnelled in WebSocket) by default, plain SPDY/3.1 as the fallback.
   - **Core (`kubemu_api::stream`):** the four pod subresources from the vendored spec; a request returns `Reply::Stream` or upstream's `Status` (option validation as `ValidatePodLogOptions`, container choice as `validateContainer`, the log instance as the kubelet's `validateContainerLogStatus`, `Upgrade request required`, no TTYs); the CRI log filter (`LogWriter`, `tail_start`) ported from `k8s.io/cri-client/pkg/logs`.
   - **Shell (`kubemu-apiserver`):** HTTP upgrades through hyper, WebSocket through `tokio-tungstenite`, a SPDY/3.1 server session of its own (`spdy.rs`); exit codes as a `NonZeroExitCode` Status on the error channel; `follow` re-reads the file and ends once the core says the instance stopped. Streams come from a `PodStreams` trait.
   - **Executors:** `kubemu_runtime::RealStreams` reads the CRI log files, runs exec through libcontainer's tenant with pipes (exits reported by the zygote), attaches through the log copiers and a stdin pipe for `stdin: true` containers (`stdinOnce` honoured), and port-forwards to `localhost:<port>` in the pod's netns. Under the sim, `SimStreams` is synthetic and says so: lifecycle log lines, exec builtins (`echo`, `cat`, `true`, `false`, `hostname`, `sh -c 'exit N'`; anything else exits 127), echoing attach and port-forward.
   - **Tested:** kubectl 1.37's own clients in `scripts/kubectl-smoke.sh` (sim) and `scripts/real-pod-check.sh` (real pods), both transports each. **Not done:** TTYs (`exec -t`, `attach -t`), the WebSocket v4 port-forward protocol, `pods/proxy`.
8. *(Done, [ADR 0022](docs/adr/0022-ingress-proxy-and-tls.md).)* **Ingress.** `kubemu up --ingress-port PORT` (`0`: a free port, printed) serves HTTP and HTTPS on one host port per cluster, under either executor.
   - **Served:** `networking.k8s.io/v1` Ingresses (`/status`, `ing`) and IngressClasses from the vendored schemas, with the registry strategies (status reset on create, generation on spec changes, status and spec updates keeping each other), every scheme defaulter, and validation in `kubemu_validation::networking` (defaultBackend or rules, rule hosts and wildcards, no IP hosts, pathType and the path sequences Exact and Prefix refuse, backends, TLS hosts and secret names, class name and annotation, load balancer status; IngressClass controller, immutable, and parameters; upstream's update allowances), fuzzed with the `networking` op through `rest.BeforeCreate`/`BeforeUpdate` and the status strategy. Not ported: upstream's warnings.
   - **IngressClass:** every cluster starts with IngressClass `kubemu` (controller `kubemu.dev/ingress`), marked default, and the API runs `DefaultIngressClass`, so charts that set no class are served, as on kind with ingress-nginx. kubemu owns Ingresses naming a class with its controller (by `spec.ingressClassName` or the deprecated annotation), or naming none while the default class (the newest marked one) is kubemu's; others are left alone, so ingress-nginx runs as a normal workload. To give it class-less Ingresses, remove the default annotation from `kubemu` and mark its class default.
   - **Core** (`kubemu-ingress`, a core crate now; `kubemu_controllers::ingress`): the routing table from Ingresses, classes, Services, EndpointSlices and Secrets. Exact host, then a one-label `*.` wildcard, then host-less rules, without falling back once a host matched; longest path first, Exact before Prefix; Prefix by whole path elements, trailing slash ignored; ImplementationSpecific is Prefix; on conflicts the oldest Ingress wins; else the oldest `defaultBackend`, else 404. Backends are a Service port (number or name) resolved to ready endpoints, one picked per request; pods directly, not through the cluster IP. Certificates per SNI name (exact, wildcard, then a TLS entry without hosts) from `tls.crt`/`tls.key`. The controller hands the table over only on change and writes `status.loadBalancer.ingress[].ip` (the bound address, `127.0.0.1` for a wildcard bind), clearing only a status it wrote.
   - **Shell** (`kubemu_runtime::ingress`): hyper 1 and tokio-rustls (ring), HTTP/1.1, a first byte of `0x16` means TLS; no certificate for a name fails the handshake. `X-Forwarded-*` headers, upgrades passed through. kubemu's own answers carry `X-Kubemu-Ingress`/`X-Kubemu-Backend`: 404 (no route), 503 (no ready endpoint, `resource` or `ExternalName` backends), 502/504 (backend failed or timed out). **Under `--executor sim`** routes are matched but nothing is dialled: a matched request answers 503 naming the endpoint it would have used.
   - **DST:** an ingress client (Ingresses of kubemu's class, of none, of an `nginx` class that comes, goes and is sometimes the newer default); after every step the table is checked against the store without its own logic (owns exactly the right Ingresses, every rule's Ingress is the oldest owned one with that host, path and type, endpoints are exactly the Service's ready slice addresses); once settled the applied table equals the store's and only owned Ingresses carry kubemu's status. Smoke: default class, defaulting, status, routing by host and path, default backend, TLS from a Secret, all as sim 503s. Privileged CI (`scripts/real-pod-check.sh`): requests through the ingress port reach real pods by host, by path and over TLS.
   - **Not yet:** HTTP/2 to clients, ssl-redirect, TLS passthrough, ingress-nginx annotations (rewrites, auth, limits), Gateway API, fault hooks in the proxy (§3.3), one port per cluster once `up` runs several.
9. *(Done, [ADR 0018](docs/adr/0018-dir-backed-volumes.md).)* **Dir-backed PVCs.** PVCs bound to per-cluster directories, access modes in metadata only (§8).
   - **Served:** PersistentVolumeClaims and PersistentVolumes (with `/status`) and `storage.k8s.io/v1` StorageClasses from the vendored schemas, with the registry strategies (status reset on create, a PV's `lastPhaseTransitionTime`), every scheme defaulter, and validation in `kubemu_validation::storage` (access modes, storage requests, claim immutability with upstream's exceptions, PV sources and capacity, StorageClass provisioner, policies and immutable fields; claim templates of StatefulSets too). The `storage` fuzz op compares creates and updates with `rest.BeforeCreate`/`BeforeUpdate`. What is not ported is in `UNPORTED`.
   - **Admission:** `DefaultStorageClass` and the `pvc-protection`/`pv-protection` finalizers. Every cluster starts with StorageClass `standard` (default, provisioner `kubemu.dev/dir`, Delete, Immediate).
   - **`kubemu_controllers::volume`:** static binding (pre-bound, then the smallest matching volume), provisioning `pvc-<uid>` as `hostPath` `<volume root>/pvc-<uid>` with `DirectoryOrCreate`, Released/Delete/Retain, Lost, protection finalizers. `kubemu up --volume-dir` (default a per-process temp dir) sets the root as `<dir>/<cluster>`; the core never touches it. The scheduler leaves pods with missing or unbound claims Unschedulable; the kubelet creates the sandbox only once claims are bound and passes the executor the pod with claim volumes replaced by the PV's `hostPath`. The real executor (step 5) already creates `DirectoryOrCreate` directories on mount, and since step 10 the shell removes those no PV references.
   - **StatefulSets** create their claims before the pods and carry out `persistentVolumeClaimRetentionPolicy` through owner references, as upstream.
   - **DST:** a storage client (claims of the default and a static class, static PVs), StatefulSets with claim templates and retention policies; invariants after every step (one claim per volume and vice versa, Bound claims point at volumes that point back, provisioned paths under the cluster's root) and once settled (provisioned claims Bound, no Bound volume without its claim). Smoke: a PVC binds to a provisioned PV.
10. *(Done.)* **Exit criteria.** A reference chart (app + real Postgres + ingress) installs with Helm and serves traffic through the ingress in CI; `kubectl logs|exec|port-forward` in the smoke test; the §4.4 budgets measured for it in `testing/bench`.
   - *(Done.)* **The reference chart** [`testing/corpus/reference-app`](testing/corpus/reference-app): PostgREST (`postgrest/postgrest:v12.2.12`, an init container waiting for the database) serving a Postgres 17 StatefulSet (`postgres:17.6-alpine`, a claim from `volumeClaimTemplates` with retention `Delete`, an init script from a ConfigMap), credentials from a Secret (env `secretKeyRef` and `$(VAR)` in the connection URI), a headless Service and a Service, and an Ingress of the default class. No kubemu change was needed for it to install and serve.
   - *(Done.)* **CI** (`reference-app` job, `scripts/reference-app-check.sh`, `mise run reference-app`, root): `helm install --server-side=false` under `kubemu up --executor real`; a request through the ingress port is answered by Postgres (its version and start time as `psql` reports them through `kubectl exec`, a row the init script wrote); a row written through the ingress is read back with `psql`, survives the database pod being recreated (the PVC) and is served over `kubectl port-forward`; `kubectl logs` shows the app's schema cache; `helm uninstall` leaves no object, claim, volume, volume directory, pod directory or mount.
   - *(Done.)* **Volume directories are removed** (ADR 0018's shell sweep, step 5's follow-up (b)): `kubemu_controllers::volume::VolumeSweepController` hands the shell the `hostPath`s that PersistentVolumes still hold, on the first round and on every change; `kubemu_runtime::volumes::DirSweeper` removes every other `pvc-*` directory under the cluster's volume root. Before this, `helm uninstall` left Postgres's data on disk.
   - *(Already done in step 7.)* `kubectl logs|exec|attach|port-forward` in `scripts/kubectl-smoke.sh` (sim) and `scripts/real-pod-check.sh` (real pods), and now on the reference app too.
   - **Budgets** (`kubemu-bench --reference`, `mise run bench-reference`, root; also in the `reference-app` job), on a 2-vCPU, 7.5 GiB orb with a warm image cache:
     - **`helm install` to Ready: 5.8 s on the orb, 2.4 s on CI; gated at 10 s.** The Postgres container starts 0.7 s after `helm install` starts; Postgres's own `initdb` on the fresh claim takes 3.0 s (0.9 s of it fsync), its init script and restart 0.8 s; PostgREST's readiness probe (1 s period, the minimum) and the route add the rest. The owner raised the budget from 3 s to 10 s rather than exclude database initialisation or pre-initialise the data directory.
     - `kubemu up` RSS with the app running: 31 MiB.
     - **Ten clusters with the app: fit.** All ten serve 31 s after their installs start at once; once settled they use 649 MiB of host memory and 0.46 cores, with no OOM kill (gates: 8 GiB, 4 cores).
   - **Gaps found:** log directories of deleted pods stay under `<state>/clusters/<cluster>/logs` (the kubelet's container GC removes them upstream; the executor never learns that a pod object is gone, so this needs a decision first).

### 12.4 Review findings (2026-11-28, at M2 step 1)

Open action items from a project review. Tick them off here as they land.

**CI and test infrastructure**
- [ ] **Flaky bench RSS gate.** *(Addressed after `d1e6969` hit 5.445 on CI: RSS is gated by budget only and reported against the baseline. Tick once 10 runs in a row pass.)* `a1511a1` (docs only) failed with `idle_rss_mib` 5.160 against a baseline of 4.109, over the +25% `MAX_RSS_GROWTH`; the baseline is from another machine. Re-record it on `ubuntu-latest`, or gate RSS by budget only until self-hosted runners exist. Done when 10 runs in a row on `main` pass the bench job.
- [x] **Privileged CI job** (ADR 0004, ADR 0008 as amended), needed by steps 5–6. Done when a job creates and cleans up a netns and a veth pair. *(Done: the `privileged` job in `ci.yml` runs `sudo -E scripts/privileged-check.sh`; steps 5–6 add their tests there.)*
- [x] **Nightly workflow** (§10, §11): long DST sweeps, long fuzz runs and long informer runs, with failing seeds filed as issues. *(Done: `.github/workflows/nightly.yml`, 01:17 UTC and `workflow_dispatch`: 50k DST seeds with the determinism check, 1M fuzz cases per op and a 30 min informer run, on new date-derived seeds each night. `scripts/nightly-file-issues.sh` files one `nightly` issue per failing seed with its replay command, and comments on (or reopens) an existing one instead of filing a duplicate. Its first dispatch found #3.)*
- [x] **Regression seeds.** AGENTS.md says a failing DST seed becomes a regression test, but nothing stores or replays saved seeds. Add a seed list that `cargo test` replays. *(Done: `testing/sim/regressions.txt`, replayed by `cargo test -p kubemu-sim`; how to add a seed is in its header and in `testing/README.md`.)*
- [x] **Trace differential against kind** (§10). Every compatibility check so far compares against Go libraries; nothing compares whole responses or watch streams with a real kube-apiserver. Start with the smoke-test request sequences. *(First step done, issue #5: `scripts/kind-diff.sh` (`mise run kind-diff`) runs the smoke test's ConfigMap reapply, Service IP retention, Deployment image change and rollback, and a watch replay through kubectl against `kubemu up` and kind, normalizes generated values and compares observations step by step; nightly and on demand in `.github/workflows/kind-diff.yml`, which files mismatches as issues. How to reproduce, including against a saved kind trace where kind does not start: `testing/README.md`. Next: Helm and client-go informer sequences, raw response bodies.)*
- [x] **Reference chart in `testing/corpus/`** (app + Postgres + ingress) now, so each M2 step can be measured against the exit criteria. *(Done in step 10: `testing/corpus/reference-app`.)*
- [x] **Property tests** exist only in `kubemu-store`. Add one for `kubemu_net::allocate` (never hands out an IP twice, never leaves the range) and use them for the step 2 controllers. *(Done: `kubemu-net` allocation; `testing/sim/tests/workloads.rs` for Deployment, ReplicaSet and StatefulSet through a `Manager` on `SimEnv`. It found a Deployment rollback that skipped scaling its ReplicaSet for a round, now fixed with a regression test.)*
- [x] **`testing/README.md` is stale**: it calls the sim "store-only" and lists only merge, JSON patch and SMP for the oracle. *(Done.)*

**Networking, before step 6**
- [ ] *(Bridge names and cleanup done in step 6: names carry the PID, the startup sweep removes only dead owners' links, and the privileged check runs two `kubemu up` at once. Open: default CIDRs, which a second `kubemu up` with the defaults reports as in use at startup.)* **Default CIDRs collide across processes.** `ClusterNetwork::default_for(n)` counts clusters per process, so every `kubemu up` on a host gives its first cluster `10.64.0.0/16` and `10.128.0.0/16`, and ADR 0003's bridges `kmu<N>` get the same names. Startup removal of leftover `kmu*` links could delete another running kubemu's bridges, for example in parallel CI jobs. Make bridge names and default CIDRs unique per host, and clean up only links this process owns. Done when a test runs two `kubemu up` at once.
- [ ] **Forks share their parent's CIDRs** and IPs (`Api::fork_cluster`). Harmless without real networking; with bridges on the host (step 6, forks in M4) the same subnet sits on two bridges. Decide whether each cluster's bridge and proxy live in their own netns or forks re-address, as an ADR 0003 amendment.
- [x] **NodePorts are not allocated**, but step 6's proxy serves them. Allocate them like cluster IPs (derived from the objects, `service` fuzz op). *(Done: `kubemu-api/src/services.rs` allocates `nodePort`s and `healthCheckNodePort` from 30000–32767 with upstream's requested-port checks and messages, derives the ports in use from the stored Services, and frees them on delete or a change to a type without them; the `service` fuzz op compares them with the oracle.)*

**Core**
- [x] **One node owns the whole pod CIDR.** With a second node (DaemonSet tests in step 2), two `SimKubelet`s could pick the same IP in one round. Give each node its own `spec.podCIDR` slice, as upstream does. *(Done: `kubemu_controllers::nodeipam` (step 1's Pods). DST runs two nodes per cluster; after every step, nodes' podCIDRs are disjoint slices of the pod CIDR and every pod IP is in its node's slice and unique.)*
- [x] **The `kubernetes` Service** is created only with the cluster; upstream recreates it when deleted. *(Done: `kubemu_controllers::bootstrap`; DST clients delete it, and once settled the Service CIDR's first IP is held again (by it, or by a Service that requested that IP meanwhile, which leaves it out as upstream). Its endpoints stay open until TLS: the API server serves plain HTTP, so pods could not use them.)*
- [x] **`hostNetwork` pods all get `NODE_IP`** (`172.18.0.2`), in every cluster. *(Done: a node's IP is its podCIDR's first host, so it differs per node and per cluster; forks share their parent's, as their CIDRs (below). The real executor gives `hostNetwork` pods no veth; they still get their own netns, not the host's.)*
- [ ] **Known gaps users hit in M2 demos** (§12.2):
  - [x] **Server-side Table output.** `kubectl get` (with `-o wide`, `--show-labels`, `-w`, `--chunk-size`) gets `meta.k8s.io/v1` (or `v1beta1`) Tables for every stored kind: upstream's column definitions, generated by Go (`mise run tablecolumns`, `crates/kubemu-api/table-columns.json`), and cells ported from `pkg/printers/internalversion` (`kubemu_api::table`), served with `Wide: true` as the apiserver does, `includeObject` (`Metadata` by default), list metadata for pagination, headers on a watch's first event only, and StorageClass's `(default)` in lists. The `table` fuzz op compares cells, row conditions and columns with Go's printers (all 22 kinds, ages across every `HumanDuration` branch). Not compared with a kind cluster: kind did not start where this was built (its node never reached `Multi-User System`). It's still JSON (as `as=APIGroupDiscoveryList` already was), so ADR 0010 is unchanged.
  - [x] **Pod spec immutability.** Pod updates run upstream's `ValidatePodUpdate` (`kubemu_validation::pod_update`): only images, `activeDeadlineSeconds` (set, or lowered), added tolerations (and `tolerationSeconds`), removed scheduling gates, added `nodeSelector` entries of gated pods and `terminationGracePeriodSeconds` from negative to 1 may change, with upstream's messages. Specs compare as Go's `Semantic.DeepEqual` does, using the wire table's pointer facts. The `validate` fuzz op now sends pod updates through `rest.BeforeUpdate`. The "may not change fields" message ends with kubemu's own path diff instead of upstream's go-cmp one. Pod updates also run the create rules again with the name (as upstream), the pod-only image whitespace rule and `activeDeadlineSeconds`' range, and repeated causes are dropped as `ToAggregate` drops them. Not ported: listed in `UNPORTED`.
  - [ ] `kube-root-ca.crt` and `serviceaccounts/token` exist (ADR 0020) but are placeholders until TLS and authentication.

**Decisions**
- [ ] ADR 0006 (Turso boundary) before M3; ADR 0009 (license and naming) before M6.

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

## 14. Decisions to write as ADRs first
ADRs live in [`docs/adr/`](docs/adr/). **Every ADR that M0, M1 and M2 need is accepted, so M2 can start.** The others aren't written yet and need sign-off before their milestone starts.

| # | Decision | Status | Needed by |
|---|---|---|---|
| [0001](docs/adr/0001-sim-executor.md) | Determinism model: synchronous deterministic core + tokio shell (Turso-style) | **Accepted** | M0 |
| [0002](docs/adr/0002-store-snapshots-and-watch-cache.md) | Store: `imbl::OrdMap` for O(1) fork, per-cluster watch log | **Accepted** | M0 |
| [0003](docs/adr/0003-pod-networking.md) | Pod networking: netns+veth to a per-cluster bridge, IPAM in the core, Service IPs on the bridge for the userspace proxy | **Accepted** | M2 |
| [0004](docs/adr/0004-rootful-first.md) | Rootful privilege model: root is expected, host protection is not a goal | **Accepted** | M2 |
| [0005](docs/adr/0005-image-format.md) | Image format: plain overlay over a content-addressed layer store for v1; EROFS later | **Accepted** | M2 |
| [0006](docs/adr/0006-turso-boundary.md) | Turso integration boundary: in-process API, connection model, how substitution is declared | Proposed, not written | M3 |
| [0007](docs/adr/0007-k8s-version-policy.md) | Kubernetes version policy: single target minor, **1.37** | **Accepted** | M0 |
| [0008](docs/adr/0008-ci-forge.md) | CI forge: GitHub Actions; hosted runners now, self-hosted later | **Accepted**; root trigger amended by 0004 | M0 |
| [0009](docs/adr/0009-license-and-naming.md) | License and naming (check that "kubemu" is free on crates.io and GitHub) | Proposed, not written | M6 |
| [0010](docs/adr/0010-object-model-and-wire-format.md) | Object model: JSON values in the store, JSON-only wire format | **Accepted**; wire format amended by 0014 | M1 |
| [0011](docs/adr/0011-api-server-shell.md) | API server: synchronous `kubemu-api` frontend + thin tokio HTTP shell (Turso-style), plain HTTP, multi-cluster deferred | **Accepted** | M1 |
| [0012](docs/adr/0012-schema-source.md) | Schemas, discovery and OpenAPI from vendored upstream `api/openapi-spec` | **Accepted** | M1 |
| [0013](docs/adr/0013-validation-and-defaulting.md) | Validation and defaulting: port only what users observe, oracle-checked | **Accepted** | M1 |
| [0014](docs/adr/0014-protobuf-request-bodies.md) | Protobuf request bodies for built-in types, decoded to JSON via a Go-generated wire table; `/openapi/v2` as protobuf | **Accepted** | M1 |
| [0015](docs/adr/0015-pod-lifecycle-and-executor.md) | Pod lifecycle in the core; `WorkloadExecutor` as a non-blocking, CRI-like effect trait in `kubemu-controllers` | **Accepted** | M2 |
| [0016](docs/adr/0016-zygote.md) | The zygote: single-threaded fork server, socketpair protocol, worker per request | **Accepted** | M2 |
| [0017](docs/adr/0017-container-runtime.md) | Containers: youki's libcontainer, pinned-namespace sandbox, CRI logs | **Accepted** | M2 |
| [0020](docs/adr/0020-config-volumes-and-env.md) | Config volumes and env resolved in the kubelet core, files written by the executor (amends 0015) | **Accepted** | M2 |
| [0018](docs/adr/0018-dir-backed-volumes.md) | Dir-backed PVCs: a built-in provisioner of `hostPath` PVs; directories left to the shell | **Accepted** | M2 |
| [0021](docs/adr/0021-streaming.md) | Streaming: requests resolved in the core, WebSocket and SPDY in the shell, a shell-side `PodStreams` trait | **Accepted** | M2 |

---

## 15. Definition of success for v1
- A typical app (web + Postgres + ingress + one operator) goes from `helm install` to passing BDD tests in seconds, on a small runner, alongside other clusters.
- Any failing chaos run reproduces from its seed.
- Conformance pass rate and corpus coverage are published and rising.
- Resource budgets hold on every merge.
