# 0034: Fault schedules: a control-API object per cluster, decisions seeded per injection point and target, faults logged as data

- Status: Accepted (signed off by the project owner, 2026-12-05)
- Date: 2026-12-05
- Builds on: [0001](0001-sim-executor.md) (deterministic core, effects in the shell), [0003](0003-pod-networking.md) (userspace Service proxy and DNS), [0022](0022-ingress-proxy-and-tls.md) (ingress proxy), [0033](0033-snapshots-and-forks.md) (forks, the control endpoint, cgroup freeze)

## Context

M4's remaining exit criteria are "fault replay identical across runs" and "example BDD suite with chaos" (PLAN.md §12). PLAN.md §3.2 L1 lists the faults: pod and node kill, network partition, latency, packet loss, connection resets, DNS failure, watch delay and drop, API errors (409/429/500/timeouts), disk full. §3.3 says a `FaultSchedule` holds a seed, generators (probability, targets, time window) and scripted faults; every injected fault is logged with its seed, logical time and target; and `kubemu replay --seed X --trace run.json` reproduces the schedule.

What exists:
- `kubemu-faults` has an M0 `FaultSchedule`: one `FaultConfig` of two probabilities (watch drop, watch gone), decisions drawn from `Env::rng`, each fired fault recorded as `Injected { at, target, fault }`. Only the sim uses it (`testing/sim`, the watch sync of its informers). `kubemu up` lists `kubemu faults` as an M4 command but has none.
- Every network hop that pods use is already ours, in userspace: the Service proxy (`kubemu-runtime::network::serve_tcp`, one accept loop per Service port, backend picked by `kubemu_net::proxy::pick`), cluster DNS (`serve_dns` over `kubemu_net::dns::answer`) and the ingress proxy (`kubemu-runtime::ingress`). All three take their decisions from a pure core and only move bytes in the shell.
- The API server's requests go through `Api::handle`, synchronous and per cluster; watches are served from the store's log.
- The real executor can stop a container with a grace period (`stop_container`) and freeze a cluster's cgroup (ADR 0033). A cluster has one node.
- Since ADR 0033, one `kubemu up` serves several clusters, each with its own controllers, executor, network namespace and listeners, managed over `/kubemu/v1alpha1` on the first cluster's loopback listener.

What constrains it:
- Real workloads are not deterministic: their timing, retries and connection counts change from run to run. A schedule that draws faults from one shared random stream in arrival order would diverge after the first extra connection.
- No real clock or rng outside `kubemu-env-real` (ADR 0001); the core stays synchronous and returns decisions for the shell to carry out.
- Traffic between pods on one bridge that does not go through a Service (pod IP to pod IP) never crosses our proxies. Neither does a container's disk I/O.

## Options

**Where a schedule lives**
1. **A control-API object per cluster.** `kubemu faults apply -f schedule.yaml --cluster C` sends it to `/kubemu/v1alpha1/clusters/C/faultschedule`; `kubemu faults get` and `kubemu faults clear` read and remove it. It is cluster data: it is saved with a snapshot and inherited by forks unless replaced. The YAML looks like a Kubernetes object (`apiVersion: kubemu.dev/v1alpha1`, `kind: FaultSchedule`), so it can become a CRD later without changing the file format.
2. **A CRD in each cluster's own store**, as PLAN.md §3.3 says. `kubectl apply` works, but the workload under test (or an operator with wide RBAC) can see, edit or delete it; it needs validation, a status and a controller that is not a cluster controller; and kubemu's own state would mix with the user's objects in snapshots, watches and the trace differential.
3. **A file passed at startup** (`kubemu up --faults file`). Simplest, but a BDD scenario cannot change faults between steps, and forks could not get their own.

**What decides whether a fault fires**
1. **Seeded per injection point and target.** Each decision is a pure function of `(schedule seed, injection point, target, n)`, where `n` counts the decisions already taken for that point and target (the 3rd connection to `default/db:5432`, the 12th DNS query for `db.default.svc`). The core holds the counters and draws from a `Xoshiro256StarStar` seeded from the hash of that tuple (the stream itself unchanged). An extra connection to one Service shifts only that Service's decisions.
2. **One stream for the whole schedule**, as the M0 `FaultSchedule` does. Correct in the sim, where the order of events is itself seeded, but under real workloads every timing change reshuffles every later fault.
3. **A precomputed timeline** ("at t=12 s partition A from B"). Fully reproducible in time, but faults land on whatever happens to run at that instant, and probabilistic faults per connection cannot be expressed.

**Time**
1. **Windows relative to when the schedule is applied**, measured with `Env`'s clock: the real clock under `kubemu up`, the virtual one under the sim. A window gates generators (`after: 10s`, `for: 30s`); it does not feed the random draws.
2. **Logical time only** (a count of API writes or controller rounds). Deterministic, but users cannot think in it, and it does not advance while a workload waits on the network.

**Injection points in M4**
1. **The ones kubemu already owns.** Service proxy and ingress proxy: connection refused, reset after N bytes, added latency, a stall (blackhole), per connection and direction. DNS: SERVFAIL, NXDOMAIN, no answer, delay. API server: an error status (409, 429 with `Retry-After`, 500, 503) or a timeout for matching requests, by verb, resource, namespace and user agent; watch drop, watch gone and watch delay. Pods: kill (SIGKILL to the containers, the kubelet restarts per policy), pause (freeze the pod's cgroup for a duration). Node: kill (every pod of the cluster at once, then the kubelet resumes as after a reboot, the same path a fork uses) and pause (freeze the cluster's cgroup).
2. **Also packet-level faults** (loss, partition of pod-to-pod traffic) with `tc netem` or nftables in the cluster's namespace. Covers traffic that bypasses Services, but faults then live in the kernel, outside the decisions we log, and loss below TCP is mostly seen as latency anyway.

## Decision

**A control-API object per cluster (1), decisions seeded per injection point and target (1), windows relative to the schedule's start (1), and M4 covers the points kubemu owns (1).**

### The schedule

```yaml
apiVersion: kubemu.dev/v1alpha1
kind: FaultSchedule
seed: 42
generators:
  - fault: connection-reset         # or refuse, latency, stall
    target: {service: default/db, port: 5432}
    probability: 0.05
    afterBytes: [0, 4096]           # drawn per connection
    window: {after: 10s, for: 60s}
  - fault: api-error
    target: {verbs: [update, patch], resources: [leases], userAgent: "cnpg*"}
    status: 409
    probability: 0.1
  - fault: dns
    target: {name: "*.default.svc.cluster.local"}
    answer: servfail
    probability: 0.2
scripted:
  - {at: 30s, fault: pod-kill, target: {namespace: default, labelSelector: "app=postgres"}}
  - {at: 45s, fault: node-pause, for: 5s}
```

A target names Services, hosts or pods the way Kubernetes users already do: a Service, a label selector, an ingress host, a DNS name pattern, API verbs and resources. A cluster has at most one schedule; applying replaces it and restarts its counters and windows. `kubemu faults clear` removes it.

### Determinism and replay

Fault injection is not DST. DST (ADR 0001) checks kubemu's own logic and replays a whole run from a seed. Fault schedules exist to find bugs in real workloads, such as operators' reconcile loops, whose goroutine scheduling, retries and timing we neither control nor can reproduce. So a schedule promises reproducible fault *decisions*, not a reproducible execution of the workload. A failure it finds is debugged from the fault log and the workload's own logs, and fixed bugs are guarded by rerunning the schedule many times, not by a single exact replay.

- The core crate `kubemu-faults` grows into the decision engine: `FaultSchedule` parses and validates the object, keeps the per-(point, target) counters and answers each injection point's question ("connection n to this Service: what happens?") with a typed `Fault`, or none. It is synchronous, has no I/O and runs under DST. The M0 watch faults become two of its generators, so the sim keeps its coverage through the same type.
- The shells ask at the points listed above and carry the answer out: the proxies before connecting and while copying, DNS before answering, `Api::handle` before running a request, the executor and kubelet for kills and pauses.
- **What "replay identical" promises:** the same schedule and the same sequence of events at each point give the same faults, and the n-th event at a point gets the same decision in every run. Scripted faults fire at the same offsets. Under the sim executor the whole run is identical (ADR 0001). Under real workloads, a run that makes the same requests in a different order or timing still gets the same faults per request; a run that makes extra requests gets extra decisions only for those. The fault log of two runs can be diffed per point to show where they diverged.

### Logging and reports

Every fired fault is an `Injected` record (point, target, `n`, wall and logical time, fault and its parameters), kept per cluster in memory and appended to `<state-dir>/clusters/<cluster>/faults.jsonl`. `kubemu faults log --cluster C` prints it. A warning Event names the pod for pod and node faults, so `kubectl get events` shows them. The compat report (testing/compat) and the BDD helpers attach the log; the JUnit and JSON test reports (PLAN.md §9) are a later step.

### `kubemu replay`

`kubemu replay --cluster C --schedule schedule.yaml --log faults.jsonl` applies the schedule and, as it runs, compares each decision with the logged one for the same point, target and `n`, printing the first divergence. Under the sim, `mise run sim -- --seed X` already replays a whole run. A replay of a real workload's full history (requests and their order) is not attempted: it would need record-and-replay of the workload itself.

### Forks

A snapshot captures its cluster's schedule and counters. A fork starts with them, so forking `base` and applying nothing gives every scenario the same faults; `kubemu faults apply` on the fork replaces them for that scenario only. A fork's log starts empty.

### Deferred

- **Disk full:** needs a size limit per volume (a loop device or a quota per overlay upper) and is left to Turso (M5), where §3.2 lists database disk errors.
- **Clock skew:** containers share the host's clock; a time namespace per pod is possible but no target workload needs it yet.
- **Packet-level loss** with `tc`: later, if a workload needs it. Partitions between clusters wait for multi-cluster routing (M6).
- **Pod-to-pod TCP** (a client reaching a pod through a headless Service, or by pod IP): not faulted; see amendment 1.
- **UDP and SCTP Service ports**, which the proxy does not serve yet (#43).
- **A CRD view** of schedules, once the control API serves objects.

## Amendment 1: pod-to-pod TCP through a transparent proxy (2026-12-05)

- Status: Withdrawn (project owner, 2026-12-05): traffic through headless Services and to pod IPs is not faulted. Headless Services themselves are supported as before; only fault injection skips them. See *Outcome* below.

**Context.** The first implementation (a3cff20) showed the gap the decision left: the reference app reaches Postgres through a headless Service, so DNS answers with pod IPs and the connection goes pod to pod over the bridge, past every proxy. CloudNativePG's replication and most StatefulSet clients behave the same. A fault schedule that cannot touch a workload's database traffic misses the failures worth finding.

**Options.**
1. **Per-pod proxy addresses:** each headless endpoint gets its own address on the bridge, DNS answers with it, and the Service proxy forwards to the pod. Reuses the proxy, but the server sees the proxy as its peer, which breaks `pg_hba.conf` rules and CloudNativePG's checks of replica addresses, and clients that use pod IPs from the API (EndpointSlices, `status.podIP`) go around it.
2. **A transparent redirect in the cluster's network namespace:** nftables rules send pod-to-pod TCP to a userspace proxy that keeps the original source and destination addresses (TPROXY, or the original destination from `SO_ORIGINAL_DST` with the source preserved by binding to it). Covers every pod-to-pod TCP connection, however the client found the address.

**Decision: option 2.**
- A new injection point, `pod-connection`, decided by the same engine, with the same faults as the Service proxy (refuse, reset after N bytes, latency, stall). Its target is the destination: a pod label selector and port, or a Service whose endpoints are the destination (headless or not). The decision key is the destination pod and port, and `n` counts connections to it.
- The rules are installed only while the cluster's schedule has a generator or scripted fault at this point, and only for the destination pods and ports it targets; they are removed when the schedule is cleared or replaced. Traffic with no schedule takes the plain bridge path, at no cost.
- Peers see each other's real addresses, so source-IP checks keep working.
- Traffic to a Service cluster IP keeps going through the Service proxy; the redirect matches only destinations that are pod IPs, so a connection is never decided twice.
- UDP between pods is still not faulted. The rules live in the cluster's namespace and go with it on `kubemu down`, shutdown and the sweep.

**Consequences.** The chaos test can fault the reference app's Postgres traffic directly instead of a Service in front of the app. The privileged CI job gains a check that a redirected connection keeps the client's source address. The shell gains TPROXY or original-destination handling, which needs root, as the real executor already does (ADR 0004).

**Outcome.** A prototype in a scratch namespace laid out like a cluster's (a bridge, two pod namespaces on veths, a proxy in the bridge's namespace) showed that neither mechanism named above works as written on the bridge. With the original destination from `SO_ORIGINAL_DST` and the upstream socket bound to the client's address (`IP_TRANSPARENT`), the connect times out: the server answers the client's address and the bridge delivers the SYN-ACK straight to the client pod, never to the proxy. TPROXY has the same return-path problem and also needs bridge-level diversion and policy routing. What worked: a bridge-family rule sends only the targeted pod and port traffic (both directions) up to the IP stack, so br_netfilter is not needed; a prerouting `dnat` sends it to the proxy; the proxy reads `SO_ORIGINAL_DST`, sets the client's IPv4 address as its upstream socket's `SO_MARK`, and a postrouting rule `snat`s to the mark (encoded over netlink; the `nft` CLI rejects `snat to meta mark` on type grounds). The server then saw the client's real address and the client the server's, but the server sees the proxy's source port, not the client's.

The owner weighed that against its cost (a new injection point, two sets of rules in the kernel, the proxy, a privileged check, and NAT and conntrack to debug) and chose not to fault headless traffic. The chaos test keeps faulting the reference app's Service, DNS for the database's name and the database pod. If a workload needs it later (CloudNativePG replication is the likely one), start from the dnat and SNAT-by-mark design above.

## Amendment 2: ingress faults per HTTP request (2026-12-05)

- Status: Accepted (signed off by the project owner, 2026-12-05)

The decision above says the ingress proxy decides faults per connection. The implementation (a3cff20) decides them per HTTP request, keyed by the request's host, and the owner kept that. With keep-alive, the client's connection pooling decides which requests share a connection, so per-connection decisions would change with the client's pool rather than with what the workload asks for. Per request, the n-th request to a host gets the same decision in every run. An ingress `connection-reset` therefore closes the connection without a response instead of after a number of bytes. The Service proxy still decides per connection, because it sees only TCP.

## Consequences

- A BDD scenario can say "with 5% connection resets to the database" in one step and assert in the next, on a fork of a shared base, and the failing run's log tells which connection was reset.
- Replay is exact under the sim executor and per request under real workloads. That is weaker than the README's "replay identical across runs" for whole real runs, and the exit criterion is read as: the same schedule gives the same decisions for the same requests, checked by a privileged CI test that runs the reference app twice and diffs the fault logs per point.
- Pod-to-pod traffic, such as a client reaching Postgres through a headless Service, is not faulted (amendment 1, withdrawn); pod kills and pauses still reach those pods.
- The API error point sits on every request, so its cost is one counter lookup when no generator matches; the benchmarks gate it.
- `kubemu-faults` grows from 160 lines into the engine; `kubemu-runtime`, `kubemu-apiserver` and `kubemu-cli` gain the calls and the `faults` commands. The work order: engine and API errors (testable under DST), then the proxies and DNS, then pod and node faults, then replay and the reference-app chaos test.
