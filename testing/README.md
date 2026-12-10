# testing

| Dir | What | Status |
|---|---|---|
| `sim/` | DST harness (`kubemu-sim`, PLAN.md §10): seeded runs of the real API frontend with random clients (CRUD, patches, finalizers, paginated lists, informers under watch drops and 410s, forks, GC propagation, namespaces, Services and IPs, every workload kind) and the built-in controllers and scheduler as actors; invariants checked continuously and once settled; determinism check | full M2 step 2 cluster; `regressions.txt` replayed by `cargo test` |
| `sim/src/fixture.rs` | In-process fixture (`kubemu_sim::fixture::Cluster`, issue #9): a fresh seeded cluster per test, requests through `Api::handle`, controllers stepped or settled by the test | `sim/tests/fixture.rs`; used by `sim/tests/workloads.rs` |
| `sim/tests/` | Property tests (proptest, fixed seed) of the workload controllers through a `Manager` on `SimEnv`: Deployment rollout and scaling bounds, ReplicaSet ownership, StatefulSet ordering and rolling updates | `cargo test -p kubemu-sim` |
| `oracle-go/` | Go oracle for differential fuzzing: upstream Go code behind a JSON-lines protocol | merge, JSON patch, SMP, quantities, defaulting, validation, registry strategies, Service IP and node port allocation, protobuf, Table printers; also generates the wire table, the Table column definitions and protobuf OpenAPI v2 |
| `oracle-fuzz/` | Rust side of the differential fuzz (`kubemu-oracle-fuzz`): generates cases and compares kubemu with the oracle | ops `merge`, `jsonpatch`, `smp`, `quantity`, `default`, `validate`, `strategy`, `proto`, `service`, `workload`, `storage`, `networking`, `table`, `ssa`, `crd-cel`, `admission`, `webhook-match`; `mise run fuzz`, which first replays `regressions.txt` |
| `informer-go/` | client-go 1.37 informers against `kubemu up` under faults: list, watch-list, watch, relist after 410, bookmarks | `mise run informer` |
| `../scripts/kind-diff.sh` | Trace differential against kind (PLAN.md §10): ConfigMap reapply, Service IP retention, Deployment image change and rollback, and a watch replay, run through kubectl against `kubemu up` and kind; normalized observations compared step by step | `mise run kind-diff` (needs Docker); nightly in `.github/workflows/kind-diff.yml` |
| `corpus/` | Helm charts, operators, golden install tests | `reference-app`, `cert-manager`, `cloudnative-pg`, `ingress-nginx`, `traefik`, `argo-cd` (`mise run cert-manager`, `mise run cloudnative-pg`, `mise run popular-charts`); continuity across a Helm config change, timed against kind: `scripts/reference-continuity.sh`, numbers in [`bench/README.md`](bench/README.md#app-continuity-across-a-helm-config-change-kubemu-vs-kind) |
| `compat/` | Compatibility by observable workflow (issue #8): `scenarios.json` lists each scenario's kinds, verbs, subresources, executor and host needs, support, script and baseline; the scripts write verdicts; `kubemu-compat` joins them with `UNPORTED` | `mise run compat`; the `compat-report` job in `ci.yml` |
| `bdd/` | The example BDD suite (ADR 0035): Gherkin features of the reference app under fault schedules (the database unavailable, issue #7; a flaky ingress; the database's name not resolving), one fork per scenario, run by godog; its kubemu calls come from the Go helper package, `helpers/kubemuhelper`. Steps use only the kubemu, kubectl and helm CLIs and the app's ingress | `mise run bdd`; CI's privileged job, then `kubemu report --junit` (artifact `bdd-report`) |
| `conformance/` | Upstream e2e skip lists and pass-rate tracking | `[sig-auth]` (M5's exit criterion): `mise run conformance-auth`, CI's privileged job; 9 of 27 pass, 18 skipped for `certificates.k8s.io`. `[sig-network] Netpol` (ADR 0037): `mise run conformance-netpol`, CI's privileged job; 44 of 51 pass, 7 skipped for UDP and SCTP Service ports |
| `bench/` | Resource and latency budgets (PLAN.md §4.4); real Helm charts timed on kubemu and kind (`bench/workloads`, `scripts/workload-bench.sh`) | idle RSS, ready time, fork; the reference app; the cert-manager and CloudNativePG cases (`mise run bench-corpus`); baseline recorded |

Other property tests live next to their code: `kubemu-store` (fork isolation) and `kubemu-net` (IP allocation).

Run a sweep: `mise run sim -- --seeds 1000 --check-determinism`.
Replay one seed: `cargo run -p kubemu-sim -- --seed 1234`.
Replay one fuzz case: `mise run fuzz -- --op smp --seed 7 --cases 1`.
Long runs (50k DST seeds, 1M fuzz cases per op, a 30 min informer run)
are nightly: `.github/workflows/nightly.yml`.

## Which test path to use

| Path | Use it for | Cost per test (2-vCPU orb, Deployment create + image rollout + assertion) |
|---|---|---|
| In-process fixture: `kubemu_sim::fixture::Cluster::new(seed)` | API semantics and controller behaviour: rollouts, scaling, config updates, GC, status. Intermediate states (`step()` runs one controller round, `round`/`settle` also jump virtual time to the next requeue). Seeded and deterministic; no sockets, threads or real clock | 0.9 ms to create (debug 6.6 ms); 39 ms with the rollout (debug 250 ms) |
| Shell tests, `crates/kubemu-apiserver/src/tests.rs` | HTTP translation the fixture skips: headers, content negotiation, protobuf and Table bodies, chunked watch streams, upgrades. A real socket against an in-memory `Api` | not measured |
| HTTP smoke: `mise run smoke` (`kubemu up` + kubectl, Helm), `mise run informer`, `mise run kind-diff` | What real clients do end to end: kubectl, Helm, client-go informers, watches over a real socket | `kubemu up` ready in 19 ms; the same rollout over curl 2.7 s, because pods start in real time |
| Real workloads: `kubemu up --executor real`, `scripts/reference-continuity.sh`, `mise run bench-reference` | Rootful OCI: images, containers, networking, ingress, app continuity | seconds per scenario ([`bench/README.md`](bench/README.md)) |

Start with the fixture; move a test to a slower path only for what that
path adds. The fixture runs `kubemu up`'s controllers and scheduler with
the sim executor, so pods become Running and Ready in virtual time and no
container runs. Each `Cluster::new` is its own `Api`, store and clock, so
tests share nothing; the same seed gives the same run. For a different
cluster shape (more nodes, the ingress controller, forks), build the
`Api` and `Manager` the same way or use the DST harness (`sim/src/lib.rs`).

The fixture times are the mean of 50 `Cluster::new` plus the rollout in
`sim/tests/fixture.rs` (release unless noted); the HTTP time is the mean of
10 runs of `kubemu up --port 0` (release; debug is the same) with the same
Deployment created by `POST`, changed by a merge patch and polled with
`curl` until `observedGeneration`, `updatedReplicas` and
`availableReplicas` match, process start and kill included (2026-11-30).

## Trace differential against kind

`scripts/kind-diff.sh` runs each scenario against both clusters and writes
one `scenario | step | value` line per observation to
`target/kind-diff/{kubemu,kind}.trace`. Generated values (UIDs, timestamps,
IPs) are normalized; a Service IP's stability is recorded as `same` or
`changed` within each run. A mismatch prints the scenario, the step, kind's
value (expected) and kubemu's (observed); a watch event that differs names
its position in the stream.

```sh
mise run kind-diff                                  # kubemu vs a fresh kind cluster (Docker)
KIND_KUBECONFIG=~/.kube/config mise run kind-diff   # vs an existing cluster
scripts/kind-diff.sh --kubemu-only                  # kubemu's trace only (seconds)
# Where kind does not start (an Amp orb): compare with the trace from CI.
gh run download "$(gh run list -w kind-diff.yml -L1 --json databaseId -q ".[0].databaseId")" -n kind-diff-traces -D /tmp/kind
KIND_TRACE=/tmp/kind/kind.trace mise run kind-diff
```

`.github/workflows/kind-diff.yml` runs it nightly and on `workflow_dispatch`,
uploads both traces as the `kind-diff-traces` artifact and files each
mismatch as a `nightly` issue. Add a scenario as a block in `run_scenarios`;
record observations a client relies on, not incidental formatting.

## Regression seeds

A failing DST seed becomes a regression test (AGENTS.md). A sweep prints
`replay: kubemu-sim --seed <seed> --steps <steps>` for each failure, and
the nightly workflow (`.github/workflows/nightly.yml`) files each one as
an issue. Once the bug is fixed, add
`<seed> <steps>  # what broke (commit)` to [`sim/regressions.txt`](sim/regressions.txt);
`cargo test -p kubemu-sim` replays every listed seed with `Config::default()`
and that step count. Also add a focused unit test of the fix next to the code.

A failing fuzz seed works the same way: add `<op> <seed>  # what broke`
to [`oracle-fuzz/regressions.txt`](oracle-fuzz/regressions.txt), which
every `mise run fuzz` replays before its sweep.

Property tests use a fixed proptest seed and no failure persistence, so
a failing case reproduces on every run. Turn its minimal input into a
unit test next to the fixed code.

## Compatibility report

`compat/scenarios.json` is a versioned list of what clients do against
kubemu (issue #8): one entry per scenario with the kinds, verbs and
subresources it touches, the executor (`sim` or `real`) and what the host
needs (`root`, `network`), whether kubemu supports it (`supported`,
`partial` with a note, `unsupported`), the script that checks it and its
baseline (`kind` trace or the same assertions on kind, `go-oracle` fuzz
op, `real-pods`, or hand-written `assertions`). Bump `version` when an
entry's meaning changes.

The scripts mark each scenario with `compat_scenario ID`
(`scripts/compat.sh`; `kind-diff.sh` uses its `scenario=` names) and, with
`COMPAT_RESULTS=FILE`, append `ID passed` or `ID diverged` to FILE; a
scenario after a failure writes nothing and is reported `untested`.
`kubemu-compat` reads those lines on stdin and prints the text view, or
the JSON with `--json`: every scenario with its `verdict` and the `gaps`
(`UNPORTED` entries) of its kinds, a `summary`, and the gaps of every
kind. `cargo test -p kubemu-compat` checks that the list and the scripts
name the same scenarios.

```sh
mkdir -p target/compat
COMPAT_RESULTS=$PWD/target/compat/smoke.txt mise run smoke
COMPAT_RESULTS=$PWD/target/compat/real-pods.txt mise run real-pods   # sudo -E keeps it
mise run compat              # text
mise run compat -- --json    # JSON
```

CI's `compat-report` job builds the report from the smoke, real-pod and
reference-app jobs and puts it in the run summary and the `compat-report`
artifact; `kind-diff.yml` does the same for the kind comparison.
