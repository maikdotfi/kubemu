# 0009: License and naming

- Status: License accepted (decided by the project owner, 2026-12-08); naming proposed
- Date: 2026-11-27

## Context

See README §14. Pick a license (Cargo.toml omitted one) and confirm "kubemu" is free on crates.io and GitHub.

## Options

_Naming: to be written._

## Decision

- **License: Apache License 2.0**, the same license as Kubernetes. `LICENSE` is the unmodified text from https://www.apache.org/licenses/LICENSE-2.0.txt, and every workspace crate declares `license = "Apache-2.0"` through `[workspace.package]`. The license will not change. Vendored code keeps its upstream license (`vendor/cel-core`: MIT OR Apache-2.0).
- **Naming:** open.

## Consequences

- Code ported from Kubernetes (Apache-2.0) stays under the same license as the rest of kubemu.
- Naming: open.
