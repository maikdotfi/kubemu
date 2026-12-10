# 0021: Streaming: requests resolved in the core, protocols in the shell, a shell-side `PodStreams` trait

- Status: Accepted (signed off by the project owner, 2026-11-29)
- Date: 2026-11-29

## Context

See PLAN.md §12.3 step 7 and step 10's exit criteria (`kubectl logs|exec|port-forward` in the smoke test). ADR 0011 already says streams live in the shell and every decision worth testing (routing, option parsing, which container and which log, error Statuses) lives in `kubemu-api`. ADR 0015 says log and exec streams are executor features outside the lifecycle commands, without saying how the shell reaches them. Open questions:

1. **How the shell reaches a pod's streams.** The `WorkloadExecutor` (ADR 0015) is synchronous, lives in the core and is owned by the controller `Manager` behind the API lock. Streams are long-lived, bidirectional byte pipes that must never hold that lock.
2. **Which wire protocols.** kubectl 1.37 (client-go v0.37.3, read in `tools/remotecommand` and `tools/portforward`):
   - `exec` and `attach`: a WebSocket `GET` offering `v5.channel.k8s.io`. Each binary message is a channel byte (0 stdin, 1 stdout, 2 stderr, 3 error `Status`, 4 resize, 255 close in v5) and data. The client falls back to SPDY (`POST`, `Upgrade: SPDY/3.1`, `X-Stream-Protocol-Version` offering `v5.channel.k8s.io` down to `channel.k8s.io`, one SPDY stream per channel) only when the WebSocket upgrade itself fails.
   - `port-forward`: a WebSocket offering `SPDY/3.1+portforward.k8s.io`, whose binary messages **tunnel a SPDY/3.1 connection**; the client opens an `error` and a `data` SPDY stream per connection, with `port` and `requestID` headers. The fallback is plain SPDY over an HTTP upgrade. So port-forward needs SPDY/3.1 framing (with zlib header compression using SPDY's dictionary) whatever kubemu does.
   - `logs`: a plain chunked `GET`.
3. **What streaming does under `SimExecutor`**, which runs no processes. `kubemu up` defaults to sim, and the smoke test runs it.

## Options

Shell access to streams:
- a. **A shell-side async trait, `kubemu_apiserver::PodStreams`**, injected into the listener like the core: open a container log (CRI bytes), start an exec, attach, dial a pod port. `kubemu-runtime` implements it over the same state as `RealExecutor`; the apiserver ships a `SimStreams`. Recommended.
- b. **Extend `WorkloadExecutor`** with stream commands. The trait is synchronous and called under the API lock, so streams would come back as raw fds or channels polled through the core; sim has no fds, and every stream byte would cross the core's lock or the trait would grow an async half anyway.
- c. **The shell reads `RealExecutor`'s files and talks to the zygote directly**, no trait. Works for real pods only, and puts executor knowledge (log paths, container IDs, namespaces) in the apiserver.

Protocols:
- i. **WebSocket (channel protocols v5 down to v1 for exec/attach, the SPDY tunnel for port-forward) plus plain SPDY/3.1 for all three.** One SPDY implementation serves both port-forward paths and the exec/attach fallback. Recommended.
- ii. WebSocket only, port-forward through the SPDY tunnel. Exec and attach then fail for clients with `KUBECTL_REMOTE_COMMAND_WEBSOCKETS=false` and for older client-go libraries (operators, test frameworks) that only speak SPDY. Saves little, since the SPDY framer exists anyway.
- iii. Also the WebSocket `portforward.k8s.io`/`v4.channel.k8s.io` port-forward protocol (channel pairs per `ports` query entry). kubectl does not use it; deferred.

Under sim:
- x. **A clear error `Status`** for every stream. The smoke test could only check the errors, and tests written against sim clusters could not use `kubectl logs` at all.
- y. **Synthetic, deterministic streams, said loudly** (recommended): logs are lifecycle lines built from the container's status (`kubemu sim: container started`, `... exited with code N`), with their real timestamps; exec runs a few builtins (`echo`, `cat`, `true`, `false`, `sh -c 'exit N'`) and answers anything else with exit code 127 and `kubemu sim: <cmd>: the sim executor runs no processes (use --executor real)` on stderr; attach echoes stdin; port-forward connects every port to an echo server. The full protocol stack (WebSocket, SPDY, channels, exit-code Statuses) is then exercised by the smoke test without root.

## Decision

**Options a, i and y.**

- **Core (`kubemu-api`).** Pods gain the `log`, `exec`, `attach` and `portforward` subresources from the vendored spec (connect actions map to `get`/`create` by method, as upstream's discovery shows them). A request for one returns `Reply::Stream(StreamRequest)`, or a `Status` error, never bytes. The core does as upstream (`pkg/registry/core/pod`, the kubelet's log and exec checks at v1.37.3):
  - parses and validates `PodLogOptions` (`container`, `follow`, `previous`, `sinceSeconds`/`sinceTime`, `timestamps`, `tailLines`, `limitBytes`) and `PodExecOptions`/`PodAttachOptions` (`command`, `container`, `stdin`, `stdout`, `stderr`, `tty`) and `PodPortForwardOptions` (`ports`);
  - requires the upgrade for exec/attach/port-forward (`Upgrade request required`), a scheduled pod, picks the container (the only one, or upstream's error listing the choices; kubectl applies the `kubectl.kubernetes.io/default-container` annotation itself) and the container instance by its status (current, or `lastState` when waiting or `previous`; `previous terminated container ... not found`, `... is waiting to start`, `cannot exec into a container in a completed pod`), and hands the shell its container ID;
  - turns `sinceSeconds` into an absolute wall time from `Env`;
  - provides the CRI log filter as a pure function (parse `<time> <stream> <P|F> <line>`, join partial lines, `since`, `tailLines`, `timestamps` as RFC 3339 nano, `limitBytes`), and answers, for `follow`, whether the container instance is still running.
- **Shell (`kubemu-apiserver`).** Handles the HTTP upgrades itself (hyper's `OnUpgrade`), WebSocket through `tokio-tungstenite`, and a SPDY/3.1 server framer of its own (data and control frames, `SYN_REPLY`, `RST_STREAM`, `PING`, `GOAWAY`, zlib header blocks with SPDY's dictionary through `flate2`'s `zlib-rs` backend). Subprotocols: the highest version the client offers. Exec exit codes are reported as upstream does, a `Status` on the error channel (`NonZeroExitCode` with an `ExitCode` cause). Follow polls the file after EOF and asks the core whether the instance still runs, so a container's exit ends `kubectl logs -f`.
- **`PodStreams`** (`kubemu-apiserver`, async, object-safe), given the pod UID, container name and container ID from the core:
  - `log(id) -> AsyncRead` of the instance's CRI log;
  - `exec(id, command, stdin, tty) -> Process` (optional stdin writer, stdout and stderr readers, exit code future);
  - `attach(id) -> Process` on the container's own stdio;
  - `port_forward(pod, port) -> AsyncRead + AsyncWrite`, connected to `localhost:<port>` **inside the pod's network namespace**, as the kubelet does (so servers bound to 127.0.0.1 work).
- **Real (`kubemu_runtime::RealStreams`, sharing `RealExecutor`'s state).** Logs: the file the executor wrote for that instance. Exec: libcontainer's tenant in a zygote worker, as for probes, but with pipes handed back over the socket and the exit reported through the zygote's reaping. Attach: containers keep a stdin pipe when `stdin: true` (closed after the first attach detaches if `stdinOnce`), and the log copier also fans raw output chunks out to attached clients. Port-forward: a zygote worker enters the pod netns, connects, and passes the socket back.
- **Sim (`kubemu_apiserver::SimStreams`)**: option y. Every synthetic line or message names the sim, so nothing is mistaken for a real workload (principle 1.6).
- **Not now:** TTYs (`tty=true` is refused with a clear `Status`; `kubectl exec -it` from a terminal therefore fails, `kubectl exec -i` works), the WebSocket v4 port-forward protocol (option iii), `pods/proxy`, ephemeral containers, `stream=Stdout|Stderr` log splitting (alpha upstream).

## Consequences

- `kubectl logs|exec|attach|port-forward` work against both executors with the protocols kubectl 1.37 picks by default, and older SPDY-only clients still work. All request validation, container choice and log filtering run in the core and its unit tests; the protocols get shell tests over real sockets, and the smoke test drives them with kubectl under sim, the privileged real-pod check under `--executor real`.
- New dependencies, shell only: `hyper` and `hyper-util` (direct, for upgrades; already transitive through axum), `tokio-tungstenite`, and `flate2`'s `zlib-rs` feature (pure Rust; it also becomes `kubemu-image`'s gzip backend through feature unification).
- `kubemu-runtime` depends on `kubemu-apiserver` for the trait (shell on shell). `kubemu up` builds the listener with the streams of the executor it picked.
- The served OpenAPI gains the four subresource paths, so `openapi-v2.pb` is regenerated (ADR 0014) and discovery lists them.
- Sim streams are synthetic: a test that passes under sim proves the plumbing, not the workload. The sim's exec builtins are deliberately few; adding more is cheap, but they must stay deterministic.
- Follow-ups: TTYs (a pty from the zygote and libcontainer's console socket, resize on channel 4), the WebSocket v4 port-forward protocol if a client needs it, `pods/proxy` and Service proxy (M3 with the ingress).
