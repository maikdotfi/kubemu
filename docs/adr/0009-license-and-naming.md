# 0009: License and naming

- Status: Accepted (decided by the project owner, 2026-12-08)
- Date: 2026-11-27

## Context

See PLAN.md §14. Pick a license (Cargo.toml omitted one) and confirm "kubemu" is free on crates.io and GitHub.

## Decision

- **License: Apache License 2.0**, the same license as Kubernetes. `LICENSE` is the unmodified text from https://www.apache.org/licenses/LICENSE-2.0.txt, and every workspace crate declares `license = "Apache-2.0"` through `[workspace.package]`. The license will not change. Vendored code keeps its upstream license (`vendor/cel-core`: MIT OR Apache-2.0).
- **Name: kubemu, kept for now.** Checked on 2026-12-08: no crate named `kubemu` on crates.io (the API answers 404), no GitHub user or organization `kubemu`, and `maikdotfi/kubemu` is the only GitHub repository with that name (similar names exist: `kubemux`, `kubemulti`). No trademark search was done. The crate name is not reserved, since every crate is `publish = false`.

## Consequences

- Code ported from Kubernetes (Apache-2.0) stays under the same license as the rest of kubemu.
- The name can still change before a crate is published; nothing reserves it until then.
