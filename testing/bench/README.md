# bench

Benchmarks for the resource and latency budgets in README §4.4 (`kubemu-bench`). Run `mise run bench` for an empty cluster and `mise run bench-reference` (root, network) for the reference app; CI runs both on every merge.

| Metric | How | Budget | Gate |
|---|---|---|---|
| `idle_rss_mib` | RSS of `kubemu up` 2 s after ready (`/proc/PID/status`) | < 20 MiB | budget, and > 25% over the baseline |
| `empty_cluster_ready_ms` | spawn of `kubemu up` until the default ServiceAccount answers 200 over HTTP | < 100 ms | budget |
| `fork_empty_us` | `Api::fork_cluster` of a settled empty cluster | < 50 ms | budget |
| `fork_10k_objects_us` | the same with 10k ConfigMaps | < 50 ms | budget |
| `ref_install_ready_ms` | `helm install` of [`testing/corpus/reference-app`](../corpus/reference-app) under `kubemu up --executor real` until `GET /info` through the ingress answers 200 (PostgREST answers only once it read Postgres), images cached | < 3 s | reported, not gated (README §12.3 step 10) |
| `ref_kubemu_rss_mib` | RSS of that `kubemu up` with the app running | - | tracked |
| `ten_clusters_ready_ms` | ten `kubemu up`s (own CIDRs), the app installed in all at once, until all ten answer | - | tracked |
| `ten_clusters_mem_mib` | host memory in use (`MemTotal - MemAvailable`) with the ten running, above what the host used before | < 8 GiB | budget |
| `ten_clusters_cpu_cores` | host CPU busy (`/proc/stat`) over 10 s, after 10 s of the ten running | < 4 cores | budget |

The ten-cluster run also fails when any app stops answering by the end or the kernel OOM-kills anything (`oom_kill` in `/proc/vmstat`). Memory and CPU are host-wide: pods' cgroups have no controllers enabled on every host (not in Amp orbs), and "fits a 4 vCPU / 8 GB runner" is a host question.

Each is the median of 5 runs (forks: of 50). Times are gated only by budget: shared CI runners are too noisy to compare with a baseline from another machine. Until M4 a fork is the store fork alone (ADR 0002); databases and volumes join it then.

`baseline.json` is the recorded baseline (`mise run bench-record`), from a 2-vCPU orb on 2026-11-28, release build: 4.1 MiB idle RSS, 4.1 ms to ready, under 1 µs per fork, empty or with 10k objects.

Reference app, measured on a 2-vCPU, 7.5 GiB orb on 2026-11-30 (release build): 5.8 s from `helm install` to serving, of which Postgres's `initdb` and init script take 3.8 s and the readiness probe period up to 1 s; `kubemu up` at 31 MiB RSS with the app running; ten clusters with the app serving after 31 s, using 649 MiB of host memory and 0.46 cores once settled, with no OOM kill.
