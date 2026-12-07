//! The proxy against real sockets on loopback: routing by host and path,
//! TLS by SNI, kubemu's own answers, and the sim mode's 503s.

use super::*;
use kubemu_ingress::Objects;
use serde_json::{Value, json};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

const CA: &[u8] = include_bytes!("testdata/ca.crt");

fn b64(data: &[u8]) -> String {
    const A: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for c in data.chunks(3) {
        let n = (c[0] as u32) << 16
            | (*c.get(1).unwrap_or(&0) as u32) << 8
            | *c.get(2).unwrap_or(&0) as u32;
        for i in 0..4 {
            out.push(if i <= c.len() {
                A[(n >> (18 - 6 * i) & 63) as usize] as char
            } else {
                '='
            });
        }
    }
    out
}

fn secret(name: &str, crt: &[u8], key: &[u8]) -> Value {
    json!({
        "metadata": {"namespace": "d", "name": name, "uid": name, "resourceVersion": "1"},
        "type": "kubernetes.io/tls",
        "data": {"tls.crt": b64(crt), "tls.key": b64(key)},
    })
}

/// A backend on loopback answering `<name> <path> <x-forwarded-proto>`.
fn backend(name: &'static str) -> u16 {
    let l = kubemu_env_real::net::bind_tcp("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    let l = tokio::net::TcpListener::from_std(l.into_std()).unwrap();
    tokio::spawn(async move {
        while let Ok((mut s, _)) = l.accept().await {
            tokio::spawn(async move {
                let mut req = Vec::new();
                let mut buf = [0u8; 1024];
                while !req.windows(4).any(|w| w == b"\r\n\r\n") {
                    match s.read(&mut buf).await {
                        Ok(0) | Err(_) => return,
                        Ok(n) => req.extend_from_slice(&buf[..n]),
                    }
                }
                let req = String::from_utf8_lossy(&req).to_ascii_lowercase();
                let path = req.split_whitespace().nth(1).unwrap_or("").to_owned();
                let proto = req
                    .lines()
                    .find_map(|l| l.strip_prefix("x-forwarded-proto: "))
                    .unwrap_or("-")
                    .trim()
                    .to_owned();
                let body = format!("{name} {path} {proto}");
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = s.write_all(resp.as_bytes()).await;
            });
        }
    });
    port
}

fn svc(name: &str, port: u16) -> (Value, Value) {
    (
        json!({"metadata": {"namespace": "d", "name": name},
               "spec": {"ports": [{"port": 80, "protocol": "TCP"}]}}),
        json!({"metadata": {"namespace": "d", "name": format!("{name}-x"),
                            "labels": {"kubernetes.io/service-name": name}},
               "addressType": "IPv4",
               "ports": [{"name": "", "port": port, "protocol": "TCP"}],
               "endpoints": [{"addresses": ["127.0.0.1"], "conditions": {"ready": true}}]}),
    )
}

fn table(api: u16, web: u16) -> Table {
    let class = json!({"metadata": {"name": "kubemu",
        "annotations": {kubemu_ingress::DEFAULT_CLASS_ANNOTATION: "true"}},
        "spec": {"controller": kubemu_ingress::CONTROLLER}});
    let path = |p: &str, s: &str| {
        json!({"path": p, "pathType": "Prefix",
               "backend": {"service": {"name": s, "port": {"number": 80}}}})
    };
    let ing = json!({
        "metadata": {"namespace": "d", "name": "i", "creationTimestamp": "t"},
        "spec": {
            "rules": [
                {"host": "a.example.test", "http": {"paths": [path("/api", "api"), path("/", "web")]}},
                {"host": "*.example.test", "http": {"paths": [path("/", "web")]}},
                {"host": "down.test", "http": {"paths": [path("/", "none")]}},
            ],
            "tls": [
                {"hosts": ["a.example.test"], "secretName": "a"},
                {"hosts": ["*.example.test"], "secretName": "wild"},
            ],
        },
    });
    let (sa, la) = svc("api", api);
    let (sw, lw) = svc("web", web);
    let (sn, mut ln) = svc("none", 1);
    ln["endpoints"] = json!([]);
    let secrets = [
        secret(
            "a",
            include_bytes!("testdata/a.crt"),
            include_bytes!("testdata/a.key"),
        ),
        secret(
            "wild",
            include_bytes!("testdata/wild.crt"),
            include_bytes!("testdata/wild.key"),
        ),
    ];
    Table::build(&Objects {
        ingresses: vec![&ing],
        classes: vec![&class],
        services: vec![&sa, &sw, &sn],
        slices: vec![&la, &lw, &ln],
        secrets: secrets.iter().collect(),
        ..Objects::default()
    })
}

/// The proxy's address, and the proxy: dropping it stops the listener.
fn proxy(dial: bool, t: &Table) -> (SocketAddr, IngressProxy) {
    proxy_with(dial, t, Faults::default())
}

fn proxy_with(dial: bool, t: &Table, faults: Faults) -> (SocketAddr, IngressProxy) {
    let l = kubemu_env_real::net::bind_tcp("127.0.0.1:0").unwrap();
    let addr = l.local_addr().unwrap();
    let (env, _) = kubemu_env_real::real_env(Some(1));
    let dialer = dial.then(|| std::sync::Arc::new(kubemu_env_real::net::Host) as _);
    let mut p = start(env, l, dialer, faults, &Handle::current()).unwrap();
    p.apply(t);
    (addr, p)
}

async fn exchange<S: AsyncRead + AsyncWrite + Unpin>(mut s: S, host: &str, path: &str) -> String {
    let req = format!("GET {path} HTTP/1.1\r\nHost: {host}\r\nConnection: close\r\n\r\n");
    s.write_all(req.as_bytes()).await.unwrap();
    let mut out = String::new();
    let _ = s.read_to_string(&mut out).await;
    out
}

fn connect(addr: SocketAddr) -> tokio::net::TcpStream {
    tokio::net::TcpStream::from_std(kubemu_env_real::net::connect_tcp(addr).unwrap()).unwrap()
}

async fn http(addr: SocketAddr, host: &str, path: &str) -> String {
    exchange(connect(addr), host, path).await
}

fn tls_client() -> tokio_rustls::TlsConnector {
    use rustls_pki_types::CertificateDer;
    use rustls_pki_types::pem::PemObject;
    let mut roots = rustls::RootCertStore::empty();
    for c in CertificateDer::pem_slice_iter(CA) {
        roots.add(c.unwrap()).unwrap();
    }
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let cfg = rustls::ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .unwrap()
        .with_root_certificates(roots)
        .with_no_client_auth();
    tokio_rustls::TlsConnector::from(Arc::new(cfg))
}

async fn https(addr: SocketAddr, sni: &str, path: &str) -> std::io::Result<String> {
    let name = rustls_pki_types::ServerName::try_from(sni.to_owned()).unwrap();
    let s = tls_client().connect(name, connect(addr)).await?;
    Ok(exchange(s, sni, path).await)
}

#[tokio::test(flavor = "multi_thread")]
async fn routes_by_host_and_path_over_http_and_tls_on_one_port() {
    let (api, web) = (backend("api"), backend("web"));
    let (addr, _proxy) = proxy(true, &table(api, web));

    let r = http(addr, "A.Example.Test:8080", "/api/v1?x=1").await;
    assert!(r.starts_with("HTTP/1.1 200"), "{r}");
    assert!(r.ends_with("api /api/v1?x=1 http"), "{r}");
    assert!(
        r.to_ascii_lowercase()
            .contains("x-kubemu-backend: d/api:80"),
        "{r}"
    );
    assert!(
        http(addr, "a.example.test", "/apix")
            .await
            .ends_with("web /apix http")
    );
    assert!(
        http(addr, "b.example.test", "/api")
            .await
            .ends_with("web /api http")
    );

    let r = http(addr, "other.test", "/").await;
    assert!(r.starts_with("HTTP/1.1 404"), "{r}");
    let r = http(addr, "down.test", "/").await;
    assert!(r.starts_with("HTTP/1.1 503"), "{r}");
    assert!(r.contains("no ready endpoints"), "{r}");

    // TLS on the same port: the exact certificate, then the wildcard
    // (each verified against the test CA for its name).
    let r = https(addr, "a.example.test", "/api").await.unwrap();
    assert!(r.ends_with("api /api https"), "{r}");
    let r = https(addr, "b.example.test", "/").await.unwrap();
    assert!(r.ends_with("web / https"), "{r}");
    // No certificate for the name: the handshake fails.
    assert!(https(addr, "other.test", "/").await.is_err());
}

#[tokio::test(flavor = "multi_thread")]
async fn simulated_pods_answer_503_naming_the_route() {
    let (addr, _proxy) = proxy(false, &table(1, 2));
    let r = http(addr, "a.example.test", "/api").await;
    assert!(r.starts_with("HTTP/1.1 503"), "{r}");
    let lower = r.to_ascii_lowercase();
    assert!(lower.contains("x-kubemu-ingress: d/i"), "{r}");
    assert!(lower.contains("x-kubemu-backend: d/api:80"), "{r}");
    assert!(r.contains("would proxy to d/api:80 at 127.0.0.1:1"), "{r}");
    let r = https(addr, "b.example.test", "/").await.unwrap();
    assert!(r.contains("would proxy to d/web:80 at 127.0.0.1:2"), "{r}");
}

/// ADR 0034: faults per request by host, decided after routing.
#[tokio::test(flavor = "multi_thread")]
async fn faults_by_host() {
    let (api, web) = (backend("api"), backend("web"));
    let faults = Faults::default();
    let (env, _) = kubemu_env_real::real_env(Some(1));
    let schedule = json!({"generators": [
        {"fault": "refuse", "target": {"host": "a.example.test"}},
        {"fault": "connection-reset", "target": {"host": "b.example.test"}},
        {"fault": "latency", "delay": "300ms", "target": {"host": "c.example.test"}},
    ]});
    faults.apply(kubemu_faults::FaultSchedule::new(env.clone(), &schedule).unwrap());
    let (addr, _proxy) = proxy_with(true, &table(api, web), faults.clone());

    let r = http(addr, "a.example.test", "/api").await;
    assert!(r.starts_with("HTTP/1.1 502"), "{r}");
    assert!(r.contains("kubemu fault injected"), "{r}");
    assert_eq!(
        http(addr, "b.example.test", "/").await,
        "",
        "closed unanswered"
    );
    let t0 = env.clock.now();
    let r = http(addr, "c.example.test", "/").await;
    assert!(r.ends_with("web / http"), "{r}");
    assert!(env.clock.now().saturating_since(t0) >= Duration::from_millis(300));
    // Hosts without a rule get their 404 undecided.
    assert!(
        http(addr, "other.test", "/")
            .await
            .starts_with("HTTP/1.1 404")
    );
    let log: Vec<String> = faults
        .log()
        .iter()
        .map(|i| i.logged().to_string())
        .collect();
    assert_eq!(
        log,
        [
            "ingress a.example.test #0: refuse",
            "ingress b.example.test #0: connection-reset afterBytes=0 direction=any",
            "ingress c.example.test #0: latency delay=300ms",
        ]
    );
}
