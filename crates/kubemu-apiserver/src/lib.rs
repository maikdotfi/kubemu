//! The thin tokio HTTP shell over `kubemu-api` (ADR 0011).
//!
//! It parses nothing it can leave to the frontend: method, path, query,
//! two headers and the body go in, the frontend's reply comes out. The
//! core sits behind a [`Mutex`] and is called inline; the lock is never
//! held across an `.await`. Watches keep a cursor, wait on a [`Notify`]
//! that every write wakes, and stream newline-delimited JSON events.
//!
//! HTTPS with the cluster's serving certificate and plain HTTP on the
//! same port, told apart by the first byte (ADR 0027). The core
//! authenticates bearer tokens; requests without credentials are
//! cluster-admin, and the core authorizes with RBAC (ADR 0036). One cluster per
//! [`Shared`], served on one or more listeners; the clusters of one
//! process share one [`Api`] ([`Shared::sibling`], ADR 0033). Requests
//! under `/kubemu/` go to the process's [`Control`], on the listeners
//! whose [`Shared`] has one.

use std::convert::Infallible;
use std::net::SocketAddr;
use std::pin::pin;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use axum::Router;
use axum::body::{Body, Bytes};
use axum::extract::{DefaultBodyLimit, Request, State};
use axum::http::{HeaderValue, Method, StatusCode, header};
use axum::response::Response;
use kubemu_api::{Api, HttpRequest, HttpResponse, Reply, WatchCursor};
use tokio::sync::Notify;

/// How often a quiet watch re-polls, for bookmarks and its deadline.
const WATCH_TICK: Duration = Duration::from_secs(1);

/// Largest request body accepted.
const MAX_BODY: usize = 64 << 20;

/// kubemu's own API (ADR 0033): snapshots and clusters, for the CLI.
/// Calls may block (they set up networks and copy volumes); they run on a
/// blocking thread.
pub trait Control: Send + Sync + std::fmt::Debug {
    fn call(&self, req: &HttpRequest) -> HttpResponse;
}

/// The frontend shared by all connections of one listener.
#[derive(Debug)]
pub struct Shared {
    api: Arc<ApiLock>,
    changed: Arc<Notify>,
    cluster: String,
    control: Option<Arc<dyn Control>>,
    /// Pod logs, exec, attach and port-forward (ADR 0021).
    streams: Arc<dyn PodStreams>,
    /// Where admission webhook calls connect from: the cluster's network
    /// namespace (ADR 0032).
    dialer: Arc<dyn kubemu_env_real::net::Dialer>,
}

impl Shared {
    /// A listener whose pod streams are the sim executor's, calling
    /// webhooks from the host.
    pub fn new(api: Api, cluster: impl Into<String>) -> Arc<Self> {
        Self::with_streams(
            api,
            cluster,
            Arc::new(SimStreams),
            Arc::new(kubemu_env_real::net::Host),
        )
    }

    pub fn with_streams(
        api: Api,
        cluster: impl Into<String>,
        streams: Arc<dyn PodStreams>,
        dialer: Arc<dyn kubemu_env_real::net::Dialer>,
    ) -> Arc<Self> {
        Arc::new(Self {
            api: Arc::new(ApiLock::new(api)),
            changed: Arc::new(Notify::new()),
            cluster: cluster.into(),
            control: None,
            streams,
            dialer,
        })
    }

    /// Another cluster of the same [`Api`], without a [`Control`].
    pub fn sibling(
        &self,
        cluster: impl Into<String>,
        streams: Arc<dyn PodStreams>,
        dialer: Arc<dyn kubemu_env_real::net::Dialer>,
    ) -> Arc<Self> {
        Arc::new(Self {
            api: Arc::clone(&self.api),
            changed: Arc::clone(&self.changed),
            cluster: cluster.into(),
            control: None,
            streams,
            dialer,
        })
    }

    /// The same cluster, serving `control` under `/kubemu/`: for the
    /// host's listeners, never pods'.
    pub fn with_control(&self, control: Arc<dyn Control>) -> Arc<Self> {
        Arc::new(Self {
            api: Arc::clone(&self.api),
            changed: Arc::clone(&self.changed),
            cluster: self.cluster.clone(),
            control: Some(control),
            streams: Arc::clone(&self.streams),
            dialer: Arc::clone(&self.dialer),
        })
    }

    pub fn cluster(&self) -> &str {
        &self.cluster
    }

    /// Runs `f` on the [`Api`], then wakes watchers and controllers.
    pub fn with_api<T>(&self, f: impl FnOnce(&mut Api) -> T) -> T {
        let r = f(&mut self.api.lock());
        self.changed.notify_waiters();
        r
    }

    fn call(&self, req: &HttpRequest) -> Reply {
        self.api.lock().handle(&self.cluster, req)
    }

    /// The cluster's current TLS identity (ADR 0027).
    fn serving(&self) -> Option<kubemu_api::pki::Serving> {
        let api = self.api.lock();
        Some(api.pki(&self.cluster)?.serving().clone())
    }
}

/// The [`Api`] behind its lock, which requests take ahead of the
/// controller loop (issue #50): [`std::sync::Mutex`] is not fair, so the
/// loop would relock before a woken request runs.
#[derive(Debug)]
struct ApiLock {
    api: Mutex<Api>,
    /// Requests blocked on `api`.
    waiting: AtomicUsize,
    /// Wakes when `waiting` drops to zero.
    served: Notify,
}

impl ApiLock {
    fn new(api: Api) -> Self {
        Self {
            api: Mutex::new(api),
            waiting: AtomicUsize::new(0),
            served: Notify::new(),
        }
    }

    /// For requests: the controller loop ends its batch of rounds while
    /// one waits here.
    fn lock(&self) -> MutexGuard<'_, Api> {
        self.waiting.fetch_add(1, Ordering::SeqCst);
        let g = self.api.lock().expect("api lock poisoned");
        if self.waiting.fetch_sub(1, Ordering::SeqCst) == 1 {
            self.served.notify_waiters();
        }
        g
    }

    /// For the controller loop, before it locks: until no request waits.
    async fn requests_served(&self) {
        loop {
            let mut served = pin!(self.served.notified());
            served.as_mut().enable();
            if !self.requests_waiting() {
                return;
            }
            served.await;
        }
    }

    fn requests_waiting(&self) -> bool {
        self.waiting.load(Ordering::SeqCst) > 0
    }
}

pub fn router(shared: Arc<Shared>) -> Router {
    Router::new()
        .fallback(handle)
        .layer(DefaultBodyLimit::max(MAX_BODY))
        .with_state(shared)
}

/// Serves `shared` on `listeners` (bound through `kubemu_env_real::net`)
/// until `shutdown` resolves: TLS when a connection's first byte starts a
/// handshake (`0x16`), else plain HTTP (ADR 0027).
pub async fn serve(
    listeners: Vec<kubemu_env_real::net::Listener>,
    shared: Arc<Shared>,
    shutdown: impl Future<Output = ()> + Send + 'static,
) -> std::io::Result<()> {
    let tls = tls::acceptor(Arc::clone(&shared))?;
    let app = router(shared);
    let mut tasks = Vec::new();
    for l in listeners {
        let l = tokio::net::TcpListener::from_std(l.into_std())?;
        tasks.push(tokio::spawn(accept(l, tls.clone(), app.clone())));
    }
    shutdown.await;
    for t in tasks {
        t.abort();
    }
    Ok(())
}

async fn accept(l: tokio::net::TcpListener, tls: tokio_rustls::TlsAcceptor, app: Router) {
    loop {
        let Ok((stream, _)) = l.accept().await else {
            tokio::time::sleep(Duration::from_millis(100)).await;
            continue;
        };
        let (tls, app) = (tls.clone(), app.clone());
        tokio::spawn(async move {
            let mut first = [0u8; 1];
            let is_tls = matches!(stream.peek(&mut first).await, Ok(1)) && first[0] == 0x16;
            if is_tls {
                if let Ok(s) = tls.accept(stream).await {
                    serve_conn(s, app).await;
                }
            } else {
                serve_conn(stream, app).await;
            }
        });
    }
}

async fn serve_conn<I>(io: I, app: Router)
where
    I: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin + Send + 'static,
{
    let svc = hyper_util::service::TowerToHyperService::new(app);
    let _ = hyper::server::conn::http1::Builder::new()
        .serve_connection(hyper_util::rt::TokioIo::new(io), svc)
        .with_upgrades()
        .await;
}

/// Longest a controller loop sleeps without a wake-up, as a safety net.
const CONTROLLER_IDLE: Duration = Duration::from_secs(10);

/// Most rounds per wake-up before yielding the lock to clients; a waiting
/// request ends the batch after the current round.
const ROUNDS_PER_WAKE: usize = 20;

/// One batch of controller rounds under `api`: until nothing changes,
/// [`ROUNDS_PER_WAKE`], or a request waits for the lock, which may be
/// before the first round. Returns the rounds run, the writes that
/// succeeded and how long to wait when quiet.
fn controller_rounds(
    lock: &ApiLock,
    api: &mut Api,
    m: &mut kubemu_controllers::Manager,
    cluster: &str,
) -> (usize, usize, Duration) {
    let mut changed = 0;
    let mut rounds = 0;
    let mut round = kubemu_controllers::Round::default();
    // Checked before the first round too: another cluster's loop may
    // have taken the lock ahead of a request (#50).
    while rounds < ROUNDS_PER_WAKE && !lock.requests_waiting() {
        round = m.step(api, cluster);
        rounds += 1;
        changed += round.succeeded;
        if round.succeeded == 0 {
            break;
        }
    }
    let now = api.env().clock.now();
    let wait = round.next_wake.map_or(CONTROLLER_IDLE, |t| {
        t.saturating_since(now).min(CONTROLLER_IDLE)
    });
    (rounds, changed, wait)
}

/// Runs controllers against the served cluster: rounds until nothing
/// changes, then waits for a write, the earliest requeue, or a change the
/// workload executor reports on `executor_changed` (ADR 0001: the shell
/// carries out the core's actions; ADR 0015).
pub async fn run_controllers(
    s: Arc<Shared>,
    mut m: kubemu_controllers::Manager,
    executor_changed: Arc<Notify>,
) {
    loop {
        let waker = Arc::clone(&s);
        let mut notified = pin!(waker.changed.notified());
        notified.as_mut().enable();
        // Enabled before the round, so a change reported during it wakes
        // the next wait.
        let mut executor = pin!(executor_changed.notified());
        executor.as_mut().enable();
        s.api.requests_served().await;
        // On a blocking thread: on a runtime worker, the rounds and the
        // wait for the lock hold up other tasks, such as serving requests,
        // when every worker runs a cluster's controllers (#50).
        let task = Arc::clone(&s);
        let batch = tokio::task::spawn_blocking(move || {
            let mut api = task.api.api.lock().expect("api lock poisoned");
            let (rounds, changed, wait) =
                controller_rounds(&task.api, &mut api, &mut m, &task.cluster);
            drop(api);
            let suspended = m.take_suspended();
            (m, rounds, changed, wait, suspended)
        });
        let (back, rounds, mut changed, wait, mut suspended) = match batch.await {
            Ok(b) => b,
            Err(e) if e.is_panic() => std::panic::resume_unwind(e.into_panic()),
            Err(_) => return,
        };
        m = back;
        if rounds == 0 {
            continue;
        }
        // Controllers' writes that wait for webhooks, carried out off the
        // lock like clients' (ADR 0028).
        while !suspended.is_empty() {
            let mut answers = Vec::new();
            for w in &suspended {
                answers.push(webhook::call_all(&s.dialer, &w.pending.calls).await);
            }
            s.api.requests_served().await;
            let mut api = s.api.api.lock().expect("api lock poisoned");
            for (w, a) in suspended.into_iter().zip(answers) {
                changed += usize::from(m.resume(&mut api, w, a));
            }
            suspended = m.take_suspended();
        }
        if changed > 0 {
            s.changed.notify_waiters();
            continue;
        }
        tokio::select! {
            () = notified => {}
            () = executor => {}
            () = tokio::time::sleep(wait) => {}
        }
    }
}

/// A kubeconfig for a cluster served at `server` (`https://host:port`)
/// whose CA is `ca_pem`. The user is the admin's static token: client-go
/// prompts for a password when an https user has no credentials (ADR 0027).
pub fn kubeconfig(cluster: &str, server: &str, ca_pem: &str) -> String {
    let n = format!("kubemu-{cluster}");
    let ca = kubemu_api::base64::encode(ca_pem.as_bytes());
    format!(
        "apiVersion: v1
kind: Config
clusters:
- name: {n}
  cluster:
    server: {server}
    certificate-authority-data: {ca}
contexts:
- name: {n}
  context:
    cluster: {n}
    user: {n}
current-context: {n}
users:
- name: {n}
  user:
    token: {token}
preferences: {{}}
",
        token = kubemu_api::token::ADMIN_TOKEN
    )
}

pub fn server_url(addr: SocketAddr) -> String {
    format!("https://{addr}")
}

async fn handle(State(s): State<Arc<Shared>>, mut req: Request) -> Response {
    let upgrade = req.extensions_mut().remove::<hyper::upgrade::OnUpgrade>();
    let (parts, body) = req.into_parts();
    let (method, uri, headers) = (parts.method, parts.uri, parts.headers);
    let Ok(body) = axum::body::to_bytes(body, MAX_BODY).await else {
        return response(HttpResponse::error(&kubemu_api::ApiError::new(
            413,
            "RequestEntityTooLarge",
            "the request body is too large or could not be read",
        )));
    };
    let header = |h: header::HeaderName| {
        headers
            .get(h)
            .and_then(|v| v.to_str().ok())
            .map(str::to_owned)
    };
    let req = HttpRequest {
        method: method.as_str().to_owned(),
        path: uri.path().to_owned(),
        query: uri.query().unwrap_or("").to_owned(),
        content_type: header(header::CONTENT_TYPE),
        accept: header(header::ACCEPT),
        upgrade: header(header::UPGRADE),
        user_agent: header(header::USER_AGENT),
        authorization: header(header::AUTHORIZATION),
        impersonate: headers
            .iter()
            .filter(|(k, _)| k.as_str().starts_with("impersonate-"))
            .filter_map(|(k, v)| Some((k.as_str().to_owned(), v.to_str().ok()?.to_owned())))
            .collect(),
        body: body.to_vec(),
    };
    if let Some(c) = s
        .control
        .clone()
        .filter(|_| req.path.starts_with("/kubemu/"))
    {
        let r = tokio::task::spawn_blocking(move || c.call(&req)).await;
        return response(r.unwrap_or_else(|e| {
            HttpResponse::error(&kubemu_api::ApiError::internal(e.to_string()))
        }));
    }
    let mut reply = s.call(&req);
    // Webhook calls happen without the lock; the core resumes the write
    // after each round of them (ADR 0028).
    while let Reply::Admission(p) = reply {
        let answers = webhook::call_all(&s.dialer, &p.calls).await;
        reply = s.api.lock().resume(p, answers);
    }
    if method != Method::GET {
        s.changed.notify_waiters();
    }
    match reply {
        Reply::Response(r) => {
            // An injected timeout (ADR 0034) answers late.
            if let Some(d) = r.delay {
                tokio::time::sleep(d).await;
            }
            response(r)
        }
        Reply::Watch(c) => watch(s, c),
        Reply::Stream(r) => remote::serve(s, r, &headers, upgrade).await,
        Reply::Admission(_) => unreachable!("resumed above"),
    }
}

fn response(r: HttpResponse) -> Response {
    let mut resp = Response::new(Body::from(r.body.to_bytes()));
    *resp.status_mut() =
        StatusCode::from_u16(r.status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
    let h = resp.headers_mut();
    if let Ok(ct) = HeaderValue::from_str(&r.content_type) {
        h.insert(header::CONTENT_TYPE, ct);
    }
    if let Some(s) = r.retry_after {
        h.insert(header::RETRY_AFTER, HeaderValue::from(s));
    }
    for w in r.warnings {
        let v = format!("299 - {}", serde_json::Value::String(w));
        if let Ok(v) = HeaderValue::from_str(&v) {
            h.append(header::WARNING, v);
        }
    }
    resp
}

/// Streams a watch: one JSON event per line, flushed per poll.
fn watch(s: Arc<Shared>, cursor: WatchCursor) -> Response {
    let stream = futures_util::stream::unfold((s, cursor, false), |(s, mut c, done)| async move {
        if done {
            return None;
        }
        loop {
            // Register for the wake-up before polling, so a write between
            // the poll and the wait is not missed.
            let waker = Arc::clone(&s);
            let mut notified = pin!(waker.changed.notified());
            notified.as_mut().enable();
            let batch = s.api.lock().watch_poll(&mut c);
            if !batch.events.is_empty() || batch.closed {
                // An injected watch delay (ADR 0034).
                if let Some(d) = batch.delay {
                    tokio::time::sleep(d).await;
                }
                let mut buf = Vec::new();
                for e in &batch.events {
                    buf.extend_from_slice(e.to_string().as_bytes());
                    buf.push(b'\n');
                }
                let closed = batch.closed;
                return Some((Ok::<_, Infallible>(Bytes::from(buf)), (s, c, closed)));
            }
            tokio::select! {
                () = notified => {}
                () = tokio::time::sleep(WATCH_TICK) => {}
            }
        }
    });
    let mut resp = Response::new(Body::from_stream(stream));
    resp.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("application/json"),
    );
    resp
}

mod remote;
mod spdy;
pub mod streams;
mod tls;
mod webhook;

pub use streams::{PodStreams, SimStreams};

#[cfg(test)]
mod tests;
