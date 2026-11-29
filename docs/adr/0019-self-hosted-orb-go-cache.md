# 0019: Persistent Go caches for self-hosted Amp orbs

- Status: Accepted (signed off by the project owner, 2026-11-29)
- Date: 2026-11-29

## Context

`.agents/setup` downloads modules and builds the Go oracle and informer harnesses. Go stores downloaded modules in `GOMODCACHE` and compiled packages in `GOCACHE`. Keeping both caches warm lets the harnesses reuse compiled Kubernetes dependencies.

The self-hosted provider in `nixos-nuc` saves the orb's writable filesystem as a Docker image when Amp requests a project snapshot. Amp can reuse a previous snapshot during a refresh, but eventually starts from the base image. If setup fails or exceeds Amp's 20-minute limit, Amp skips saving the refreshed snapshot. In both cases a subsequent orb may have to compile the Go dependencies again. [Amp orb lifecycle](https://ampcode.com/docs/orbs/customizing#the-orb-lifecycle)

On 2026-11-29, four complete setup logs on the NUC showed **9m07s to 10m57s** for the Go phase and **14m14s to 19m18s** for total setup. Eight other logs reached the Go phase without logging its completion. The Go timer includes both downloads and compilation. One run spent **16m55s** on toolchain setup before reaching Go, so a warm Go cache addresses only part of that run's cost.

## Options

1. **Keep both Go caches on the NUC.** Mount a dedicated local Docker volume in each new orb on the trusted provider and point Go at two directories on that volume. `ci-runner.nix` already uses separate persistent directories for the same two Go caches.
2. **Keep relying on snapshots.** This works when Amp can start from a warmed snapshot. Base image refreshes and failed setup runs can still leave the next orb with a cold cache.
3. **Prebuild the dependencies in a custom orb image.** This can warm the very first orb. It requires rebuilding and distributing the image when Go or the dependency pins change.

## Decision

Choose option 1. Give newly created orbs on the trusted NUC provider a named Docker volume for Go caches. Set `GOCACHE` and `GOMODCACHE` to fixed paths in that mount before Amp bootstraps the orb. Ensure the orb's default user can write to both paths. Stable paths let Go reuse compiler outputs that include module source paths. Go manages cache keys and supports concurrent builds against a shared local build cache. [Go build cache documentation](https://pkg.go.dev/cmd/go#hdr-Build_and_test_caching)

Keep the existing setup builds so the first orb seeds the volume. Time downloads and builds separately in the setup log. Verify that both the setup hook and the agent shell see the mounted paths. Compare setup times for two new orbs started from the base image, with the first orb deleted between runs, to verify reuse independently of Docker snapshots.

## Consequences

- The volume survives orb deletion and stays outside Docker snapshot layers. A new orb can reuse work from a previous orb even if that orb never published a snapshot. Existing containers pick up the mount when they are replaced. [Docker volumes](https://docs.docker.com/engine/storage/volumes/) and [Docker commit](https://docs.docker.com/reference/cli/docker/container/commit/)
- Orbs on this provider have read and write access to the same cached sources and compiled packages. This assumes the orbs using the provider already share a trust boundary. The cache has its own volume, separate from the NUC's CI runner.
- The cache uses space on the NUC independently of orb retention. Go periodically trims compiled output, while downloaded modules accumulate until cleaned. The first run on an empty volume still pays the compile cost. Rust builds still depend on the snapshot or the orb's own target directory.
