# kubemu-helper

Rust helpers for tests against kubemu, with the same calls as the Go package [`kubemuhelper`](../kubemuhelper). They start `kubemu up` or attach to a running one, fork a snapshot per test, apply a FaultSchedule, read the fault log, and take the fork down, all through the `kubemu` binary.

```rust
use kubemu_helper::{Kubemu, cluster_name};

let k = Kubemu::up("kubemu".as_ref(), dir, &["--cluster", "base"])?; // or Kubemu::attach(binary, "6443", dir)
k.save("base", "base")?;
let name = cluster_name("Lists fail while the API answers 503");
let fork = k.fork("base", &name)?;
k.apply_faults(&name, schedule)?;
// ... test against fork.kubeconfig ...
let (faults, jsonl) = k.faults(&name)?;
k.down(&name)?;
// dropping `k` stops the kubemu up it started
```

It lives in the kubemu workspace and is not on crates.io yet. Depend on it by git, and pin a release tag from v0.2.0 on (v0.1.0 predates the crate):

```toml
kubemu-helper = { git = "https://github.com/maikdotfi/kubemu", branch = "main" }
```

`tests/kubemu.rs` runs it against `kubemu up --executor sim`.
