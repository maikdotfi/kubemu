# 0032: A network namespace per cluster, so forks keep their addresses

- Status: Proposed
- Date: 2026-12-05
- Amends: [0003](0003-pod-networking.md)

## Context

M4 snapshots and forks clusters (README §4.3, §12), and a fork per test scenario is what makes chaos runs cheap. `Api::fork_cluster` copies the parent's `ClusterNetwork`, so a fork has its parent's pod and Service CIDRs, pod IPs, `clusterIP`s and gateway. Under ADR 0003 every cluster's bridge, gateway address and Service addresses sit in the host's network namespace. Two bridges on one subnet break routing there, so a fork cannot run on the same host as its parent ([#35](https://github.com/maikdotfi/kubemu/issues/35)). It has to come before the fork work.

The addresses a fork carries go well beyond IPAM records:
- Service `spec.clusterIP` is immutable and is copied into pods' `*_SERVICE_HOST` variables, EndpointSlices and the `kubernetes` Service's endpoints.
- The cluster CA's API server certificate has the gateway and `kubernetes` Service IPs in its SANs (ADR 0027, `cover_addresses`).
- Operators and apps keep addresses in custom resources, Secrets and volumes: cert-manager Certificates with IP SANs, CloudNativePG status, Postgres `pg_hba.conf` CIDRs, application config.

Other forces:
- Today one `kubemu up --executor real` takes the first free pair of the 64 defaults (`ClusterNetwork::default_for`), under a host-wide lock. That caps a host at 64 live clusters, forks included, and concurrent CI jobs share the cap.
- The host side of a cluster talks into the pod network. The API server listens on `gateway:6443` for pods. Cluster DNS listens on `gateway:53`. The Service proxy listens on every `clusterIP:port`. Probes (zygote worker), admission webhook calls, the ingress proxy and port-forward connect to pod and Service IPs.
- Users reach a cluster only through host ports: the API server on loopback, ingress, NodePorts. No script or test connects to a pod or Service IP from the host. `scripts/real-pod-check.sh` does check that two kubemus get different default pairs.
- A socket stays in the network namespace that was current on the thread that called `socket(2)`, even after the thread moves. `setns(CLONE_NEWNET)` is per thread, so it is safe in kubemu's multi-threaded process and in the zygote's workers (ADR 0016).
- Privileged code belongs in `kubemu-env-real` and the shells. Which cluster a socket belongs to is deterministic bookkeeping, so it goes in the core.

## Options

1. **A network namespace per cluster.** Each cluster, including the first, gets its own netns. Its bridge, gateway, Service addresses, DNS, masquerade and pod veths live there, and kubemu opens the sockets that face pods inside it. Forks reuse every address unchanged. The cluster count is no longer capped by address pairs.
2. **Re-address forks.** A fork takes a new free pair, and the fork rewrites pod IPs, `clusterIP`s, endpoints, the `kubernetes` Service and the API certificate. It cannot rewrite what workloads keep: IP SANs in user certificates, operator status, config on volumes. So a fork stops being the same cluster as its parent, the 64-cluster cap stays, and every fork adds a rewrite pass that can be wrong.
3. **A VRF per cluster.** Overlapping subnets on one host, with each cluster's bridge enslaved to an `l3mdev` VRF device and kubemu's sockets bound to it with `SO_BINDTODEVICE`. No thread changes namespace. But it needs the `vrf` module, which slim CI kernels and WSL often lack. nftables masquerade needs conntrack zones per VRF, and bound sockets still leak through unbound paths such as the zygote's probes. It is less common and has more ways to fail than a netns.
4. **A netns only for forks; the original cluster stays on the host.** Smaller first diff, but two code paths for every listener and connection. Forking a fork then needs the netns path anyway.

## Decision

**Option 1.** ADR 0003 stays as written inside the cluster. This changes where it sits.

- **Per cluster:** a netns (kept open by fd, and bind-mounted under `/run/kubemu/netns/<pid>-<cluster>` so the sweep can find it) holds:
  - the bridge (always `kmu0`) and its gateway address;
  - the Service addresses and the proxy's listeners;
  - cluster DNS and the API server's pod-facing listener (`gateway:6443`);
  - the egress masquerade;
  - the host end of every pod veth.
  Pods' netns are created as today, with the veth peer moved into the cluster netns instead of the host.
- **Uplink and egress:** a veth pair `kmu<pid>u<n>` between the host and the cluster netns. This point-to-point link needs only two addresses, the host end and the cluster end, so it gets a /30 from a transit range (`100.64.0.0/10`, about a million /30s, allocated under the existing host lock). The cluster's pod and Service CIDRs stay /16s inside the netns, and no pod or Service address is ever on this link. The cluster netns routes by default through it and masquerades pod traffic to its uplink address. The host masquerades the transit /30 out of the host. Egress stays switchable off per cluster (ADR 0003).
- **Default CIDRs:** every cluster uses the first default pair (`10.64.0.0/16`, `10.128.0.0/16`) unless `--pod-cidr` and `--service-cidr` say otherwise. Host-wide pair picking and its "in use" error go away, since a pair is never on the host. `real-pod-check.sh`'s check of distinct pairs becomes "two kubemus both get the first pair and both work".
- **Sockets:** `kubemu-env-real` gets `NetNs` (an fd) and a per-namespace socket factory: one long-lived thread per cluster netns that creates sockets on request and hands them back. Callers bind or connect them from any thread, under tokio as today. `Env` gains a cluster-scoped way to ask for a listener or connection, so the core says which cluster a socket is for and the sim gives every cluster its own address space. The proxy, DNS, ingress backends, webhook calls, port-forward and API server pod listener use it. Host-facing listeners (API server loopback, ingress, NodePorts) stay in the host netns.
- **Probes:** the zygote gets the cluster netns fd when the cluster starts, and its probe workers `setns` into it before connecting.
- **Netlink:** `Rtnl` opens its socket inside the cluster netns for cluster objects, and in the host netns for the uplink and the sweep.
- **Cleanup:** shutdown deletes the uplink, unmounts and closes the netns, and that removes everything inside it. The startup sweep also removes `/run/kubemu/netns/<pid>-*` entries whose PID is dead. It already removes their `kmu<pid>*` links and `kubemu-<pid>` tables.
- **Forks:** a fork gets a new netns built from the copied `ClusterNetwork`, with the same addresses. How its pods restart, and whether they keep their recorded pod IPs, is the snapshot and fork ADR's question.

## Consequences

- A fork is the same network as its parent: Service IPs, certificate SANs and addresses workloads stored all stay valid. Forks per scenario are no longer capped at 64 per host.
- Concurrent kubemus stop competing for CIDRs, so CI jobs and local runs no longer fail with "in use on this host".
- The host can no longer reach pod or Service IPs directly. Nothing does today. Debugging goes through `kubectl port-forward`, `exec`, or `nsenter --net=/run/kubemu/netns/...`, which docs and `kubemu` will name.
- Egress is masqueraded twice (cluster to uplink, uplink to host). That costs one more conntrack entry per flow. Fine at test scale.
- Every pod-facing socket now takes a cluster. It is a wide but mechanical change across the proxy, DNS, ingress, webhooks, streaming and probes. Sim tests gain overlapping address spaces across clusters, so DST can cover forks and parents running side by side.
- The uplink masquerade is for traffic leaving the host only. It is not how clusters reach each other, and this ADR does not decide that. As under ADR 0003, clusters have no route to each other. M6 decides cross-cluster traffic in its own ADR. The likely shape: clusters meant to talk get distinct CIDRs, as real flat multi-cluster networks require, and a veth between their namespaces routes pod to pod without NAT, so source addresses are kept. Clusters with overlapping CIDRs, such as a fork and its parent, would need address translation, or would talk only through exposed Services. A link per cluster pair is also a clean place for partition faults.
- Follow-up: a privileged CI test runs a cluster and a fork of it on the same host, both serving the reference app. It closes #35 once that passes.
