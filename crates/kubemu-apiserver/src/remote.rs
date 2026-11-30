//! Pod streams over HTTP (ADR 0021): `pods/log` as a chunked body, and
//! `exec`, `attach` and `portforward` over an HTTP upgrade, WebSocket
//! (kubectl 1.37's default) or SPDY/3.1 (its fallback).
//!
//! - exec and attach: WebSocket `v5.channel.k8s.io` or `v4.channel.k8s.io`
//!   (one byte of channel, then data; in v5 the client closes stdin with
//!   `[255, 0]`), or SPDY with one stream per channel (`streamType` header).
//!   The outcome is a `Status` on the error channel, as upstream's.
//! - port-forward: SPDY with an `error` and a `data` stream per connection
//!   (`port`, `requestID` headers), either directly or tunnelled in
//!   WebSocket binary messages (`SPDY/3.1+portforward.k8s.io`).

use std::collections::BTreeMap;
use std::convert::Infallible;
use std::sync::Arc;
use std::time::Duration;

use axum::body::{Body, Bytes};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::Response;
use futures_util::{SinkExt, StreamExt};
use hyper::upgrade::OnUpgrade;
use hyper_util::rt::TokioIo;
use kubemu_api::{
    ApiError, HttpResponse, LogRequest, LogWriter, PodRef, StdStreams, StreamOp, StreamRequest,
    tail_start,
};
use serde_json::{Value, json};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio::sync::mpsc;
use tokio_tungstenite::WebSocketStream;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::handshake::derive_accept_key;
use tokio_tungstenite::tungstenite::protocol::Role;
use tokio_tungstenite::tungstenite::protocol::frame::CloseFrame;
use tokio_tungstenite::tungstenite::protocol::frame::coding::CloseCode;

use crate::Shared;
use crate::spdy;
use crate::streams::{Process, Reader};

/// Channel protocols for exec and attach, most preferred first.
const EXEC_PROTOCOLS: [&str; 2] = ["v5.channel.k8s.io", "v4.channel.k8s.io"];
const PF_WEBSOCKET: &str = "SPDY/3.1+portforward.k8s.io";
const PF_SPDY: &str = "portforward.k8s.io";
/// How long a SPDY client has to open the streams it announced.
const STREAM_SETUP: Duration = Duration::from_secs(30);
/// How often a followed log is re-read at its end.
const FOLLOW_TICK: Duration = Duration::from_millis(250);

enum Transport {
    WebSocket { key: String, protocol: String },
    Spdy { protocol: String },
}

fn values(h: &HeaderMap, name: &str) -> Vec<String> {
    h.get_all(name)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(','))
        .map(|v| v.trim().to_owned())
        .filter(|v| !v.is_empty())
        .collect()
}

/// Picks the transport and the most preferred protocol both sides speak.
fn negotiate(h: &HeaderMap, websocket: &[&str], spdy: &[&str]) -> Result<Transport, ApiError> {
    let upgrade = values(h, "upgrade");
    let is = |p: &str| upgrade.iter().any(|u| u.eq_ignore_ascii_case(p));
    let (offered, ours) = if is("websocket") {
        (values(h, "sec-websocket-protocol"), websocket)
    } else if is("SPDY/3.1") {
        (values(h, "x-stream-protocol-version"), spdy)
    } else {
        return Err(ApiError::bad_request("Upgrade request required"));
    };
    let Some(protocol) = ours.iter().find(|p| offered.iter().any(|o| o == *p)) else {
        return Err(ApiError::new(
            403,
            "Forbidden",
            format!(
                "unable to upgrade: unable to negotiate protocol: client supports {offered:?}, server supports {ours:?}"
            ),
        ));
    };
    let protocol = (*protocol).to_owned();
    if is("websocket") {
        let key = h
            .get("sec-websocket-key")
            .and_then(|v| v.to_str().ok())
            .ok_or_else(|| ApiError::bad_request("missing Sec-WebSocket-Key"))?;
        Ok(Transport::WebSocket {
            key: key.to_owned(),
            protocol,
        })
    } else {
        Ok(Transport::Spdy { protocol })
    }
}

fn switching(t: &Transport) -> Response {
    let mut r = Response::new(Body::empty());
    *r.status_mut() = StatusCode::SWITCHING_PROTOCOLS;
    let h = r.headers_mut();
    h.insert(header::CONNECTION, HeaderValue::from_static("Upgrade"));
    let set = |h: &mut HeaderMap, k: &'static str, v: &str| {
        if let Ok(v) = HeaderValue::from_str(v) {
            h.insert(k, v);
        }
    };
    match t {
        Transport::WebSocket { key, protocol } => {
            h.insert(header::UPGRADE, HeaderValue::from_static("websocket"));
            set(
                h,
                "sec-websocket-accept",
                &derive_accept_key(key.as_bytes()),
            );
            set(h, "sec-websocket-protocol", protocol);
        }
        Transport::Spdy { protocol } => {
            h.insert(header::UPGRADE, HeaderValue::from_static("SPDY/3.1"));
            set(h, "x-stream-protocol-version", protocol);
        }
    }
    r
}

fn error(e: &ApiError) -> Response {
    crate::response(HttpResponse::error(e))
}

/// Serves a stream the core resolved.
pub(crate) async fn serve(
    s: Arc<Shared>,
    req: StreamRequest,
    headers: &HeaderMap,
    upgrade: Option<OnUpgrade>,
) -> Response {
    let StreamRequest { pod, op } = req;
    if let StreamOp::Log(log) = op {
        return serve_log(s, pod, log).await;
    }
    let pf = matches!(op, StreamOp::PortForward { .. });
    let t = match pf {
        true => negotiate(headers, &[PF_WEBSOCKET], &[PF_SPDY]),
        false => negotiate(headers, &EXEC_PROTOCOLS, &EXEC_PROTOCOLS),
    };
    let (t, Some(upgrade)) = (
        match t {
            Ok(t) => t,
            Err(e) => return error(&e),
        },
        upgrade,
    ) else {
        return error(&ApiError::bad_request("Upgrade request required"));
    };
    let resp = switching(&t);
    tokio::spawn(async move {
        let Ok(io) = upgrade.await else { return };
        let io = TokioIo::new(io);
        match (t, op) {
            (Transport::WebSocket { .. }, StreamOp::PortForward { .. }) => {
                let ws = WebSocketStream::from_raw_socket(io, Role::Server, None).await;
                let (a, b) = tokio::io::duplex(256 << 10);
                tokio::spawn(port_forward(a, s, pod));
                ws_tunnel(ws, b).await;
            }
            (Transport::Spdy { .. }, StreamOp::PortForward { .. }) => {
                port_forward(io, s, pod).await
            }
            (Transport::WebSocket { .. }, op) => {
                let ws = WebSocketStream::from_raw_socket(io, Role::Server, None).await;
                ws_exec(ws, s, pod, op).await;
            }
            (Transport::Spdy { .. }, op) => spdy_exec(io, s, pod, op).await,
        }
    });
    resp
}

// ---- logs -----------------------------------------------------------------

struct Follow {
    s: Arc<Shared>,
    pod: PodRef,
    log: LogRequest,
    r: Reader,
    w: LogWriter,
    /// Read but not yet a whole record.
    pending: Vec<u8>,
    /// Bytes read from the log so far.
    offset: u64,
    started: bool,
    done: bool,
}

impl Follow {
    /// Feeds the whole records in `pending` (and, at the end, the rest).
    fn drain(&mut self, out: &mut Vec<u8>, at_end: bool) {
        let cut = match self.pending.iter().rposition(|b| *b == b'\n') {
            Some(i) => i + 1,
            None => 0,
        };
        let rest = self.pending.split_off(cut);
        for rec in self.pending.split_inclusive(|b| *b == b'\n') {
            self.w.record(rec, out);
        }
        self.pending = rest;
        if at_end && !self.pending.is_empty() {
            let mut last = std::mem::take(&mut self.pending);
            last.push(b'\n');
            self.w.record(&last, out);
        }
    }

    /// The instance's state now, if it still runs; `None` otherwise.
    fn state(&self) -> (bool, Option<Value>) {
        let st = self
            .s
            .api
            .lock()
            .expect("api lock poisoned")
            .container_instance(&self.s.cluster, &self.pod, &self.log.container_id);
        (st.as_ref().is_some_and(|s| s["running"].is_object()), st)
    }

    /// Once the instance stopped: reopens its log as it is now (a
    /// synthetic sim log gains its exit line) at the offset read so far.
    async fn reopen(&mut self, state: Option<Value>) {
        let mut log = self.log.clone();
        if let Some(st) = state {
            log.state = st;
        }
        if let Ok(mut r) = self.s.streams.log(&self.pod, &log).await {
            let mut skip = (&mut r).take(self.offset);
            if tokio::io::copy(&mut skip, &mut tokio::io::sink())
                .await
                .is_ok()
            {
                self.r = r;
            }
        }
    }

    /// The next non-empty piece of output, or `None` at the end.
    async fn next(&mut self) -> Option<Vec<u8>> {
        let mut out = Vec::new();
        if !self.started {
            self.started = true;
            let mut all = Vec::new();
            let _ = self.r.read_to_end(&mut all).await;
            self.offset = all.len() as u64;
            let start = tail_start(&all, self.log.options.tail_lines);
            self.pending = all.split_off(start);
            let end = !self.log.options.follow;
            self.drain(&mut out, end);
            self.done = end || self.w.done();
            if !out.is_empty() {
                return Some(out);
            }
        }
        let mut buf = vec![0; 32 << 10];
        let mut last_look = false;
        while !self.done {
            match self.r.read(&mut buf).await {
                Ok(n) if n > 0 => {
                    self.offset += n as u64;
                    self.pending.extend_from_slice(&buf[..n]);
                    self.drain(&mut out, false);
                    self.done = self.w.done();
                    if !out.is_empty() {
                        return Some(out);
                    }
                }
                Ok(_) if last_look => {
                    self.drain(&mut out, true);
                    self.done = true;
                }
                Ok(_) => {
                    // At the end: once the instance stopped, read once more.
                    let (running, state) = self.state();
                    if !running {
                        self.reopen(state).await;
                        last_look = true;
                        continue;
                    }
                    tokio::time::sleep(FOLLOW_TICK).await;
                }
                Err(_) => self.done = true,
            }
        }
        (!out.is_empty()).then_some(out)
    }
}

async fn serve_log(s: Arc<Shared>, pod: PodRef, log: LogRequest) -> Response {
    let r = match s.streams.log(&pod, &log).await {
        Ok(r) => r,
        Err(e) => {
            return error(&ApiError::internal(format!(
                "failed to open the log of container {:?} in pod {:?}: {e}",
                log.container, pod.name
            )));
        }
    };
    let f = Follow {
        w: LogWriter::new(&log.options),
        s,
        pod,
        log,
        r,
        pending: Vec::new(),
        offset: 0,
        started: false,
        done: false,
    };
    let stream = futures_util::stream::unfold(f, |mut f| async move {
        let chunk = f.next().await?;
        Some((Ok::<_, Infallible>(Bytes::from(chunk)), f))
    });
    let mut resp = Response::new(Body::from_stream(stream));
    resp.headers_mut()
        .insert(header::CONTENT_TYPE, HeaderValue::from_static("text/plain"));
    resp
}

// ---- exec and attach ---------------------------------------------------------

/// What a process session sends the client.
enum Out {
    Data(u8, Vec<u8>),
    /// The process closed this output channel.
    Close(u8),
    /// The outcome; the session ends after it.
    Status(Value),
}

fn success() -> Value {
    json!({"metadata": {}, "status": "Success"})
}

fn failure(message: String) -> Value {
    json!({"metadata": {}, "status": "Failure", "message": message, "reason": "InternalError", "code": 500})
}

fn exit_status(code: i64, command: &[String]) -> Value {
    if code == 0 {
        return success();
    }
    json!({
        "metadata": {},
        "status": "Failure",
        "message": format!(
            "command terminated with non-zero exit code: error executing command {command:?}, exit code {code}"
        ),
        "reason": "NonZeroExitCode",
        "details": {"causes": [{"reason": "ExitCode", "message": code.to_string()}]},
    })
}

/// Starts the exec or attach `op` asks for.
async fn open(
    s: &Shared,
    pod: &PodRef,
    op: &StreamOp,
) -> Result<(Process, StdStreams, Vec<String>), String> {
    let r = match op {
        StreamOp::Exec {
            container,
            container_id,
            command,
            streams,
        } => s
            .streams
            .exec(pod, container, container_id, command, *streams)
            .await
            .map(|p| (p, *streams, command.clone())),
        StreamOp::Attach {
            container,
            container_id,
            streams,
        } => s
            .streams
            .attach(pod, container, container_id, *streams)
            .await
            .map(|p| (p, *streams, Vec::new())),
        _ => unreachable!("only exec and attach run processes"),
    };
    r.map_err(|e| format!("failed to start in container: {e}"))
}

async fn pump(r: Option<Reader>, ch: u8, wanted: bool, out: mpsc::UnboundedSender<Out>) {
    let Some(mut r) = r else { return };
    let mut buf = vec![0; 32 << 10];
    loop {
        match r.read(&mut buf).await {
            Ok(0) | Err(_) => break,
            Ok(n) if wanted => {
                if out.send(Out::Data(ch, buf[..n].to_vec())).is_err() {
                    return;
                }
            }
            Ok(_) => {}
        }
    }
    if wanted {
        let _ = out.send(Out::Close(ch));
    }
}

/// Runs a started process: stdin from `stdin_rx` (closed at its end),
/// output and the outcome to `out`.
async fn run_process(
    p: Process,
    want: StdStreams,
    command: Vec<String>,
    mut stdin_rx: mpsc::UnboundedReceiver<Vec<u8>>,
    out: mpsc::UnboundedSender<Out>,
) {
    let Process {
        stdin,
        stdout,
        stderr,
        exit,
    } = p;
    let feed = tokio::spawn(async move {
        let Some(mut w) = stdin else { return };
        while let Some(b) = stdin_rx.recv().await {
            if w.write_all(&b).await.is_err() || w.flush().await.is_err() {
                break;
            }
        }
        let _ = w.shutdown().await;
    });
    tokio::join!(
        pump(stdout, 1, want.stdout, out.clone()),
        pump(stderr, 2, want.stderr, out.clone())
    );
    let status = match exit.await {
        Ok(code) => exit_status(code, &command),
        Err(e) => failure(format!("error executing command: {e}")),
    };
    feed.abort();
    let _ = out.send(Out::Status(status));
}

async fn ws_exec<S>(ws: WebSocketStream<S>, s: Arc<Shared>, pod: PodRef, op: StreamOp)
where
    S: AsyncRead + AsyncWrite + Unpin + Send + 'static,
{
    let (mut sink, mut source) = ws.split();
    let (stdin_tx, stdin_rx) = mpsc::unbounded_channel();
    let (out_tx, mut out_rx) = mpsc::unbounded_channel();
    let run = match open(&s, &pod, &op).await {
        Ok((p, want, command)) => tokio::spawn(run_process(p, want, command, stdin_rx, out_tx)),
        Err(e) => {
            let _ = out_tx.send(Out::Status(failure(e)));
            tokio::spawn(async {})
        }
    };
    let mut stdin_tx = Some(stdin_tx);
    let binary = |ch: u8, b: &[u8]| {
        let mut m = Vec::with_capacity(b.len() + 1);
        m.push(ch);
        m.extend_from_slice(b);
        Message::Binary(m.into())
    };
    loop {
        tokio::select! {
            m = source.next() => match m {
                Some(Ok(Message::Binary(b))) => match b.first() {
                    Some(0) => {
                        if let Some(tx) = &stdin_tx {
                            let _ = tx.send(b[1..].to_vec());
                        }
                    }
                    Some(255) if b.get(1) == Some(&0) => stdin_tx = None,
                    _ => {}
                },
                Some(Ok(Message::Close(_)) | Err(_)) | None => break,
                Some(Ok(_)) => {}
            },
            o = out_rx.recv() => {
                let sent = match o {
                    Some(Out::Data(ch, b)) => sink.send(binary(ch, &b)).await,
                    // v5's `[255, channel]` close is only sent by clients;
                    // output ends with the connection.
                    Some(Out::Close(_)) => Ok(()),
                    Some(Out::Status(st)) => {
                        let _ = sink.send(binary(3, st.to_string().as_bytes())).await;
                        let close = CloseFrame { code: CloseCode::Normal, reason: "".into() };
                        let _ = sink.send(Message::Close(Some(close))).await;
                        // Wait for the client's close, so nothing it still
                        // sends turns into a reset that loses our last frames.
                        let _ = tokio::time::timeout(Duration::from_secs(5), async {
                            while let Some(Ok(m)) = source.next().await {
                                if m.is_close() {
                                    break;
                                }
                            }
                        })
                        .await;
                        break;
                    }
                    None => break,
                };
                if sent.is_err() {
                    break;
                }
            }
        }
    }
    run.abort();
}

async fn spdy_exec<T>(io: T, s: Arc<Shared>, pod: PodRef, op: StreamOp)
where
    T: AsyncRead + AsyncWrite + Send + 'static,
{
    let Ok((session, mut new)) = spdy::serve(io) else {
        return;
    };
    let want = match &op {
        StreamOp::Exec { streams, .. } | StreamOp::Attach { streams, .. } => *streams,
        _ => StdStreams::default(),
    };
    let mut need = vec!["error"];
    for (on, name) in [
        (want.stdin, "stdin"),
        (want.stdout, "stdout"),
        (want.stderr, "stderr"),
    ] {
        if on {
            need.push(name);
        }
    }
    let mut got: BTreeMap<String, spdy::Stream> = BTreeMap::new();
    let setup = tokio::time::timeout(STREAM_SETUP, async {
        while !need.iter().all(|n| got.contains_key(*n)) {
            let Some(st) = new.recv().await else {
                return false;
            };
            let ty = st.headers.get("streamtype").cloned().unwrap_or_default();
            got.insert(ty, st);
        }
        true
    })
    .await;
    if setup != Ok(true) {
        session.close().await;
        return;
    }
    let error_tx = got.remove("error").expect("checked above").tx;
    let (stdin_tx, stdin_rx) = mpsc::unbounded_channel();
    if let Some(si) = got.remove("stdin") {
        let mut rx = si.rx;
        tokio::spawn(async move {
            while let Some(b) = rx.recv().await {
                if stdin_tx.send(b).is_err() {
                    break;
                }
            }
        });
    }
    let writer = |name: &str| got.get(name).map(|st| st.tx.clone());
    let outs = [writer("stdin"), writer("stdout"), writer("stderr")];
    let (out_tx, mut out_rx) = mpsc::unbounded_channel();
    let run = match open(&s, &pod, &op).await {
        Ok((p, want, command)) => tokio::spawn(run_process(p, want, command, stdin_rx, out_tx)),
        Err(e) => {
            let _ = out_tx.send(Out::Status(failure(e)));
            tokio::spawn(async {})
        }
    };
    loop {
        tokio::select! {
            st = new.recv() => match st {
                // Streams opened later (resize) are not used.
                Some(_) => {}
                None => break,
            },
            o = out_rx.recv() => match o {
                Some(Out::Data(ch, b)) => {
                    if let Some(w) = &outs[usize::from(ch)] && w.write(&b).await.is_err() {
                        break;
                    }
                }
                Some(Out::Close(ch)) => {
                    if let Some(w) = &outs[usize::from(ch)] {
                        let _ = w.close().await;
                    }
                }
                Some(Out::Status(st)) => {
                    let _ = error_tx.write(st.to_string().as_bytes()).await;
                    let _ = error_tx.close().await;
                    break;
                }
                None => break,
            },
        }
    }
    run.abort();
    session.close().await;
}

// ---- port-forward ------------------------------------------------------------

/// Carries a byte stream in WebSocket binary messages, both ways.
async fn ws_tunnel<S>(ws: WebSocketStream<S>, inner: tokio::io::DuplexStream)
where
    S: AsyncRead + AsyncWrite + Unpin + Send + 'static,
{
    let (mut sink, mut source) = ws.split();
    let (mut r, mut w) = tokio::io::split(inner);
    let mut buf = vec![0; 64 << 10];
    loop {
        tokio::select! {
            m = source.next() => match m {
                Some(Ok(Message::Binary(b))) => {
                    if w.write_all(&b).await.is_err() {
                        break;
                    }
                }
                Some(Ok(Message::Close(_)) | Err(_)) | None => break,
                Some(Ok(_)) => {}
            },
            n = r.read(&mut buf) => match n {
                Ok(n) if n > 0 => {
                    if sink.send(Message::Binary(buf[..n].to_vec().into())).await.is_err() {
                        break;
                    }
                }
                _ => {
                    let _ = sink.send(Message::Close(None)).await;
                    break;
                }
            },
        }
    }
}

/// A port-forward SPDY session: each `data` stream is one connection to
/// its `port` in the pod; its `error` stream (same `requestID`) gets the
/// dial error, if any, and ends when the connection does.
async fn port_forward<T>(io: T, s: Arc<Shared>, pod: PodRef)
where
    T: AsyncRead + AsyncWrite + Send + 'static,
{
    let Ok((session, mut new)) = spdy::serve(io) else {
        return;
    };
    let mut errors: BTreeMap<String, spdy::StreamWriter> = BTreeMap::new();
    while let Some(st) = new.recv().await {
        let id = st.headers.get("requestid").cloned().unwrap_or_default();
        match st.headers.get("streamtype").map(String::as_str) {
            Some("error") => {
                errors.insert(id, st.tx);
            }
            Some("data") => {
                let err = errors.remove(&id);
                tokio::spawn(forward_one(Arc::clone(&s), pod.clone(), st, err));
            }
            _ => {
                let _ = st.tx.reset().await;
            }
        }
    }
    session.close().await;
}

async fn forward_one(
    s: Arc<Shared>,
    pod: PodRef,
    st: spdy::Stream,
    err: Option<spdy::StreamWriter>,
) {
    let port = st.headers.get("port").and_then(|p| p.parse::<u16>().ok());
    let finish = |msg: Option<String>| {
        let (err, tx) = (err.clone(), st.tx.clone());
        async move {
            if let Some(e) = &err {
                if let Some(m) = msg {
                    let _ = e.write(m.as_bytes()).await;
                }
                let _ = e.close().await;
            }
            let _ = tx.close().await;
        }
    };
    let Some(port) = port else {
        return finish(Some("invalid port".into())).await;
    };
    let conn = match s.streams.port_forward(&pod, port).await {
        Ok(c) => c,
        Err(e) => {
            let msg = format!("error forwarding port {port} to pod {}, uid : {e}", pod.uid);
            return finish(Some(msg)).await;
        }
    };
    let (mut r, mut w) = tokio::io::split(conn);
    let mut rx = st.rx;
    let tx = st.tx.clone();
    let up = async move {
        while let Some(b) = rx.recv().await {
            if w.write_all(&b).await.is_err() {
                break;
            }
        }
        let _ = w.shutdown().await;
    };
    let down = async {
        let mut buf = vec![0; 32 << 10];
        loop {
            match r.read(&mut buf).await {
                Ok(n) if n > 0 => {
                    if tx.write(&buf[..n]).await.is_err() {
                        break;
                    }
                }
                _ => break,
            }
        }
        finish(None).await;
    };
    tokio::join!(up, down);
}
