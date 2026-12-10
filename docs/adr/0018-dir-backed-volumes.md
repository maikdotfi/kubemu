# 0018: Dir-backed PVCs: a built-in provisioner of `hostPath` PVs, directories left to the shell

- Status: Accepted (signed off by the project owner, 2026-11-29)
- Date: 2026-11-29
- Amended: 2026-12-07 (signed off by the project owner): M5's dynamic provisioning is kept minimal, emulating what charts and operators observe of PVCs rather than upstream's machinery: generic ephemeral volumes get a claim owned by their pod; a bound claim's grown request is copied to its provisioned volume and status at once; a claim that asks to be cloned or restored (`dataSource`, `dataSourceRef`) stays `Pending` with a warning event instead of getting an empty directory. `WaitForFirstConsumer`, `allowVolumeExpansion`, `ReadWriteOncePod`, CSI kinds and upstream's storage e2e suite stay out (a broader proposal, 0038, was withdrawn). See "M5 amendment" below.

## Context

See PLAN.md §8 and §12.3 step 9: at M2, PersistentVolumeClaims bind to per-cluster directories, with access modes in metadata only; StorageClass/PV dynamic provisioning proper is M5+. Charts in the corpus (Postgres in the reference chart, §12.4) create PVCs, usually through a StatefulSet's `volumeClaimTemplates`, and wait for them to be `Bound`; `kubectl get pvc` shows the claim's volume, capacity, access modes and storage class; operators and `kubectl describe` follow `spec.volumeName` to the PV. Some charts set `storageClassName` (often to `standard` or `""`), most leave it unset and rely on a default class.

What is not decided:
- whether PersistentVolume and StorageClass objects exist at all, and which component creates them;
- how a claim maps to a directory, and where that is recorded;
- who creates and deletes the directory, given ADR 0001 (core crates never touch the filesystem; effects go through injected traits or returned actions);
- how the executor (step 5, another thread) learns the directory when it starts a pod.

Constraints: ADR 0001 (synchronous core, no fs), ADR 0012 (served kinds come from the vendored spec), ADR 0013 (port the defaulting and validation users observe, oracle-checked), ADR 0015 (`WorkloadExecutor::create_sandbox(pod, ip)` receives the pod object).

## Options

1. **A built-in provisioner and binder in the core, PVs with `hostPath`.** Serve PVCs, PVs and `storage.k8s.io/v1` StorageClasses. Each cluster starts with a default StorageClass `standard` (as kind's), provisioner `kubemu.dev/dir`. A core controller provisions a PV `pvc-<claim uid>` for every claim of a `kubemu.dev/dir` class, with `spec.hostPath: {path: <cluster volume root>/pvc-<uid>, type: DirectoryOrCreate}`, and binds claims to PVs both ways (also user-created PVs: static binding). The directory is recorded in the PV, where `kubectl get pv -o yaml` shows it. The kubelet resolves a pod's claim volumes to their PV's `hostPath` before `create_sandbox`, so the executor sees an ordinary `hostPath` volume and creates the directory as `DirectoryOrCreate` says. Removing directories no PV references is a shell sweep.
2. **No PV objects.** The controller marks claims `Bound` with a synthetic `spec.volumeName` and records the path in a claim annotation. Smaller, but `volumeName` dangles (`kubectl get pv`, `describe`, operators that read the PV, Helm `lookup` see nothing), and user-created PVs cannot be used at all.
3. **Option 1 plus an fs effect trait in the core** (`VolumeFs::create_dir/remove_dir`), called by the controller. Directory creation then runs under DST, but the core gains a second effect trait for work the executor must do anyway at mount time, and deleting a directory from a reconcile that may be retried or run on a fork is risky. Nothing in the core needs to know whether a directory exists.
4. **A separate provisioner process or CSI driver** (like kind's `local-path-provisioner`). Contradicts §1.1 (one binary) and puts the logic outside DST.

## Decision

**Option 1.**

- **Served.** `persistentvolumeclaims` (namespaced, `/status`, short name `pvc`), `persistentvolumes` (cluster-scoped, `/status`, `pv`) and `storage.k8s.io/v1` `storageclasses` (`sc`; vendored per ADR 0012). Registry strategies as upstream (status reset on create, status preserved by spec updates, PVC and PV `/status`), every scheme defaulter, and the validation people trip over (access modes, storage request, immutable claim spec except `resources.requests` growth and `volumeName` set once, PV sources and capacity, StorageClass provisioner, reclaim policy, binding mode, immutable `parameters`/`provisioner`/`reclaimPolicy`/`volumeBindingMode`), all fuzzed against `k8s.io/kubernetes` with the existing `default` and `validate` ops. Admission as upstream's plugins: `DefaultStorageClass` (a claim without `storageClassName` gets the default class's name on create) and `StorageObjectInUseProtection` (`kubernetes.io/pvc-protection` and `kubernetes.io/pv-protection` finalizers).
- **The default StorageClass** `standard` is created with the cluster, as the `kubernetes` Service is: annotation `storageclass.kubernetes.io/is-default-class: "true"`, provisioner `kubemu.dev/dir`, `reclaimPolicy: Delete`, `volumeBindingMode: Immediate`. Users may delete it or add classes; a class with another provisioner is never provisioned (claims stay `Pending`, as upstream with no provisioner).
- **The volume controller** (`kubemu-controllers::volume`, `reconcile -> Vec<Action>`), ported from upstream `pkg/controller/volume/persistentvolume` (v1.37.3) where users observe it:
  - **binding:** a `Pending` claim binds to an `Available` PV that matches (pre-bound by `spec.volumeName` or `claimRef`; otherwise same class, access modes a superset, capacity at least the request, label selector), smallest first, as upstream's `findBestMatchForClaim`; then PV `claimRef` and phase `Bound`, claim `spec.volumeName`, the `pv.kubernetes.io/bind-completed` (and `bound-by-controller`) annotations, and claim status `Bound` with the PV's capacity and access modes;
  - **provisioning:** a `Pending` claim with no match whose class has provisioner `kubemu.dev/dir` gets a PV `pvc-<uid>`: the claim's access modes and requested storage as capacity, the class's reclaim policy and mount options, `claimRef`, annotation `pv.kubernetes.io/provisioned-by: kubemu.dev/dir`, and `hostPath` at `<root>/pvc-<uid>` with `type: DirectoryOrCreate`;
  - **release:** a bound PV whose claim is gone becomes `Released`; with `reclaimPolicy: Delete` it is then deleted, with `Retain` it stays (`Recycle` is refused by validation for non-`hostPath` sources upstream and treated as `Retain`);
  - **protection:** the `pvc-protection` finalizer is removed once no pod that is not finished uses the claim; `pv-protection` once the PV is not `Bound`;
  - claims that lose their PV become `Lost`.
- **Metadata only:** access modes, capacity and `volumeBindingMode` are recorded and matched but not enforced: any number of pods may mount a `ReadWriteOnce` claim, nothing limits a directory's size, and `WaitForFirstConsumer` claims bind immediately (one node). Expansion is not ported (requests may grow, status capacity stays).
- **The directory.** Each cluster has a volume root, an absolute path given to the volume controller (`standard(...)` takes it; `kubemu up --volume-dir`, default a fresh per-process directory under the temp dir, then `<dir>/<cluster>`). The PV's `hostPath.path` is the only record of where a volume lives. The core never touches it: no fs trait. Under DST the root is a fixed fake path.
- **Pods.** The scheduler, like upstream's VolumeBinding filter, leaves a pod `Unschedulable` while a claim it uses is missing (`persistentvolumeclaim "<name>" not found`), being deleted, or unbound (`pod has unbound immediate PersistentVolumeClaims`). The kubelet does not create a sandbox until every claim the pod uses is bound to a PV, and passes `create_sandbox` the pod with each `persistentVolumeClaim` volume replaced by its PV's volume source (`hostPath`), so the executor needs no API access.
- **The shell** (step 5's executor and `kubemu up`) creates a `hostPath` directory with `DirectoryOrCreate` when it mounts it, and removes directories under the volume root that no PV references (a sweep on startup and after PV deletions); `Retain` keeps the directory while its PV exists.

## Consequences

- `kubectl get pvc,pv,sc`, `describe`, and charts that wait for `Bound` behave as on kind (whose default class is also `standard`), and statically provisioned `hostPath` PVs work too. Binding, provisioning, release and protection run under DST with invariants (one claim per PV and vice versa, both sides agree, every provisioned PV under its cluster's root).
- PV paths are absolute host paths in the store. Forks (M4) share their parent's PVs and therefore its directories until fork support copies the directories (reflink, §8) and rewrites the paths; that is an M4 decision. Snapshots likewise refer to directories they do not contain.
- The executor's contract grows by one rule (claim volumes arrive as `hostPath`), with no change to the `WorkloadExecutor` trait. Directory removal is level-triggered in the shell, so a crash between deleting a PV and its directory leaves a directory the next sweep removes.
- Not done at M2: expansion, `WaitForFirstConsumer` topology, volume snapshots, `Recycle`, CSI, `VolumeAttachment`, capacity enforcement (§8 places them at M5+).
- Follow-ups: step 5 implements the mount and the sweep; M4 decides forks' directories.

## M5 amendment (2026-12-07)

M5 (PLAN.md §8, §12) asks for "StorageClass/PV dynamic provisioning". kubemu emulates the behaviour of PVCs that charts, operators and tests observe; it does not reimplement upstream's volume subsystem. The gaps that make a chart or operator fail or hang today are closed, and nothing else:

- **Generic ephemeral volumes.** For each `volumes[].ephemeral` of a pod, the volume controller creates the claim `<pod>-<volume>` from `volumeClaimTemplate` (its labels, annotations and spec), owned by the pod (`controller: true`, `blockOwnerDeletion: true`), so the garbage collector deletes it with the pod. From then on the scheduler, the kubelet and protection treat the volume as a `persistentVolumeClaim` volume of that claim. A claim of that name not owned by the pod is never used: the pod stays `Unschedulable` with upstream's message (`PVC <ns>/<name> was not created for pod <ns>/<pod> (pod is not owner)`). Before this, such pods failed with `CreateContainerConfigError`.
- **Resize.** When a bound claim's `resources.requests.storage` grows past the capacity of its volume and the volume was provisioned by `kubemu.dev/dir`, the volume controller raises the volume's `spec.capacity` to the request; the claim's `status.capacity` follows in the next write as it already does. Directories have no size, so nothing else changes. Upstream's `allowVolumeExpansion` admission check, the `Resizing` conditions and node expansion are not ported: a resize kind would refuse succeeds on kubemu. Statically provisioned volumes are not resized (no resizer for them, as upstream).
- **Data sources.** A claim with `spec.dataSource` or `spec.dataSourceRef` is not provisioned by `kubemu.dev/dir`: it stays `Pending` with one `ProvisioningFailed` warning event saying kubemu cannot clone or restore volumes. It may still bind to a matching existing volume, as upstream.
- **Unchanged:** every claim still binds at once (`WaitForFirstConsumer` ignored, the default class stays `Immediate`), access modes and capacity stay metadata, and no other `storage.k8s.io` kind is served.
- **Checks:** unit tests of the controller, a DST invariant (every `ephemeral` volume of a pod that is not deleting is served only by a claim the pod owns), and the real-executor test of claim volumes extended with an ephemeral volume.

