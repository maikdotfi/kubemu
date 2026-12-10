# 0029: `RuntimeDefault` seccomp is not applied, said loudly (amends 0017)

- Status: Accepted (signed off by the project owner, 2026-12-04); amends 0017
- Date: 2026-12-04

## Context

PLAN.md §12.3 step 4's corpus case runs cert-manager v1.19.1's chart under `kubemu up --executor real`. Every cert-manager pod (controller, webhook, cainjector, the startupapicheck Job) sets `securityContext.seccompProfile.type: RuntimeDefault` at pod level, and ADR 0017 fails such containers with `CreateContainerConfigError`, because libcontainer applies seccomp only with its `libseccomp` feature, which links the C `libseccomp`. CloudNativePG 1.27.1 (step 5) is the same: its operator Deployment sets `RuntimeDefault`, and `pkg/specs/pods.go` puts the Cluster's seccomp profile, `RuntimeDefault` by default, on every instance pod. With the profile overridden to `Unconfined` through the chart's values, the webhook path of ADR 0028 works end to end.

containerd turns `RuntimeDefault` into its default profile: an allow-list of syscalls, extra ones allowed per capability. Most of what it blocks already needs capabilities a container lacks; what it blocks regardless includes unprivileged user namespaces (`unshare -U`, rootless builds in a pod), the kernel keyring (`keyctl`, `add_key`) and, without their capabilities, `bpf` and `perf_event_open`. Protecting the host is not a goal (ADR 0004), and upstream runs pods unconfined unless they ask.

## Options

1. **libcontainer's `libseccomp` feature with containerd's default profile**, statically linked. Faithful; every machine that builds kubemu needs `libseccomp-dev`, and the profile has to be generated and kept pinned.
2. **A pure-Rust filter** installed by kubemu. libcontainer has no hook between its setup and `execve`, so it needs a shim process in the container or a fork of libcontainer.
3. **Run `RuntimeDefault` containers unconfined, with a warning.** No dependency. A workload differs only if it makes a syscall the profile blocks; it can then pass in kubemu and fail on a node that enforces the profile.

## Decision

**Option 3.** Supporting the profile is deferred: low priority, revisit if a corpus case depends on a blocked syscall.

- `kubemu-runtime` accepts `RuntimeDefault` (container's profile, else the pod's) and builds no seccomp section. `Localhost` profiles keep failing with `CreateContainerConfigError`.
- The kubelet records a `Warning` Event `SeccompNotApplied` ("seccompProfile RuntimeDefault is not applied: kubemu runs containers unconfined") on each container that asks for it, when it starts (PLAN.md §1.6), under either executor. `kubemu up --executor real` says so in its startup notice.

## Consequences

- cert-manager's and CloudNativePG's pods start with their own security contexts unmodified.
- No build-time C dependency.
- A workload relying on the profile to block something (rare) is not caught.
- Amends ADR 0017's "No seccomp until a pod asks for one" consequence: `RuntimeDefault` no longer fails the container.
