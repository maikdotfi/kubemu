# 0020: Config volumes and env: resolved in the kubelet core, files written by the executor

- Status: Accepted (signed off by the project owner, 2026-11-29)
- Date: 2026-11-29
- Amends: [ADR 0015](0015-pod-lifecycle-and-executor.md)'s `WorkloadExecutor` trait (`create_sandbox` takes resolved volume files, new `update_volume`, `start_container` takes a resolved container)

## Context

See PLAN.md §12.3 step 5, follow-up (a), and §12.2. The real executor (ADR 0017) rejects with `CreateContainerConfigError` every pod that uses `secret`, `configMap`, `projected` or `downwardAPI` volumes, `env[].valueFrom` or `envFrom`. Step 10's exit chart (app, Postgres, ingress) and most real charts use them, and almost every pod on a real cluster gets the `kube-api-access-*` projected volume (ServiceAccount token, `kube-root-ca.crt`, namespace) from admission.

Users observe upstream's behaviour (v1.37.3):
- **Env:** `envFrom` first (keys prefixed, invalid names skipped), then `env` in order; `$(VAR)` expanded from earlier entries of the container's own env only (not the image's); `valueFrom` values are not expanded; `optional` refs; `CreateContainerConfigError` with messages such as `configmap "x" not found` and `couldn't find key k in ConfigMap ns/x`; `command`/`args` expanded with the same env.
- **Files:** the atomic writer's layout: `..<timestamp>/` holds the files, `..data` is a symlink to it, every top-level key is a symlink through `..data`, so an update swaps one symlink; `items` (paths, per-item `mode`), `defaultMode` (0644; 0644 for projected), `optional`; updates of Secrets, ConfigMaps, downward-API fields and rotated tokens reach mounted files, except through `subPath` mounts.
- **Tokens:** `kubectl create token` (the `serviceaccounts/token` subresource, a `TokenRequest`) and projected `serviceAccountToken` sources, refreshed by the kubelet at 80% of their lifetime.

What no accepted ADR covers:
1. how resolved env and file content cross the `WorkloadExecutor` boundary (ADR 0015), and how later updates do;
2. whether the core writes files through a new fs trait (ADR 0018 rejected one for claim directories, for different reasons);
3. what the token and `ca.crt` contain while the API server has no TLS or authentication (ADR 0011).

Constraints: ADR 0001 (resolution is a decision, so it runs in the core under DST; the core never touches the filesystem except through injected traits), ADR 0015 (commands return at once, idempotent, relisted), ADR 0018 (the executor needs no API access).

## Options

### Boundary

1. **Resolved content as data in the trait.** The kubelet resolves everything from the `View` and hands the executor finished values:
   - `start_container` receives the container with a literal, fully expanded `env` (no `valueFrom`, no `envFrom`) and expanded `command`/`args`; the executor merges the image's env under it and expands nothing.
   - `create_sandbox(pod, ip, volumes)` gains `volumes: &BTreeMap<String, VolumeFiles>` (volume name → relative path → bytes and mode), and a new command `update_volume(pod_uid, name, files)` replaces one volume's content. The executor implements the atomic writer and knows nothing about Secrets.
   - The kubelet keeps a hash of each volume's last content and calls `update_volume` when a round resolves something different; level-triggered, so a lost update is resent.
2. **A core fs trait** (`VolumeFs`): the kubelet (core) runs the atomic writer itself through `write_file`/`symlink`/`rename`, with a sim implementation under DST. The layout logic would be simulated, but the core gains a second effect trait whose calls block on I/O (against ADR 0015's non-blocking commands), and the paths are executor internals (pod dirs under the state dir) the core would have to learn.
3. **Executor reads the API.** The executor gets a read-only store handle and resolves refs itself. Decisions leave DST and are written twice (sim and real), against ADR 0001 and ADR 0018's "no API access".
4. **Resolved values inside the pod JSON** (e.g. Secret volumes rewritten to an internal `kubemu.dev/files` source with base64 data, env rewritten in place). No trait change, but internal fields leak into a `Value` that looks like a pod, updates still need a new command, and binary data is base64'd twice.

### Token and CA

- **Token:** (a) an unsigned JWT (`alg: none`, empty signature) carrying upstream's claims; (b) an RS256 JWT signed with a per-cluster key generated from `Env::rng` (new crypto dependency in the core, still unverifiable because nothing serves the JWKS or checks it); (c) an opaque random string.
- **`ca.crt`:** (a) a fixed, valid self-signed CA certificate checked into the repo, its key discarded; (b) a per-cluster CA generated in the core (crypto dependency, determinism via the seeded rng); (c) empty.

## Decision

**Boundary option 1, token (a), CA (a).**

- **Core (`kubemu-controllers::kubelet::config`, pure, under DST):**
  - `container_env(view, pod, container) -> Result<Vec<(String, String)>, String>`: upstream's `makeEnvironmentVariables` for `envFrom` (`configMapRef`, `secretRef`, `prefix`, `optional`) and `env` (`value`, `configMapKeyRef`, `secretKeyRef`, `fieldRef`: `metadata.name|namespace|uid|labels['k']|annotations['k']`, `spec.nodeName`, `spec.serviceAccountName`, `status.hostIP(s)`, `status.podIP(s)`; `resourceFieldRef` with `divisor`, limits defaulting to node allocatable as upstream), `$(VAR)` expansion as upstream's `expansion` package, and upstream's error messages. An `Err` becomes the container's waiting state `CreateContainerConfigError` with that message, set by the kubelet without calling the executor, retried every round as upstream does.
  - `volume_files(view, pod, volume) -> Result<Option<VolumeFiles>, String>` for `secret`, `configMap`, `downwardAPI` and `projected` (`secret`, `configMap`, `downwardAPI`, `serviceAccountToken`, `clusterTrustBundle` refused), with `items`, `defaultMode`, `mode`, `optional` and upstream's messages. A missing non-optional source keeps the sandbox from being created (upstream: `MountVolume.SetUp failed`, the pod stays `ContainerCreating`), with the reason in the container's waiting state.
  - Token minting for projected volumes: the kubelet keeps each volume's token and its expiry and re-mints at 80% of `expirationSeconds` (requeue at that time), as upstream's token manager.
- **Trait (amends ADR 0015):** `create_sandbox(pod, ip, volumes)`, new `update_volume(pod_uid, volume, files)`, and `start_container` receives the resolved container. `SimExecutor` stores the files so DST can compare them; `RealExecutor` writes them.
- **Shell (`kubemu-runtime`):** the atomic writer as upstream's `pkg/volume/util/atomic_writer.go`: content in `..<timestamp>_<n>/` (a tmpfs per volume, like the kubelet's for Secrets), `..data` swapped with `rename(2)`, top-level symlinks added and removed, old dirs removed after the swap. `subPath` mounts of these volumes bind the file inside the current timestamped dir at container start, so they keep the old content, as upstream. Image env is merged under the resolved env; no second expansion.
- **API:**
  - `kube-root-ca.crt` ConfigMap in every active namespace (`ca.crt`), kept as upstream's root-CA publisher keeps it (recreated if deleted, data reset if edited).
  - `POST serviceaccounts/<name>/token` (`authentication.k8s.io/v1` `TokenRequest`): `expirationSeconds` defaulted to 3600 and at least 600, `audiences` defaulted to the API server's (`https://kubernetes.default.svc.cluster.local`), `boundObjectRef` to a Pod or Secret checked to exist; replies with `status.token` and `expirationTimestamp`.
  - The ServiceAccount admission plugin's `kube-api-access-<5 random chars>` projected volume (token with 3607 s, `kube-root-ca.crt`'s `ca.crt`, the namespace from the downward API), mounted read-only at `/var/run/secrets/kubernetes.io/serviceaccount` in every container, unless `automountServiceAccountToken: false` on the pod or its ServiceAccount; and the admission check that the ServiceAccount exists (`error looking up service account ns/name`), only for pods that mount a token, as upstream.
- **Token content:** an unsigned JWT, header `{"alg":"none","typ":"JWT"}`, empty signature, claims as upstream's (`iss` `https://kubernetes.default.svc.cluster.local`, `sub` `system:serviceaccount:<ns>:<name>`, `aud`, `exp`, `iat`, `nbf`, `jti` from `Env::rng`, and `kubernetes.io` with namespace, ServiceAccount, pod and node names and UIDs). Nothing verifies it: the API server has no authentication (ADR 0011). Clients that only read claims (Vault's Kubernetes auth in "no review" mode, apps logging their identity) work; clients that verify the signature fail visibly.
- **CA content:** a fixed self-signed CA certificate (`CN=kubemu-ca`, ECDSA P-256, valid 100 years) generated once and checked into `kubemu-controllers` as a constant, its key never kept. It parses, so client-go's `InClusterConfig` and tools that load `ca.crt` start; nothing is signed by it, and the API server is plain HTTP, so in-cluster clients cannot connect over HTTPS until TLS arrives. When TLS lands, the cluster's real CA replaces it.

## Consequences

- Every decision (env, file content, modes, optional refs, token refresh, which update reaches which pod) runs under DST and replays from a seed. DST checks, once settled, that every running pod's files in `SimExecutor` equal what the current objects resolve to, and that no container whose env refs are missing runs.
- The executor stays free of API access and of Kubernetes semantics beyond "write these files atomically". The trait gains one command and one parameter; every executor (sim, real, test doubles) changes once.
- Updates reach files on the next kubelet round, not after upstream's sync period plus cache TTL (up to a minute or more). Tests that rely on the delay will see the change sooner; that is a deliberate deviation in kubemu's favour.
- Every new pod gets a `kube-api-access-*` volume with a random suffix, so existing DST seeds change outcome (the random draws shift); saved regression seeds are re-checked and kept if their invariant still holds.
- The token and CA are honest placeholders: right shape, no security. Workloads that authenticate to the API server in-cluster still fail until TLS and authentication (PLAN.md §12.2), which is now the documented next gap.
- Not done: `clusterTrustBundle` projections, `subPathExpr`, Service env vars (`enableServiceLinks`, `<SVC>_SERVICE_HOST`), Secret-type checks beyond what validation already does, `immutable` Secrets and ConfigMaps skipping update checks (they simply never change).
