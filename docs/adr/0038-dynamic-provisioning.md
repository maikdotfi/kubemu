# 0038: Dynamic provisioning proper: late binding as kind, generic ephemeral volumes, expansion, and upstream's storage e2e suite as the check

- Status: Proposed
- Date: 2026-12-07

## Context

M5 (README §12) is T3. RBAC (ADR 0036) and NetworkPolicy (ADR 0037) are done; README §5 and §8 list "PV/StorageClass with dynamic provisioning" next. ADR 0018 (M2) already serves PVCs, PVs and StorageClasses, creates a default class `standard` with provisioner `kubemu.dev/dir`, provisions a `hostPath` PV per claim, binds, releases and protects. It left these out, as M5+:

- `volumeBindingMode: WaitForFirstConsumer` is recorded but ignored: every claim binds at once.
- Expansion: a claim's request may grow, but nothing happens and `allowVolumeExpansion` is not checked.
- Generic ephemeral volumes (`volumes[].ephemeral`, GA since v1.23): validated, but no claim is created for them and the real executor fails the pod with `CreateContainerConfigError`.
- Cloning (`dataSource` a PVC), snapshots, `ReadWriteOncePod`, capacity, CSI, `VolumeAttachment`.
- The other `storage.k8s.io` kinds (CSIDriver, CSINode, CSIStorageCapacity, VolumeAttachment, VolumeAttributesClass) are not served, so a chart that ships a CSIDriver fails with "no matches for kind".

The reference point is kind. Its default class is also `standard`, provisioned by `rancher.io/local-path` (local-path-provisioner): `volumeBindingMode: WaitForFirstConsumer`, `reclaimPolicy: Delete`, no `allowVolumeExpansion`; PVs are `hostPath` directories created `0777` under `/var/local-path-provisioner`, with node affinity to the node the first pod was scheduled to. It cannot clone, snapshot, expand or limit capacity.

M5 needs an exit criterion like the earlier steps' upstream e2e jobs. Storage has no feature-level conformance suite, but upstream's e2e binary has the one CSI drivers and provisioners run to claim support: **External Storage**, `e2e.test --storage.testdriver=<driver.yaml>`, which takes a StorageClass and the driver's capabilities and runs the storage test suites (provisioning, volumes, subPath, multiVolume, volume-expand, generic ephemeral volumes, volumeMode) against it. A dry run against v1.37.3 with kubemu's capabilities lists 68 tests, 50 of them neither `[Disruptive]` nor `[Feature:…]`. Separately, `[sig-storage] [Conformance]` has 91 tests: config, Secret, projected, downward API, emptyDir volumes and subPath (which ADR 0020 covers), plus API lifecycle tests of the storage kinds above.

Constraints: ADR 0001 (synchronous core, no fs), ADR 0018 (the PV's `hostPath` is the only record of a volume's directory; the shell creates and sweeps directories), ADR 0013 (port defaulting and validation users observe, oracle-checked), ADR 0033 (forks copy the store and overlay volumes), one node per cluster.

## Options

**A. `WaitForFirstConsumer`**

1. **Honour it as upstream.** A claim of a `WaitForFirstConsumer` class that is not pre-bound stays `Pending` with a `WaitForFirstConsumer` Normal event ("waiting for first consumer to be created before binding"). The scheduler, as upstream's VolumeBinding plugin, finds a pod's unbound late-binding claims, picks the node, and in PreBind writes `volume.kubernetes.io/selected-node: <node>` on each claim that needs provisioning (and binds static PVs that match, as upstream's scheduler does); the pod waits, not yet bound to the node, until its claims are bound. The volume controller provisions only claims with `selected-node`, and the PV gets `nodeAffinity` on `kubernetes.io/hostname`, as local-path's. Charts and operators that wait for a pod to bind a claim, or that read `selected-node`, behave as on kind.
2. **Keep ignoring it.** Simpler, but a claim no pod uses binds on kubemu and stays `Pending` on kind, so a test of "my PVC is bound" passes on kubemu only.

**B. The default class's binding mode**

1. **`WaitForFirstConsumer`, as kind's `standard`.** Principle 1.6: a chart or script that waits for a PVC to be `Bound` before creating its pod hangs on kind and must not pass on kubemu. Clusters created before this change keep their stored class (`Immediate`).
2. **Keep `Immediate`.** No behaviour change for existing users, but kubemu's default differs from kind's in the one way users observe most (`kubectl get pvc` right after `helm install`).

**C. Generic ephemeral volumes**

1. **Port upstream's ephemeral controller and the kubelet's resolution.** For each `ephemeral` volume of a pod, the controller creates the claim `<pod>-<volume>` from `volumeClaimTemplate`, owned by the pod (`controller: true`), so the existing garbage collector deletes it with the pod. A claim of that name not owned by the pod is an error, as upstream (the pod does not start; a warning event). The scheduler and kubelet treat an `ephemeral` volume as a `persistentVolumeClaim` volume of that claim, so binding, `WaitForFirstConsumer` and the `hostPath` resolution of ADR 0018 apply unchanged.
2. **Leave them unsupported.** Charts use them for scratch space that should survive container restarts; they appear in the e2e suite (10 tests).

**D. Expansion**

1. **Admission and controller expansion for `kubemu.dev/dir`.** Port the `PersistentVolumeClaimResize` admission plugin: growing a bound claim's request is refused unless its class has `allowVolumeExpansion: true` (upstream's message). The volume controller then expands as a CSI driver without node expansion does: PV `spec.capacity` raised, claim `status.allocatedResources` and `status.capacity` set, `Resizing` condition and `VolumeResizeSuccessful` event in between. Directories have no size, so nothing else changes. The default class does not allow expansion (kind's does not); users add a class that does.
2. **Leave it out.** Operators (CloudNativePG, Strimzi) resize claims; the request would grow and status never follow, so they wait forever.

**E. Cloning and snapshots**

1. **Refuse, visibly.** A claim with `dataSource` or `dataSourceRef` of a `kubemu.dev/dir` class stays `Pending` with a `ProvisioningFailed` warning event, as external-provisioner does for a driver without the clone capability. Copying a directory is shell work (ADR 0018 keeps fs out of the core) and kind cannot do it either. Snapshots stay "later" (README §8).
2. **Clone through a shell copy** (reflink when available), with the PV marked ready by the shell. Useful, but needs a new effect path for directory contents and kind does not support it.

**F. Access modes and capacity**

1. **Enforce `ReadWriteOncePod` in the scheduler** (upstream's VolumeRestrictions plugin: a second pod using the claim is `Unschedulable`, "node has pod using PersistentVolumeClaim with the same name and ReadWriteOncePod access mode"). `ReadWriteOnce` is per node upstream, so with one node it already allows every pod, as kubemu does. Capacity stays unenforced: a directory has no size, as on kind.
2. **Leave both as metadata.** `ReadWriteOncePod` is GA and is the only access mode with behaviour on a one-node cluster.

**G. The other `storage.k8s.io` kinds**

1. **Serve CSIDriver, CSINode, CSIStorageCapacity, VolumeAttachment and VolumeAttributesClass (`storage.k8s.io/v1`) as stored objects**, defaulted and validated per ADR 0013, with no behaviour (as APIServices, ADR 0030). No CSI driver ever runs, so no claim uses them. Charts that ship a CSIDriver install, and the API lifecycle tests in `[sig-storage] [Conformance]` can pass. `kubemu.dev/dir` is not a CSI driver and gets no CSIDriver object.
2. **Leave them unserved.** They stay "no matches for kind".

**H. The check for M5**

1. **`mise run conformance-storage`** (`scripts/conformance.sh storage`, a privileged CI job as the others): upstream `e2e.test` v1.37.3 with `--storage.testdriver=testing/conformance/kubemu-dir.yaml`, focusing `External Storage \[Driver: kubemu-dir\]` and `\[sig-storage\].*\[Conformance\]`, skipping `[Disruptive]` (they restart the kubelet over SSH) and `[Feature:…]` tests (they need driver support kubemu does not claim: VolumeAttributesClass modification, snapshots, SELinux, XFS), 50 External Storage tests plus the 91 conformance ones (dry run); every other test passing except a skip list with an issue per skip, the counts recorded in `testing/conformance`. The driver file declares what kubemu does: a `FromFile` class with provisioner `kubemu.dev/dir`; `persistence`, `exec`, `multipods`, `RWX`, `controllerExpansion`, `onlineExpansion`, `offlineExpansion`, `singleNodeVolume`; not `fsGroup` (upstream's kubelet does not apply `fsGroup` to `hostPath` volumes, so kind's do not either), `nodeExpansion`, `pvcDataSource`, `snapshotDataSource`, `block`, `topology`, `capacity`.
2. **Only kubemu's own tests and the corpus.**

## Decision

**A1, B1, C1, D1, E1, F1, G1, H1.**

Order of work, each step pushed when green:
1. `WaitForFirstConsumer` in the volume controller and scheduler (A1), DST invariants: no late-binding claim is provisioned or bound before it has a consumer pod and `selected-node`; a pod is bound to the node only once its claims are bound.
2. The default class becomes `WaitForFirstConsumer` (B1); corpus and tests that wait for `Bound` before creating pods are fixed.
3. Generic ephemeral volumes (C1), DST invariant: every `ephemeral` volume's claim is owned by its pod.
4. Expansion (D1) and refusal of data sources (E1), with the admission and validation ports fuzzed against `k8s.io/kubernetes` as ADR 0018's.
5. `ReadWriteOncePod` in the scheduler (F1).
6. The stored storage kinds (G1), vendored per ADR 0012.
7. The e2e job (H1), then fixes until it passes minus the skip list.

## Consequences

- Claims behave as on kind: a PVC nobody uses stays `Pending` under the default class; pods wait for provisioning; `kubectl get pv` shows node affinity; ephemeral volumes work; operators that resize claims see them resized when their class allows it.
- Behaviour change: with the new default, a script or test that waits for a PVC before creating its pod now hangs, as it does on kind. Stored clusters (snapshots, forks, ADR 0033) keep their `Immediate` class.
- The scheduler gains a PreBind-like step that writes claims, so a pod's scheduling takes one more controller round when it has late-binding claims.
- Still not done: cloning, snapshots, capacity, block volumes, CSI drivers, real `VolumeAttachment`s, `fsGroup` on PV directories (as kind). Each skip in the e2e list names its issue; the rest go to the `known-gap` issues.
- HPA and Gateway API, the rest of T3, need their own ADRs.
