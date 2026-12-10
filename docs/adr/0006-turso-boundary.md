# 0006: Turso integration boundary: Postgres containers substituted per pod by an annotation, Turso in-process behind the pod's own address

- Status: Deferred (project owner, 2026-12-06): Turso Postgres and SQLite are postponed to the distant future; nothing here is implemented. The proposal below is kept for when it is picked up again.
- Date: 2026-12-06
- Builds on: [0001](0001-sim-executor.md) (deterministic core, effects in the shell), [0011](0011-api-server-shell.md) (Turso's frontend/server split as prior art), [0015](0015-pod-lifecycle-and-executor.md) (kubelet core, `WorkloadExecutor`), [0020](0020-config-volumes-and-env.md) (env and config volumes resolved in the core), [0033](0033-snapshots-and-forks.md) (volume copies on save), [0034](0034-fault-schedules.md) (fault engine and injection points)

## Outcome

The spike below showed that the reference app's PostgREST does not start on Turso at `51568be`, and that getting it there is upstream work of unknown length. The project owner postponed Turso to the distant future (PLAN.md §12) rather than change the exit criterion:
- **Postgres:** users keep running the real image, which already works (M2). The findings are in [#51](https://github.com/maikdotfi/kubemu/issues/51), to rerun against a newer Turso.
- **SQLite:** needs no support from kubemu. An app links its own SQLite and keeps its file on a PVC, which snapshots and forks already copy (ADR 0033).
- **No `Database` CRD,** so no kind clashes with CloudNativePG's `databases.postgresql.cnpg.io`.

T3 becomes M5 and multi-cluster M6.

## Context

M5 (PLAN.md §12): "Turso Postgres + SQLite, `Database` CRD, image substitution, its fault injection point"; exit criterion "Reference app on Turso". PLAN.md §7 lists three ways in: a `Database` CRD in kubemu's group, image substitution of `postgres:*` per cluster or per workload, and the real image as the escape hatch.

The purpose, as the project owner puts it: users take their real Postgres out of their tests and get a much cheaper one from Turso, and they opt in by changing their deployment manifests. So the question is what change to the manifests says "this Postgres is Turso", and how little of the rest of the chart has to change.

What upstream Turso offers, read at [`51568be`](https://github.com/tursodatabase/turso/tree/51568bee8724e12cbf83f22ef68305dd6c99f18d/postgres) (2026-12-06):
- `turso_pg` (`postgres/frontend`): the synchronous Postgres frontend over `turso_core`, the split ADR 0011 copied. SQL is parsed with libpg_query (C, built by the crate), translated to Turso's AST, and fails closed: an unimplemented clause is an error with SQLSTATE `0A000`, not a silent change of meaning. `postgres/COMPAT.md` is the support matrix: PostgreSQL 18 as reference, a pg_catalog emulation of the main tables, snapshot isolation only, no advisory locks, no LISTEN/NOTIFY, `SET` only for `search_path` and custom settings.
- `turso_pg_server` (`postgres/server`): a tokio shell on `pgwire` 0.36. One `TursoPgServer` serves one database file on one listener; `serve(listener)` accepts forever. It does not authenticate (any user and password are accepted), ignores the database name in the startup packet and refuses session time zones other than UTC.
- Neither crate is on crates.io. Turso pins Rust 1.88; we build it with our toolchain.

What kubemu has: a pod sandbox (network namespace, pod IP on the cluster bridge, volumes) created by `WorkloadExecutor::create_sandbox` before any container starts; env and config volumes resolved in the kubelet core (ADR 0020); probes run through `run_handler`; a fault engine with per-(point, target) decisions (ADR 0034); volume copies on snapshot save, with pods frozen by cgroup (ADR 0033).

The reference app (`testing/corpus/reference-app`) is PostgREST in front of a `postgres:17.6-alpine` StatefulSet with a headless Service, credentials from a Secret, an init script from a ConfigMap in `/docker-entrypoint-initdb.d`, an `exec` readiness probe running `pg_isready`, and an init container in the app pod that runs `pg_isready` from the same image.

A naming question: CloudNativePG 1.25 and later serves `databases.postgresql.cnpg.io` (kind `Database`, a database declared inside a CNPG `Cluster`), and Crossplane's SQL provider and others have their own `Database` kinds. A kubemu `Database` in `kubemu.dev` would not clash in the API server, since groups differ, but `kubectl get database` resolves to only one of them, and a chart that ships both reads ambiguously.

## Options

**How a user opts in**
1. **An annotation on the pod template:** `kubemu.dev/substitute: turso-postgres` on a StatefulSet's, Deployment's or Pod's template. The rest of the chart (Service, Secret, ConfigMaps, env, the app's connection string) stays as it is in production. kubemu does not run the annotated pod's Postgres container; Turso serves on the pod's own address instead. A real cluster ignores the annotation, so the same manifests stay deployable. In Helm it is one `podAnnotations` value in the test values file.
2. **A `Database` CRD** (`engine: postgres|sqlite`) that creates a Service and a credentials Secret, as PLAN.md §7 planned. The user replaces their Postgres StatefulSet, Service and Secret with it and points the app at what it creates: a bigger difference between production and test manifests, and the CNPG name collision above.
3. **Image substitution per cluster** (a rule in `kubemu.yaml`: every `postgres:*` container is Turso). No manifest change at all, but the opt-in is invisible to whoever reads the chart, it catches Postgres images used only as clients (the reference app's `pg_isready` init container), and it is not what the owner asked for.

**Where Turso listens**
1. **In the pod's network namespace, on the container's ports.** The sandbox is created as for any pod (IP, endpoints, DNS); only the container is replaced. The shell opens the listening socket inside the pod's namespace and serves it from kubemu's process. Headless Services, ClusterIP Services, `status.podIP` and port-forward all reach it unchanged, through the same paths ADR 0034 already faults.
2. **On a kubemu address behind the Service proxy, with no pod.** Needs a rewrite of Services and endpoints, and headless Services (the reference app's) would resolve to nothing.

**How we use Turso**
1. **`turso_pg` and `turso_pg_server` as git dependencies pinned to a commit,** in `kubemu-data` (a shell crate). kubemu accepts each connection itself and hands the socket to Turso's server code. What we need and its API lacks (serving one accepted socket with a session we open, a password check, the database name, a hook that sees each statement and its error) goes upstream as small PRs, as PLAN.md §7 says; until they merge we pin a branch of ours that carries only those PRs.
2. **Our own wire shell over `turso_pg`,** copying `turso_pg_server`'s 2,800 lines of value and error conversion. No upstream dependency for the shell, but we would carry a fork of its hardest part.
3. **`tursopg` as a separate process per database.** No in-process engine, so no shared memory with kubemu, no statement hook and no seeded disk faults; one process per database is what Turso was meant to save.

**SQLite**
1. **Deferred.** An app that uses SQLite links its own SQLite library and opens a file; on a dir-backed PVC that already works, and snapshots and forks already copy it (ADR 0033). Turso cannot sit between the app and its file, so it would add neither fidelity nor fault injection. What would remain is provisioning a seeded database file, which an init container does today.
2. **A `Database` CRD with `engine: sqlite`** that provisions a Turso-written file into a volume, as PLAN.md §7 planned.

## Decision

**Opt in per pod with an annotation (1), Turso listens in the pod's own network namespace (1), `turso_pg` and `turso_pg_server` as pinned git dependencies with our needs upstreamed (1), SQLite and a `Database` CRD deferred (1).**

### The opt-in

```yaml
# values-test.yaml of a chart; nothing else changes
postgres:
  podAnnotations:
    kubemu.dev/substitute: turso-postgres
```

- The annotation names the substitute, so others can follow (`turso-sqlite` has no meaning, see SQLite above). It applies to the pod's containers whose image is a Postgres server image (`postgres`, `docker.io/library/postgres`, `bitnami/postgresql`, by repository; tag ignored). A pod with the annotation and no such container gets a Warning Event `SubstitutionIgnored` and runs as usual. Other containers of the pod (sidecars, exporters) run for real in the same sandbox; init containers run for real.
- The pod is created, scheduled and given an IP as usual; the substituted container is reported `Running` with `imageID` `kubemu.dev/turso-postgres@<turso commit>` and becomes ready when Turso serves. The pod gets a Warning Event `Substituted` ("container postgres is served by Turso <commit>, not postgres:17.6-alpine"), and `kubemu report` lists it (PLAN.md §1 rule 6).
- No `Database` CRD in M5, so there is no kind to collide with CloudNativePG's. If a CRD returns later (SQLite, or a Postgres without a chart), it gets a name that is not `Database`.

### What a substituted container emulates

The contract of the official `postgres` image, which charts depend on:
- `POSTGRES_USER` (default `postgres`), `POSTGRES_PASSWORD` (or `POSTGRES_PASSWORD_FILE`), `POSTGRES_DB` (default the user), resolved by the kubelet core as for any container (ADR 0020). Clients must log in as that user with that password (cleartext or MD5 over the wire as the client asks; SCRAM when pgwire's support allows), and ask for that database or `postgres`; others get Postgres's errors (`28P01`, `3D000`). `POSTGRES_HOST_AUTH_METHOD=trust` turns the password check off.
- On an empty data directory, `/docker-entrypoint-initdb.d/*.sql` and `*.sql.gz` run in name order, as the user, in the database, each in one session, the way the entrypoint's `psql -v ON_ERROR_STOP=1` does. A `*.sh` script cannot run: the container fails with reason `UnsupportedInitScript` and an Event naming the file. A script that fails leaves the container in `CrashLoopBackOff` with Turso's error in its log, like the image does.
- The data directory is `PGDATA` (default `/var/lib/postgresql/data`). Turso's files go into the pod volume mounted there (`<volume>/<PGDATA subpath>/turso.db` and its WAL), so a PVC keeps the database across restarts, and with no volume the database is lost on restart, as with the image.
- The ports are the container's `containerPort`s, default 5432.
- Logs: the container's log (`kubectl logs`) is written by kubemu in the image's style: startup, init scripts, and every statement Turso refused as unsupported (`0A000`), so a test failure shows why. Each distinct unsupported statement also becomes one Warning Event `UnsupportedStatement` on the pod (deduplicated by normalized text), which `kubemu report` picks up.
- Probes and handlers on the container: `tcpSocket` probes connect for real; `exec` probes and `kubectl exec` cannot run a binary that is not there. An `exec` probe whose command runs `pg_isready` (the common case, the reference app's) passes when Turso accepts connections; any other `exec` handler fails with a clear message and an Event. `kubectl exec` into the container is refused with an error saying it is substituted.
- Stopping the container closes its sessions and the engine; SIGKILL from a fault (ADR 0034 `pod-kill`) drops them without a checkpoint, and the next start recovers from the WAL, as Postgres would.

### Layers

- **Core** (`kubemu-controllers`, kubelet): decides that a container is substituted (annotation plus image), resolves its env and files as for any container, and asks the executor to start it as before; the substitution travels in the container spec the kubelet hands to `start_container`. Probes and handlers on it go through `run_handler` unchanged, so the decision runs under DST. `SimExecutor` treats a substituted container as a fake container that never touches Turso.
- **Shell** (`kubemu-data`, new dependents in `kubemu-runtime`): opens the engine on the volume path through a Turso `IO` (Turso's own Unix I/O in `kubemu-env-real`; an adapter over `Env` with seeded disk faults later, as ADR 0001 planned), runs the init scripts, binds the listener inside the pod's network namespace and serves each connection with `turso_pg_server` on kubemu's tokio runtime. One `turso_core::Database` per substituted container, shared by its connections.
- **Dependency:** `turso_pg`, `turso_pg_server` and `turso_core`, pinned by git revision in `Cargo.toml`, versions tracked by the weekly update job (PLAN.md §11). Their `tokio` and `pgwire` dependencies stay in shell crates; `scripts/check-core-deps.sh` keeps them out of core crates. libpg_query needs a C compiler and libclang (for bindgen) at build time; CI and `.agents/setup` install `libclang-dev`. A clean release build of `tursopg` took about 20 minutes on the orb's 2 cores, so CI caches it.

### Snapshots and forks

Turso runs in kubemu's process, so freezing the pod's cgroup (ADR 0033) does not pause it. On snapshot save, before the volume copy, kubemu suspends each engine of the cluster (new statements wait, running ones finish) and checkpoints its WAL into the database file, then resumes it after the copy. A fork's pods restart (ADR 0033), so its substituted containers open the copy in their overlay as a Postgres would after a power loss.

### Faults

A new injection point in the ADR 0034 engine, `database`, keyed by the pod and container, with `n` counting connections for connection faults and statements for statement faults:
- connection: refuse, reset after N statements, latency on accept;
- statement: an error with a chosen SQLSTATE (`40001` serialization failure, `40P01` deadlock, `53100` disk full, `57P01` admin shutdown, which also closes the session), and latency, filtered by statement kind (`select`, `insert`, ..., `ddl`) and by a text pattern.

Connections that reach the pod through a ClusterIP Service still meet the Service proxy's faults first, as for any pod. Disk-full at the I/O layer (a real `ENOSPC` from Turso's `IO`) waits for the `Env` adapter.

### Feasibility at `51568be`: PostgREST does not start

A spike ran `tursopg --server` (built from `51568be`) with the reference app's init script, then PostgREST v12.2.12 against it, then each of PostgREST's schema-cache queries (from `src/PostgREST/SchemaCache.hs` at v12.2.12) on its own through psycopg. Only the first error of each query shows, so more gaps may sit behind them.

| What | Turso's answer |
|---|---|
| init script: `pg_postmaster_start_time()` | `no such function` |
| init script, PostgREST: `current_setting('server_version')`, `'server_version_num'` | `42704 unrecognized configuration parameter` |
| PostgREST's transactions: `BEGIN ISOLATION LEVEL READ COMMITTED` | `0A000`: only snapshot isolation (REPEATABLE READ) |
| PostgREST's schema reload channel: `LISTEN pgrst` | not supported (PostgREST can turn it off: `PGRST_DB_CHANNEL_ENABLED=false`) |
| schema cache, every query | each fails: `has_function_privilege`, `pg_has_role`, `parse_ident`, `regexp_replace` missing; `~ ANY (array)`, a schema-qualified function call and `jsonb_array_elements` in `FROM` not supported; `pg_aggregate` and `pg_timezone_names` missing |

PostgREST is the hardest kind of client for an emulated Postgres: it reads the catalog to build its API. Getting it to start needs about a dozen features upstream in Turso, some small (settings, `pg_postmaster_start_time`, accepting READ COMMITTED as snapshot isolation is debatable upstream), some large (privilege functions over a role model Turso is still building, set-returning JSON functions in `FROM`). That is upstream work of unknown length, outside kubemu's control.

### The exit criterion (as proposed; superseded by *Outcome*)

Options for M5's "Reference app on Turso":
1. **Keep PostgREST and fix Turso upstream** until it starts and serves `/info` and `/greetings`. Proves the most, but M5's end then depends on Turso's review queue and on gaps not yet visible.
2. **Exit on the reference chart's database path, with a plain-SQL client:** the chart unchanged except for the annotation and an init script without `pg_postmaster_start_time`/`server_version`, PostgREST swapped (in a test values file) for a client that runs ordinary SQL: a migration and CRUD through `psql` from the same `postgres` image, as a Job the BDD suite checks. Exercises everything kubemu itself adds (opt-in, image contract, init scripts, probes, Services, snapshots, faults). PostgREST on Turso becomes a tracked upstream gap with this table as its issue list.
3. **Both:** exit on 2, and send the small upstream fixes (settings, `pg_postmaster_start_time`, the missing catalog functions) to Turso as M5 work, leaving the large ones as issues.

Recommended: 3. kubemu's part is done and checked when 2 passes; the upstream fixes are worth sending regardless, and the reference app on Turso follows when Turso catches up.

## Consequences

- Taking Postgres out of a test is one annotation in a values file; production manifests stay valid, and a real cluster ignores it.
- The unchanged chart keeps its probes, init containers, Secrets and headless Service, so kubemu has to emulate the `postgres` image's contract (env, init scripts, `pg_isready` probes); charts that go beyond it (shell init scripts, extensions, a custom entrypoint) get a clear failure, not a silent one.
- kubemu takes on Turso's build (libpg_query, a large dependency tree) and a pinned git dependency outside crates.io, plus a short-lived branch for our upstream PRs.
- Each substituted database costs a `turso_core::Database` in kubemu's process instead of a Postgres server's processes and shared memory; the reference-app benchmark (PLAN.md §4.4) gains a Turso variant to show it.
- PLAN.md §7, §9 and §12 change: no `Database` CRD and no SQLite in M5; M5's exit criterion is decided above.
- Deferred: SQLite; a CRD; substitution per cluster in `kubemu.yaml`; disk-full faults through the `Env` I/O adapter; replacing a CloudNativePG `Cluster` with Turso (emulating the operator's Services and Secrets), which is the next most likely request.
