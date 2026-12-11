# Quickstart: test a web app on kubemu

From nothing to `curl`ing your app through an Ingress. Linux only; running real containers needs root (ADR 0004).

## 1. Install

Download a release binary for Linux amd64 or arm64 from [GitHub releases](https://github.com/maikdotfi/kubemu/releases); it runs on glibc 2.28 and later:

```sh
v=v0.1.0 arch=$(uname -m | sed 's/x86_64/amd64/;s/aarch64/arm64/')
curl -fsSLO https://github.com/maikdotfi/kubemu/releases/download/$v/kubemu-$v-linux-$arch.tar.gz
tar -xzf kubemu-$v-linux-$arch.tar.gz
sudo install kubemu-$v-linux-$arch/kubemu /usr/local/bin/
```

Or build the latest `main` with Cargo (a recent stable Rust, e.g. from [rustup](https://rustup.rs)): `cargo install --locked --git https://github.com/maikdotfi/kubemu kubemu-cli` puts it in `~/.cargo/bin`. You also want `kubectl` and, for charts, `helm`.

## 2. Start a cluster

```sh
sudo kubemu up --ingress-port 8080 --kubeconfig /tmp/kubemu.kubeconfig
```

- As root, pods run as real containers (`--executor real`, the default as root). Without root, or with `--executor sim`, pods are only simulated: they show `Running`, but nothing runs, logs are synthetic and the Ingress answers 503.
- `--ingress-port 8080` serves Ingresses of the default IngressClass `kubemu` on `127.0.0.1:8080` (HTTP and HTTPS on the one port). Without it, Ingresses are not served.
- Images, logs and volumes live under `--state-dir` (default `/var/lib/kubemu`). It must not be on overlayfs; inside a container, pass e.g. `--state-dir /tmp/kubemu-state`. The cluster's objects live in memory only: stopping `kubemu up` (Ctrl-C) deletes the cluster's pods, and a restart starts an empty cluster.
- The cluster is ready when the log says `kubemu: cluster "kubemu" ready, serving on https://127.0.0.1:6443`.
- The kubeconfig carries the cluster's CA, which is new on every start, so let `--kubeconfig` rewrite it after a restart.

In another terminal:

```sh
export KUBECONFIG=/tmp/kubemu.kubeconfig
kubectl get nodes
```

`kubemu up --help` lists the other flags. To run several clusters side by side, give each its own `--cluster`, `--port` and `--ingress-port`; with the real executor each takes the next default pod and Service CIDRs free on the host.

## 3. Deploy your app

Any image from a registry works (`imagePullSecrets` included), and so does one you built locally (below). Here [`traefik/whoami`](https://hub.docker.com/r/traefik/whoami), which answers on port 80:

```sh
kubectl create deployment web --image=docker.io/traefik/whoami --port=80
kubectl expose deployment web --port=80
kubectl create ingress web --rule='web.test/*=web:80'
kubectl wait --for=condition=Available deployment/web --timeout=120s
```

### Your own image, without a registry

Pipe a local build into the image store, then use it with `imagePullPolicy: IfNotPresent` (the default for tagged images other than `:latest`) or `Never`:

```sh
docker build -t myapp:dev .
docker save myapp:dev | sudo kubemu image load -
kubectl create deployment myapp --image=myapp:dev
```

`kubemu image load` also takes a file or directory: `docker save -o` output, or an OCI layout from `docker buildx build --output type=oci`, `skopeo copy oci:` or `podman save --format oci-dir` (add `--name myapp:dev` when the layout carries only a bare tag, as buildx's does). Every cluster on the host sees the image at once. After a rebuild under the same tag, load it again and `kubectl rollout restart deployment/myapp`; the pods' `imageID` shows the new digest. Pass the same `--state-dir` as `kubemu up` if you changed it.

Registry images can go in ahead of the pods too, so a CI job pulls them while it builds: `sudo kubemu image pull docker.io/library/postgres:17.6-alpine ...`, or `kubemu up --pull REF` (repeatable) to start pulling as the cluster starts. Pulls are anonymous, and `imagePullPolicy: Always` still asks the registry.

Helm charts install with Helm 4's defaults, which apply server-side:

```sh
helm install myapp ./chart
```

## 4. Reach it

The Ingress routes by the `Host` header:

```sh
curl -H 'Host: web.test' http://127.0.0.1:8080/
```

`kubectl logs`, `exec`, `attach` and `port-forward` work as usual (no TTYs yet).

## 5. Stop

Press Ctrl-C in the `kubemu up` terminal. It removes its containers, network and cgroups; anything a killed `kubemu` left behind is removed by the next `kubemu up`.

## Next

- [Test your chart or operator with Gherkin](testing-with-gherkin.md): a fork of the cluster per scenario, faults, and a JUnit report.
- [Fault schedules](faults.md): every fault kubemu can inject.

## Known limits

- Server-side apply works for built-in kinds; apply bodies in CBOR get 415.
- Events (`kubectl describe`, `kubectl get events`) come from the kubelet, scheduler, Deployments, ReplicaSets and Jobs only; StatefulSets, DaemonSets and CronJobs emit none yet.
- Local images go in with `kubemu image load` (see step 3); `imagePullPolicy: Always`, the default for `:latest`, still asks a registry, so give local builds another tag.
- The full list of gaps is in the GitHub issues labelled [`known-gap`](https://github.com/maikdotfi/kubemu/issues?q=is%3Aissue+is%3Aopen+label%3Aknown-gap).
