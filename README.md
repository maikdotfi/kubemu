# kubemu: foundation plan

> **kubemu** (pronounced *kube emu*) is a single Rust binary that emulates enough of Kubernetes to deploy and test real workloads (app, database, ingress, operators) across multiple clusters, in CI or locally. It uses a fraction of the resources of kind/k3s, and seeded fault injection is a first-class feature.

> **Status: M0–M2 are done.** The T0 and T1 resources are served, and the reference chart (PostgREST, Postgres with a PVC, an Ingress) installs with Helm under `kubemu up --executor real` and serves traffic through the ingress in CI, within the §4.4 budgets. M3 is under way in the order of its work plan (§12.3): server-side apply with managed fields is done (Helm 4 installs with its defaults, `kubectl apply --server-side` and `kubectl diff` work), and so are CRDs with custom resources (cert-manager's and CloudNativePG's CRDs install, CEL rules included) and in-cluster API access (HTTPS from a per-cluster CA, signed ServiceAccount tokens, the `kubernetes` Service's endpoints, Leases, PodDisruptionBudgets with evictions, RBAC stored but not enforced); admission webhooks are under way (configurations, matching, the resumable write pipeline for every operation, the HTTPS client, DST webhook servers and the oracle's `admission` and `webhook-match` ops are in; APIServices are stored, not aggregated; the cert-manager corpus is next), then CloudNativePG. Turso is deprioritised until after M5 (§12). Known gaps are in §12.1, open action items in §12.2.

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
| **T2** | CRDs (structural schemas, validation, defaulting, status subresource), server-side apply with managed fields, admission webhooks (validating and mutating), Leases, PodDisruptionBudget; RBAC objects stored but not enforced (operator charts ship them) | M3 |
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

M0 (skeleton), M1 (API core, T0) and M2 (real workloads, T1) are done. What they left open is in §12.1 and §12.2.

| Milestone | Scope | Exit criteria |
|---|---|---|
| **M3: Server-side apply + operators (T2)** | SSA with managed fields first, then CRDs, webhooks | Reference chart installs with Helm 4's defaults (no `--server-side=false`); `kubectl apply --server-side` works; cert-manager + CloudNativePG corpus green; SSA fuzz green |
| **M4: Snapshots + faults (L1)** | Snapshot/fork, `FaultSchedule`, all injection points, replay, reports | Scenario fork < budget; fault replay identical across runs; example BDD suite with chaos |
| **M5: Multi-cluster + T3** | Cross-cluster networking/partitions, RBAC, NetworkPolicy, StorageClass | Multi-cluster failover example; RBAC conformance subset |
| **Turso (deprioritised, after M5)** | Turso Postgres + SQLite, `Database` CRD, image substitution | Reference app on Turso |
| **M6: Public alpha** | Docs, GitHub Action, helpers, published compatibility dashboard | External users run it in CI |
| **Research tracks** | L2 workload determinism, lazy pulling, object-storage-backed snapshots and volumes | Spikes with ADRs |

### 12.1 Known gaps

Each is a deliberate deferral unless it says otherwise.

**API server**
- One cluster per `kubemu up` (ADR 0011). HTTPS from the cluster's own CA and plain HTTP on the same port (ADR 0027); a restart is a new CA, and the keys derive from the seed, so they protect nothing. ServiceAccount bearer tokens are checked (401 when forged, expired or unbound), but requests without credentials, and kubeconfigs' fixed `kubemu-admin` token, are cluster-admin, and authorization is allow-all: RBAC objects are stored (with upstream's bootstrap roles and ClusterRole aggregation) but not enforced, and access reviews always allow. APIServices (ADR 0030) are stored with an `Available` condition (`Local`, or `False` saying why: `ServiceNotFound`, `MissingEndpoints`, else not proxied), but requests are never proxied to their Services, no `Local` APIServices exist for the built-in groups, and the groups they name are not in discovery. Not served: client certificates, OIDC discovery and `/openid/v1/jwks`, `--service-account-issuer`, extra serving-certificate SANs (`--tls-san`), HTTP/2, `CertificateSigningRequest`s, node Leases from the kubelet.
- PodDisruptionBudgets and evictions follow upstream (ADR 0027), but the disruption controller records none of its events (`NoPods`, `UnmanagedPods`, `NotDeleted`), and an eviction's budget update writes no managed fields.
- The `ssa` oracle op fuzzes built-in kinds only; server-side apply on custom resources is compared with kind by `testing/corpus/crds/ssa.sh`, run by hand. Apply bodies in CBOR get 415. YAML apply bodies are parsed as YAML 1.2, so YAML 1.1 booleans such as `yes` stay strings (Go's `yaml.v2` reads them as `true`).
- One served version per kind, so managed fields are never converted between versions; an entry recorded at another apiVersion is dropped as upstream drops one it cannot convert.
- Apply results drop empty `map[string]T` fields as Go's `omitempty` does; other writes keep them (see the typed round trip below).
- Protobuf request bodies only: no protobuf or CBOR responses, no protobuf objects embedded in `RawExtension`, and refused bodies get a `Status` but no compatibility report entry.
- Go's typed round trip is not emulated: fields Go drops as omitempty zero values (`hostNetwork: false`, `limits: {}`) stay in kubemu's JSON, and quantities sent as JSON floats in exponent form (`1e3`) canonicalize from serde_json's float text.
- Still guessed: DELETE response shapes, deletecollection's response. Server-side Tables are fuzzed against Go's printers but not compared with a kind cluster.
- Events (ADR 0023) come from the kubelet, scheduler, Deployment, ReplicaSet and Job controllers only, and stay until their namespace is deleted (no 1 h TTL). No events.k8s.io/v1: neither M3 operator uses it (controller-runtime v0.22.3, which both pin, records through `tools/record` and core/v1). `FailedScheduling` repeats only when its message changes. The recorder's correlation state is per process, so a fork or restart starts new event series.

**Admission webhooks** (ADR 0028, in progress)
- Mutating webhooks on a create see the object after the strategy's preparation: name, UID, `creationTimestamp`, `generation` and a Service's cluster IPs are already set (upstream: before). Built-in mutating plugins are not re-run on reinvocation. A Service create resumed after a webhook does not recheck its cluster IP.
- `matchPolicy: Equivalent` matches the request's own version only (no other served CRD version is tried). `authorizer` checks in matchConditions always allow (authorization is allow-all, ADR 0027), so a condition such as a break-glass exemption evaluates as if every user were permitted. matchConditions error texts are not checked against upstream.
- Denials keep a webhook's code and message; their `details`, and reasons outside metav1's, are dropped. `managedFields` a webhook breaks are not reset. Warnings from CONNECT webhooks are dropped (a stream has no headers for them), and a patch to CONNECT options is refused as one on a DELETE is (upstream applies it to the options). Webhook URLs must name an IP (no resolver), and an empty `caBundle` fails verification (upstream: system roots). `AdmissionReview` v1beta1 is not spoken.

**Validation and defaulting** (partial by design, ADR 0013)
- Metadata for every kind plus the mistakes people trip over in pods, Services, workloads, Ingresses and storage. Everything else is accepted unchecked and listed in `kubemu_validation::validation::UNPORTED` (notably Job template immutability, and whether a well-formed CronJob `timeZone` exists). Update validation of kinds other than pods mostly reuses the create rules.
- Pod updates' "may not change fields" message ends with kubemu's own path diff, not upstream's go-cmp one. Not ported: upstream's Ingress warnings, pod-level resource requests (`PrepareForCreate`), the H2C probe protocol (alpha, off).

**CRDs and custom resources** (ADR 0026)
- Conversion is `None` only; `Webhook` conversion is refused at CRD admission. No `selectableFields`, no protobuf for custom resources (as upstream).
- CEL rules run on a vendored, locally patched cel-core 0.5.1 (`vendor/cel-core`, see its `KUBEMU.md`). Kubernetes' quantity, URL, format, regex and string libraries are bound. The lists, sets, IP/CIDR and semver libraries are not: a rule that calls them fails to compile, so its CRD is refused with the checker's error rather than accepted unchecked.
- The `crd-cel` oracle op fuzzes rule results and remaining budget for a few schema shapes (strings, integers with `oldSelf`, set lists), not whole CRDs. The CRD corpus comparison with kind (`testing/corpus/crds/compare.sh`) is manual, not a CI job; it checks four documented objects (valid and invalid), reducing errors to `Invalid`, and one server-side apply sequence on a custom resource.

**Controllers and scheduler**
- Controllers scan everything each round (O(objects)), with no upstream expectations or slow-start batching; replace with informers/work queues when benchmarks say so.
- Job: no podFailurePolicy, successPolicy, backoffLimitPerIndex or managedBy. CronJob: UTC only; any other zone is never scheduled.
- A Deployment `/status` update keeps the request's annotations (a reading of upstream, not verified against it).
- Cluster CIDRs come from `kubemu up` flags only; the `kubemu.yaml` of §9 doesn't exist yet.

**Kubelet and real executor**
- Kubelet logic has no oracle op (it is unexported upstream); unit tests encode upstream behaviour, and CrashLoopBackOff timing is a reading of `flowcontrol.Backoff`. The trace differential against kind should check it. No ephemeral containers, no in-place resize, no per-probe random start offset.
- `CreateContainerConfigError` for volume types other than `emptyDir`, `hostPath`, `secret`, `configMap`, `downwardAPI` and `projected`, for `subPathExpr`, `Localhost` seccomp profiles and `shareProcessNamespace`. `RuntimeDefault` seccomp is not applied: containers run unconfined, with a `SeccompNotApplied` warning Event (ADR 0029). gRPC and HTTPS handlers fail as unsupported. OOM kills are reported as `Error`. `hostNetwork` pods get their own netns, not the host's.
- Env and config volumes: no Service env vars other than the `kubernetes` Service's (`enableServiceLinks`), `fileKeyRef`, `clusterTrustBundle`/`podCertificate` projections. Updates reach files on the next kubelet round, faster than upstream's sync period.
- Pull secrets: no wildcard or path-scoped config keys, credential provider plugins or `imagePullCredentialsVerificationPolicy`. Image pull back-off is per container (upstream: per image and pod).
- Log directories of deleted pods stay under `<state>/clusters/<cluster>/logs`. Upstream's container GC removes them, but the executor never learns that a pod object is gone, so this needs a decision first.

**Images**
- Plain overlay, no EROFS yet (§4.2). Nothing is deleted from the layer store: no prune, no `kubemu` prune command. No pull progress or parallel layer downloads.
- The deterministic parts (`reference`, `manifest`, `auth`, `digest`) still live in the shell crate `kubemu-image`; move them to a core crate when the core needs them.
- Basic auth is tested only against a loopback stand-in registry; no token-auth private registry is tested.

**Networking**
- No UDP/SCTP Service ports, DNS over TCP, `SRV`/`PTR`/pod records, `sessionAffinity`, `externalTrafficPolicy` or `hostPort`. No egress opt-out per cluster, and no check that egress reaches the internet.
- Default CIDRs and forks' CIDRs: see §12.2.

**Streaming**
- No TTYs (`exec -t`, `attach -t`), no WebSocket v4 port-forward protocol, no `pods/proxy`.

**Ingress**
- No HTTP/2 to clients, ssl-redirect, TLS passthrough, ingress-nginx annotations (rewrites, auth, limits), Gateway API or fault hooks in the proxy (§3.3). One port per cluster once `up` runs several.

**Testing and CI**
- The informer harness is not replayable: faults are seeded, but their interleaving with the real server is not, so a failing seed may not repeat. Per merge it runs for 20 s, which doesn't reach periodic bookmarks (once a minute), only `initial-events-end` ones.
- Benchmarks gate by budget only; RSS more than 25% over the baseline is reported, not gated. Baseline gates and a per-runner trend report wait for self-hosted runners (ADR 0008).
- The trace differential against kind (`scripts/kind-diff.sh`) covers the smoke test's sequences only. Next: Helm and client-go informer sequences, raw response bodies.

### 12.2 Open action items

From the 2026-11-28 project review. Remove them here as they land.

- [ ] **Flaky bench RSS gate.** RSS is now gated by budget only and reported against the baseline (after `d1e6969` hit 5.445 MiB on CI against a 4.109 baseline from another machine). Done when 10 runs in a row on `main` pass the bench job.
- [ ] **Forks share their parent's CIDRs** and IPs (`Api::fork_cluster`). With bridges on the host (forks in M4) the same subnet sits on two bridges. Decide whether each cluster's bridge and proxy live in their own netns or forks re-address, as an ADR 0003 amendment.
- [ ] **ADRs:** 0006 (Turso boundary) before the Turso milestone; 0009 (license and naming) before M6 (§14).

### 12.3 M3 work plan

M3's exit criteria (§12) in priority order. Each step is one thread's work: it drafts its ADR (next free number) and gets it signed off before implementing (AGENTS.md), lands green on `mise run ci` with its own DST clients, oracle ops and CI checks, and marks itself done here with what it left out. Later steps build on earlier ones, so they run one at a time.

What the corpus needs, from the release manifests (cert-manager v1.19.1, CloudNativePG 1.27.1):
- **Both:** CRDs with structural schemas and list types; ClusterRoles, Roles and bindings; a validating and a mutating webhook whose CA the operator injects itself; Leases for leader election; controllers running in pods with client-go's in-cluster config (HTTPS to the `kubernetes` Service, a ServiceAccount token, the CA from `kube-root-ca.crt`). Neither uses conversion webhooks.
- **cert-manager:** 6 CRDs, no CEL rules; leader-election Roles in `kube-system`; cainjector patches `caBundle`s; the Helm chart's `startupapicheck` Job creates a Certificate with `dryRun`.
- **CloudNativePG:** 10 CRDs with 29 CEL `x-kubernetes-validations` (including transition rules such as `oldSelf == self`); the operator creates Pods, PVCs, Jobs, Services, Secrets, PDBs, Roles and ServiceAccounts itself, and reaches instance pods by pod IP.

Steps:
1. **Server-side apply with managed fields.** A port of `structured-merge-diff` (v6, as pinned by ADR 0007) over the schemas `kubemu-api-types` already carries (list types, map keys, atomic structs and maps, `x-kubernetes-preserve-unknown-fields`): typed values, `fieldsV1` sets, apply with conflicts and `force`, ownership taken by `Update` operations, `managedFields` written on every create, update and patch (manager from `fieldManager`, else the user agent as upstream), apply creating missing objects, the `/status` and `/scale` subresources, and kubectl's client-side-to-server-side migration of `last-applied-configuration`. Also `dryRun=All` on every write, which `kubectl diff`, `apply --dry-run=server` and cert-manager's startupapicheck use. An `ssa` oracle op with differential fuzzing in CI, DST clients that apply as several managers, the 415 removed. Design the schema access so step 2 can add schemas at runtime. **Done when** the reference chart installs, upgrades and uninstalls with Helm 4's defaults (no `--server-side=false`; `reference-app-check.sh` and the quickstart drop it), `kubectl apply --server-side` (conflicts, `--force-conflicts`) and `kubectl diff` work in the smoke test, and the kind differential covers an apply sequence. **Done** (ADR 0025): `kubemu-ssa` ports structured-merge-diff v6.4.2 behind a `Type` lookup (`Api::ssa_type`, where CRD schemas plug in); `kubemu-api`'s `managed` module ports apimachinery's managedfields stack; the oracle's `ssa` op runs `managedfields.NewDefaultFieldManager` with the registry strategies' reset fields; the sim's apply client checks ownership, conflicts and no-op re-applies. Left out: SSA for custom resources (step 2), CBOR apply bodies (415), managed-field version conversion (one version per kind), YAML 1.1 scalars; the kind differential's apply scenario runs nightly, not in this orb (kind cannot boot a node here).
2. **CRDs.** `apiextensions.k8s.io/v1` CustomResourceDefinitions with upstream's validation, structural-schema checks, `Established`/`NamesAccepted` conditions and deletion that removes their objects. Custom resources served from them: discovery, OpenAPI v2/v3 and Table columns (`additionalPrinterColumns`) changing at runtime, CRUD, list/watch, merge and JSON patch (SMP refused as upstream), SSA through the CRD's schema, OpenAPI v3 validation, defaulting, pruning, `x-kubernetes-int-or-string`/`embedded-resource`, `/status` and `/scale`, several versions with `None` conversion. CEL `x-kubernetes-validations` with transition rules on an existing CEL engine (the `cel` crate, cel-rust, or `cel-core`; the step's ADR picks one), not one written here: kubemu adds only the schema bindings (`self`, `oldSelf`), Kubernetes' own CEL libraries as extensions (quantity, url, format, regex, ...) and upstream's messages and cost limits, oracle-fuzzed against apiextensions-apiserver; a rule kubemu can't evaluate is reported loudly, never passed silently. kubectl's create-only validation stops needing `--validate=false`. **Done when** both operators' CRDs install, and objects copied from their docs (valid and invalid) get the same answers as from kind. **Done** (ADR 0026; ran in parallel with step 1 and was rebased onto it): `kubemu-api-types`' `SchemaRegistry` serves installed CRD versions' structural schemas beside the built-in arena; `kubemu-validation` compiles them (`structural`) with CEL rules on a vendored, patched cel-core (`crd_cel`: bindings, Kubernetes' libraries, cost estimates and runtime budgets); custom resources get server-side apply through a `CustomNode` variant of `Api::ssa_type`, with their strategies' reset fields, `specReplicasPath` for `/scale` ownership and no empty-map dropping. CRDs and custom resources refuse unconditional updates, as upstream. The oracle's `crd-cel` op fuzzes rules against apiextensions-apiserver's validator. cert-manager's 6 and CloudNativePG's 10 CRDs install, and `testing/corpus/crds/compare.sh` gets the same answers from kubemu and kind for their documented objects (valid and invalid) and for a server-side apply sequence on a custom resource. Left out: conversion webhooks, `selectableFields`, the CEL lists, sets, IP/CIDR and semver libraries (rules using them are refused at CRD admission), `ssa` fuzzing of custom resources, and a CI job for the kind comparison (§12.1).
3. **In-cluster API access and the operators' plumbing (amends ADR 0011).** HTTPS from a per-cluster CA kubemu creates; a real `kube-root-ca.crt`; signed ServiceAccount tokens, checked by the API server and by `TokenReview` (authorization stays allow-all, said loudly); endpoints for the `kubernetes` Service so pods reach the API under `--executor real`; kubeconfigs move to `https`. Served without enforcement: `rbac.authorization.k8s.io/v1`, `SubjectAccessReview`s that allow. Served for real: `coordination.k8s.io/v1` Leases, `policy/v1` PodDisruptionBudgets with the disruption controller's status (and the eviction subresource), `events.k8s.io/v1` if controller-runtime's recorder needs it. **Done when** a client-go program in a pod lists, watches and holds a leader-election Lease through the `kubernetes` Service in the privileged CI job. **Done** (ADR 0027): `kubemu_api::pki` makes each cluster's CA, serving certificate and ServiceAccount key (ECDSA P-256 from `Env::rng`); the shell serves TLS and plain HTTP on one port, also on the bridge gateway under `--executor real`; kubeconfigs are `https` with the CA and a fixed admin token (client-go prompts for a password otherwise; ADR 0027's amendment); tokens are ES256 and checked on every request and by `TokenReview`; the bootstrap controller keeps the `kubernetes` Service's endpoints at the advertised address and the kubelet sets `KUBERNETES_SERVICE_*`; Leases, PodDisruptionBudgets (the disruption controller's status, `pods/eviction` as upstream's `EvictionREST`) and RBAC (upstream's bootstrap policy, ClusterRole aggregation, validation checked against the Go oracle) are served. DST clients mint, forge and replay tokens, evict pods under budgets, and contend for Leases from stale copies; `scripts/real-pod-check.sh` runs `testing/informer-go/incluster` in a pod. `events.k8s.io/v1` is not served (neither operator needs it). Left out: RBAC enforcement (M5), client certificates, OIDC discovery, HTTP/2, the disruption controller's events (§12.1).
4. **Admission webhooks and cert-manager.** `admissionregistration.k8s.io/v1` Validating- and MutatingWebhookConfigurations: `AdmissionReview` v1 over HTTPS to a Service (or URL) with its `caBundle`, rules, namespace and object selectors, `matchConditions` (CEL from step 2), `failurePolicy`, timeouts, `sideEffects` with `dryRun`, reinvocation, patches applied as JSON patch. The core decides which webhooks a request needs and the shell calls them without holding the API lock (ADR 0011), so the request pipeline becomes resumable; DST runs simulated webhook servers that answer, mutate, time out and fail. A `testing/corpus/cert-manager` case and CI job: `helm install` with Helm 4's defaults, the startupapicheck passes, a self-signed issuer and a CA issuer issue Certificates whose Secrets verify, a webhook-rejected object is refused, `helm uninstall` leaves nothing.
   **In progress** (ADR 0028): both configuration kinds are served with upstream's defaults and validation; `kubemu-api`'s `webhook` module ports rule, namespace- and object-selector and matchConditions matching, builds `AdmissionReview` v1 requests, and applies answers (denials, JSON patches re-decoded and defaulted, warnings, `failurePolicy`, uid and patch checks, `IfNeeded` reinvocation). Creates, updates, patches, applies, `/status` writes, deletes (each object of a deletecollection, which carries its remaining names across suspensions), CONNECT (`exec`, `attach`, `portforward`, with their options as the object), `pods/eviction`, `pods/binding` and `/scale` (as an `autoscaling/v1` Scale) suspend as `Reply::Admission` and continue with `Api::resume`; an update or delete whose object moved meanwhile re-runs admission from the top, and the API server's own writes on a request's behalf (an eviction's delete, a Scale's parent update, system objects) skip webhooks. The shell calls webhooks over HTTPS off the lock (loopback test with its own CA, wrong-CA and timeout cases), and the controller `Manager` hands its suspended writes to the shell's loop. The sim runs webhook servers that allow, deny, patch, warn, time out, refuse or answer malformed under `Fail` and `Ignore`, races updates between suspension and resume, and checks ADR 0028's invariants (a mutation test of each core rule fails it); the `dryRun`/`sideEffects: Some` invariant cannot be built, as v1 refuses `Some`. The oracle's `admission` op fuzzes both kinds' defaulting and validation (creates and updates) through the `validate` op, and `webhook-match` sends creates, updates and deletes of ConfigMaps, Namespaces, ClusterRoles and `/scale` through kubemu with one webhook configured and compares whether it is called (or the request refused) with `k8s.io/apiserver`'s `ShouldCallHook`. `scripts/cert-manager-check.sh` (unfinished, not in CI) installs the chart: its webhook path works end to end once seccomp is overridden, and its pods start (`RuntimeDefault` seccomp runs unconfined with a warning, ADR 0029), and cainjector needs the `APIService` kind, now served as stored objects (ADR 0030): upstream's defaults and validation (the oracle's `apiservice` op fuzzes them with update validation and the strategy), and a controller that sets `Available` as upstream's availability controller does for local APIServices and for missing Services or endpoints, and otherwise `False` because kubemu does not proxy; the sim creates and deletes APIServices and checks every condition once settled. Still to do: rerun the check against ADR 0030, fix what it finds, and the corpus case's CI job.
5. **CloudNativePG and M3's exit.** A `testing/corpus/cloudnative-pg` case and CI job: the operator installs, a three-instance `Cluster` becomes ready, `psql` through its `-rw` Service writes a row that a replica reads, a switchover and a deleted primary pod recover, the Cluster's deletion leaves nothing. Fix what it finds (most likely in PDBs, Jobs, pod-level API use and events). Then mark M3 done: README status, §5, §12 and §12.1 brought up to date, and the cert-manager and CloudNativePG cases' budgets measured in `testing/bench`.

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
| [0006](docs/adr/0006-turso-boundary.md) | Turso integration boundary: in-process API, connection model, how substitution is declared | Proposed, not written | Turso (after M5) |
| [0009](docs/adr/0009-license-and-naming.md) | License and naming (check that "kubemu" is free on crates.io and GitHub) | Proposed, not written | M6 |
---

## 15. Definition of success for v1
- A typical app (web + Postgres + ingress + one operator) goes from `helm install` to passing BDD tests in seconds, on a small runner, alongside other clusters.
- Any failing chaos run reproduces from its seed.
- Conformance pass rate and corpus coverage are published and rising.
- Resource budgets hold on every merge.
