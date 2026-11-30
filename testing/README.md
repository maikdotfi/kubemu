# testing

| Dir | What | Status |
|---|---|---|
| `sim/` | DST harness (`kubemu-sim`, README §10): seeded runs of the real API frontend with random clients (CRUD, patches, finalizers, paginated lists, informers under watch drops and 410s, forks, GC propagation, namespaces, Services and IPs, every workload kind) and the built-in controllers and scheduler as actors; invariants checked continuously and once settled; determinism check | full M2 step 2 cluster; `regressions.txt` replayed by `cargo test` |
| `sim/tests/` | Property tests (proptest, fixed seed) of the workload controllers through a `Manager` on `SimEnv`: Deployment rollout and scaling bounds, ReplicaSet ownership, StatefulSet ordering and rolling updates | `cargo test -p kubemu-sim` |
| `oracle-go/` | Go oracle for differential fuzzing: upstream Go code behind a JSON-lines protocol | merge, JSON patch, SMP, quantities, defaulting, validation, registry strategies, Service IP and node port allocation, protobuf, Table printers; also generates the wire table, the Table column definitions and protobuf OpenAPI v2 |
| `oracle-fuzz/` | Rust side of the differential fuzz (`kubemu-oracle-fuzz`): generates cases and compares kubemu with the oracle | ops `merge`, `jsonpatch`, `smp`, `quantity`, `default`, `validate`, `strategy`, `proto`, `service`, `workload`, `storage`, `networking`, `table`; `mise run fuzz`, which first replays `regressions.txt` |
| `informer-go/` | client-go 1.37 informers against `kubemu up` under faults: list, watch-list, watch, relist after 410, bookmarks | `mise run informer` |
| `corpus/` | Helm charts, operators, golden install tests | empty |
| `conformance/` | Upstream e2e skip lists and pass-rate tracking | empty |
| `bench/` | Resource and latency budgets (README §4.4) | idle RSS, ready time, fork; baseline recorded |

Other property tests live next to their code: `kubemu-store` (fork isolation) and `kubemu-net` (IP allocation).

Run a sweep: `mise run sim -- --seeds 1000 --check-determinism`.
Replay one seed: `cargo run -p kubemu-sim -- --seed 1234`.
Replay one fuzz case: `mise run fuzz -- --op smp --seed 7 --cases 1`.
Long runs (50k DST seeds, 1M fuzz cases per op, a 30 min informer run)
are nightly: `.github/workflows/nightly.yml`.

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
