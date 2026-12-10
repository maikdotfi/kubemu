//! The built-in Ingress proxy (PLAN.md §6, ADR 0022): one
//! listener per cluster serving HTTP and HTTPS on the same port (a first
//! byte of `0x16`, a TLS handshake record, means TLS). Every decision is
//! made in the core: the routing table and certificate choice in
//! `kubemu-ingress`, the table built by `kubemu_controllers::ingress`.
//! This module accepts connections, terminates TLS with the certificate
//! the table picks, and forwards HTTP/1.1 requests (and upgrades, such as
//! WebSockets) to a ready endpoint of the matched Service port, chosen
//! at random per request as the Service proxy does.
//!
//! Gateway API HTTPRoutes (ADR 0040) are served on the same port, routed
//! by the same table. Their filters are applied here as the core computes
//! them: `RequestHeaderModifier` and `URLRewrite` on the forwarded request
//! (the original host stays in `X-Forwarded-Host`), `ResponseHeaderModifier`
//! on every response to the rule, kubemu's own included, and
//! `RequestRedirect` answered by kubemu.
//!
//! Responses kubemu makes itself: 404 (no rule and no default backend, or
//! a Gateway listener serves the host but none of its routes matches),
//! 500 (an HTTPRoute rule's picked backend reference does not resolve, or
//! it has none), 503 (no ready endpoint, an unsupported backend, or
//! simulated pods), 502 (the backend refused or failed), 504 (connect
//! timeout). Every routed response carries `X-Kubemu-Ingress:
//! <namespace>/<name>`, or for an HTTPRoute `X-Kubemu-Gateway:
//! <namespace>/<gateway>/<listener>` and `X-Kubemu-Route:
//! <namespace>/<httproute>/<rule index>`, and, for a Service backend,
//! `X-Kubemu-Backend: <namespace>/<service>:<port>`.
//!
//! Faults (ADR 0034) are decided per request by host, once it matched a
//! route: `refuse` answers 502, `connection-reset` closes the client's
//! connection without a response, `latency` forwards late, `stall` never
//! answers (the connection closes after ten minutes).
//!
//! Backends are dialled from the cluster's network namespace (ADR 0032).
//! Under the sim executor (no dialer) routing is unchanged, but pods
//! have no interfaces: a matched route answers 503 naming the endpoint it
//! would have used, so tests can still check routing.

use std::collections::{BTreeMap, BTreeSet};
use std::convert::Infallible;
use std::net::{SocketAddr, SocketAddrV4};
use std::sync::{Arc, RwLock};
use std::time::Duration;

use http_body_util::combinators::BoxBody;
use http_body_util::{BodyExt, Full};
use hyper::body::{Bytes, Incoming};
use hyper::header::{self, HeaderMap, HeaderName, HeaderValue};
use hyper::{Request, Response, StatusCode, Uri};
use hyper_util::rt::TokioIo;
use kubemu_controllers::ingress::IngressDataplane;
use kubemu_env::Env;
use kubemu_env_real::net::Dialer;
use kubemu_faults::{Fault, Faults};
use kubemu_ingress::gateway::{self, Filter, HeaderFilter};
use kubemu_ingress::{Backend, Certificate, Route, Table, Target, normalize_host};
use rustls::server::{ClientHello, ResolvesServerCert};
use rustls::sign::CertifiedKey;
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::runtime::Handle;

type Body = BoxBody<Bytes, hyper::Error>;

const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);

#[derive(Debug, Default)]
struct State {
    table: Table,
    /// Parsed certificates by [`Certificate::version`].
    keys: BTreeMap<String, Arc<CertifiedKey>>,
}

type Shared = Arc<RwLock<Arc<State>>>;

/// The [`IngressDataplane`] of `kubemu up --ingress-port`.
#[derive(Debug)]
pub struct IngressProxy {
    state: Shared,
    /// Warnings already logged, so each is logged once while it lasts.
    warned: BTreeSet<String>,
    /// Secret versions whose PEM did not parse (logged once).
    bad: BTreeSet<String>,
    /// The listener's task, stopped when the cluster goes (ADR 0033).
    accept: tokio::task::AbortHandle,
}

impl Drop for IngressProxy {
    fn drop(&mut self) {
        self.accept.abort();
    }
}

impl IngressDataplane for IngressProxy {
    fn apply(&mut self, table: &Table) {
        let now: BTreeSet<String> = table.warnings.iter().cloned().collect();
        for w in now.difference(&self.warned) {
            eprintln!("kubemu: ingress: {w}");
        }
        self.warned = now;
        let old = Arc::clone(&self.state.read().expect("ingress state poisoned"));
        let mut keys = BTreeMap::new();
        let gateway = table.gateway.certificates.values();
        for c in table.certificates.values().chain(gateway) {
            if keys.contains_key(&c.version) || self.bad.contains(&c.version) {
                continue;
            }
            let key = match old.keys.get(&c.version) {
                Some(k) => Arc::clone(k),
                None => match certified_key(c) {
                    Ok(k) => Arc::new(k),
                    Err(e) => {
                        eprintln!("kubemu: ingress: TLS secret {}: {e}", c.secret);
                        self.bad.insert(c.version.clone());
                        continue;
                    }
                },
            };
            keys.insert(c.version.clone(), key);
        }
        *self.state.write().expect("ingress state poisoned") = Arc::new(State {
            table: table.clone(),
            keys,
        });
    }
}

fn certified_key(c: &Certificate) -> Result<CertifiedKey, String> {
    use rustls_pki_types::pem::PemObject;
    use rustls_pki_types::{CertificateDer, PrivateKeyDer};
    let certs: Vec<CertificateDer<'static>> = CertificateDer::pem_slice_iter(&c.cert_pem)
        .collect::<Result<_, _>>()
        .map_err(|e| format!("tls.crt: {e}"))?;
    if certs.is_empty() {
        return Err("tls.crt holds no certificate".into());
    }
    let key = PrivateKeyDer::from_pem_slice(&c.key_pem).map_err(|e| format!("tls.key: {e}"))?;
    let signer = rustls::crypto::ring::sign::any_supported_type(&key)
        .map_err(|e| format!("tls.key: {e}"))?;
    Ok(CertifiedKey::new(certs, signer))
}

/// Asks the table which certificate a client hello gets; none fails the
/// handshake.
#[derive(Debug)]
struct Resolver(Shared);

impl ResolvesServerCert for Resolver {
    fn resolve(&self, hello: ClientHello<'_>) -> Option<Arc<CertifiedKey>> {
        let st: Arc<State> = Arc::clone(&*self.0.read().ok()?);
        let sni = hello.server_name().map(normalize_host);
        let c = st.table.certificate(sni.as_deref())?;
        st.keys.get(&c.version).cloned()
    }
}

#[derive(Clone, Debug)]
struct Ctx {
    state: Shared,
    env: Env,
    dialer: Option<Arc<dyn Dialer>>,
    faults: Faults,
}

/// How long a stalled request is held before its connection closes.
const STALL: Duration = Duration::from_secs(600);

/// Serves the ingress on `listener` from `rt`, connecting to backends
/// through `dialer`. `None` under the sim executor: routes are matched but
/// nothing is connected to. `faults` are the cluster's (ADR 0034).
pub fn start(
    env: Env,
    listener: kubemu_env_real::net::Listener,
    dialer: Option<Arc<dyn Dialer>>,
    faults: Faults,
    rt: &Handle,
) -> Result<IngressProxy, String> {
    let _g = rt.enter();
    let sock = tokio::net::TcpListener::from_std(listener.into_std())
        .map_err(|e| format!("ingress listener: {e}"))?;
    let state: Shared = Arc::default();
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let mut cfg = rustls::ServerConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .map_err(|e| format!("ingress TLS: {e}"))?
        .with_no_client_auth()
        .with_cert_resolver(Arc::new(Resolver(Arc::clone(&state))));
    cfg.alpn_protocols = vec![b"http/1.1".to_vec()];
    let tls = tokio_rustls::TlsAcceptor::from(Arc::new(cfg));
    let ctx = Ctx {
        state: Arc::clone(&state),
        env,
        dialer,
        faults,
    };
    let accept = rt.spawn(accept(sock, tls, ctx)).abort_handle();
    Ok(IngressProxy {
        state,
        warned: BTreeSet::new(),
        bad: BTreeSet::new(),
        accept,
    })
}

async fn accept(sock: tokio::net::TcpListener, tls: tokio_rustls::TlsAcceptor, ctx: Ctx) {
    loop {
        let Ok((stream, peer)) = sock.accept().await else {
            tokio::time::sleep(Duration::from_millis(100)).await;
            continue;
        };
        let (tls, ctx) = (tls.clone(), ctx.clone());
        tokio::spawn(async move {
            let mut first = [0u8; 1];
            let is_tls = matches!(stream.peek(&mut first).await, Ok(1)) && first[0] == 0x16;
            if is_tls {
                if let Ok(s) = tls.accept(stream).await {
                    serve_conn(s, peer, true, ctx).await;
                }
            } else {
                serve_conn(stream, peer, false, ctx).await;
            }
        });
    }
}

async fn serve_conn<I>(io: I, peer: SocketAddr, tls: bool, ctx: Ctx)
where
    I: AsyncRead + AsyncWrite + Unpin + Send + 'static,
{
    let svc = hyper::service::service_fn(move |req| handle(req, peer, tls, ctx.clone()));
    let _ = hyper::server::conn::http1::Builder::new()
        .serve_connection(TokioIo::new(io), svc)
        .with_upgrades()
        .await;
}

/// What a request matched: kubemu's headers on every response to it
/// (`X-Kubemu-Ingress`, or `X-Kubemu-Gateway` and `X-Kubemu-Route`, and
/// `X-Kubemu-Backend`) and the rule's `ResponseHeaderModifier`s.
#[derive(Debug, Default)]
struct Tags {
    headers: Vec<(&'static str, String)>,
    response: Vec<HeaderFilter>,
}

impl Tags {
    fn ingress(b: &Backend) -> Tags {
        let mut t = Tags::default();
        t.headers.push(("x-kubemu-ingress", b.ingress.clone()));
        t.backend(b.service());
        t
    }

    fn gateway(rule: &gateway::Rule) -> Tags {
        let mut t = Tags::default();
        t.headers.push(("x-kubemu-gateway", rule.listener.clone()));
        t.headers.push(("x-kubemu-route", rule.route.clone()));
        for f in &rule.filters {
            if let Filter::ResponseHeaders(h) = f {
                t.response.push(h.clone());
            }
        }
        t
    }

    fn backend(&mut self, service: Option<&str>) {
        if let Some(s) = service {
            self.headers.push(("x-kubemu-backend", s.to_owned()));
        }
    }

    fn apply<B>(&self, r: &mut Response<B>) {
        let h = r.headers_mut();
        for (n, v) in &self.headers {
            if let Ok(v) = HeaderValue::from_str(v) {
                h.insert(HeaderName::from_static(n), v);
            }
        }
        for f in &self.response {
            modify(h, f);
        }
    }
}

/// Applies an `HTTPHeaderFilter`: `set` replaces, `add` appends, `remove`
/// drops. Names and values that are not valid HTTP are skipped (the CRD's
/// validation rejects them).
fn modify(h: &mut HeaderMap, f: &HeaderFilter) {
    let pair = |n: &str, v: &str| {
        Some((
            HeaderName::from_bytes(n.as_bytes()).ok()?,
            HeaderValue::from_str(v).ok()?,
        ))
    };
    for (n, v) in f.set.iter().filter_map(|(n, v)| pair(n, v)) {
        h.insert(n, v);
    }
    for (n, v) in f.add.iter().filter_map(|(n, v)| pair(n, v)) {
        h.append(n, v);
    }
    for n in &f.remove {
        h.remove(n.as_str());
    }
}

fn text(code: StatusCode, tags: Option<&Tags>, body: String) -> Response<Body> {
    let body = Full::new(Bytes::from(body))
        .map_err(|n: Infallible| match n {})
        .boxed();
    let mut r = Response::new(body);
    *r.status_mut() = code;
    r.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/plain; charset=utf-8"),
    );
    if let Some(t) = tags {
        t.apply(&mut r);
    }
    r
}

/// An injected `connection-reset`: hyper closes the connection without
/// answering.
#[derive(Debug)]
struct Reset;

impl std::fmt::Display for Reset {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("kubemu fault: connection-reset")
    }
}

impl std::error::Error for Reset {}

/// A request's route, owned so the table can change meanwhile.
enum Hit {
    Ingress(Backend),
    Gateway(gateway::Rule),
}

async fn handle(
    mut req: Request<Incoming>,
    peer: SocketAddr,
    tls: bool,
    ctx: Ctx,
) -> Result<Response<Body>, Reset> {
    let host = req
        .headers()
        .get(header::HOST)
        .and_then(|h| h.to_str().ok())
        .or_else(|| req.uri().host())
        .map(normalize_host)
        .unwrap_or_default();
    let path = req.uri().path().to_owned();
    let query = req.uri().query().unwrap_or("").to_owned();
    let hit = {
        let st = Arc::clone(&ctx.state.read().expect("ingress state poisoned"));
        let headers: Vec<(&str, &str)> = req
            .headers()
            .iter()
            .filter_map(|(n, v)| Some((n.as_str(), v.to_str().ok()?)))
            .collect();
        let r = gateway::Request {
            method: req.method().as_str(),
            path: &path,
            query: &query,
            headers: &headers,
        };
        match st.table.resolve(tls, &host, &r) {
            Some(Route::Ingress(b)) => Hit::Ingress(b.clone()),
            Some(Route::Gateway(rule)) => Hit::Gateway(rule.clone()),
            Some(Route::GatewayNotFound { listener }) => {
                let msg = format!(
                    "kubemu gateway: no HTTPRoute on {listener} matches host {host:?} and path {path:?}\n"
                );
                let tags = Tags {
                    headers: vec![("x-kubemu-gateway", listener.to_owned())],
                    ..Tags::default()
                };
                return Ok(text(StatusCode::NOT_FOUND, Some(&tags), msg));
            }
            None => {
                let msg = format!("kubemu ingress: no rule for host {host:?} and path {path:?}\n");
                return Ok(text(StatusCode::NOT_FOUND, None, msg));
            }
        }
    };
    let (mut tags, name) = match &hit {
        Hit::Ingress(b) => (Tags::ingress(b), b.ingress.clone()),
        Hit::Gateway(rule) => (Tags::gateway(rule), rule.route.clone()),
    };
    match ctx.faults.on_ingress(&host) {
        Some(Fault::Refuse) => {
            let msg = format!(
                "kubemu ingress: backend of {name} refused the connection (kubemu fault injected)\n"
            );
            return Ok(text(StatusCode::BAD_GATEWAY, Some(&tags), msg));
        }
        Some(Fault::Reset { .. }) => return Err(Reset),
        Some(Fault::Stall) => {
            tokio::time::sleep(STALL).await;
            return Err(Reset);
        }
        Some(Fault::Latency { delay }) => tokio::time::sleep(delay).await,
        _ => {}
    }
    let (target, rule) = match hit {
        Hit::Ingress(b) => (b.target, None),
        Hit::Gateway(rule) => {
            if let Some((code, location)) = rule.redirect(tls, &host, &path, &query) {
                let code = StatusCode::from_u16(code).unwrap_or(StatusCode::FOUND);
                let mut r = text(code, Some(&tags), String::new());
                if let Ok(v) = HeaderValue::from_str(&location) {
                    r.headers_mut().insert(header::LOCATION, v);
                }
                return Ok(r);
            }
            // Upstream: requests for a reference that does not resolve,
            // or a rule without backends, get 500.
            let target = match rule.pick(ctx.env.rng.as_ref()).map(|b| &b.target) {
                Some(Ok(t)) => t.clone(),
                Some(Err(reason)) => {
                    let msg = format!("kubemu gateway: {name}: {reason}\n");
                    return Ok(text(StatusCode::INTERNAL_SERVER_ERROR, Some(&tags), msg));
                }
                None => {
                    let msg = format!("kubemu gateway: {name}: no backend\n");
                    return Ok(text(StatusCode::INTERNAL_SERVER_ERROR, Some(&tags), msg));
                }
            };
            if let Target::Service { service, .. } = &target {
                tags.backend(Some(service));
            }
            (target, Some(rule))
        }
    };
    let unavailable =
        |tags: &Tags, msg: String| Ok(text(StatusCode::SERVICE_UNAVAILABLE, Some(tags), msg));
    let (service, endpoints) = match &target {
        Target::Unavailable { reason } => {
            return unavailable(&tags, format!("kubemu ingress: {name}: {reason}\n"));
        }
        Target::Service { service, endpoints } => (service, endpoints),
    };
    let Some(ep) = kubemu_net::proxy::pick(endpoints, ctx.env.rng.as_ref()) else {
        return unavailable(
            &tags,
            format!("kubemu ingress: {service} has no ready endpoints\n"),
        );
    };
    let Some(dialer) = ctx.dialer.clone() else {
        return unavailable(
            &tags,
            format!("kubemu ingress: pods are simulated; would proxy to {service} at {ep}\n"),
        );
    };
    let mut new_host = None;
    if let Some(rule) = &rule {
        for f in &rule.filters {
            if let Filter::RequestHeaders(h) = f {
                modify(req.headers_mut(), h);
            }
        }
        let (h, p) = rule.rewrite(&path);
        new_host = h.and_then(|h| HeaderValue::from_str(h).ok());
        if let Some(p) = p {
            let pq = if query.is_empty() {
                p
            } else {
                format!("{p}?{query}")
            };
            if let Ok(u) = pq.parse::<Uri>() {
                *req.uri_mut() = u;
            }
        }
    }
    Ok(match forward(dialer, req, ep, peer, tls, new_host).await {
        Ok(mut r) => {
            tags.apply(&mut r);
            r
        }
        Err((code, msg)) => text(code, Some(&tags), msg),
    })
}

type Failure = (StatusCode, String);

/// Sends `req` to `ep` and returns its response; a 101 joins the two
/// upgraded connections.
async fn forward(
    dialer: Arc<dyn Dialer>,
    mut req: Request<Incoming>,
    ep: SocketAddrV4,
    peer: SocketAddr,
    tls: bool,
    host: Option<HeaderValue>,
) -> Result<Response<Body>, Failure> {
    let bad = |e: &dyn std::fmt::Display| {
        (
            StatusCode::BAD_GATEWAY,
            format!("kubemu ingress: backend {ep}: {e}\n"),
        )
    };
    let up =
        tokio::task::spawn_blocking(move || dialer.connect_tcp_timeout(ep.into(), CONNECT_TIMEOUT))
            .await
            .map_err(|e| bad(&e))?;
    let stream = match up {
        Ok(s) => tokio::net::TcpStream::from_std(s).map_err(|e| bad(&e))?,
        Err(e) if e.kind() == std::io::ErrorKind::TimedOut => {
            return Err((
                StatusCode::GATEWAY_TIMEOUT,
                format!("kubemu ingress: backend {ep}: {e}\n"),
            ));
        }
        Err(e) => return Err(bad(&e)),
    };
    let (mut sender, conn) = hyper::client::conn::http1::handshake(TokioIo::new(stream))
        .await
        .map_err(|e| bad(&e))?;
    tokio::spawn(async move {
        let _ = conn.with_upgrades().await;
    });

    let upgrade = req.headers().contains_key(header::UPGRADE);
    let client_upgrade = upgrade.then(|| hyper::upgrade::on(&mut req));
    if let Some(pq) = req.uri().path_and_query()
        && let Ok(u) = pq.as_str().parse::<Uri>()
    {
        *req.uri_mut() = u;
    }
    let h = req.headers_mut();
    if !upgrade {
        h.remove(header::CONNECTION);
    }
    for n in ["keep-alive", "proxy-connection"] {
        h.remove(n);
    }
    h.remove(header::TE);
    h.remove(header::TRAILER);
    let fwd_host = h.get(header::HOST).cloned();
    if let Ok(ip) = HeaderValue::from_str(&peer.ip().to_string()) {
        h.append(HeaderName::from_static("x-forwarded-for"), ip.clone());
        h.insert(HeaderName::from_static("x-real-ip"), ip);
    }
    h.insert(
        HeaderName::from_static("x-forwarded-proto"),
        HeaderValue::from_static(if tls { "https" } else { "http" }),
    );
    if let Some(v) = fwd_host {
        h.insert(HeaderName::from_static("x-forwarded-host"), v);
    }
    // A URLRewrite hostname.
    if let Some(v) = host {
        h.insert(header::HOST, v);
    }

    let mut resp = sender.send_request(req).await.map_err(|e| bad(&e))?;
    if resp.status() == StatusCode::SWITCHING_PROTOCOLS
        && let Some(client_upgrade) = client_upgrade
    {
        let server_upgrade = hyper::upgrade::on(&mut resp);
        tokio::spawn(async move {
            if let (Ok(c), Ok(s)) = (client_upgrade.await, server_upgrade.await) {
                let (mut c, mut s) = (TokioIo::new(c), TokioIo::new(s));
                let _ = tokio::io::copy_bidirectional(&mut c, &mut s).await;
            }
        });
    }
    Ok(resp.map(BodyExt::boxed))
}

#[cfg(test)]
mod tests;
