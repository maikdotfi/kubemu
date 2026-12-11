# bench

Benchmarks for the resource and latency budgets in PLAN.md §4.4 (`kubemu-bench`). Run `mise run bench` for an empty cluster, `mise run bench-reference` (root, network) for the reference app and `mise run bench-corpus` (root, network) for the cert-manager and CloudNativePG corpus cases; CI runs all of them on every merge.

| Metric | How | Budget | Gate |
|---|---|---|---|
| `idle_rss_mib` | RSS of `kubemu up` 2 s after ready (`/proc/PID/status`) | < 20 MiB | budget, and > 25% over the baseline |
| `empty_cluster_ready_ms` | spawn of `kubemu up` until the default ServiceAccount answers 200 over HTTP | < 100 ms | budget |
| `snapshot_fork_ms` | a scenario fork, end to end (ADR 0033): `kubemu up --executor sim` shaped like the reference app (two Deployments of one Ready pod each, their Services) plus 10k ConfigMaps is saved as a snapshot; each fork is timed from `POST /kubemu/v1alpha1/clusters` (what `kubemu snapshot fork` sends) until the fork's API answers its first request, which is after its controllers' first settle; median of 11 forks, each stopped before the next | < 50 ms | budget |
| `fork_empty_us` | `Api::fork_cluster` of a settled empty cluster, the store fork alone | < 50 ms | budget |
| `fork_10k_objects_us` | the same with 10k ConfigMaps | < 50 ms | budget |
| `ref_install_ready_ms` | `helm install` of [`testing/corpus/reference-app`](../corpus/reference-app) under `kubemu up --executor real` until `GET /info` through the ingress answers 200 (PostgREST answers only once it read Postgres), images cached | < 10 s | budget |
| `ref_kubemu_rss_mib` | RSS of that `kubemu up` with the app running | - | tracked |
| `ref_cold_pull_ms` | `kubemu image pull` of the reference app's images (its `values.yaml`'s `image:` lines) into an empty store, once, before the installs ([#64](https://github.com/maikdotfi/kubemu/issues/64)) | - | tracked |
| `ten_clusters_ready_ms` | ten `kubemu up`s (own CIDRs), the app installed in all at once, until all ten answer | - | tracked |
| `ten_clusters_mem_mib` | host memory in use (`MemTotal - MemAvailable`) with the ten running, above what the host used before | < 8 GiB | budget |
| `ten_clusters_cpu_cores` | host CPU busy (`/proc/stat`) over 10 s, after 10 s of the ten running | < 4 cores | budget |
| `cm_install_ready_ms` | `helm install` of [cert-manager](../corpus/cert-manager) (chart pulled beforehand, Helm 4's defaults, `crds.enabled=true`) on a fresh `kubemu up --executor real` until it exits, which is after its startupapicheck hook had the webhook admit a Certificate; images cached | < 30 s | budget |
| `cm_certificate_ready_ms` | then a self-signed ClusterIssuer and a Certificate applied until the Certificate is Ready | < 5 s | budget |
| `cm_kubemu_rss_mib` | RSS of that `kubemu up`, 5 s later | - | tracked |
| `cm_mem_mib` | host memory in use above what it used before that `kubemu up` started, at the same time | < 512 MiB | budget |
| `cnpg_operator_ready_ms` | `kubectl apply --server-side` of [CloudNativePG](../corpus/cloudnative-pg)'s release manifest on a fresh `kubemu up --executor real` until the operator's Deployment has rolled out; images cached | < 20 s | budget |
| `cnpg_cluster_ready_ms` | then the case's three-instance `Cluster` (applied again until the operator's webhooks admit it) until it has three ready instances and is healthy | < 120 s | budget |
| `cnpg_kubemu_rss_mib` | RSS of that `kubemu up`, 5 s later | - | tracked |
| `cnpg_mem_mib` | host memory in use above what it used before that `kubemu up` started, at the same time | < 1.5 GiB | budget |

The ten-cluster run also fails when any app stops answering by the end or the kernel OOM-kills anything (`oom_kill` in `/proc/vmstat`). Memory and CPU are host-wide: pods' cgroups have no controllers enabled on every host (not in Amp orbs), and "fits a 4 vCPU / 8 GB runner" is a host question.

Each is the median of 5 runs (store forks: of 50, scenario forks: of 11; `--runs` changes only the 5). The corpus cases' first run pulls the images and is not counted. Times are gated only by budget: shared CI runners are too noisy to compare with a baseline from another machine. `snapshot_fork_ms` runs in sim mode, so without root: real mode adds the fork's network namespace and volume overlays, which the reference-app fork test (#35) will cover.

`baseline.json` is the recorded baseline (`mise run bench-record`), from a 2-vCPU orb on 2026-11-28, release build: 4.1 MiB idle RSS, 4.1 ms to ready, under 1 µs per fork, empty or with 10k objects. `snapshot_fork_ms` was added on 2026-12-05 from a 2-vCPU orb, release build: 32 ms.

`snapshot_fork_ms` gates the PLAN.md §4.4 fork budget (< 50 ms) for a reference-app-sized snapshot only, as the project owner approved on 2026-12-05. Measured: 17.8 ms in CI (run [47568936979](https://github.com/maikdotfi/kubemu/actions/runs/47568936979), `ubuntu-latest`), 32 ms on a 2-vCPU orb; medians of 11 forks. Larger workloads are over that budget: a fork's first settle writes every pod, ReplicaSet and Deployment, and under the sim executor it runs until the restarted pods are Ready again once its rounds take longer than the sim's 100 ms minimum sandbox start. Their target is 100 pods in < 2 s, as the project owner set on 2026-12-06 ([#49](https://github.com/maikdotfi/kubemu/issues/49)): ~1.47 s on the orb (median of 5, 50 Deployments × 2 pods with Services), down from ~1.73 s before cheaper writes and controller rounds. Not gated. The fork's first request also waits behind the controller loop's rounds ([#50](https://github.com/maikdotfi/kubemu/issues/50)).

Reference app, measured on a 2-vCPU, 7.5 GiB orb on 2026-11-30 (release build): 5.8 s from `helm install` to serving, of which Postgres's `initdb` and init script take 3.8 s and the readiness probe period up to 1 s; `kubemu up` at 31 MiB RSS with the app running; ten clusters with the app serving after 31 s, using 649 MiB of host memory and 0.46 cores once settled, with no OOM kill. Rerun on 2026-12-04 with Helm 4's defaults (server-side apply; before, the bench passed `--server-side=false`), medians of 3, on an orb that had just run the corpus benches: 7.6 s to serving, 40 MiB RSS; ten clusters serving after 55 s, using 1660 MiB and 1.5 cores, no OOM kill. These are within budget; the difference from the earlier run is not yet explained.

Operator corpus cases, measured on the same orb on 2026-12-04 (release build, medians of 3 warm runs): cert-manager installs in 9.2 s and issues a self-signed Certificate 1.5 s later, with `kubemu up` at 77 MiB RSS and 90 MiB more host memory in use. CloudNativePG's operator rolls out in 7.3 s; its three-instance Cluster is healthy 60.5 s later (`initdb`, then the two replicas cloned one after the other), with `kubemu up` at 84 MiB RSS and 741 MiB more host memory in use, most of it the three Postgres servers. The budgets are about two to three times these numbers, for shared runners' noise. The cold priming run's Postgres image (263 MB compressed) took about 10 minutes to pull on the orb.

Cold pulls, measured on a 2-vCPU orb on 2026-12-11 (release build without LTO, `kubemu image pull` into an empty store, the same binary with the old and new image store, alternating runs): up to three layers at once, each extracted while it downloads ([#64](https://github.com/maikdotfi/kubemu/issues/64)), took ingress-nginx's controller v1.15.1 (116 MB) from 14.8 s to 10.4 s, `postgres:17.6-alpine` (111 MB) from 16.6 s to 11.4 s (each the mean of 2 runs, which were within 1 s of each other) and CloudNativePG's `postgresql:18.0-system-trixie` (276 MB) from 38.5 s to 25.4 s (1 run each).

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

## Real Helm charts launched, scaled and torn down, kubemu vs kind

[`scripts/workload-bench.sh`](../../scripts/workload-bench.sh) runs the Gherkin scenarios of [`workloads/lifecycle.feature`](workloads/lifecycle.feature) step by step on either target and times each step. The scenarios use public charts with their own images: [podinfo](https://github.com/stefanprodan/podinfo) 6.9.4, scaled 2 → 20 → 1 and uninstalled; [NATS](https://github.com/nats-io/k8s) 2.15.3 with JetStream (a StatefulSet with a volume), with a message stored through `kubectl exec` and its namespace deleted; and ten podinfo releases installed at once, then their namespaces deleted. Each run starts one fresh cluster. An untimed priming run fills the image caches first (kind: the images go into the node with `kind load image-archive`, timed as part of the cluster start). It is a manual comparison, not a CI gate. `.github/workflows/workload-bench.yml` runs both targets on one runner (`workflow_dispatch`, input `runs`).

Run [47915883985](https://github.com/maikdotfi/kubemu/actions/runs/47915883985) on 2026-12-07: GitHub `ubuntu-latest`, release build, kind 0.33.0. Medians of 3 warm runs:

| Step | kubemu | kind | kind / kubemu |
|---|---|---|---|
| Cluster ready (kind: `kind create cluster` and image load) | 0.17 s | 16.5 s | 97× |
| podinfo: `helm install` until 2 replicas are available | 2.3 s | 14.9 s | 6.4× |
| podinfo: scaled to 20 until available | 2.5 s | 5.3 s | 2.1× |
| podinfo: scaled to 1 until the other 19 pods are gone | 3.2 s | 5.7 s | 1.8× |
| podinfo: `helm uninstall` until no pods are left | 3.1 s | 4.0 s | 1.3× |
| NATS: `helm install` until the StatefulSet is ready | 10.3 s | 15.1 s | 1.5× |
| NATS: a stream created and a message stored through `kubectl exec` | 0.27 s | 0.37 s | 1.4× |
| NATS: namespace deleted until gone | 0.11 s | 15.5 s | 140× |
| NATS three-node cluster (skipped on kubemu in this run, #52) | skipped | 15.8 s to ready | - |
| Ten podinfo releases: parallel `helm install` until all are available | 3.5 s | 14.2 s | 4.0× |
| Ten podinfo releases: namespaces deleted until gone | 3.2 s | 12.1 s | 3.8× |
| Teardown | 0.06 s | 1.1 s | 18× |
| Total, without the three-node scenario (kind: 112.7 s of its 144.9 s) | 29.0 s | 112.7 s | 3.9× |

The apps set a floor that is the same on both targets. podinfo sleeps 3 s on `SIGTERM` before it exits, so scaling down and deleting take at least 3 s. The NATS chart's startup probe waits 10 s before its first check. kubemu's times are mostly that floor. kind adds its control plane: system pods still starting when the first chart installs, the namespace controller and local-path volume cleanup. On a 2-vCPU orb the kubemu run takes 34.3 s in total. kind does not start in an orb.

Two gaps showed up and are worked around or skipped in the scenarios. The NATS chart's config-reloader sidecar needs `shareProcessNamespace` (#53), so the scenarios turn it off. A three-node NATS cluster did not form, because EndpointSlices ignored `publishNotReadyAddresses` and carried no pod hostnames (#52, fixed since this run; the scenario now runs on kubemu too). Scaling podinfo past this benchmark on a 2-vCPU orb (100, then 200 replicas) showed that `kubemu up`'s idle CPU (#54) and its RSS and thread count (#55) grow with the number of pods.
