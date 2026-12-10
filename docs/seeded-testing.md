# Seeded testing: what a seed reproduces

kubemu has three kinds of seeded tests, and a seed means something different in each. In the **DST simulator**, a seed reproduces the whole run, byte for byte. In **fault schedules** under real workloads, a seed reproduces which faults fire, but not when the app does things. In the **informer harness**, a seed only steers which faults are tried, so a failing seed may pass the next time.

```mermaid
flowchart LR
    seed(["seed"])
    seed --> dst
    seed --> faults
    seed --> inf

    subgraph dst["DST simulator: testing/sim"]
        d1["virtual clock + Xoshiro RNG<br/>from kubemu_env::Env"]
        d2["clients, controllers, scheduler<br/>stepped one at a time"]
        d3["trace hash"]
        d1 --> d2 --> d3
    end

    subgraph faults["Fault schedules: kubemu up --executor real"]
        f1["FaultSchedule seed"]
        f2["decision = f of seed, point, target, n"]
        f3["fault log"]
        f1 --> f2 --> f3
    end

    subgraph inf["Informer harness: testing/informer-go"]
        i1["Go math/rand seeded"]
        i2["real goroutines, real clock,<br/>real sockets to kubemu up"]
        i3["pass or fail"]
        i1 --> i2 --> i3
    end

    d3 --> r1["Fully replayable:<br/>same seed, same trace"]
    f3 --> r2["Decisions replayable:<br/>app timing is not"]
    i3 --> r3["Not replayable:<br/>seed steers, timing decides"]

    classDef good fill:#d4f4dd,stroke:#2b8a3e
    classDef mid fill:#fff3bf,stroke:#e67700
    classDef bad fill:#ffe3e3,stroke:#c92a2a
    class r1 good
    class r2 mid
    class r3 bad
```

## The determinism boundary makes DST possible

Core crates never touch the real clock, RNG, threads, files, network or `HashMap` iteration order. They get time and randomness from `kubemu_env::Env`, and the clippy lints in `clippy.toml` enforce that rule. `kubemu up` passes in `kubemu-env-real`. The simulator passes in `kubemu-env-sim`, which has a clock that moves only when the harness advances it and a `Xoshiro256StarStar` seeded from the run's seed. That is why AGENTS.md forbids changing the Xoshiro output stream: if the stream changed, every saved seed would replay as a different run.

```mermaid
flowchart TB
    subgraph core["Core crates: kubemu-api, store, controllers, scheduler, faults, ..."]
        code["logic"]
    end
    env{{"kubemu_env::Env<br/>clock + rng"}}
    code -->|"now, rng"| env
    env -->|"kubemu up"| real["kubemu-env-real<br/>wall clock, OS randomness"]
    env -->|"tests, DST"| sim["kubemu-env-sim<br/>virtual clock, seeded Xoshiro"]
    lint["clippy determinism lints"] -.->|"forbid direct clock, rng,<br/>threads, fs, net, HashMap"| core
```

## The DST simulator replays a seed exactly

`kubemu-sim` builds whole clusters in one process. One seeded RNG chooses every step: which writer, informer, lister, fork or controller goes next, and what it sends. Every request still goes through the real `Api::handle`. Invariants are checked after each step and again once everything has settled. Each step also appends a line to a trace, and the run's identity is the FNV hash of that trace.

`--check-determinism` runs each seed twice and fails if the two hashes differ. That catches accidental nondeterminism, such as an unordered map or a stray real clock, even when no invariant broke.

```mermaid
sequenceDiagram
    autonumber
    participant H as kubemu-sim harness
    participant R as seeded Xoshiro
    participant A as actors: writers, informers,<br/>listers, controllers, scheduler
    participant API as Api::handle + store
    participant T as trace

    H->>R: seed = N
    loop each step, up to --steps
        H->>R: pick actor + action
        H->>A: run one action
        A->>API: request, through the real path
        API-->>A: response or watch events
        H->>H: check invariants
        H->>T: append a line
    end
    H->>H: stop clients, advance virtual time<br/>until controllers settle
    H->>H: check settled invariants:<br/>GC done, rollouts done, no lost events
    H->>T: hash = fnv1a of the trace
    Note over H,T: --check-determinism runs seed N again<br/>and both hashes must match
```

Where it runs: `cargo test -p kubemu-sim` replays the regression seeds, CI sweeps seeds 0 to 999 on every push through `scripts/dst-sweep.sh`, and nightly sweeps 2,000 new seeds derived from the date.

## A failing seed becomes a permanent test

```mermaid
flowchart LR
    n["nightly sweep<br/>2000 new seeds"] -->|"FAIL seed=1234"| issue["issue filed with<br/>kubemu-sim --seed 1234 --steps 500"]
    issue --> replay["replay locally:<br/>same seed, same failure"]
    replay --> fix["fix + focused unit test"]
    fix --> reg["add '1234 500' to<br/>testing/sim/regressions.txt"]
    reg --> ct["cargo test replays it<br/>on every push"]
```

The differential fuzzer (`testing/oracle-fuzz`) works the same way. A seed generates objects and patches, and the fuzzer sends them to kubemu and to upstream's Go code (`testing/oracle-go`) and compares the answers. Failing seeds go into `testing/oracle-fuzz/regressions.txt`. Both sides are pure functions of their input, so a fuzz seed replays exactly too.

## Fault schedules replay decisions, not timing

Real pods run real binaries such as Postgres and PostgREST on the real clock, so their timing changes between runs. ADR 0034 therefore does not draw faults from one shared random stream. If it did, a single extra connection would shift every later fault. Instead, each decision is a pure function of the schedule seed, the injection point, the target, and n, the count of decisions already made for that point and target. The 3rd connection to `default/db:5432` gets the same answer in every run, however many DNS queries came before it.

```mermaid
flowchart LR
    subgraph run1["Run 1"]
        a1["conn #1 to db:5432"] --> a2["conn #2"] --> a3["conn #3"]
        x1["DNS query #1 for db"]
    end
    subgraph run2["Run 2: app made an extra DNS query"]
        b1["conn #1 to db:5432"] --> b2["conn #2"] --> b3["conn #3"]
        y1["DNS query #1"] --> y2["DNS query #2: extra"]
    end
    dec{{"decide seed, point, target, n"}}
    a3 --> dec
    b3 --> dec
    dec --> same["conn #3 gets the same fault<br/>in both runs"]
```

`scripts/reference-app-chaos.sh` checks this in CI. It runs one schedule against two forks of the same snapshot, then `kubemu faults diff` checks that the two fault logs agree decision by decision, and `kubemu replay` checks the log against a third fork. What stays unreproduced is the app's own behavior between faults.

## The informer harness cannot replay a seed

**What it is.** An informer is client-go's cache of a resource. A reflector inside it lists all objects, then watches for changes, resumes the watch after a disconnect, and lists everything again when the server answers 410 Gone because the history it asked for is gone. Nearly every controller and operator is built on informers, so if they drift, real operators silently act on stale data. The harness, `testing/informer-go`, is a Go program that uses client-go 1.37 with default settings against a real `kubemu up`. It is M1's exit criterion and runs for 20 seconds on every push and 30 minutes nightly.

**What it does.** The harness starts `kubemu up` with a short watch log of 200 events, so resumed watches run past it and get 410. Four writers churn ConfigMaps and pods across three namespaces. A fault injector wraps the informers' HTTP transport. It fails about 1 in 10 requests, delays watches so their resume point ages out, and cuts watch streams after 0.2 to 2 seconds. Then the faults stop, and every cache must match what the server lists. The harness also requires that every handler saw resourceVersions only go up, that no handler got an add for an object it already had, and that the run actually exercised watch-lists, resumed watches, 410s with relists, and bookmarks.

```mermaid
sequenceDiagram
    autonumber
    participant W as 4 writers<br/>rand seeded seed*1000+i
    participant K as kubemu up<br/>real clock, watch log 200
    participant J as fault injector<br/>rand seeded with seed
    participant I as client-go informers<br/>reflector goroutines

    W->>K: create, update, delete ConfigMaps and pods
    I->>J: list / watch
    J->>J: roll: fail 1 in 10?<br/>delay 0.3 to 1.5 s?<br/>cut after 0.2 to 2 s?
    J->>K: forward, maybe after a delay
    K-->>J: events, bookmarks
    J--xI: cut the stream
    I->>J: resume watch at its last resourceVersion
    J->>K: forward
    K-->>I: 410 Gone, history too old
    I->>J: relist
    Note over W,I: The Go scheduler, network and real clock decide<br/>the order of these requests, and so which request<br/>gets which random number
    W->>W: stop after duration
    J->>J: disable faults
    I->>K: settle for up to 60 s
    I->>I: check: cache equals server list,<br/>handler state equals cache,<br/>resourceVersions never go backwards
```

**Why a seed does not reproduce.** Every request takes the next number from one shared `math/rand` stream, so the faults depend on the order in which requests arrive. That order comes from goroutine scheduling, socket timing and the real clock, none of which the seed controls. A run that fails with seed 7 may pass with seed 7 the next time. This is the gap in `known-gap` issue #46, and the code admits it in `injector.roll`: "Faults depend on the seed, but the interleaving with the server does not, so runs are not exactly replayable."

The informer behaviors themselves are also tested deterministically. The DST simulator's informers do paginated lists, watches with bookmarks, injected drops and 410s, and relists, all in virtual time. The Go harness exists to check that the real client-go code gets along with kubemu's real HTTP server, which the simulator does not run.

## What this means for v1

README §15 asks that "any failing chaos run reproduces from its seed". That holds today for the DST simulator, the fuzzer, and the fault decisions in chaos runs. It does not hold for the informer harness. Two fixes would close the gap. One gives the injector a decision per request, keyed like ADR 0034's points by resource, namespace and request count, so the same request gets the same fault even when arrival order changes. The other narrows the v1 promise to the layers whose order kubemu controls. Neither fix makes client-go's own goroutine timing replayable.
