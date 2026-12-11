# kubemu

**Kubernetes for your tests, in one binary.** kubemu emulates the Kubernetes API server, controllers, scheduler and kubelet in a single Linux process, and runs your pods as real containers. Install your Helm chart or operator once, give every test its own copy of the cluster, break things on purpose with seeded faults, and get a JUnit report that says which faults hit which test.

```gherkin
Scenario: The site survives a flaky ingress
  Given the chart is installed in snapshot "base"
  And the scenario runs on a fork of snapshot "base"
  When this fault schedule is applied:
    """yaml
    apiVersion: kubemu.dev/v1alpha1
    kind: FaultSchedule
    seed: 1
    generators:
      - {fault: connection-reset, target: {host: site.test}, probability: 0.3}
    """
  Then a client that retries gets the home page 20 times
```

## Why kubemu

- **It starts in a fraction of a second.** A cluster with its ingress serves in 0.15 s; kind with ingress-nginx takes 42 s on the same runner. Installing a Postgres-backed app and passing its checks takes 4.8 s in total, against kind's 64 s ([measurements](testing/bench/README.md)).
- **It is small.** That app run peaks at 177 MiB of memory against kind's 1.2 GiB, so many clusters fit on one CI runner.
- **Every test gets its own cluster.** Save a snapshot after your chart is installed, then fork it per test: the objects and volumes are copied in milliseconds, and the pods start again as after a node reboot. Tests cannot leak state into each other.
- **Faults are data, chosen by a seed.** Reset or stall connections at the ingress and Services, fail DNS lookups, return API errors to your operator, drop watches, kill or pause pods. The same seed makes the same decisions for the same requests in every run, and every fault that fired is logged.
- **Real clients work unchanged.** kubectl, Helm 4 and client-go talk to it as to any cluster. CI installs and checks cert-manager, CloudNativePG, ingress-nginx, Traefik and Argo CD on every change.

## What it is not

- **Linux only.** On a Mac, run it in a Linux VM ([guide](docs/macos-podman.md)).
- **Real containers need root.** Without root, pods are only simulated: they report `Running`, but nothing runs.
- **Not for production, and not all of Kubernetes.** One node per cluster; resource requests and limits are stored but not enforced; Services carry TCP only; `exec` and `attach` have no TTY. [`COMPAT.md`](COMPAT.md) lists every resource and feature, and the [`known-gap` issues](https://github.com/maikdotfi/kubemu/issues?q=is%3Aissue+is%3Aopen+label%3Aknown-gap) what is missing.
- **Alpha.** The current release is 0.1.0, and the CLI and fault schedule format can still change.

## Get started

| Guide | What you do |
|---|---|
| [Quickstart](docs/quickstart.md) | Install kubemu, start a cluster, deploy an app and `curl` it through an Ingress |
| [Test your chart or operator with Gherkin](docs/testing-with-gherkin.md) | Write scenarios in plain language, run each on its own fork, add faults, get a JUnit report |
| [Run kubemu in GitHub Actions](docs/github-action.md) | Start a cluster in a workflow, upload the test report and fault logs, cache images between runs |
| [Fault schedules](docs/faults.md) | Every fault, target and option, and what a seed reproduces |
| [Run on a Mac](docs/macos-podman.md) | Build and run kubemu in a Podman Machine VM, use it from macOS |

The short version:

```sh
sudo kubemu up --ingress-port 8080 --kubeconfig /tmp/kubemu.kubeconfig
export KUBECONFIG=/tmp/kubemu.kubeconfig     # in another terminal
helm install myapp ./chart
kubectl get pods
```

## Working on kubemu

The design plan, milestones and principles are in [`PLAN.md`](PLAN.md), the decisions behind them in [`docs/adr/`](docs/adr/), and the test layers in [`testing/README.md`](testing/README.md).

```sh
mise install                      # Go, kubectl, helm, kind; Rust comes from rust-toolchain.toml
mise run test-fast                # workspace tests, without the slow simulator ones
mise run test                     # every workspace test
mise run sim -- --seed 42         # replay one deterministic simulation seed
mise run smoke                    # kubectl and Helm against `kubemu up`
mise run reference-app            # the reference chart with real containers (network, sudo)
cargo run -p kubemu-cli -- help   # the kubemu binary
```

kubemu is licensed under [Apache-2.0](LICENSE).
