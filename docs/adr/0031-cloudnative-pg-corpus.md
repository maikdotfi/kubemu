# 0031: CloudNativePG: what its first run broke, and the corpus case that closes M3

- Status: Accepted (signed off by the project owner, 2026-12-04)
- Date: 2026-12-04

## Context

PLAN.md §12.2 step 5, the last step of M3: a `testing/corpus/cloudnative-pg` case and CI job in which the CloudNativePG 1.27.1 operator installs, a three-instance `Cluster` becomes ready, `psql` through its `-rw` Service writes a row that a replica reads, a switchover and a deleted primary pod recover, and deleting the Cluster leaves nothing.

This ADR is drafted from a first run of the published release manifest (`cnpg-1.27.1.yaml`, server-side applied) against `kubemu up --executor real` at `7a0a9b6`, with no kubemu changes. Each blocker was worked around in the run, outside kubemu or with a throwaway patch that was not kept, so that the run could reach the next one.

**What worked unchanged:** the 10 CRDs and their CEL rules; server-side apply of the manifest; the operator's in-cluster client, its leader-election Lease and the webhook certificates it generates itself; both webhook configurations, through the `cnpg-webhook-service` Service; the operator creating the Roles, ServiceAccounts, Secrets, Services (`-rw`, `-ro`, `-r`), PDBs (`pg`, `pg-primary`), PVCs and `initdb`/`join` Jobs; Job back-off and `backoffLimit`; instance pods reached by pod IP; streaming replication. Once the blockers below were worked around, the Cluster reached `Cluster in healthy state` with 3/3 instances in 60 s with images cached. A row written through `pg-rw` was read on `pg-ro` (`pg_is_in_recovery() = t`). A switchover to `pg-2` (the status patch `kubectl cnpg promote` makes) finished in about 15 s, with the old primary restarting as a replica, as upstream. After the primary pod was deleted, failover to `pg-1` and the recreated `pg-2` rejoining took about 20 s, with the data intact. Deleting the Cluster left only the namespace's defaults: no PVs, and no volume directories on disk.

**What broke, in the order the run hit it:**

1. **HTTPS probes.** The operator's startup, readiness and liveness probes, and every instance pod's probes (`/startupz`, `/readyz`, `/healthz` on port 8000), are `httpGet` with `scheme: HTTPS`. kubemu fails them as unsupported (`crates/kubemu-runtime/src/lib.rs`, issue #41), so the operator is killed after its startup probe's 6 failures and instance pods never become ready. The kubelet makes HTTPS probes without verifying the certificate (`InsecureSkipVerify`).
2. **A leaf certificate as `caBundle`.** The operator writes its own webhook *serving* certificate into every webhook's `caBundle` (`CN=cnpg-webhook-service.cnpg-system.svc`, `CA:FALSE`, issued by `CN=cnpg-ca-secret`), not the CA that issued it. Go's `crypto/x509` accepts that: a root that is byte-identical to the presented leaf is a chain of one (`Certificate.Verify`, `opts.Roots.contains(c)`), with the validity period and host name still checked. rustls/webpki looks for a trust anchor whose subject is the leaf's *issuer* and fails with `UnknownIssuer`, so every write of a CloudNativePG object is refused with a 500 (`failurePolicy: Fail`). The operator re-injects the leaf each time it starts, so patching the configurations does not last. A smaller problem found alongside it: every TLS error, a connection reset or EOF included, is reported as `tls: failed to verify certificate: …`.
3. **Volume permissions.** Instance pods run as uid/gid 26 with `fsGroup: 26`. kubemu creates `emptyDir` directories and provisioned PV directories `0755 root:root`, so `bootstrap-controller` cannot write `/controller/manager` into its `emptyDir` (`panic: open /controller/manager: permission denied`), and `initdb` cannot write the PVC. Upstream's kubelet creates `emptyDir`s `0777` and applies `fsGroup` to them (group ownership, setgid, group read-write); kind's `local-path-provisioner`, which upstream-like clusters use for the default class, creates PV directories `0777`. kubemu already applies `fsGroup` to Secret, ConfigMap, downward API and projected volumes (`atomic.rs`, ADR 0020), but not to `emptyDir`.
4. **The executable check.** `bootstrap-controller` installs `/controller/manager` with mode `0750` owned by 26:26, and the `postgres` and `initdb` containers then run it as uid 26. youki's `DefaultExecutor::validate` (libcontainer 0.8.0, `workload/default.rs`) accepts a file only if its *others* execute bit is set (`mode & 0o001`), whoever runs it, so the container fails with `StartError`, exit 128. runc and crun leave this to `execve` as the container's user, which succeeds. A smaller problem found alongside it: the container status's `terminated.message` is empty, and the cause is only in kubemu's stderr; the kubelet puts the runtime's error there.
5. **The pod network after veths change (hypothesis, not verified).** About 40 s of pod-to-API-server requests (through the `kubernetes` Service at the bridge gateway) timed out after the Cluster was deleted, and about 10 s after five pods were created, while the same requests from the host answered in milliseconds. The operator's Lease renewals timed out (`context deadline exceeded`) and it exited with `leader election lost`, restarting three times in the run. The Linux bridge has no fixed MAC address, so it takes the lowest MAC among its ports: the run saw the bridge's MAC change when pods were added (`2a:60:…` → `1e:68:…`) and change back when they were deleted, which would leave every pod's neighbour entry for the gateway stale until it is probed again. This explains both outages, but the run did not check the pods' neighbour tables or test a fix.

Not blockers, noted: pulling `ghcr.io/cloudnative-pg/postgresql:18.0-system-trixie` (263 MB compressed) took about 10 min on the orb, where a plain `curl` of one of its blobs was as slow, so it is the network, not kubemu. CI's budget must allow for the pull or cache the image.

Constraints: decisions worth testing stay in the core and under DST (ADR 0001); determinism lints apply outside `kubemu-env-real`; the corpus case follows `scripts/cert-manager-check.sh`.

## Options

**A. HTTPS probes** (finding 1)
1. **As the kubelet: TLS without verification**, in the zygote worker's existing `probe` op, with rustls (already a dependency of `kubemu-runtime`), a verifier that accepts any certificate but still checks the handshake signatures and no SNI for an IP address, as Go's client. Success and failure codes as for HTTP.
2. **Treat HTTPS as a TCP probe.** Less code, but a server that accepts connections and fails TLS or answers 500 would pass, so it is wrong exactly when tests care.

**B. A leaf in `caBundle`** (finding 2)
1. **Go's rule in the webhook client:** a `ServerCertVerifier` that first runs webpki against the bundle, as today, and on `UnknownIssuer` accepts the presented end-entity certificate if it is byte-identical to a certificate in the bundle, within its validity period, and valid for the server name. Handshake signatures are always checked. TLS errors are reported by kind (`connection reset`, `EOF`, `x509: certificate signed by unknown authority`), as Go's messages.
2. **Add every bundle certificate as its own trust anchor and ignore issuers.** This trusts more than Go does, such as a different leaf signed by a bundle certificate that is not a CA.

**C. Volume permissions** (finding 3)
1. **As the kubelet and local-path-provisioner:** `emptyDir` directories (disk and `medium: Memory`) are created `0777`; with `fsGroup` they are made group-owned by it, with setgid and `g+rwx`; provisioned `kubemu.dev/dir` PV directories are created `0777`. `hostPath` volumes are left alone, as upstream.
2. **Also apply `fsGroup` to PV directories.** Upstream does not apply `fsGroup` to `hostPath` PVs, so charts that work on kubemu would fail on kind.

**D. The executable check** (finding 4)
1. **A kubemu `Executor` for libcontainer**, registered with `ContainerBuilder::with_executor`, which wraps `DefaultExecutor` but replaces its permission check with what `execve` does: the executable is found on `PATH` and is a regular file, and the decision about permissions is left to `execve` as the container's user. An `EACCES` is reported as runc reports it (`exec: "<path>": permission denied`). Start errors go into the container status's `terminated.message`.
2. **Patch libcontainer** (vendor and fix `is_executable`). That means carrying a fork of a crate for a check kubemu can replace through its public API.

**E. The pod network** (finding 5)
1. **Reproduce, then fix it where the evidence points.** First a `scripts/real-pod-check.sh` case that creates and deletes pods while another pod polls the API server, which fails today if the hypothesis holds. If it does hold, give the bridge a fixed, locally administered MAC address at creation (`IFLA_ADDRESS`, derived from the cluster's name, so it is stable across restarts), as Docker and the CNI bridge plugin do. If the case shows another cause, fix that one instead; it is a bug fix inside ADR 0003's design either way.
2. **Raise the operator's lease timeouts in the corpus case.** That hides an outage that any operator using leader election would hit.

**F. The corpus case**
1. **`scripts/cloudnative-pg-check.sh`** as `testing/corpus/cloudnative-pg` (`VERSION` 1.27.1), in a CI job `cloudnative-pg` (`mise run cloudnative-pg`): the release manifest server-side applied unchanged; the operator Deployment rolls out with its probes; a three-instance Cluster reaches `Cluster in healthy state`; a `psql` pod writes a row through `pg-rw` that it reads on `pg-ro` with `pg_is_in_recovery()` true; a switchover through the status patch `kubectl cnpg promote` makes, with no plugin dependency; deleting the primary pod fails over and the instance rejoins, with the row still there; deleting the Cluster leaves nothing in the namespace and no PVs or volume directories; and **the operator never restarted**, which catches finding 5. The Postgres image is pinned by digest.
2. **The Helm chart** (`cloudnative-pg/charts`). M3's exit names CloudNativePG, not its chart, and the release manifest is what CloudNativePG documents first. Helm is already covered by the reference chart and cert-manager.

## Decision

**A1, B1, C1, D1, E1, F1.** Then M3's exit, as PLAN.md §12.2 says: the README status, §5 and §12 brought up to date, and the cert-manager and CloudNativePG cases' budgets measured in `testing/bench`.

### Checks
- A: a shell test with an HTTPS server on loopback (self-signed certificate; 200, 500 and a TLS failure); `scripts/real-pod-check.sh` adds an HTTPS readiness probe.
- B: webhook client tests: a bundle holding the leaf passes; a different leaf from the same CA, an expired identical leaf and a wrong server name fail; a CA bundle still works. Error messages are checked against Go's for reset, EOF and unknown authority.
- C: `real-pod-check.sh` runs a non-root pod with `fsGroup` that writes to an `emptyDir` and a PVC; a unit test covers directory modes and ownership.
- D: `real-pod-check.sh` runs a binary with mode `0750` that its owner, a non-root user, executes; a missing binary still fails with its message in `terminated.message`.
- E: the reproduction above, failing before the fix and passing after.
- Nothing here is in the core, so DST does not change.

## Consequences

- With these fixes, CloudNativePG's release manifest runs unchanged, with no workarounds in the corpus case.
- HTTPS probes, fsGroup on `emptyDir`, and the start-error message are removed from known-gap issue #41.
- If E1's hypothesis is right, every real-executor cluster stops losing pod-to-gateway traffic when pods come and go. That affects cert-manager and the reference chart too, and may explain flakes nobody has filed yet.
- The `cloudnative-pg` CI job pulls about 300 MB of images. Its budget is measured, not guessed, and if pulls dominate, the job caches the Postgres image.
- Finding 2's rule is wider than webpki's in one case only: the exact certificate the bundle names, which is what Go and so kube-apiserver accept.
