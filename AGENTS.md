# AGENTS.md

## Rules
- commit directly to main, always, no PRs
  - pull first from remote
  - trunk-based: push every session's work to main by default, including unfinished work (say what is missing in the commit message); never leave work only in a local checkout
- all ADRs must be signed off by a human before accepted and the work can be done
- ask questions if something important is unclear
- no real clock, threads, fs, net, processes or `HashMap` outside `kubemu-env-real`
  - go through `kubemu_env::Env`
  - never silence the clippy determinism lints
- `BTreeMap` where order leaks into behavior
- never change the `Xoshiro256StarStar` output stream
- failing DST seed = new regression test
- keep `COMPAT.md` in sync: update it in the same commit when you add, remove or change support for a resource, subresource, API feature, controller, pod feature or known gap
- add deps only when code uses them

## Testing on Linux
- While editing, run `cargo test -p <crate>` with an optional test-name filter.
- For a broad check, run `mise run test-fast`. It skips kubemu-sim, whose DST regression seeds and workload property tests take minutes in debug; run `mise run test-sim` for those when you touch the simulator, controllers or API server.
- Run `mise run test` for all workspace tests. Don't run `mise run ci` before committing: CI runs after the push.
- Open github issues via `gH` whenever you find a flaky test or routinely run tests are taking too long

## Issue triage
- Close duplicates and already-fixed issues when you find them; do not skip or just suggest it
  - comment with the issue or commit that covers it, then `gh issue close`

## Setup
- `mise install` (Go, kubectl, helm, kind)
- Rust via `rust-toolchain.toml`
- plan: `README.md`, decisions: `docs/adr/`

## Git
- plain `git push` works via `gh`
- auth broken: `gh auth setup-git -h github.com`
