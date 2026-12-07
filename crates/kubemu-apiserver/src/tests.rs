//! Shell tests: real HTTP over a real socket against an in-memory core
//! (ADR 0011). Everything else is tested in `kubemu-api`.

use std::net::SocketAddr;

use kubemu_api::Api;
use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpStream;

use super::*;

async fn start() -> (SocketAddr, tokio::sync::oneshot::Sender<()>) {
    let (addr, tx, _) = start_with_ca().await;
    (addr, tx)
}

/// A served cluster, its address and its CA (PEM).
async fn start_with_ca() -> (SocketAddr, tokio::sync::oneshot::Sender<()>, String) {
    let (env, _) = kubemu_env_real::real_env(Some(1));
    let mut api = Api::new(env);
    api.add_cluster("test");
    let ca = api.pki("test").unwrap().ca_pem().to_owned();
    let l = kubemu_env_real::net::bind_tcp("127.0.0.1:0").unwrap();
    let addr = l.local_addr().unwrap();
    let (tx, rx) = tokio::sync::oneshot::channel::<()>();
    tokio::spawn(serve(vec![l], Shared::new(api, "test"), async {
        let _ = rx.await;
    }));
    (addr, tx, ca)
}

async fn connect(addr: SocketAddr) -> TcpStream {
    TcpStream::from_std(kubemu_env_real::net::connect_tcp(addr).unwrap()).unwrap()
}

/// One HTTP/1.1 request; returns status, headers and body.
async fn call(
    addr: SocketAddr,
    method: &str,
    path: &str,
    ct: &str,
    body: &str,
) -> (u16, String, Value) {
    let mut s = connect(addr).await;
    let req = format!(
        "{method} {path} HTTP/1.1\r\nHost: x\r\nConnection: close\r\nContent-Type: {ct}\r\nContent-Length: {}\r\n\r\n{body}",
        body.len()
    );
    s.write_all(req.as_bytes()).await.unwrap();
    let mut raw = String::new();
    s.read_to_string(&mut raw).await.unwrap();
    let (head, body) = raw.split_once("\r\n\r\n").unwrap();
    let status = head[9..12].parse().unwrap();
    let body = if head
        .to_ascii_lowercase()
        .contains("transfer-encoding: chunked")
    {
        dechunk(body)
    } else {
        body.to_owned()
    };
    (
        status,
        head.to_owned(),
        serde_json::from_str(&body).unwrap_or(Value::Null),
    )
}

fn dechunk(mut s: &str) -> String {
    let mut out = String::new();
    while let Some((len, rest)) = s.split_once("\r\n") {
        let n = usize::from_str_radix(len.trim(), 16).unwrap_or(0);
        if n == 0 {
            break;
        }
        out.push_str(&rest[..n]);
        s = &rest[n + 2..];
    }
    out
}

#[tokio::test]
async fn crud_over_http() {
    let (addr, _stop) = start().await;
    let (s, _, v) = call(addr, "GET", "/api/v1/namespaces/default", "", "").await;
    assert_eq!((s, v["metadata"]["name"].as_str()), (200, Some("default")));

    let cm = json!({"metadata": {"name": "a"}, "data": {"k": "v"}, "bogus": 1}).to_string();
    let (s, head, v) = call(
        addr,
        "POST",
        "/api/v1/namespaces/default/configmaps",
        "application/json",
        &cm,
    )
    .await;
    assert_eq!(s, 201);
    assert_eq!(v["data"]["k"], "v");
    assert!(
        head.to_ascii_lowercase()
            .contains("warning: 299 - \"unknown field \\\"bogus\\\"\""),
        "{head}"
    );

    let (s, _, v) = call(
        addr,
        "GET",
        "/api/v1/namespaces/default/configmaps/nope",
        "",
        "",
    )
    .await;
    assert_eq!(
        (s, v["kind"].as_str(), v["reason"].as_str()),
        (404, Some("Status"), Some("NotFound"))
    );
    let (s, _, _) = call(
        addr,
        "GET",
        "/api/v1/namespaces/default/configmaps?labelSelector=a%20in%20(b)",
        "",
        "",
    )
    .await;
    assert_eq!(s, 200);
}

#[tokio::test]
async fn watch_streams_changes() {
    let (addr, _stop) = start().await;
    let mut w = connect(addr).await;
    w.write_all(b"GET /api/v1/namespaces/default/configmaps?watch=1&timeoutSeconds=30 HTTP/1.1\r\nHost: x\r\n\r\n")
        .await
        .unwrap();
    let mut r = BufReader::new(w);
    let mut line = String::new();
    loop {
        line.clear();
        r.read_line(&mut line).await.unwrap();
        if line == "\r\n" {
            break;
        }
    }
    let cm = json!({"metadata": {"name": "w"}}).to_string();
    call(
        addr,
        "POST",
        "/api/v1/namespaces/default/configmaps",
        "application/json",
        &cm,
    )
    .await;
    // Chunked: a size line, then the event line.
    let event = tokio::time::timeout(std::time::Duration::from_secs(5), async {
        loop {
            line.clear();
            r.read_line(&mut line).await.unwrap();
            if line.starts_with('{') {
                return serde_json::from_str::<Value>(line.trim()).unwrap();
            }
        }
    })
    .await
    .expect("the watch delivers the write");
    assert_eq!(event["type"], "ADDED");
    assert_eq!(event["object"]["metadata"]["name"], "w");
}

#[test]
fn kubeconfig_names_the_server_and_its_ca() {
    let k = kubeconfig("dev", "https://127.0.0.1:6443", "PEM\n");
    assert!(k.contains("server: https://127.0.0.1:6443"));
    assert!(k.contains("certificate-authority-data: UEVNCg=="));
    assert!(k.contains("current-context: kubemu-dev"));
}

/// One HTTPS request trusting only `ca`, to `name`; returns the status
/// line and the negotiated ALPN protocol.
async fn call_tls(
    addr: SocketAddr,
    ca: &str,
    name: &str,
    auth: Option<&str>,
) -> std::io::Result<(String, Option<Vec<u8>>)> {
    use rustls_pki_types::pem::PemObject;
    let mut roots = rustls::RootCertStore::empty();
    for c in rustls_pki_types::CertificateDer::pem_slice_iter(ca.as_bytes()) {
        roots.add(c.unwrap()).unwrap();
    }
    let provider = std::sync::Arc::new(rustls::crypto::ring::default_provider());
    let mut cfg = rustls::ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .unwrap()
        .with_root_certificates(roots)
        .with_no_client_auth();
    cfg.alpn_protocols = vec![b"h2".to_vec(), b"http/1.1".to_vec()];
    let tls = tokio_rustls::TlsConnector::from(std::sync::Arc::new(cfg));
    let server = rustls_pki_types::ServerName::try_from(name.to_owned()).unwrap();
    let mut s = tls.connect(server, connect(addr).await).await?;
    let alpn = s.get_ref().1.alpn_protocol().map(<[u8]>::to_vec);
    let auth = auth.map_or(String::new(), |a| format!("Authorization: {a}\r\n"));
    let req = format!(
        "GET /api/v1/namespaces/default HTTP/1.1\r\nHost: x\r\n{auth}Connection: close\r\n\r\n"
    );
    s.write_all(req.as_bytes()).await?;
    let mut raw = Vec::new();
    let _ = s.read_to_end(&mut raw).await;
    let raw = String::from_utf8_lossy(&raw).into_owned();
    Ok((raw.lines().next().unwrap_or("").to_owned(), alpn))
}

#[tokio::test]
async fn serves_https_and_plain_http_on_one_port() {
    let (addr, _stop, ca) = start_with_ca().await;
    // Verified against the cluster's CA, by IP and by the Service's names.
    for name in ["127.0.0.1", "kubernetes.default.svc", "localhost"] {
        let (status, alpn) = call_tls(addr, &ca, name, None).await.unwrap();
        assert_eq!(status, "HTTP/1.1 200 OK", "{name}");
        assert_eq!(alpn.as_deref(), Some(&b"http/1.1"[..]), "HTTP/1.1 only");
    }
    // A name the certificate does not cover fails the handshake.
    assert!(call_tls(addr, &ca, "example.com", None).await.is_err());
    // Another cluster's CA does not verify this one.
    let (env, _) = kubemu_env_real::real_env(Some(2));
    let mut other = Api::new(env);
    other.add_cluster("other");
    let other_ca = other.pki("other").unwrap().ca_pem().to_owned();
    assert!(call_tls(addr, &other_ca, "127.0.0.1", None).await.is_err());
    // The core authenticates what the shell passes through.
    let (status, _) = call_tls(addr, &ca, "127.0.0.1", Some("Bearer forged.token.x"))
        .await
        .unwrap();
    assert_eq!(status, "HTTP/1.1 401 Unauthorized");
    // Plain HTTP on the same port still works.
    let (s, _, _) = call(addr, "GET", "/api/v1/namespaces/default", "", "").await;
    assert_eq!(s, 200);
}

/// An HTTPS webhook server on loopback with its own CA (ADR 0028): answers
/// each `AdmissionReview` with `respond(request)`, or never when `hang`.
/// Returns its address, CA and serving certificate (PEM).
async fn webhook_server(
    seed: u64,
    respond: fn(&Value) -> Value,
    hang: bool,
) -> (SocketAddr, String, String) {
    let (env, _) = kubemu_env_real::real_env(Some(seed));
    let pki = kubemu_api::pki::Pki::new(&env, "cluster.local", &["127.0.0.1".parse().unwrap()]);
    let serving = pki.serving().clone();
    let leaf = kubemu_api::base64::encode(&serving.chain[0]);
    let leaf = leaf
        .as_bytes()
        .chunks(64)
        .map(|l| format!("{}\n", std::str::from_utf8(l).unwrap()))
        .collect::<String>();
    let leaf = format!("-----BEGIN CERTIFICATE-----\n{leaf}-----END CERTIFICATE-----\n");
    let key = rustls_pki_types::PrivateKeyDer::Pkcs8(serving.key.clone().into());
    let chain = serving.chain.iter().map(|c| c.clone().into()).collect();
    let cfg = rustls::ServerConfig::builder_with_provider(std::sync::Arc::new(
        rustls::crypto::ring::default_provider(),
    ))
    .with_safe_default_protocol_versions()
    .unwrap()
    .with_no_client_auth()
    .with_single_cert(chain, key)
    .unwrap();
    let acceptor = tokio_rustls::TlsAcceptor::from(std::sync::Arc::new(cfg));
    let l = kubemu_env_real::net::bind_tcp("127.0.0.1:0").unwrap();
    let addr = l.local_addr().unwrap();
    let l = tokio::net::TcpListener::from_std(l.into_std()).unwrap();
    tokio::spawn(async move {
        loop {
            let Ok((s, _)) = l.accept().await else { return };
            let acceptor = acceptor.clone();
            tokio::spawn(async move {
                let Ok(tls) = acceptor.accept(s).await else {
                    return;
                };
                let mut r = BufReader::new(tls);
                let mut len = 0;
                loop {
                    let mut line = String::new();
                    if r.read_line(&mut line).await.unwrap_or(0) == 0 {
                        return;
                    }
                    if let Some(v) = line.to_ascii_lowercase().strip_prefix("content-length:") {
                        len = v.trim().parse().unwrap();
                    }
                    if line == "\r\n" {
                        break;
                    }
                }
                let mut body = vec![0; len];
                r.read_exact(&mut body).await.unwrap();
                if hang {
                    tokio::time::sleep(Duration::from_secs(3600)).await;
                }
                let review: Value = serde_json::from_slice(&body).unwrap();
                let mut resp = respond(&review["request"]);
                resp["uid"] = review["request"]["uid"].clone();
                let out = json!({"apiVersion": "admission.k8s.io/v1", "kind": "AdmissionReview", "response": resp}).to_string();
                let msg = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{out}",
                    out.len()
                );
                let _ = r.get_mut().write_all(msg.as_bytes()).await;
            });
        }
    });
    (addr, pki.ca_pem().to_owned(), leaf)
}

fn webhook_call(addr: SocketAddr, ca: &str, timeout: Duration) -> kubemu_api::WebhookCall {
    kubemu_api::WebhookCall {
        webhook: "w.example.com".into(),
        url: format!("https://{addr}/v?timeout=1s"),
        address: addr.to_string(),
        server_name: "127.0.0.1".into(),
        ca_bundle: ca.as_bytes().to_vec(),
        timeout,
        review: json!({"apiVersion": "admission.k8s.io/v1", "kind": "AdmissionReview", "request": {"uid": "u1"}}),
    }
}

#[tokio::test]
async fn webhooks_deny_through_the_shell_over_https() {
    let (hook, hook_ca, _) = webhook_server(
        2,
        |req| {
            let allowed = req["object"]["metadata"]["name"] != "bad";
            json!({"allowed": allowed, "status": {"code": 403, "reason": "Forbidden", "message": "bad name"}})
        },
        false,
    )
    .await;
    let (addr, _tx) = start().await;
    let config = json!({
        "apiVersion": "admissionregistration.k8s.io/v1", "kind": "ValidatingWebhookConfiguration",
        "metadata": {"name": "v"},
        "webhooks": [{"name": "w.example.com", "admissionReviewVersions": ["v1"], "sideEffects": "None",
            "clientConfig": {"url": format!("https://{hook}/v"),
                "caBundle": kubemu_api::base64::encode(hook_ca.as_bytes())},
            "rules": [{"operations": ["CREATE"], "apiGroups": [""], "apiVersions": ["v1"], "resources": ["configmaps"]}]}],
    });
    let (s, _, v) = call(
        addr,
        "POST",
        "/apis/admissionregistration.k8s.io/v1/validatingwebhookconfigurations",
        "application/json",
        &config.to_string(),
    )
    .await;
    assert_eq!(s, 201, "{v}");
    let cm = |name: &str| {
        json!({"apiVersion": "v1", "kind": "ConfigMap", "metadata": {"name": name}}).to_string()
    };
    let cms = "/api/v1/namespaces/default/configmaps";
    let (s, _, v) = call(addr, "POST", cms, "application/json", &cm("bad")).await;
    assert_eq!(s, 403, "{v}");
    assert_eq!(
        v["message"],
        r#"admission webhook "w.example.com" denied the request: bad name"#
    );
    let (s, _, v) = call(addr, "POST", cms, "application/json", &cm("good")).await;
    assert_eq!(s, 201, "{v}");
}

fn host() -> std::sync::Arc<dyn kubemu_env_real::net::Dialer> {
    std::sync::Arc::new(kubemu_env_real::net::Host)
}

#[tokio::test]
async fn webhook_calls_fail_on_a_wrong_ca_and_time_out() {
    let (hook, ca, leaf) = webhook_server(3, |_| json!({"allowed": true}), false).await;
    let ok = webhook::call(&host(), &webhook_call(hook, &ca, Duration::from_secs(5))).await;
    let kubemu_api::CallResult::Response(body) = ok else {
        panic!("{ok:?}")
    };
    let v: Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(v["response"]["uid"], "u1");

    let (_, other_ca, other_leaf) = webhook_server(4, |_| json!({"allowed": true}), false).await;
    let wrong = webhook::call(
        &host(),
        &webhook_call(hook, &other_ca, Duration::from_secs(5)),
    )
    .await;
    let kubemu_api::CallResult::Failed(why) = wrong else {
        panic!("{wrong:?}")
    };
    assert_eq!(
        why,
        format!(
            "Post \"https://{hook}/v?timeout=1s\": tls: failed to verify certificate: x509: certificate signed by unknown authority"
        )
    );

    // Go's rule: the served leaf itself in caBundle is trusted (CloudNativePG
    // injects its serving certificate, not its CA; ADR 0031)...
    let own = webhook::call(&host(), &webhook_call(hook, &leaf, Duration::from_secs(5))).await;
    assert!(
        matches!(own, kubemu_api::CallResult::Response(_)),
        "{own:?}"
    );
    // ...but only that exact certificate, and still for its names only.
    let other = webhook::call(
        &host(),
        &webhook_call(hook, &other_leaf, Duration::from_secs(5)),
    )
    .await;
    assert_eq!(
        other,
        kubemu_api::CallResult::Failed(format!(
            "Post \"https://{hook}/v?timeout=1s\": tls: failed to verify certificate: x509: certificate signed by unknown authority"
        ))
    );
    let mut renamed = webhook_call(hook, &leaf, Duration::from_secs(5));
    renamed.server_name = "w.example.com".into();
    let renamed = webhook::call(&host(), &renamed).await;
    assert_eq!(
        renamed,
        kubemu_api::CallResult::Failed(format!(
            "Post \"https://{hook}/v?timeout=1s\": tls: failed to verify certificate: x509: certificate is not valid for the server name"
        ))
    );

    let (hung, hung_ca, _) = webhook_server(5, |_| json!({"allowed": true}), true).await;
    // The call's own 1 s deadline ends it, well before this bound.
    let slow = tokio::time::timeout(
        Duration::from_secs(3),
        webhook::call(
            &host(),
            &webhook_call(hung, &hung_ca, Duration::from_secs(1)),
        ),
    )
    .await
    .expect("the call times out by itself");
    assert_eq!(
        slow,
        kubemu_api::CallResult::Failed(format!(
            "Post \"https://{hung}/v?timeout=1s\": context deadline exceeded"
        ))
    );
}

/// Creates one ConfigMap per round, so the controllers never settle; a
/// request starts waiting for the lock during round `request_at`.
#[derive(Debug)]
struct Busy {
    rounds: usize,
    request_at: usize,
    lock: Arc<ApiLock>,
}

impl kubemu_controllers::Controller for Busy {
    fn name(&self) -> &'static str {
        "busy"
    }

    fn reconcile(
        &mut self,
        _: kubemu_controllers::View<'_>,
        _: kubemu_env::MonoTime,
    ) -> Vec<kubemu_controllers::Action> {
        self.rounds += 1;
        if self.rounds == self.request_at {
            self.lock.waiting.fetch_add(1, Ordering::SeqCst);
        }
        let cm = json!({"apiVersion": "v1", "kind": "ConfigMap",
            "metadata": {"name": format!("cm-{}-{}", self.request_at, self.rounds)}});
        let r = kubemu_controllers::res("", "configmaps");
        vec![kubemu_controllers::Action::create(r, "default", &cm)]
    }
}

#[test]
fn a_waiting_request_ends_the_controller_batch() {
    let (env, _) = kubemu_env_real::real_env(Some(1));
    let mut api = Api::new(env);
    api.add_cluster("test");
    let lock = Arc::new(ApiLock::new(api));
    let busy = |request_at| {
        let lock = Arc::clone(&lock);
        kubemu_controllers::Manager::new(vec![Box::new(Busy {
            rounds: 0,
            request_at,
            lock,
        })])
    };
    let mut api = lock.api.lock().unwrap();
    let mut m = busy(0);
    let (rounds, ..) = controller_rounds(&lock, &mut api, &mut m, "test");
    assert_eq!(rounds, ROUNDS_PER_WAKE, "busy controllers run a full batch");
    // A request that starts waiting during the third round runs after it.
    let mut m = busy(3);
    let (rounds, changed, _) = controller_rounds(&lock, &mut api, &mut m, "test");
    assert_eq!((rounds, changed), (3, 3));
    // One that waits already, behind another cluster's loop, runs first.
    let (rounds, changed, _) = controller_rounds(&lock, &mut api, &mut m, "test");
    assert_eq!((rounds, changed), (0, 0));
}
