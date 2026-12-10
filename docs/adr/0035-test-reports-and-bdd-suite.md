# 0035: Test reports and the example BDD suite: `kubemu report` joins the runner's JUnit with each fork's faults, and a godog suite drives kubemu through its CLI

- Status: Accepted (signed off by the project owner, 2026-12-05)
- Date: 2026-12-05
- Builds on: [0033](0033-snapshots-and-forks.md) (fork per scenario), [0034](0034-fault-schedules.md) (schedules and `faults.jsonl`), issue [#8](https://github.com/maikdotfi/kubemu/issues/8) (`testing/compat` report), issue [#7](https://github.com/maikdotfi/kubemu/issues/7) (first real-workload fault scenario)

## Context

M4's row in PLAN.md §12 still lists "reports" and the exit criterion "example BDD suite with chaos". PLAN.md §9 says the test report is "JSON plus JUnit plus a human summary" with the seed, injected faults, compatibility warnings and resource usage, and that kubemu ships thin helpers (a Rust crate, a Go package, a GitHub Action) and an example cucumber-style suite.

What exists:
- `kubemu report` is listed in the CLI's command table as an M4 stub and does nothing.
- `testing/compat` renders a per-scenario verdict report (JSON and text) from result lines that the CI scripts write; it knows nothing of faults or of a test runner's results.
- Since ADR 0033 a scenario runs on its own fork (`kubemu snapshot fork base --to sN --wait`, then `kubemu down --cluster sN`). Since ADR 0034 each cluster has a schedule, a `faults.jsonl` under `<state-dir>/clusters/<cluster>/`, and `kubemu faults log --json`.
- kubemu already emits warning Events for what it does not do (`SeccompNotApplied`, `NodePortNotServed`, `FaultInjected`).
- Issue #7 asks for the first real-workload fault acceptance test: a baseline, the targeted path failing or retrying during the fault, an unaffected control path staying healthy, recovery afterwards, and the fault sequence recorded beside the app outcome.

The test framework is the user's, not kubemu's: kubemu does not know which test passed. It does know, per cluster, the seed, the schedule, every fired fault and its own warnings.

## Options

**What `kubemu report` reports on**
1. **Join the runner's JUnit with kubemu's per-cluster data.** The runner writes JUnit as usual. `kubemu report --junit results.xml` reads it and, for each test case, attaches the data of the cluster named after it (a fork per scenario makes the name the join key; `--map CASE=CLUSTER` overrides). Output: JSON (the full data), JUnit (the runner's file with kubemu `<properties>` and the fault log in `<system-out>`, so CI UIs show it), and a short text summary.
2. **kubemu's data only.** A JSON dump of every cluster's schedule, faults and warnings. Simple, but the user has to match faults to failing tests by hand, which is the whole point of the report.
3. **kubemu runs the tests** (`kubemu test ./features`). One tool, but it ties kubemu to one framework and language, against PLAN.md §9's "any test framework works".

**Where the data comes from**
1. **The running `kubemu up`, over the control endpoint** (`/kubemu/v1alpha1/report`): live clusters, and the last state of clusters already taken `down` (kept in memory until the process exits). Forks are usually gone by the time the runner finishes, so `down` keeps a cluster's report data: seed, schedule, faults, warnings, peak pod count and the process RSS sampled while it ran.
2. **Files only** (`faults.jsonl` and friends under the state dir). Works after `kubemu up` exits, but warnings and resource usage would need new files, and the state dir is root-owned under the real executor.

**The example suite's language and framework**
1. **Go with godog** (`testing/bdd`, its own Go module like `testing/informer-go`). Gherkin features; step definitions shell out to `kubemu` and `kubectl` and call the app through its ingress. Operators and most Kubernetes test code are Go, so it is the suite users will copy, and it doubles as the start of the Go helper package (`kubemuhelper`: fork, down, apply faults, wait).
2. **Rust with the `cucumber` crate.** Same shape, closer to the codebase, but fewer users would copy it, and it would invite step code that calls kubemu's crates instead of its public surface.
3. **Shell scripts in the `scripts/*-check.sh` style.** Already how CI tests things, but not BDD and not something users adopt.

## Decision

**Join the runner's JUnit (1), from the running `kubemu up` (1), with an example suite in Go and godog (1).**

### `kubemu report`

`kubemu report [--junit FILE] [--map CASE=CLUSTER]... [--json OUT] [--junit-out OUT] [--server-port PORT]` asks the running `kubemu up` for every cluster it has served, live or down, and writes:
- **JSON** (format version 1): per cluster its parent snapshot, seed, schedule, fired faults (as `faults.jsonl`), kubemu's warning Events (reason, object, count; `FaultInjected` excluded, they are in the fault list), peak pods and RSS samples; per test case its status from the JUnit and the cluster it maps to; and the process's totals.
- **JUnit:** the input file, unchanged apart from a `<properties>` block per test case (cluster, seed, schedule hash, fault count, warning count) and the case's fault log appended to `<system-out>`. Without `--junit`, one `<testcase>` per cluster, passed, so CI still shows faults per cluster.
- **Summary** on stdout: per test case, its status, cluster and the faults that fired, failures first.

The `testing/compat` verdict report stays as it is; its scenarios are kubemu's compatibility, not the user's tests.

### The example suite (`testing/bdd`)

- A feature for the reference app with a `Background` that installs the chart once and saves snapshot `base`, and scenarios that each fork `base` (named after the scenario, so the report joins), apply a schedule in a step, and assert through the ingress:
  - **Database unavailable (issue #7):** a baseline request succeeds; while Postgres pods are killed by a scripted fault, requests that need the database fail or retry, and a control path that does not touch it (PostgREST's root, or a second Service) stays healthy; after the window, requests succeed and the data written before the fault is still there.
  - **Flaky ingress:** with connection resets and latency at the ingress, a client with retries still completes its work.
  - **DNS failure** for the database's name while PostgREST reconnects.
- The `.feature` files are plain Gherkin with no Go in them, so the same scenarios can later run under Rust's `cucumber` crate with step code of its own (the owner's note at sign-off: works in Go, works in Rust).
- Steps talk to kubemu only through its CLI and kubeconfigs, never its crates or the state dir, to prove the language-agnostic surface. The fork, down, faults and wait calls live in `testing/bdd/kubemuhelper`, the seed of the Go helper package.
- It runs in CI's privileged job (it needs real containers), writes JUnit, and ends with `kubemu report --junit`, uploaded as an artifact. Each scenario asserts outcomes that hold under any interleaving (eventually fails, eventually recovers, data intact), not exact request counts, because fault injection is not DST (ADR 0034).

### Deferred

- The Rust crate and the GitHub Action helpers (PLAN.md §9): after the Go package settles the calls.
- Report data that outlives `kubemu up`; `kubemu report` against a stopped process.
- Resource usage per cluster beyond pod counts: one process serves every cluster, so RSS is the process's.

## Consequences

- A failing scenario's JUnit entry shows which faults hit its fork, so "why did this fail" starts from the report, not from rerunning.
- `kubemu down` keeps a cluster's report data in memory until the process exits: a few KB per fork plus its fault log, bounded by the faults that fired. A suite with thousands of forks can clear it with `kubemu report --reset`.
- `testing/bdd` adds a Go module with godog as a dependency, used only there.
- Issue #7 closes with the database-unavailable scenario.
- M4's remaining exit criteria are then met: the fork benchmark gates the 50 ms budget (in progress separately), fault decisions replay identically (ADR 0034's chaos test), and this suite runs with chaos in CI.
