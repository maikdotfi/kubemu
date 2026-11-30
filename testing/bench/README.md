# bench

Benchmarks for the resource and latency budgets in README §4.4 (`kubemu-bench`). Run `mise run bench` for an empty cluster and `mise run bench-reference` (root, network) for the reference app; CI runs both on every merge.

| Metric | How | Budget | Gate |
|---|---|---|---|
| `idle_rss_mib` | RSS of `kubemu up` 2 s after ready (`/proc/PID/status`) | < 20 MiB | budget, and > 25% over the baseline |
| `empty_cluster_ready_ms` | spawn of `kubemu up` until the default ServiceAccount answers 200 over HTTP | < 100 ms | budget |
| `fork_empty_us` | `Api::fork_cluster` of a settled empty cluster | < 50 ms | budget |
| `fork_10k_objects_us` | the same with 10k ConfigMaps | < 50 ms | budget |
| `ref_install_ready_ms` | `helm install` of [`testing/corpus/reference-app`](../corpus/reference-app) under `kubemu up --executor real` until `GET /info` through the ingress answers 200 (PostgREST answers only once it read Postgres), images cached | < 10 s | budget |
| `ref_kubemu_rss_mib` | RSS of that `kubemu up` with the app running | - | tracked |
| `ten_clusters_ready_ms` | ten `kubemu up`s (own CIDRs), the app installed in all at once, until all ten answer | - | tracked |
| `ten_clusters_mem_mib` | host memory in use (`MemTotal - MemAvailable`) with the ten running, above what the host used before | < 8 GiB | budget |
| `ten_clusters_cpu_cores` | host CPU busy (`/proc/stat`) over 10 s, after 10 s of the ten running | < 4 cores | budget |

The ten-cluster run also fails when any app stops answering by the end or the kernel OOM-kills anything (`oom_kill` in `/proc/vmstat`). Memory and CPU are host-wide: pods' cgroups have no controllers enabled on every host (not in Amp orbs), and "fits a 4 vCPU / 8 GB runner" is a host question.

Each is the median of 5 runs (forks: of 50). Times are gated only by budget: shared CI runners are too noisy to compare with a baseline from another machine. Until M4 a fork is the store fork alone (ADR 0002); databases and volumes join it then.

`baseline.json` is the recorded baseline (`mise run bench-record`), from a 2-vCPU orb on 2026-11-28, release build: 4.1 MiB idle RSS, 4.1 ms to ready, under 1 µs per fork, empty or with 10k objects.

Reference app, measured on a 2-vCPU, 7.5 GiB orb on 2026-11-30 (release build): 5.8 s from `helm install` to serving, of which Postgres's `initdb` and init script take 3.8 s and the readiness probe period up to 1 s; `kubemu up` at 31 MiB RSS with the app running; ten clusters with the app serving after 31 s, using 649 MiB of host memory and 0.46 cores once settled, with no OOM kill.

## App continuity across a Helm config change, kubemu vs kind

[`scripts/reference-continuity.sh`](../../scripts/reference-continuity.sh) (issue #6) runs one scenario on either target with the same chart, images and assertions: `helm install` the reference app and wait for `GET /info` through the ingress, write a row, record the app Service's UID and cluster IP, then `helm upgrade --reuse-values --set app.motd=...`, which PostgREST reads as its `app.settings.motd` config and `/info` serves. After the rollout, the new setting must come back through the app, the row must read back and the Service's UID and IP must be unchanged. Each run starts a fresh cluster, so the isolation cost is a new cluster per run plus the teardown (`reset`). An untimed priming run fills the image caches first: kubemu's `--state-dir` image store, which the runs share, and the host's Docker for kind, whose images go into each new node with `kind load image-archive`.

`.github/workflows/reference-continuity.yml` runs both targets one after the other on one runner (`workflow_dispatch`, input `runs`). Both run as root (`sudo`, see the script's header): kubemu's real executor needs root, and the memory sampler reads every process's `smaps_rollup`.

Run [46528142559](https://github.com/maikdotfi/kubemu/actions/runs/46528142559) on 2026-11-30: GitHub `ubuntu-latest` (4 vCPU, 16 GiB, Docker 29.4.2), release build, kind 0.33.0 with ingress-nginx 1.15.1. Medians of 3 warm runs (images cached; runs within 2% of each other):

| | kubemu (`up --executor real`) | kind | kind / kubemu |
|---|---|---|---|
| Cluster ready: API serving and the ingress controller up (kind: `kind create cluster`, image load, ingress-nginx rollout) | 0.15 s | 42.2 s | 280× |
| App ready: `helm install` until `/info` answers through the ingress | 3.2 s | 13.3 s | 4.2× |
| `helm upgrade` until every assertion passed | 1.3 s | 7.9 s | 5.9× |
| Total wall time, cluster start to the last assertion | 4.8 s | 63.6 s | 13× |
| Peak memory: summed PSS of every host process above the idle host (0.5 s samples; kind includes dockerd and containerd) | 177 MiB | 1199 MiB | 6.8× |
| Reset: tearing the cluster down | 0.29 s | 2.2 s | 7.6× |

With a cold cache, kubemu's priming run pulled the images inside its total of 8.0 s. kind's priming run loaded the same cached images and took 54 s to cluster readiness, against 42 s in the warm runs. These numbers do not include the API startup and fork figures above, which measure an empty cluster and the store alone.
