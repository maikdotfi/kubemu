# Quickstart: test a web app on kubemu

From nothing to `curl`ing your app through an Ingress. Linux only; running real containers needs root (ADR 0004).

## 1. Install

kubemu has no prebuilt releases yet. Build it with Cargo (a recent stable Rust, e.g. from [rustup](https://rustup.rs)):

```sh
cargo install --locked --git https://github.com/maikdotfi/kubemu kubemu-cli
```

This puts a release build of `kubemu` in `~/.cargo/bin`. (A `cargo build` debug binary works too, but is much larger and slower.) You also want `kubectl` and, for charts, `helm`.

## 2. Start a cluster

```sh
sudo ~/.cargo/bin/kubemu up --ingress-port 8080 --kubeconfig /tmp/kubemu.kubeconfig
```

- As root, pods run as real containers (`--executor real`, the default as root). Without root, or with `--executor sim`, pods are only simulated: they show `Running`, but nothing runs, logs are synthetic and the Ingress answers 503.
- `--ingress-port 8080` serves Ingresses of the default IngressClass `kubemu` on `127.0.0.1:8080` (HTTP and HTTPS on the one port). Without it, Ingresses are not served.
- Images, logs and volumes live under `--state-dir` (default `/var/lib/kubemu`). It must not be on overlayfs; inside a container, pass e.g. `--state-dir /tmp/kubemu-state`. The cluster's objects live in memory only: stopping `kubemu up` (Ctrl-C) deletes the cluster's pods, and a restart starts an empty cluster.
- The cluster is ready when the log says `kubemu: cluster "kubemu" ready, serving on http://127.0.0.1:6443`.

In another terminal:

```sh
export KUBECONFIG=/tmp/kubemu.kubeconfig
kubectl get nodes
```

`kubemu up --help` lists the other flags. To run several clusters side by side, give each its own `--cluster`, `--port`, `--ingress-port`, `--pod-cidr` and `--service-cidr`.

## 3. Deploy your app

Any image from a registry works (`imagePullSecrets` included). Here [`traefik/whoami`](https://hub.docker.com/r/traefik/whoami), which answers on port 80:

```sh
kubectl create deployment web --image=docker.io/traefik/whoami --port=80
kubectl expose deployment web --port=80
kubectl create ingress web --rule='web.test/*=web:80'
kubectl wait --for=condition=Available deployment/web --timeout=120s
```

For a Helm chart, pass `--server-side=false` until kubemu serves server-side apply (M3), which Helm 4 uses by default:

```sh
helm install myapp ./chart --server-side=false
```

## 4. Reach it

The Ingress routes by the `Host` header:

```sh
curl -H 'Host: web.test' http://127.0.0.1:8080/
```

`kubectl logs`, `exec`, `attach` and `port-forward` work as usual (no TTYs yet).

## 5. Stop

Press Ctrl-C in the `kubemu up` terminal. It removes its containers, network and cgroups; anything a killed `kubemu` left behind is removed by the next `kubemu up`.

## Known limits

- No server-side apply yet (`helm install --server-side=false`, no `kubectl apply --server-side`).
- No Events, so `kubectl describe` ends with `Events: <none>`; the pod's status shows pull errors and back-off.
- Images come from registries only; to test a local build, push it to a registry on `localhost:5000` (`docker run -d -p 5000:5000 registry:2`, loopback registries are spoken to over plain HTTP).
- The full list of gaps is in README §12.1.
