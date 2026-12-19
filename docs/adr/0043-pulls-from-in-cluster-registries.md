# 0043: Pulls from in-cluster registries: Service and pod IPs dialed from the cluster's network namespace, plain HTTP by `--insecure-registry`

- Status: Accepted (signed off by the project owner, 2026-12-19)
- Date: 2026-12-19
- Amends: [0005](0005-image-format.md), [0032](0032-cluster-network-namespaces.md)

## Context

[#69](https://github.com/maikdotfi/kubemu/issues/69): a user runs `registry:2` behind a Service, and a rootless BuildKit Job pushes to it by its Service name over plain HTTP. Pods cannot then pull those images, because the kubelet pulls from the host:

- `registry.<ns>.svc.cluster.local:5000/app:1` fails name resolution. Real nodes do not use cluster DNS either, so this matches Kubernetes.
- `<clusterIP>:5000/app:1` fails twice. The Service IP lives only in the cluster's network namespace (ADR 0032), so the host gets `Connection refused`. And `Reference::api_base` speaks plain HTTP only to `localhost` and `127.*` (ADR 0005), so even a reachable registry would get HTTPS.

On a real node, kube-proxy makes ClusterIPs reachable from the node, and containerd can be told to use plain HTTP for a registry through `hosts.toml`. kind's local-registry guide does exactly that. The workaround today, a NodePort pulled as `localhost:<nodePort>`, works but makes builds push to one name and pods pull another.

Forces:

- ADR 0032 put every pod-facing socket in the cluster netns and kept "host-facing" connections on the host; it says nothing on the host connects to pod or Service IPs. Image pulls are host-facing today.
- Each cluster's executor already builds its own registry client, and holds the cluster's `NetNs`, whose `Dialer` creates sockets inside it (used by the Service proxy, webhooks and port-forward). Forks get their own netns, so a per-executor choice follows them.
- Public registries must keep working when a cluster's egress is off (ADR 0003), so pulls cannot move into the netns wholesale.
- `ureq` 3 accepts a custom `Connector`, so the registry client can open its TCP connections through a `Dialer` and keep rustls on top.
- A ClusterIP is allocated when the Service is created, after `kubemu up` starts, unless the Service pins `spec.clusterIP`.

## Options

1. **Pulls reach pod and Service IPs, as on a node with kube-proxy; plain HTTP per registry by flag.** The registry client dials a registry whose host is an IP inside the cluster's pod or Service CIDR through the cluster netns, and every other registry from the host, as today. `kubemu up --insecure-registry <host[:port] | CIDR>` (repeatable) makes matching registries plain HTTP, as containerd's `hosts.toml` or Docker's `insecure-registries`. A CIDR, such as the Service CIDR, covers ClusterIPs not known before the Service exists. The workload uses one name, `<clusterIP>:5000/app:1`, for push and pull when its Service pins `clusterIP` (BuildKit needs its own insecure setting for it, as on any cluster).
2. **Service names resolve for pulls through cluster DNS.** The registry client resolves `*.svc.<domain>` names through the cluster's DNS and dials the answer from the cluster netns, plus option 1's flag for plain HTTP. One name, the Service name, for push and pull, with no pinned IP. It goes beyond Kubernetes: a manifest that works here fails on kind and real clusters, which is the opposite of what kubemu is for.
3. **Both 1 and 2.** The simplest setup for tests, and the most surface: two ways to reach a registry, one of them non-standard.
4. **Keep the NodePort workaround and document it.** No code, but the two-names problem the issue reports stays.

## Decision

**Option 1.**

- **Routing.** The executor's registry client gets the cluster's `NetNs` as a `Dialer` and the cluster's pod and Service CIDRs. A connection whose target is a literal IP inside either CIDR is made through the netns; any other target, including names, is resolved and dialed from the host as today. Only literal IPs are routed, so no name a user writes changes meaning. The proxy and the client's `*_PROXY` handling are bypassed for routed targets, which no host proxy could reach. `kubemu image pull`, which has no cluster, dials from the host only.
- **Plain HTTP.** `kubemu up --insecure-registry <value>`, repeatable. A value is a registry `host[:port]`, matched exactly against the image's registry, or a CIDR, matched against a literal IP host on any port. Matching registries use `http://`; loopback stays plain HTTP without a flag, as today. No HTTPS-then-HTTP fallback and no "skip TLS verify" mode: a registry is either HTTP or verified HTTPS. Forks inherit the parent's list.
- **Where it lives.** The CIDR test and the scheme choice are pure functions in `kubemu-image` (core logic, no I/O). The connector that hands sockets to `ureq` lives in `kubemu-env-real`'s `http` module, which already owns the client.
- COMPAT.md's image pull row names both, and the issue's scenario (in-cluster `registry:2`, an image pushed by IP and pulled by a pod) becomes a real-executor test.

## Consequences

- The issue's setup works with one registry name and needs no NodePort, matching kind's local-registry model.
- A Service the user wants to pull from by IP must pin `clusterIP` (or the user reads it after creation and only then creates the pods), and the flag must be given at `kubemu up`. A CIDR value avoids knowing the IP in advance.
- ADR 0032's "nothing on the host connects to pod or Service IPs" no longer holds for pulls. Each routed connection takes one round trip to the netns thread to create its socket; registries see the cluster's gateway address as the client, as a real registry Pod sees a node.
- NetworkPolicy never blocks pulls: they reach the registry pod from the gateway, and ADR 0037 always allows connections the node opens, as kind does.
- Follow-up, only if asked: option 2 as an opt-in flag, if pinned ClusterIPs prove too awkward in practice.
