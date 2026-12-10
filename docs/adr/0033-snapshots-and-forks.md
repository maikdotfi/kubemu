# 0033: Snapshots and forks: in-process clusters, pods restart as after a node reboot, volumes as overlays on a frozen copy

- Status: Accepted (signed off by the project owner, 2026-12-05)
- Date: 2026-12-05
- Builds on: [0002](0002-store-snapshots-and-watch-cache.md) (O(1) store fork), [0015](0015-pod-lifecycle-and-executor.md) (kubelet state on a fork), [0018](0018-dir-backed-volumes.md) (forks' volume directories), [0032](0032-cluster-network-namespaces.md) (a fork keeps its parent's addresses)

## Context

M4's first exit criterion is "scenario fork < budget" (PLAN.md §12, §4.3, §4.4: fork from snapshot < 50 ms). The use case: many BDD scenarios forked from one shared base (a cluster with the app installed), each run in isolation, then thrown away. Issue [#35](https://github.com/maikdotfi/kubemu/issues/35) closes when a cluster and its fork serve the reference app side by side on one host in CI.

What exists:
- `Api::fork_cluster` forks the store in O(1) (ADR 0002) and copies the cluster's CRD catalog, `ClusterNetwork` and PKI. The sim (`testing/sim`, action 15) already forks mid-run with a fresh `Manager` and `SimExecutor`, and its invariants hold.
- The kubelet already treats a pod it never ran as a node reboot does (`PodState::from_status`): it keeps the pod IP, `restartCount` carries on, running containers get `lastState` `terminated` with reason `Unknown` and exit code 255, and they start again. Init containers of an initialized pod are not rerun.
- Controllers keep no state that matters outside the store: ClusterIPs, NodePorts and pod IPs are recomputed from stored objects, and the caches (`seen`, event correlation, requeue timers) start empty and re-apply in full. A fresh `Manager` on the fork is correct.

What breaks today if a real cluster were forked:
- **One cluster per process.** `kubemu up` builds one `Api` cluster, one `Manager`, one executor, one network namespace (`CLUSTER_INDEX = 0`) and one `Shared` (the API server's state names a single cluster). There is no command to save or fork.
- **The node name comes from the cluster name** (`<cluster>-node` in `standard_with`), but a fork's pods are bound to `<parent>-node`. The sim works around it by naming kubelets after the root cluster.
- **PVs hold absolute paths into the parent's directory** (`<volume-dir>/<parent>/pvc-<uid>`). A fork would mount its parent's live Postgres data directory.
- **Names that collide in one process:** pod cgroups are `kubemu-<pid>/<pod uid>/...` and a fork has the same pod UIDs. NodePorts bind on the host's wildcard address, so a fork's copy of a NodePort Service fails to bind.
- **A volume copied while its pod writes is torn.** Postgres recovers from a crash-consistent copy (WAL replay), not from files copied one by one at different moments.

Constraints: ADR 0001 (deterministic core, effects in the shell), PLAN.md §4.3 (no CRIU: forks restart pods from their specs), §1.1 (one binary, one in-process store, every cluster a tenant), §4.4 (10 clusters with the reference app on a 4 vCPU / 8 GB runner). GitHub-hosted runners have ext4, which has no reflinks.

## Options

**Where a fork runs**
1. **In the same process.** `kubemu up` hosts any number of clusters. A fork shares the parent's store structure (O(1), ADR 0002), image store, zygote and tokio runtime; each cluster gets its own controllers, executor, network namespace and host ports.
2. **One process per fork, from a snapshot file.** Keeps "one cluster per process" but needs a store serialization format now, a zygote and runtime per fork, and a full copy of every object per fork (no structural sharing). Process start alone eats most of the 50 ms, and 10 forks pay 10 control planes' memory.

**What happens to the fork's pods**
1. **Restart in place, as after a node reboot.** Same pods, UIDs, names and IPs; containers start again with `restartCount` carried on and the restart policy applied. This is what the kubelet already does, and what operators are built to survive.
2. **Delete pods and let controllers recreate them.** Bare pods are lost, ReplicaSet pods get new names, StatefulSet pods wait on ordered start, and the fork stops matching its parent.

**Volumes**
1. **Save copies, forks overlay.** Saving a snapshot freezes the cluster's pods (cgroup v2 `cgroup.freeze`), copies each provisioned volume directory (reflink where the filesystem has it, else a plain copy), and thaws. A snapshot is then immutable, so each fork mounts an overlayfs per volume: the snapshot's copy as the lower layer, its own upper. Forking is O(1) in volume size on any filesystem.
2. **Copy on every fork.** Simpler (no overlay mounts), but on ext4 every scenario pays a full copy of every volume, which breaks the budget as soon as Postgres holds data.
3. **Overlay the parent's live directory.** No copy at all, but an overlay's lower layer must not change, and the parent keeps writing it.
4. **No freeze.** Saves the pause (tens of milliseconds with reflinks), but the copy is torn and Postgres may refuse to start or silently lose data.

**Surface**
1. **CLI over a control endpoint of the running `kubemu up`.** `kubemu snapshot save|fork|delete` and `kubemu down --cluster`, which call `/kubemu/v1alpha1/...` on the process's loopback API listener. Any test framework in any language can shell out to them; the Rust and Go helpers (PLAN.md §9) wrap the same endpoint.
2. **Kubernetes-style `Snapshot` and `Cluster` objects** served by kubemu (PLAN.md §9 "everything is CRDs"). Nicer for `kubectl wait`, but they need a home that is not any cluster's store, their own validation and status, and a decision on which cluster's kubeconfig serves them. It fits better once export, import and faults also want objects.

## Decision

**In-process forks (1), pods restart as after a node reboot (1), volumes copied on save and overlaid on fork (1), and a CLI over a control endpoint (1).**

### A snapshot

A snapshot is a named, immutable capture of one cluster, held by the process that took it:
- the cluster's `ClusterStore` (an O(1) `imbl` clone: objects, resourceVersion and retained watch history);
- its CRD catalog, `ClusterNetwork`, PKI and node names;
- in real mode, a copy of each provisioned volume directory under `<state-dir>/snapshots/<pid>/<snapshot>/pvc-<uid>`.

Saving happens between controller rounds, under the `Api` lock, so the store is consistent. Writes suspended on admission webhooks are not committed and are not part of it. In real mode, the cluster's pod cgroups are frozen first, the store captured and the volumes copied, and then thawed. A Postgres in the snapshot therefore looks as if the machine had lost power at that instant, and replays its WAL in a fork. The parent pauses for the copy: a metadata operation per file with reflinks, and proportional to the data with a plain copy on ext4. The save benchmark will measure both. Disk `emptyDir`s and tmpfs volumes are not copied. A fork's pods start with empty `emptyDir`s, which a real node reboot would keep on disk. This is a deliberate gap: the reference app, cert-manager and CloudNativePG keep their state in PVCs or the API, and copying per-pod directories would lengthen the pause for what are mostly caches.

Snapshots live until deleted or until the process exits. The startup sweep removes `<state-dir>/snapshots/<pid>` of dead PIDs, as it does for their network namespaces. A snapshot that live forks still use as their overlay's lower layer cannot be deleted. Export to disk or object storage, and import into another process (`kubemu snapshot export|import`, PLAN.md §9), are left to a later ADR. They need a store serialization format, which forks inside one process do not.

### A fork

A fork is a new cluster built from a snapshot. `fork --from <cluster>` saves an anonymous snapshot and forks it. Everything else follows from ADR 0032 and the kubelet:
- **Same addresses:** the fork gets its own network namespace (ADR 0032; the process numbers its clusters' uplinks and nft tables `0, 1, 2, ...` instead of `CLUSTER_INDEX = 0`) built from the copied `ClusterNetwork`. Service `clusterIP`s, pod IPs, the gateway and the certificate's SANs stay valid.
- **Same node names.** The node name becomes cluster data: a fork's kubelet serves the Node its snapshot has (`<root>-node`), not `<fork>-node`. `standard_with` takes the node name instead of deriving it, which is what the sim already does by hand.
- **Same PKI.** Tokens and certificates issued by the parent are valid in the fork. The networks are isolated, so only a host client could cross over, and the keys already derive from the seed (ADR 0027).
- **Fresh controllers, executor and kubelet.** They rebuild from the store, as after a kubemu restart. Pods restart as after a node reboot: `restartPolicy: Always` and `OnFailure` containers start again with `lastState` `Unknown` / 255; `Never` pods whose containers were running end `Failed`, and their Job counts the failure. Pods being deleted in the snapshot finish deleting. Pod status `startTime` and object timestamps are inherited unchanged.
- **Volumes:** before the fork's controllers start, the fork rewrites each PV provisioned under the snapshot's volume root (`pv.kubernetes.io/provisioned-by: kubemu.dev/dir`) to its own root, `<volume-dir>/<fork>/pvc-<uid>`. This is a normal write in the fork's store, so `kubectl get pv` shows where the data is. In real mode the shell mounts an overlay there, with the snapshot's copy as the lower layer, before any pod starts. User-created `hostPath` PVs and `hostPath` pod volumes are not rewritten: a fork shares them with its parent, as two clusters on one machine would.
- **Per-process names gain the cluster index:** pod cgroups become `kubemu-<pid>/<n>/<pod uid>/...`. The executor's state already lives under `<state-dir>/clusters/<cluster>/`.
- **Host ports:** each cluster gets its own loopback API listener and, if the parent had one, its own ingress listener. Both pick a free port unless the fork request names one, and the reply says which. A fork does not bind its NodePorts on the host, because its parent holds the same numbers. Each such Service gets a warning event that names the fork and points to the ingress port or `kubectl port-forward`.

`fork` returns once the fork's API serves its first request, after its controllers' first `settle` (pods restarting, not yet Ready). That instant is what the "fork from snapshot < 50 ms" budget measures. `--wait` blocks until every pod that was Ready in the snapshot is Ready again, which is what a BDD step usually wants. That time is dominated by the workloads (Postgres's recovery), not kubemu.

### Surface

- `kubemu snapshot save NAME [--cluster C]`
- `kubemu snapshot fork NAME --to F [--port P] [--ingress-port P] [--kubeconfig FILE] [--wait]`, where `--from C` forks a live cluster instead of a saved snapshot
- `kubemu snapshot delete NAME`
- `kubemu down --cluster F`, which stops one cluster (its pods, network namespace, overlays and listeners) and leaves the process and its other clusters running. Ctrl-C in `kubemu up` still stops everything.

They call a control endpoint, `/kubemu/v1alpha1/...` (JSON), on the loopback listener `kubemu up` was started with. It is reachable from the host only, never from pods' listeners. `--kubeconfig` writes the fork's kubeconfig (context `kubemu-<fork>`); without it the reply prints its server URL and the CA is the parent's. A Kubernetes-style object view of snapshots and clusters can come later on the same endpoint.

### Where the code goes

- **Core** (`kubemu-snapshot`, today a placeholder): the `Snapshot` type, save and fork on `Api` (store, catalog, network, PKI, node names) and the PV rewrite. They are deterministic and run under DST.
- **Shell** (`kubemu-runtime`, `kubemu-cli`, `kubemu-apiserver`): `Shared` and `run_controllers` serve a set of clusters, one `Manager` and executor each. Also the freeze, copy and overlay mounts, the per-cluster netns index, the control endpoint and the sweep of dead PIDs' snapshots and overlays.
- **DST:** the sim's fork action goes through `Snapshot`. It also saves snapshots and forks them later, possibly several times, so fork-of-a-snapshot and fork-of-a-fork are covered. Invariants: no write on a fork or parent is visible on the other; a fork's first state equals its snapshot apart from the PV rewrite; every pod Ready at the snapshot is Ready again in the fork unless a fault says otherwise; a fork's PVs all sit under its own root.

## Consequences

- A BDD suite installs the app once, saves `base`, and per scenario runs `kubemu snapshot fork base --to sN --wait`, runs the scenario, then `kubemu down --cluster sN`. Scenarios run in parallel in one process, each in its own network with its parent's addresses. Restoring a cluster in place is not offered; fork-and-discard covers it.
- The fork budget covers kubemu's part. Real workloads still restart, so "Ready again" takes as long as the slowest pod's start and recovery (seconds for Postgres). The README's "known state in milliseconds" holds for the API state and under the sim executor; real workloads need `--wait`. CRIU stays a non-goal.
- Forks are cheap in memory: shared store structure, one zygote, one image store. Each fork's pods are new processes, so the §4.4 "10 clusters with the reference app" budget becomes the one forks are measured against.
- New privileged mechanics in the shell: cgroup freeze, reflink-or-copy, overlay mounts per fork volume (cleaned on `down`, shutdown and by the sweep). Postgres on overlayfs copies a file up on its first write. That is fine at test scale, and the benchmarks will show it.
- `kubemu up`, `Shared` and `run_controllers` change from one cluster to many. This is the largest part of the work and comes first, with the first cluster unchanged for users.
- Known gaps (filed under `known-gap`): `emptyDir` contents are not kept across a fork; a fork has no host NodePorts; snapshots do not outlive the process until export/import.
- Follow-ups: the privileged CI test from ADR 0032 (reference app in a cluster and in a fork of it, both answering through their own ingress ports) closes #35. A fork benchmark joins the gating suite. Export/import and the `FaultSchedule` ADRs are separate M4 steps.
