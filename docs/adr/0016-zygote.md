# 0016: The zygote: a single-threaded fork server and its protocol

- Status: Accepted (signed off by the project owner, 2026-11-29)
- Date: 2026-11-29

## Context

See PLAN.md §2.1 and §12.3 step 5. PLAN.md §2.1 says the binary forks a single-threaded zygote before any async runtime or thread exists, and that every later fork comes from it. It doesn't say when the zygote starts, what it may do, or how the main process talks to it.

Forces:
- `fork` in a multi-threaded process copies only the calling thread. Locks held by other threads (the allocator's, tokio's, the API mutex) stay locked in the child, so anything but `exec` right after the fork can deadlock. youki's `libcontainer` (ADR 0017) does real work between `clone` and `exec`: mounts, `pivot_root`, capabilities, waiting on sync pipes. It must run in a single-threaded process.
- The executor commands of ADR 0015 return at once and run inside a controller round, under the API lock. Container starts, image pulls and probes take milliseconds to seconds, so they run on tokio tasks in the main process and only the forking part goes to the zygote.
- Containers outlive the fork that made them. Someone has to reap them and report exit codes, and kill them if kubemu dies.
- ADR 0001: creating real-world handles goes through `kubemu-env-real`. ADR 0004: root is needed only for real pods; the simulated executor stays unprivileged and is the default.
- PLAN.md §4.4: idle RSS budget. A zygote that the simulated default doesn't need shouldn't exist.

## Options

1. **Zygote forked in `main()` only when the real executor is selected, talking over a `SOCK_SEQPACKET` socketpair with JSON messages and `SCM_RIGHTS` fds; it forks one short-lived worker per request.** Below.
2. **The zygote handles requests itself, in one loop.** Simpler, but a slow request (an overlay mount with many layers, a libcontainer start waiting on its init) blocks every other start, and a panic or leak in libcontainer kills or bloats the one process every pod depends on.
3. **Re-exec instead of a zygote** (`/proc/self/exe` with an argument, as runc's `nsexec` and Docker's re-exec do): no fork-safety question, but every container start pays an `execve` and the binary's startup, and the "zygote first" design of §2.1 is dropped.
4. **`posix_spawn`/`vfork`+`exec` from the main process for everything.** Safe in a threaded process, but libcontainer can't work that way; we'd need our own runtime (ADR 0017, option 2) written to exec immediately into a helper.

## Decision

**Option 1.**

- **When.** `kubemu up --executor real` checks for root (ADR 0004: a clear error at startup, not per pod), then forks the zygote as the very first thing `main()` does after parsing arguments, before the tokio runtime is built. `--executor sim` (the default) forks nothing.
- **Where the code lives.** The mechanism (fork, socketpair, `SCM_RIGHTS`, subreaper, `waitpid`, signals) is in `kubemu-env-real` (module `zygote`, behind a `zygote` feature like `http`). It takes the request handler as a plain `fn`, so `kubemu-runtime` owns the protocol and what each request does, and never calls `fork` itself.
- **The zygote** is single-threaded and stays so: it never builds a runtime or spawns a thread. It sets `PR_SET_CHILD_SUBREAPER`, so container processes whose creators exit are reparented to it. It notices the main process going away by end-of-file on the socket, which also happens when the main process is killed. Its loop `poll`s the socket and a `SIGCHLD` signalfd.
- **Per request, one worker.** The zygote forks a worker per request, passing it the request and its fds; the worker does the work (mount, libcontainer, `setns`), sends its reply to the zygote on a socketpair of its own and exits. The zygote forwards the reply. A request in flight never blocks others; a crash in a worker fails one request (the zygote replies with an error when a worker exits without replying).
- **Protocol.** One `socketpair(AF_UNIX, SOCK_SEQPACKET)`. Each packet is one JSON message (serde, already a dependency) of at most 64 KiB, with up to 8 fds attached. Main → zygote: `{id, request}`. Zygote → main: `{id, reply}` (with fds such as a pidfd, log pipes or a socket created in a pod's netns), and unsolicited `{exited: pid, status}` for every container process the zygote reaps. Only the zygote writes to the main socket and it sends an exit as soon as it reaps, so an exit for a pid always arrives before any reply naming a process that reuses that pid.
- **Signals and timeouts** don't go through the zygote: the reply to a container start carries a pidfd, and the main process sends SIGTERM and SIGKILL with `pidfd_send_signal`, free of pid reuse.
- **Shutdown.** When the main process exits, the socket closes; the zygote kills every container process it has seen, unmounts and removes what the executor registered as cleanup, and exits. When the zygote dies, the main process logs it and every real pod's containers are reported exited (`Error`, code 255).

## Consequences

- Every fork after startup happens in a process with one thread, as PLAN.md §2.1 requires; libcontainer runs where it is safe.
- One extra process (a few MB of RSS, shared pages with the parent) only when real pods are enabled; the simulated default and the RSS budget are unchanged.
- Two hops per container start (main → zygote → worker), each a `fork` of a small process; noise next to an overlay mount and libcontainer's own two clones.
- The zygote's copy of the parent's memory is whatever `main()` allocated before the fork: argument parsing only, so it stays small.
- The protocol is internal (one binary, both ends built together), so it has no versioning.
- Tests of the protocol run unprivileged (fork and socketpair need no root); requests that mount or create namespaces run in the privileged CI job.
