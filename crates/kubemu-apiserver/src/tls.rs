//! The API server's TLS (ADR 0027): the cluster's serving certificate from
//! its PKI, looked up on every handshake so a reissued one (new addresses,
//! `Api::cover_addresses`) is served without a restart. TLS 1.2 and 1.3,
//! ALPN `http/1.1` only, no client certificates.

use std::sync::{Arc, Mutex};

use rustls::server::{ClientHello, ResolvesServerCert};
use rustls::sign::CertifiedKey;
use rustls_pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer};

use crate::Shared;

pub(crate) fn acceptor(shared: Arc<Shared>) -> std::io::Result<tokio_rustls::TlsAcceptor> {
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let mut cfg = rustls::ServerConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .map_err(std::io::Error::other)?
        .with_no_client_auth()
        .with_cert_resolver(Arc::new(Resolver {
            shared,
            cached: Mutex::default(),
        }));
    cfg.alpn_protocols = vec![b"http/1.1".to_vec()];
    Ok(tokio_rustls::TlsAcceptor::from(Arc::new(cfg)))
}

#[derive(Debug)]
struct Resolver {
    shared: Arc<Shared>,
    /// The last serving chain's leaf and its key, ready for rustls.
    cached: Mutex<Option<(Vec<u8>, Arc<CertifiedKey>)>>,
}

impl ResolvesServerCert for Resolver {
    fn resolve(&self, _hello: ClientHello<'_>) -> Option<Arc<CertifiedKey>> {
        let serving = self.shared.serving()?;
        let mut cached = self.cached.lock().ok()?;
        if let Some((leaf, k)) = cached.as_ref()
            && Some(leaf) == serving.chain.first()
        {
            return Some(Arc::clone(k));
        }
        let key = PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(serving.key.clone()));
        let signer = rustls::crypto::ring::sign::any_supported_type(&key).ok()?;
        let chain = serving
            .chain
            .iter()
            .map(|c| CertificateDer::from(c.clone()))
            .collect();
        let k = Arc::new(CertifiedKey::new(chain, signer));
        *cached = Some((serving.chain.first()?.clone(), Arc::clone(&k)));
        Some(k)
    }
}
