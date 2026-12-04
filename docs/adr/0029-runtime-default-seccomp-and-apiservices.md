# 0029: `RuntimeDefault` seccomp in real pods, and APIService objects stored but not aggregated (amends 0017)

- Status: Proposed
- Date: 2026-12-04

## Context

README §12.3 step 4's corpus case runs cert-manager v1.19.1's chart under `kubemu up --executor real`. With admission webhooks in (ADR 0028) it stops at two gaps, found by running it in an orb:

1. **Seccomp.** Every cert-manager pod (controller, webhook, cainjector, the startupapicheck Job) sets `securityContext.seccompProfile.type: RuntimeDefault` at pod level. ADR 0017 fails such containers with `CreateContainerConfigError` ("seccompProfile RuntimeDefault is not supported by kubemu yet"), because libcontainer applies seccomp only with its `libseccomp` feature, which links the C `libseccomp`. CloudNativePG 1.27.1 (step 5) is the same: its operator Deployment sets `RuntimeDefault`, and `pkg/specs/pods.go` puts the Cluster's seccomp profile, `RuntimeDefault` by default, on every instance pod. With the profile overridden to `Unconfined` through the chart's values, the controller and webhook run, and startupapicheck's dry-run Certificate create goes through kubemu to the webhook Service over HTTPS: the ADR 0028 path works end to end.
2. **APIService.** cainjector then exits at startup: `error making injectable indexable by inject-ca-from-secret annotation: no matches for kind "APIService" in version "apiregistration.k8s.io/v1"`. It registers a reconciler for `apiregistration.k8s.io/v1` APIServices next to the webhook configurations and CRDs, and controller-runtime needs the kind in discovery to index it, even when no APIService exists. Without cainjector the webhook configurations' `caBundle` stays empty, so every webhook call fails verification (`UnknownIssuer`) and `helm install` times out in startupapicheck. CloudNativePG does not use APIServices.

Upstream for reference: containerd's CRI plugin turns `RuntimeDefault` into its default profile (an allow-list of syscalls, `SCMP_ACT_ERRNO` otherwise, extra syscalls allowed per capability). kube-apiserver serves APIServices through kube-aggregator: it creates a `Local` APIService for every built-in group version (the autoregister controller), proxies groups whose APIService names a Service, and sets `Available` from an availability controller.

Constraints: one self-contained binary (§1.1); faithful defaults where cheap, loud deviations otherwise (§1.6); realism over isolation in pods (ADR 0004); every new resource needs a corpus case (§13), which this one has.

## Options

**A. `RuntimeDefault`**

1. **libcontainer's `libseccomp` feature with containerd's default profile.** Vendor containerd's `contrib/seccomp` default profile (pinned with the other k8s pins, ADR 0007) as data in `kubemu-runtime`, put it in the OCI spec's `linux.seccomp` for `RuntimeDefault` (with containerd's per-capability additions), and enable the feature. `libseccomp-sys` links statically with `LIBSECCOMP_LINK_TYPE=static`, so the binary needs nothing at run time; every machine that builds `kubemu-cli` needs `libseccomp-dev` (one apt package; CI jobs gain an install step, `mise` cannot provide it). `Localhost` profiles stay unsupported.
2. **A pure-Rust filter.** Compile the profile to BPF with a pure-Rust crate (such as `seccompiler`) and install it ourselves. libcontainer offers no point between its own setup and `execve` to install a filter, so this needs a shim process in the container (changing its PID 1 and `/proc/1/cmdline`) or a fork of libcontainer. More code to own than A1 to avoid one build dependency.
3. **Run `RuntimeDefault` containers unconfined, said loudly**: a `Warning` event on the pod (`SeccompNotApplied`), a line in `kubemu up`'s startup notice, and a compatibility report entry. No new dependency. A workload behaves differently only if it makes a syscall the default profile blocks (`mount`, `unshare`, `keyctl`, `ptrace`, `bpf`, ...), which a test would then not catch.

**B. APIService**

1. **Served as stored objects, not aggregated.** `apiregistration.k8s.io/v1` `APIService` (cluster-scoped, `/status`) with upstream's defaults and validation (checked by the oracle's validate op), served in discovery and OpenAPI like the RBAC kinds (stored, not acted on, ADR 0027). Requests are never proxied to an APIService's Service. A small controller sets its `Available` condition: `True` for one without a Service (`Local`), `False` with reason `ServiceNotFound`/`MissingEndpoints` as upstream when the Service is missing, and otherwise `False` with a message saying kubemu does not proxy aggregated APIs, logged at startup and in the compatibility report. No `Local` APIServices are created for built-in groups (`kubectl get apiservices` lists none, where kind lists one per served group version).
2. **B1 plus autoregistered `Local` APIServices** for every served group version, as kube-apiserver does. More faithful listings; a few dozen extra objects per cluster, and they must follow CRDs coming and going.
3. **Configure the corpus around it** (cainjector's `--enable-apiservices-injectable=false` through the chart's `extraArgs`). Passes the test, but every user's cert-manager install would still fail with the chart's defaults.

## Decision (proposed)

**A1 and B1.**

- A1 is what ADR 0017 expected ("adding the `libseccomp` feature later needs the C library on CI runners and dev machines") and what ADR 0004 asks for: pods see the profile they would on a real node. Static linking keeps §1.1's single binary. A3 is the fallback if a build-time C dependency is not acceptable.
- B1 is the smallest thing that serves the kind cainjector needs; B2 can follow if a corpus case lists APIServices.

### Seccomp (`kubemu-runtime`, shell)
- `libcontainer` gains `features = ["v2", "libseccomp"]`; `.cargo/config.toml` sets `LIBSECCOMP_LINK_TYPE=static`. CI jobs that build `kubemu-cli` install `libseccomp-dev`; `README` Developing and `mise install`'s notes say so.
- `spec.rs` turns `RuntimeDefault` (container, else pod) into containerd's default profile for the container's effective capabilities; `Unconfined` and unset stay without a filter (upstream's default, `seccompDefault` off). `Localhost` keeps failing with `CreateContainerConfigError`.
- The profile is generated from containerd's source at a pinned tag into a committed JSON file by a script (`mise run seccomp-profile`), with its version file as `bootstrap-rbac/VERSION` has.
- Checks: unit tests of the translation (capability additions, container overriding pod); in the privileged job, a `RuntimeDefault` pod whose `unshare -U` fails with `EPERM` while an `Unconfined` one succeeds, and `/proc/self/status` showing `Seccomp: 2`.

### APIService (core)
- Kind, defaults and validation in `kubemu-api-types`/`kubemu-validation` (oracle `validate` and `default` ops), strategy (status reset on update, spec reset on `/status`) checked by the `strategy` op.
- The availability controller in `kubemu-controllers` (DST: the settled check that every APIService has a condition matching its Service).
- Not served: proxying to aggregated APIs, `Local` APIServices for built-in groups, discovery of groups an APIService names.

## Consequences

- cert-manager's chart, and CloudNativePG's operator and instance pods, run with their own security contexts unmodified.
- Building kubemu needs `libseccomp-dev` on Linux build machines (§0 already limits kubemu to Linux). The C library is linked statically.
- Containers asking for `RuntimeDefault` can now fail where they ran before this change, as on a real node.
- APIServices with a Service report `Available: False`; anything waiting on an aggregated API (metrics-server, custom aggregated apiservers) still does not work, now with an explicit condition rather than a missing kind.
- Amends ADR 0017's "No seccomp until a pod asks for one" consequence.
