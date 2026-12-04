//! The admission webhook client (ADR 0028): POSTs the core's
//! `AdmissionReview`s over HTTPS (HTTP/1.1, `tokio-rustls`) with the
//! webhook's `caBundle` as the only roots, outside the API lock.

use std::net::SocketAddr;
use std::sync::Arc;

use axum::body::Body;
use axum::http::{Request, header};
use hyper_util::rt::TokioIo;
use kubemu_api::{CallResult, WebhookCall};
use rustls_pki_types::pem::PemObject;
use rustls_pki_types::{CertificateDer, ServerName};

/// Largest webhook response read.
const MAX_RESPONSE: usize = 16 << 20;

/// Makes `calls` concurrently; results in the same order.
pub(crate) async fn call_all(calls: &[WebhookCall]) -> Vec<CallResult> {
    futures_util::future::join_all(calls.iter().map(call)).await
}

/// One call within its timeout. Failures read as Go's client words them.
pub(crate) async fn call(c: &WebhookCall) -> CallResult {
    match tokio::time::timeout(c.timeout, attempt(c)).await {
        Ok(Ok(body)) => CallResult::Response(body),
        Ok(Err(Failure::Transport(e))) => CallResult::Failed(format!("Post {:?}: {e}", c.url)),
        Ok(Err(Failure::Status(e))) => CallResult::Failed(e),
        Err(_) => CallResult::Failed(format!("Post {:?}: context deadline exceeded", c.url)),
    }
}

enum Failure {
    /// Before a response: dial, TLS, the connection (a `url.Error`).
    Transport(String),
    /// A response other than 2xx (a `StatusError`).
    Status(String),
}

fn transport(e: impl std::fmt::Display) -> Failure {
    Failure::Transport(e.to_string())
}

async fn attempt(c: &WebhookCall) -> Result<Vec<u8>, Failure> {
    let addr: SocketAddr = c.address.parse().map_err(|_| {
        // No resolver for webhook URLs with host names yet (issue #37).
        Failure::Transport(format!("dial tcp: lookup {}: no such host", c.server_name))
    })?;
    let mut roots = rustls::RootCertStore::empty();
    for cert in CertificateDer::pem_slice_iter(&c.ca_bundle).flatten() {
        let _ = roots.add(cert);
    }
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let mut cfg = rustls::ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .map_err(transport)?
        .with_root_certificates(roots)
        .with_no_client_auth();
    cfg.alpn_protocols = vec![b"http/1.1".to_vec()];
    let name = ServerName::try_from(c.server_name.clone()).map_err(transport)?;
    let timeout = c.timeout;
    let tcp = tokio::task::spawn_blocking(move || {
        kubemu_env_real::net::connect_tcp_timeout(addr, timeout)
    })
    .await
    .map_err(transport)?
    .map_err(|e| Failure::Transport(format!("dial tcp {addr}: {e}")))?;
    let tcp = tokio::net::TcpStream::from_std(tcp).map_err(transport)?;
    let tls = tokio_rustls::TlsConnector::from(Arc::new(cfg))
        .connect(name, tcp)
        .await
        .map_err(|e| Failure::Transport(format!("tls: failed to verify certificate: {e}")))?;
    let (mut sender, conn) = hyper::client::conn::http1::handshake(TokioIo::new(tls))
        .await
        .map_err(transport)?;
    tokio::spawn(conn);
    let rest = c.url.strip_prefix("https://").unwrap_or(&c.url);
    let (authority, path) = rest.split_at(rest.find(['/', '?']).unwrap_or(rest.len()));
    let path = match path {
        "" => "/".to_owned(),
        p if p.starts_with('?') => format!("/{p}"),
        p => p.to_owned(),
    };
    let req = Request::post(path)
        .header(header::HOST, authority)
        .header(header::CONTENT_TYPE, "application/json")
        .header(header::ACCEPT, "application/json, */*")
        .body(Body::from(c.review.to_string()))
        .map_err(transport)?;
    let resp = sender.send_request(req).await.map_err(transport)?;
    let status = resp.status();
    let body = axum::body::to_bytes(Body::new(resp.into_body()), MAX_RESPONSE)
        .await
        .map_err(transport)?;
    if !status.is_success() {
        let message = serde_json::from_slice::<serde_json::Value>(&body)
            .ok()
            .and_then(|v| v["message"].as_str().map(str::to_owned))
            .filter(|m| !m.is_empty());
        return Err(Failure::Status(message.unwrap_or_else(|| {
            format!(
                "the server responded with the status code {} but did not return more information",
                status.as_u16()
            )
        })));
    }
    Ok(body.to_vec())
}
