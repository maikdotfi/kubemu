# 0024: Loading local images without a registry

- Status: Accepted (signed off by the project owner, 2026-12-01)
- Date: 2026-12-01

## Context

Issue #21. Most people testing a web app test their own image. Today the only way to get one into kubemu's real executor is a registry: a hands-on run needed a Docker daemon plus a `registry:2` container on `localhost:5000`. kind has `kind load docker-image`; kubemu has nothing.

What constrains the answer:
- The image store (ADR 0005) is host-wide under `<state-dir>/images`, shared by every `kubemu up` on the host, written only through temp-and-rename, and a compatibility surface once CI caches it. Its entries are blobs, extracted layers, and one `refs/<reference>` record (`repoDigest`, `manifest`) per reference. `ImageStore::ensure` with `IfNotPresent` or `Never` takes an image when that record and all its layers exist.
- The store is rootful (ADR 0004): extraction keeps file owners, so writing layers needs root.
- `kubemu_image::OciLayout` already reads an OCI image layout as a `Source`, so `OverlayStore::pull` from a layout writes exactly what a registry pull writes.
- The inputs people have: `docker save` (Docker 25+ writes an OCI layout plus a legacy `manifest.json`; older Docker and `podman save --format docker-archive` write only the legacy form: `manifest.json` with `Config`, `RepoTags` and uncompressed layer tars), and OCI layouts from `docker buildx --output type=oci`, `skopeo copy oci:` and `podman save --format oci-dir`, as a directory or a tar of one.
- `status.containerStatuses[].imageID` is empty today. Upstream it is the CRI `imageRef`: containerd reports `<registry>/<repository>@<digest of the manifest or index the name points at>`, also for imported images, whose names it records on import.

## Options

**Where loading happens**

1. **`kubemu image load [--state-dir DIR] [--name REF] <path>...`**: a separate command that writes into the store on disk, run with `sudo` like `kubemu up --executor real`. Works whether or not a cluster runs; every cluster on the host sees the image at once; the image's next same-tag load replaces the reference for new containers.
2. **`kubemu up --image-dir DIR`**: `up` loads the images in DIR at startup. No new command, but a rebuilt image needs a cluster restart, which is the loop `kind load` exists to avoid.
3. **An API on the running cluster** (an upload endpoint or `kubectl cp`-style stream). Works without root on the client, but adds an unauthenticated write path to the API server (ADR 0011 serves everyone as cluster-admin) and only reaches one cluster.

**What it accepts**

- (a) OCI layouts only, as a directory or tar. Covers Docker 25+ `docker save`, buildx, skopeo and podman `oci-dir`.
- (b) (a) plus the legacy Docker archive, by synthesizing an OCI manifest from `manifest.json` (config plus the layer tars as uncompressed `application/vnd.oci.image.layer.v1.tar` descriptors), as containerd's `ctr import` does. Covers Docker before 25 and podman's default `docker-archive`.

**What `imageID` reports for a loaded image**

- (i) `<registry>/<repository>@<digest>`, where digest is what the reference names in the archive (the index entry's manifest or index; the synthesized manifest for a legacy archive). Same format as pulled images and containerd's imports.
- (ii) `sha256:<config digest>`, the image ID proper. What containerd reports only when it has no repo digest (schema 1 images); a format clients do not expect after a pull.

## Decision

**Option 1 with (b) and (i)**, with a tar read from stdin as well as from a file, so a build pipes straight in.

- `kubemu image load <path | ->...` takes OCI layout directories and tars of an OCI layout or a Docker archive (detected by `oci-layout` or `manifest.json` at the top), plain or gzipped; `-` reads the tar from stdin: `docker save myapp:dev | sudo kubemu image load -`, or `docker buildx build --output type=oci,dest=- . | sudo kubemu image load --name myapp:dev -`. A tar is unpacked into the store's `tmp/` and removed afterwards. Only regular files and directories are written; links inside the archive (old `docker save` links repeated layers) are resolved within it, and paths or links that leave it are refused.
- **Names** come from the archive: `io.containerd.image.name`, else `org.opencontainers.image.ref.name` when it is a full reference, in `index.json`; `RepoTags` in a legacy `manifest.json`. A bare `ref.name` tag (`latest`, as buildx writes) or an untagged image needs `--name REF`, which also overrides the archive's names when one image is in it. Names are normalized as pod specs are (`myapp:dev` is `docker.io/library/myapp:dev`), so the pod's `image:` finds them.
- **Writing** goes through the existing pull path: an `OverlayStore` over a `Source` for the archive (`OciLayout`, or a new `DockerArchive` source that serves the synthesized manifest), `pull` per name. No new store entries, no layout change, no `STORE_VERSION` bump; a load running next to `kubemu up` is the concurrent-writer case ADR 0005 already covers.
- **Policy:** `IfNotPresent` and `Never` find a loaded image; `Always` goes to the registry, which fails for an image that only exists locally, as on kind. The command prints each loaded reference and its `imageID`, and says so when the reference's registry is not reachable for `Always`.
- **`imageID`** follows (i) for pulled and loaded images alike; it is empty until the image is present, and under the sim executor, which pulls nothing. A same-tag rebuild loads under a new digest, so new containers report a new `imageID` and running ones keep theirs.
- Needs root (the store is rootful); without it the command stops with the same message as `up --executor real`.

## Consequences

- The `docker build` loop works without a registry: `docker save myapp:dev | sudo kubemu image load -` (or a file), then `kubectl rollout restart`.
- Legacy archives' manifests are synthesized, so their digest does not match any registry's: `imageID` is stable per content but not pullable. OCI inputs keep their real digests.
- Loading touches only the store, so it reaches every cluster on the host at once; there is no per-cluster image list. Unused images stay until the store gets a prune command (ADR 0005).
- `kubemu image` becomes a command group; `image ls` and `image prune` can join it later.
- A cluster's pods on the sim executor are unaffected: they never read the store.
