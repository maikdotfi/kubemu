# 0042: `hostNetwork` pods join their cluster's network namespace

- Status: Accepted (signed off by the project owner, 2026-12-09)
- Date: 2026-12-09
- Amends: [0017](0017-container-runtime.md), [0032](0032-cluster-network-namespaces.md)

## Context

Issue #41 lists "`hostNetwork` pods get their own netns, not the host's". The gap is worse than that line says. The kubelet core gives a `hostNetwork` pod the node's IP (the first host of the node's podCIDR, which is the bridge gateway, ADR 0003), and the API reports it as `podIP` and `hostIP`. The real executor skips the pod's veth, but `create_pod_namespaces` still unshares a new network namespace with only `lo` in it. The pod is Running and Ready at an address nothing can reach, and nothing tells the user.

This came up running a third-party resource benchmark against kubemu: its node-exporter DaemonSet (`hostNetwork: true`, `hostPID: true`) went Ready, but nothing listened on `10.64.0.1:9100` in the cluster's netns, and the exporter sat in a third namespace that was neither the host's nor the cluster's. A default kube-prometheus-stack install has the same DaemonSet, so its node targets fail to scrape for no visible reason. PLAN.md §1.6 says fidelity is never silently degraded.

`hostNetwork` is common in infrastructure charts: node-exporter, CNI and kube-proxy DaemonSets, ingress controllers in host mode, some operators' webhooks. kubemu's users install such charts as part of a stack, and expect them to behave as on kind.

What "the host's network" means has to fit ADR 0032:
- Every cluster has its own netns, holding its bridge, the node's IP (the gateway), Service addresses, cluster DNS and the API server's pod-facing listener (`gateway:6443`). That netns is what a node's network is in kubemu: on kind, the equivalent is the kind node container's netns, not the machine's.
- Forks keep their parent's addresses, which only works because nothing of a cluster sits in the host netns.
- Several clusters run on one host, often in one CI job.

## Options

1. **Join the cluster's netns.** The pod's network namespace is the cluster's: it sees the bridge and the uplink, binds on the node's IP, and reaches pods, Services and cluster DNS as the node does. kind's model.
2. **Join the host's netns.** What a kubelet on a real machine does. But every cluster's `hostNetwork` pods would share one network stack, so two clusters (or a cluster and its fork) running node-exporter collide on `:9100`; the pod's IP (the gateway) is not an address in that netns, so nothing reaching `podIP` finds it; and the pod could not reach pod or Service IPs, which live only in the cluster netns. It undoes ADR 0032 for these pods.
3. **Keep a private netns, and say so** with an Event and in the startup notice, as ADR 0041 does for `shareProcessNamespace`. Honest, but these charts would still not work, and the fix is small.

## Decision

**Option 1.**

- **Sandbox.** For a `hostNetwork` pod the executor sends the cluster's netns path (`/run/kubemu/netns/<pid>-<cluster>`) instead of a veth. The worker bind-mounts it at the pod's `ns/net` instead of unsharing a new one; IPC and UTS stay the pod's own, as today, with the hostname set to the node's name, as upstream gives `hostNetwork` pods the node's hostname. Containers join `ns/net` by path, unchanged (ADR 0017).
- **Teardown.** Removing the sandbox unmounts everything under the pod's directory, as today. For the shared netns that drops only the bind mount: kubemu keeps the cluster netns open by fd and removes it at shutdown (ADR 0032).
- **DNS.** As upstream's kubelet: a `hostNetwork` pod with `dnsPolicy: ClusterFirst` (the default) gets the node's `resolv.conf`, as `Default` does; `ClusterFirstWithHostNet` gets cluster DNS. Today both get cluster DNS.
- **Ports.** The pod shares the node's ports with kubemu's own listeners in that netns: the API server on `gateway:6443` and cluster DNS on `gateway:53`. A pod binding them fails with `EADDRINUSE`, as it would beside a real node's apiserver and kubelet. Two `hostNetwork` pods on one port collide, as on a real node.
- **Unchanged.** IP allocation and the API's `podIP`/`hostIP` (already the node's); NetworkPolicy, which already treats these pods as the node (ADR 0037); probes, port-forward and Service proxying, which already connect to the pod's IP from the cluster netns and will now find it listening there; `exec` and logs; the sim executor.

Out of scope, each its own gap in #41: `hostPID` (containers keep their own PID namespace; kubemu has no per-cluster one to join, and the host's would show every cluster's processes), `hostIPC`, and `hostPort` reaching the machine's network.

## Consequences

- Charts with `hostNetwork` DaemonSets work as on kind: in-cluster clients reach node-exporter at `<node IP>:9100` and through a Service selecting it.
- Each cluster's node network is isolated from the host's and from other clusters', so many clusters on one host can each run node-exporter. Forks rebuild the netns with the same addresses (ADR 0033); a forked `hostNetwork` pod's restarted sandbox binds the fork's.
- A `hostNetwork` pod sees the cluster's links (`kmu0`, the uplink), not the machine's network cards. Network metrics from node-exporter describe the cluster's traffic, as they describe the node container's on kind.
- A `hostNetwork` pod is not reachable from the host by its IP, as every pod (ADR 0032). Exposing a port on the host stays the job of NodePorts, the ingress and port-forward.
- Network faults applied to a pod's veth (ADR 0034) do not apply to `hostNetwork` pods, which have none; node faults do.
- `scripts/real-pod-check.sh` gains a `hostNetwork` pod serving on a port, reached from another pod at its `status.hostIP` and through a Service, and a check of its `resolv.conf` under both DNS policies. Issue #41's line is updated to the `hostPID`, `hostIPC` and `hostPort` gaps that remain.
