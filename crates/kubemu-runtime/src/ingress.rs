//! The built-in Ingress proxy (README §6, ADR 0022): one
//! listener per cluster serving HTTP and HTTPS on the same port (a first
//! byte of `0x16`, a TLS handshake record, means TLS). Every decision is
//! made in the core: the routing table and certificate choice in
//! `kubemu-ingress`, the table built by `kubemu_controllers::ingress`.
//! This module accepts connections, terminates TLS with the certificate
//! the table picks, and forwards HTTP/1.1 requests (and upgrades, such as
//! WebSockets) to a ready endpoint of the matched Service port, chosen
//! at random per request as the Service proxy does.
//!
//! Responses kubemu makes itself: 404 (no rule and no default backend),
//! 503 (no ready endpoint, an unsupported backend, or simulated pods),
//! 502 (the backend refused or failed), 504 (connect timeout). Every
//! routed response carries `X-Kubemu-Ingress: <namespace>/<name>` and,
//! for a Service backend, `X-Kubemu-Backend: <namespace>/<service>:<port>`.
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
use hyper::header::{self, HeaderName, HeaderValue};
use hyper::{Request, Response, StatusCode, Uri};
use hyper_util::rt::TokioIo;
use kubemu_controllers::ingress::IngressDataplane;
use kubemu_env::Env;
use kubemu_env_real::net::Dialer;
use kubemu_faults::{Fault, Faults};
use kubemu_ingress::{Backend, Certificate, Table, Target, normalize_host};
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
        for c in table.certificates.values() {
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

fn tag<B>(r: &mut Response<B>, b: &Backend) {
    let h = r.headers_mut();
    if let Ok(v) = HeaderValue::from_str(&b.ingress) {
        h.insert(HeaderName::from_static("x-kubemu-ingress"), v);
    }
    if let Some(v) = b.service().and_then(|s| HeaderValue::from_str(s).ok()) {
        h.insert(HeaderName::from_static("x-kubemu-backend"), v);
    }
}

fn text(code: StatusCode, b: Option<&Backend>, body: String) -> Response<Body> {
    let body = Full::new(Bytes::from(body))
        .map_err(|n: Infallible| match n {})
        .boxed();
    let mut r = Response::new(body);
    *r.status_mut() = code;
    r.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/plain; charset=utf-8"),
    );
    if let Some(b) = b {
        tag(&mut r, b);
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

async fn handle(
    req: Request<Incoming>,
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
    let backend = {
        let st = Arc::clone(&ctx.state.read().expect("ingress state poisoned"));
        st.table.route(&host, &path).cloned()
    };
    let Some(backend) = backend else {
        let msg = format!("kubemu ingress: no rule for host {host:?} and path {path:?}\n");
        return Ok(text(StatusCode::NOT_FOUND, None, msg));
    };
    match ctx.faults.on_ingress(&host) {
        Some(Fault::Refuse) => {
            let msg = format!(
                "kubemu ingress: backend of {} refused the connection (kubemu fault injected)\n",
                backend.ingress
            );
            return Ok(text(StatusCode::BAD_GATEWAY, Some(&backend), msg));
        }
        Some(Fault::Reset { .. }) => return Err(Reset),
        Some(Fault::Stall) => {
            tokio::time::sleep(STALL).await;
            return Err(Reset);
        }
        Some(Fault::Latency { delay }) => tokio::time::sleep(delay).await,
        _ => {}
    }
    let unavailable = |msg: String| Ok(text(StatusCode::SERVICE_UNAVAILABLE, Some(&backend), msg));
    let endpoints = match &backend.target {
        Target::Unavailable { reason } => {
            return unavailable(format!("kubemu ingress: {}: {reason}\n", backend.ingress));
        }
        Target::Service { endpoints, .. } => endpoints,
    };
    let Some(ep) = kubemu_net::proxy::pick(endpoints, ctx.env.rng.as_ref()) else {
        let svc = backend.service().unwrap_or("");
        return unavailable(format!("kubemu ingress: {svc} has no ready endpoints\n"));
    };
    let Some(dialer) = ctx.dialer.clone() else {
        let svc = backend.service().unwrap_or("");
        return unavailable(format!(
            "kubemu ingress: pods are simulated; would proxy to {svc} at {ep}\n"
        ));
    };
    Ok(match forward(dialer, req, ep, peer, tls).await {
        Ok(mut r) => {
            tag(&mut r, &backend);
            r
        }
        Err((code, msg)) => text(code, Some(&backend), msg),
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
