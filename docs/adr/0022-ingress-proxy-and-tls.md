# 0022: Ingress: routing in the core, a hyper and rustls shell on one host port per cluster

- Status: Accepted (signed off by the project owner, 2026-11-29); amends 0001's crate list
- Date: 2026-11-29

## Context

See PLAN.md §6 ("Ingress: built in (Pingora or hyper)"), §3.3 (the ingress proxy is a fault injection point) and §12.3 step 8. Every cluster gets a built-in Ingress controller that routes by host and path (`Exact`, `Prefix`, `ImplementationSpecific`), uses `spec.defaultBackend`, terminates TLS with certificates from Secrets, writes `status.loadBalancer`, listens on one host port per cluster (a `kubemu up` flag), and leaves Ingresses of other IngressClasses alone so ingress-nginx and the like run as normal workloads. The reference chart of step 10 serves its traffic through it.

ADR 0001 puts every decision in the core under DST: which Ingress rule and backend match a request, which certificate a TLS client gets, and the routing table built from Ingresses, IngressClasses, Services, EndpointSlices and Secrets. What is not decided:

- the HTTP and TLS stack of the shell (the README leaves Pingora or hyper open);
- where TLS is terminated and how certificates from Secrets reach it, including what a client gets for a name no Ingress covers;
- how HTTP and HTTPS share "one host port per cluster";
- what the proxy does under the default sim executor, where no backend runs;
- which crates hold the core and the shell.

Constraints: core crates stay runtime-free (`scripts/check-core-deps.sh`); real handles come from `kubemu-env-real` (clippy's determinism lints); the step 7 thread is adding hyper 1.13 and hyper-util 0.1.21 (already in `Cargo.lock` through axum) as shell dependencies, and `rustls` 0.23 with `ring` is already built for `ureq`.

## Options

**Proxy stack**

1. **hyper 1 (server and client connections) with hyper-util, TLS by `tokio-rustls` with rustls's `ring` provider.** All but `tokio-rustls` are already in the lock file; the same versions as the API server shell. kubemu owns the accept loop, so one listener can sniff the first byte for TLS, and proxying is a few hundred lines: read the request, ask the core for a route, open a connection to the backend, forward with `X-Forwarded-*` headers, pass `Upgrade` through.
2. **Pingora.** A full proxy framework with load balancing, retries and connection pools. It brings its own server runtime and lifecycle (daemonizing, graceful upgrade, its own thread pools), prefers BoringSSL or OpenSSL (its rustls support is newer and partial), adds a large dependency tree and a C toolchain for the default TLS backend, and expects its own routing hooks. Most of what it offers (configuration, health checks, balancing) would duplicate decisions ADR 0001 wants in the core.
3. **Raw TCP with a hand-written HTTP/1 parser.** No new dependencies, but HTTP framing (chunked bodies, keep-alive, pipelining, upgrades) is exactly what a library gets right and we would not.

**TLS termination and certificates**

1. **In the shell, per connection, with the certificate chosen by the core.** The core resolves, for each TLS entry of an owned Ingress, its hosts to a Secret (`kubernetes.io/tls` or any Secret with `tls.crt` and `tls.key`) in the Ingress's namespace and picks the certificate for an SNI name (exact host before a `*.` wildcard of one label; an entry without hosts is the default certificate). The shell parses the PEM into rustls `CertifiedKey`s, cached by Secret UID and resourceVersion, through a `ResolvesServerCert` that asks the core's table.
2. **Re-encrypting or passing TLS through to backends** (`ssl-passthrough`). Not what Ingress specifies; possible later as an annotation.
3. **A generated self-signed fallback certificate** (as ingress-nginx's "fake certificate") for names no Ingress covers. Needs `rcgen` and gives clients a certificate they will reject anyway; refusing the handshake says more.

**Ports**

1. **One TCP port, HTTP and HTTPS both**: a connection whose first byte is `0x16` (a TLS handshake record) is TLS, anything else plain HTTP. Matches "one host port per cluster" literally; `curl http://host:P` and `curl https://host:P` both work.
2. **Two flags, HTTP and HTTPS ports.** Familiar, but twice the ports for many clusters on one host, and tests must track two numbers per cluster.

## Decision

**Proxy option 1, TLS option 1, ports option 1.**

- **Crates.** `kubemu-ingress` becomes a core crate (added to `check-core-deps.sh`): the routing table (`Table::build` from Ingresses, IngressClasses, Services, EndpointSlices and Secrets), request matching (`Table::route(host, path)`), certificate choice (`Table::certificate(sni)`), and which Ingresses kubemu owns. `kubemu_controllers::ingress::IngressController` builds the table when one of those objects changed, hands it to an `IngressDataplane`, and writes Ingress `status.loadBalancer`. The shell is `kubemu_runtime::ingress` next to the Service proxy (`kubemu_runtime::network`); it runs under both executors.
- **Stack.** hyper 1 and hyper-util at the step 7 versions, `tokio-rustls` with rustls's `ring` provider (no aws-lc, no C toolchain), HTTP/1.1 only towards clients (ALPN `http/1.1`) and backends. `Upgrade` (WebSocket) requests are passed through.
- **Routing**, as the Ingress API says and ingress-nginx does where it is silent: rules of all owned Ingresses merge; exact hosts before wildcards, then rules without a host; within a host the longest matching path wins, `Exact` before `Prefix` at equal length; `Prefix` matches by `/`-separated elements, ignoring a trailing slash; `ImplementationSpecific` is `Prefix`. On conflicts the oldest Ingress (creation timestamp, then namespace/name) wins. No rule matches: the oldest owned Ingress's `spec.defaultBackend`, else 404. Backends are a Service port (number or name) resolved to the ready endpoints of its EndpointSlices, one picked at random per request, as the Service proxy does; the ingress goes to pods directly, not through the cluster IP, so it is a fault point of its own (§3.3). `resource` backends get 503.
- **Responses kubemu makes itself:** 404 (no route), 503 (no ready endpoint, or a `resource` backend), 502 (backend refused or reset), 504 (backend connect timeout). Each carries `X-Kubemu-Ingress: <namespace>/<ingress>` and `X-Kubemu-Backend: <service>:<port>` when a route matched, so tests can check routing without a backend.
- **Under the sim executor** routing runs unchanged, but nothing is dialled (simulated pod IPs have no interfaces): a matched route answers 503 with those headers and a body naming the pod endpoint it would have picked. The smoke test checks host, path, default-backend and TLS routing this way.
- **TLS.** No certificate for an SNI name (or no SNI and no default entry): the handshake fails with `unrecognized_name`. A Secret that is missing, of the wrong shape or with unparsable PEM is treated as absent and logged once per resourceVersion. Plain HTTP to a host that has TLS is served, not redirected (no `ssl-redirect`).
- **Host port.** `kubemu up --ingress-port PORT` binds `--host:PORT` (127.0.0.1 by default) for the cluster; `0` picks a free port, printed at startup; without the flag there is no ingress listener (and no status). Several clusters in one process will take a port each when multi-cluster `up` lands.
- **IngressClass.** Every cluster starts with IngressClass `kubemu` (`spec.controller: kubemu.dev/ingress`), marked default (`ingressclass.kubernetes.io/is-default-class: "true"`), and the API runs upstream's `DefaultIngressClass` admission, so charts that set no class are served, as on kind with ingress-nginx installed. kubemu owns an Ingress whose `spec.ingressClassName` (or the deprecated `kubernetes.io/ingress.class` annotation) names a class with its controller, or that names none while a kubemu class is the only default. To hand class-less Ingresses to ingress-nginx, users remove the annotation from `kubemu` (or delete it) and make theirs the default.
- **Status.** Owned Ingresses get `status.loadBalancer.ingress: [{ip: <host address>}]` (`127.0.0.1` when bound to `0.0.0.0`) while the listener is up; Ingresses kubemu stops owning get their status cleared only if kubemu wrote it.

## Consequences

- **Amends ADR 0001's crate list:** `kubemu-ingress` becomes a core crate (runtime-free, checked by `scripts/check-core-deps.sh`), and the ingress proxy moves to the shell crate `kubemu-runtime` (PLAN.md §2.3 listed `kubemu-ingress` as the controller and proxy together). Pingora is not used for now.

- One new dependency (`tokio-rustls`); the HTTP stack is shared with the API server shell, and no C toolchain is needed.
- Routing, defaulting of classes, certificate choice and status run under DST with invariants on the table (every route's backends are ready endpoints of the named Service, no route for an Ingress kubemu does not own, the oldest Ingress wins each host/path).
- The shell is thin but owns HTTP framing and TLS handshakes, which DST does not cover; privileged CI checks them against real pods (by host, by path, with TLS).
- Not now: HTTP/2 to clients, ssl-redirect, TLS passthrough, ingress-nginx annotations (rewrites, auth, rate limits), Gateway API (PLAN.md §2.2 "later"), fault injection hooks (the injection point exists).
- Alternatives stay open: if Pingora's rustls support matures and we need its pooling, the shell can be swapped behind the same `IngressDataplane` without touching the core.
