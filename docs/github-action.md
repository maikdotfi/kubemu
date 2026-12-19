# Run kubemu in GitHub Actions

The kubemu action starts a cluster with real containers for the rest of a job and exports `KUBECONFIG`. The stop action writes the test report, stops the cluster and uploads the report and fault logs as an artifact. It needs a Linux runner with passwordless `sudo`, such as GitHub's `ubuntu-latest` (amd64) or `ubuntu-24.04-arm`.

```yaml
jobs:
  e2e:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v5
      - uses: maikdotfi/kubemu@main
        id: kubemu
        with:
          images: docker.io/library/postgres:17.6-alpine ghcr.io/me/myapp:1.4.0
      - name: Install and test
        run: |
          helm install myapp ./chart --wait
          curl -fsS -H 'Host: myapp.test' http://127.0.0.1:${{ steps.kubemu.outputs.ingress-port }}/healthz
          go test ./e2e/... -v 2>&1 | go-junit-report >junit.xml
      - uses: maikdotfi/kubemu/stop@main
        if: always()
        with:
          junit: junit.xml
```

The action ships in releases from 0.2.0: pin it to a tag, such as `@v0.2.0`, or follow `@main`. It downloads the latest kubemu release unless `version` names one. Run the stop action with `if: always()`, so a failed test still gets its report and the cluster stops cleanly. `kubectl` and `helm` are preinstalled on GitHub's Ubuntu runners.

## Inputs

| Input | Default | What it does |
|---|---|---|
| `version` | `latest` | The kubemu release to download, such as `v0.2.0` |
| `kubemu` | | A kubemu binary to use instead, such as one your job built |
| `cluster` | `kubemu` | The cluster's name |
| `port` | `6443` | The API server's port on 127.0.0.1 |
| `ingress-port` | `8080` | The built-in ingress's port on 127.0.0.1; empty serves no Ingresses |
| `state-dir` | `/var/lib/kubemu` | Images, logs and fault logs |
| `images` | | The images your job pulls, separated by spaces; part of the cache key |
| `cache` | `true` | Cache downloaded image layers between runs |
| `args` | | More `kubemu up` flags, such as `--seed 42` |
| `timeout` | `60` | Seconds to wait for the cluster |

Outputs: `kubeconfig`, `server`, `ingress-port` and `seed`. The action also sets `KUBECONFIG`, `KUBEMU_SERVER_PORT` and `KUBEMU_CLUSTER` for later steps, so `kubectl`, `helm` and `kubemu faults|snapshot|report --server-port "$KUBEMU_SERVER_PORT"` reach the cluster without flags.

The stop action takes `junit` (your test runner's JUnit file), `report-args` (more `kubemu report` flags, such as `--map CASE=CLUSTER`), `path` (where to write, default `$RUNNER_TEMP/kubemu-report`) and `artifact-name` (default `kubemu-report`; empty uploads nothing).

## What the stop action uploads

- `report.xml`: your JUnit with each case's cluster, seed, schedule and fault count, and its fault log in `<system-out>`. Without `junit`, one case per cluster. See [Test your chart or operator with Gherkin](testing-with-gherkin.md) for how cases join clusters by name.
- `report.json` and `summary.txt`: the same as JSON and as text. The summary also goes into the job summary.
- `faults/<cluster>.jsonl`: every fault that fired, per cluster, forks included. `kubemu faults diff` compares two runs' logs.
- `kubemu-up.log`: kubemu's own log.

To rerun with the same keys and fault decisions, pass the `seed` output of the first run back as `args: --seed N`.

## The image cache

The action caches the compressed image layers kubemu downloaded (`<state-dir>/images/blobs`) with `actions/cache`. A later run asks the registry only for each image's manifest, a few kilobytes, and unpacks the cached layers on the first pod that needs them, which is local disk work.

The cache key is the image store's version, the runner's OS and architecture, and the `images` input. List the images your job pulls there: a run restores the newest cache for the same list, and the stop action saves a new one when the run downloaded something new. When you change the list, the first run starts cold. Set `cache: false` to turn it off.

Unpacked layers aren't cached: they belong to root and hold overlay whiteouts, which `actions/cache` can't save or restore.
