# 0017: Containers: youki's libcontainer, a pinned-namespace sandbox, CRI logs

- Status: Accepted (signed off by the project owner, 2026-11-29); `RuntimeDefault` seccomp amended by [0029](0029-runtime-default-seccomp.md)
- Date: 2026-11-29

## Context

See PLAN.md §4.1 and §12.3 step 5. ADR 0015 fixed the `WorkloadExecutor` trait and left its real implementation to `kubemu-runtime`. PLAN.md §4.1 names youki's `libcontainer`, but no ADR weighs it against writing the container setup ourselves, and several choices behind the trait are open: what a pod sandbox is, where logs go and in what format, how probes reach a container.

Forces:
- ADR 0004: root, no user namespace, the default OCI capability set; realism over isolation. ADR 0005: an overlay rootfs from `kubemu-image`, upper and work dirs per container, removed with the pod. ADR 0003: a netns per pod shared by its containers; the veth, bridge and IP come in step 6.
- ADR 0016: everything that forks runs in the zygote's workers, which are single-threaded.
- The kubelet core decides everything; the executor only runs commands and reports states (ADR 0015). Failures are states (`ErrImagePull`, `CreateContainerError`, `RunContainerError`), never errors.
- Step 7 serves `kubectl logs` (follow, previous, tail, timestamps), so the log files must keep stream and time per line, as the kubelet's CRI log format does.
- Upstream Kubernetes 1.37 runs containers `Unconfined` unless a pod asks for `RuntimeDefault` (`seccompDefault` is off by default), so no seccomp filter is the faithful default.

### libcontainer 0.8.0 (2026-11-23), read for this ADR

- Builds an OCI bundle (`config.json` plus a rootfs directory) into a running container: namespaces (joining existing ones by path), mounts, `pivot_root`, masked and read-only paths, capabilities, rlimits, user and groups, `no_new_privs`, and optionally seccomp. `with_stdout`/`with_stderr` take fds; `as_sibling` clones the container's init as a sibling of the caller, so it becomes the zygote's child; `TenantContainerBuilder` runs a process in a running container (what `exec` probes need).
- Forks with `clone3`, no re-exec. It spawns threads only for OCI hooks and the seccomp notify listener, neither of which we use.
- Dependencies: `oci-spec`, `nix`, `caps`, `procfs`, `libcgroups`, `pathrs`, netlink crates and `rust-criu` (all pure Rust; criu is non-optional). With `default-features = false, features = ["v2"]` there is no systemd/D-Bus and no C library; seccomp (`libseccomp` feature) would need the C `libseccomp` on every build machine.
- It always creates a cgroup per container (v2 here). It keeps per-container state under a root directory we choose.

## Options

1. **libcontainer for containers, kubemu code for the rest.** Below.
2. **Our own clone/`pivot_root` setup** in the zygote worker. Fewer dependencies and full control, but we would reimplement and maintain what libcontainer already gets right: mount propagation and masked paths, `/dev` setup, capability sets and bounding, user and supplementary groups, `exec` into a running container's namespaces. Several hundred lines of subtle, root-only code with no prior art in the repo to test against.
3. **Shell out to a `youki`/`runc` binary.** Battle-tested, but a second binary to ship against §1.1, and process startup on every container and probe.

## Decision

**Option 1, with libcontainer 0.8 pinned, `default-features = false, features = ["v2"]`, used only from `kubemu-runtime`'s zygote handlers.**

- **Sandbox = pinned namespaces, no pause process.** `create_sandbox` makes the pod directory `<state>/clusters/<cluster>/pods/<uid>/` and, in a worker, `unshare`s a network, IPC and UTS namespace, sets the hostname (pod `hostname` or name), brings `lo` up and bind-mounts the three namespace files under the pod directory (as `ip netns add` does). Containers join them by path; each container gets its own mount and PID namespace (Kubernetes' default; `shareProcessNamespace` is not supported yet and is reported, see below). `remove_sandbox` kills what is left, unmounts and deletes the directory. The netns is where step 6 adds `eth0`.
- **Container start**, on a tokio task in the main process: pull with `ImageStore::ensure` (on `spawn_blocking`; image pull secrets are not resolved yet, so pulls are anonymous), then a worker mounts the overlay from `ImageStore::rootfs` under `<pod>/containers/<name>-<attempt>/`, writes `config.json` and runs libcontainer (`as_sibling`, detached, then `start`). The spec follows containerd's defaults for Kubernetes: the image's entrypoint, cmd, env, working dir and user combined with the container's `command`, `args`, `env` (literal values; `valueFrom` and `envFrom` are not resolved yet), `workingDir` and `securityContext` (`runAsUser`, `runAsGroup`, `privileged`, `capabilities`); containerd's default capabilities and masked and read-only paths; `/proc`, `/dev`, `/dev/pts`, `/dev/shm`, `/dev/mqueue`, read-only `/sys`, `/etc/hosts`, `/etc/hostname`, `/etc/resolv.conf` (the host's until step 6 brings cluster DNS) and `/dev/termination-log`. `emptyDir` volumes are directories in the pod directory; any other volume type, and `RuntimeDefault`/`Localhost` seccomp profiles, fail the container with `CreateContainerConfigError` naming what is missing (principle 1.6) rather than running it differently. Deeper images than one page of overlay options use `lowerdir+` (kubemu-image's note).
- **Cgroups.** libcontainer's per-container cgroup goes under one cgroup per kubemu process, `kubemu-<pid>/<pod uid>/<container>`, with no limits (PLAN.md §4.1: accounting and cleanup only).
- **Exit codes and stop.** The zygote reaps each container's init and reports its wait status: exit code, or 128 + signal. Reasons as the kubelet shows them: `Completed` for 0, `Error` otherwise (OOM is not detected yet). `stop_container` sends SIGTERM through the pidfd and SIGKILL when the grace period ends, from a tokio timer.
- **Logs.** Each container's stdout and stderr are pipes whose read ends the worker returns to the main process, where a tokio task writes the CRI log format the kubelet uses (`<RFC 3339 nano time> <stream> <P|F> <line>`) to `<state>/clusters/<cluster>/logs/<namespace>_<pod>_<uid>/<container>/<restartCount>.log`. Step 7 reads these files. A line longer than 16 KiB is split into partial (`P`) lines as the kubelet does.
- **Handlers.** `exec` runs the command with libcontainer's tenant builder in a worker and succeeds on exit code 0. `httpGet` and `tcpSocket` connect from a socket that a worker creates inside the pod's netns and passes back; the main process connects on tokio to the pod IP (127.0.0.1 until step 6 puts the IP on `eth0`), with the handler's timeout. HTTP success is a status in 200–399, as upstream. `grpc` handlers fail with a message saying they are not supported yet.
- **Startup and shutdown.** Real pods' state lives under `--state-dir` (default `/var/lib/kubemu`; the image store under `images/`, ADR 0005). Neither it nor the image store may be on overlayfs, which `kubemu up` checks at startup. On shutdown the zygote kills containers and the executor unmounts and removes each pod directory; a startup sweep of leftovers from a killed kubemu is left to step 6, together with the `kmu*` links.
- **Fidelity.** `kubemu up --executor real` logs once what is not supported yet (above), and the node's `containerRuntimeVersion` says `kubemu://real`.

## Consequences

- The first real pod needs only libcontainer's well-trodden path; we write the sandbox, the spec translation, logs and probes, which are Kubernetes-specific anyway.
- A sizeable dependency tree (about 60 crates, including `rust-criu` and `protobuf` which we never call), compiled into every `kubemu` binary. Binary size is tracked, not gated (§4.4). libcontainer's API moves between minor versions; it is pinned, and updates go through the weekly update job (PLAN.md §13).
- No seccomp until a pod asks for one is faithful to upstream's default but means pods that request `RuntimeDefault` fail to start; adding the `libseccomp` feature later needs the C library on CI runners and dev machines.
- Pods are root-only end to end; everything here is tested in the privileged CI job. The spec translation is a pure function, unit-tested unprivileged.
- Unsupported pod features fail loudly per container, so a chart that needs them shows `CreateContainerConfigError` with a reason instead of misbehaving. Lifting each (Secrets and ConfigMaps as env and volumes, the service account token, `shareProcessNamespace`) is follow-up work, some of it core (resolving `valueFrom` belongs to the kubelet, not the executor).
