//! The admission webhook client (ADR 0028): POSTs the core's
//! `AdmissionReview`s over HTTPS (HTTP/1.1, `tokio-rustls`) with the
//! webhook's `caBundle` as the only roots, outside the API lock, from the
//! cluster's network namespace (ADR 0032), where Service IPs are.

use std::net::SocketAddr;
use std::sync::Arc;

use axum::body::Body;
use axum::http::{Request, header};
use hyper_util::rt::TokioIo;
use kubemu_api::{CallResult, WebhookCall};
use kubemu_env_real::net::Dialer;
use rustls_pki_types::pem::PemObject;
use rustls_pki_types::{CertificateDer, ServerName};

/// Largest webhook response read.
const MAX_RESPONSE: usize = 16 << 20;

/// Makes `calls` concurrently; results in the same order.
pub(crate) async fn call_all(dialer: &Arc<dyn Dialer>, calls: &[WebhookCall]) -> Vec<CallResult> {
    futures_util::future::join_all(calls.iter().map(|c| call(dialer, c))).await
}

/// One call within its timeout. Failures read as Go's client words them.
pub(crate) async fn call(dialer: &Arc<dyn Dialer>, c: &WebhookCall) -> CallResult {
    match tokio::time::timeout(c.timeout, attempt(dialer, c)).await {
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

async fn attempt(dialer: &Arc<dyn Dialer>, c: &WebhookCall) -> Result<Vec<u8>, Failure> {
    let addr: SocketAddr = c.address.parse().map_err(|_| {
        // No resolver for webhook URLs with host names yet (issue #37).
        Failure::Transport(format!("dial tcp: lookup {}: no such host", c.server_name))
    })?;
    let bundle: Vec<CertificateDer<'static>> = CertificateDer::pem_slice_iter(&c.ca_bundle)
        .flatten()
        .collect();
    let mut roots = rustls::RootCertStore::empty();
    for cert in &bundle {
        let _ = roots.add(cert.clone());
    }
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    // An empty or CA-less bundle still builds a verifier that refuses
    // everything but an identical leaf.
    let webpki = rustls::client::WebPkiServerVerifier::builder_with_provider(
        Arc::new(roots),
        Arc::clone(&provider),
    )
    .build()
    .ok();
    let verifier = Arc::new(BundleVerifier {
        webpki,
        bundle,
        provider: Arc::clone(&provider),
    });
    let mut cfg = rustls::ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .map_err(transport)?
        .dangerous()
        .with_custom_certificate_verifier(verifier)
        .with_no_client_auth();
    cfg.alpn_protocols = vec![b"http/1.1".to_vec()];
    let name = ServerName::try_from(c.server_name.clone()).map_err(transport)?;
    let timeout = c.timeout;
    let dialer = Arc::clone(dialer);
    let tcp = tokio::task::spawn_blocking(move || dialer.connect_tcp_timeout(addr, timeout))
        .await
        .map_err(transport)?
        .map_err(|e| Failure::Transport(format!("dial tcp {addr}: {e}")))?;
    let tcp = tokio::net::TcpStream::from_std(tcp).map_err(transport)?;
    let tls = tokio_rustls::TlsConnector::from(Arc::new(cfg))
        .connect(name, tcp)
        .await
        .map_err(|e| Failure::Transport(handshake_error(e)))?;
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

/// A handshake failure as Go's `crypto/tls` and `net` word it.
fn handshake_error(e: std::io::Error) -> String {
    use rustls::{CertificateError, Error};
    let tls = e.get_ref().and_then(|i| i.downcast_ref::<Error>()).cloned();
    match (e.kind(), tls) {
        (_, Some(Error::InvalidCertificate(c))) => {
            let why = match c {
                // Go says this also when a candidate root's signature fails.
                CertificateError::UnknownIssuer
                | CertificateError::BadSignature
                | CertificateError::UnsupportedSignatureAlgorithmContext { .. }
                | CertificateError::UnsupportedSignatureAlgorithmForPublicKeyContext { .. } => {
                    "certificate signed by unknown authority".into()
                }
                CertificateError::Expired
                | CertificateError::ExpiredContext { .. }
                | CertificateError::NotValidYet
                | CertificateError::NotValidYetContext { .. } => {
                    "certificate has expired or is not yet valid".into()
                }
                CertificateError::NotValidForName
                | CertificateError::NotValidForNameContext { .. } => {
                    "certificate is not valid for the server name".into()
                }
                other => format!("{other:?}"),
            };
            format!("tls: failed to verify certificate: x509: {why}")
        }
        (_, Some(Error::AlertReceived(a))) => format!("remote error: tls: {a:?}"),
        (_, Some(other)) => format!("tls: {other}"),
        (std::io::ErrorKind::UnexpectedEof, None) => "EOF".into(),
        (std::io::ErrorKind::ConnectionReset, None) => "read: connection reset by peer".into(),
        (_, None) => e.to_string(),
    }
}

/// The webhook's `caBundle` as roots, after Go's `crypto/x509` rule that
/// a bundle certificate identical to the served leaf is a chain of one
/// (`Certificate.Verify` checks `opts.Roots.contains(c)` first); its
/// validity period and name are still checked. CloudNativePG puts its serving certificate
/// itself in `caBundle` (ADR 0031).
#[derive(Debug)]
struct BundleVerifier {
    webpki: Option<Arc<rustls::client::WebPkiServerVerifier>>,
    bundle: Vec<CertificateDer<'static>>,
    provider: Arc<rustls::crypto::CryptoProvider>,
}

impl BundleVerifier {
    /// The leaf is in the bundle: valid now and for `name`.
    fn identical_leaf(
        &self,
        leaf: &CertificateDer<'_>,
        name: &ServerName<'_>,
        now: rustls_pki_types::UnixTime,
    ) -> Result<rustls::client::danger::ServerCertVerified, rustls::Error> {
        use rustls::{CertificateError, Error};
        use x509_cert::der::Decode;
        let cert = x509_cert::Certificate::from_der(leaf)
            .map_err(|_| Error::InvalidCertificate(CertificateError::BadEncoding))?;
        let validity = cert.tbs_certificate().validity();
        let now = now.as_secs();
        if now < validity.not_before.to_unix_duration().as_secs() {
            return Err(Error::InvalidCertificate(CertificateError::NotValidYet));
        }
        if now > validity.not_after.to_unix_duration().as_secs() {
            return Err(Error::InvalidCertificate(CertificateError::Expired));
        }
        rustls::client::verify_server_name(
            &rustls::server::ParsedCertificate::try_from(leaf)?,
            name,
        )?;
        Ok(rustls::client::danger::ServerCertVerified::assertion())
    }
}

impl rustls::client::danger::ServerCertVerifier for BundleVerifier {
    fn verify_server_cert(
        &self,
        leaf: &CertificateDer<'_>,
        intermediates: &[CertificateDer<'_>],
        name: &ServerName<'_>,
        ocsp: &[u8],
        now: rustls_pki_types::UnixTime,
    ) -> Result<rustls::client::danger::ServerCertVerified, rustls::Error> {
        // Go checks for the leaf among the roots before building chains.
        if self.bundle.iter().any(|c| c.as_ref() == leaf.as_ref()) {
            return self.identical_leaf(leaf, name, now);
        }
        match &self.webpki {
            Some(v) => v.verify_server_cert(leaf, intermediates, name, ocsp, now),
            None => Err(rustls::Error::InvalidCertificate(
                rustls::CertificateError::UnknownIssuer,
            )),
        }
    }

    fn verify_tls12_signature(
        &self,
        msg: &[u8],
        cert: &CertificateDer<'_>,
        dss: &rustls::DigitallySignedStruct,
    ) -> Result<rustls::client::danger::HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls12_signature(
            msg,
            cert,
            dss,
            &self.provider.signature_verification_algorithms,
        )
    }

    fn verify_tls13_signature(
        &self,
        msg: &[u8],
        cert: &CertificateDer<'_>,
        dss: &rustls::DigitallySignedStruct,
    ) -> Result<rustls::client::danger::HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls13_signature(
            msg,
            cert,
            dss,
            &self.provider.signature_verification_algorithms,
        )
    }

    fn supported_verify_schemes(&self) -> Vec<rustls::SignatureScheme> {
        self.provider
            .signature_verification_algorithms
            .supported_schemes()
    }
}
