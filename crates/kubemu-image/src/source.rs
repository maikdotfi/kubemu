//! Where images come from (shell): a registry over HTTPS, or an OCI image
//! layout directory (air-gapped preloads, test fixtures).

use std::collections::BTreeMap;
use std::io::{self, Read};
use std::net::IpAddr;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use kubemu_env_real::net::Dialer;
use kubemu_env_real::{fs, http};
use serde_json::Value;

use crate::auth::{self, Challenge, Credentials};
use crate::digest::Digest;
use crate::hosts::{self, Cidr, Insecure};
use crate::manifest::{self, MAX_MANIFEST_BYTES};
use crate::reference::Reference;

/// A manifest or index as fetched, before parsing.
#[derive(Debug)]
pub struct Fetched {
    pub bytes: Vec<u8>,
    pub content_type: Option<String>,
    /// Digest of `bytes`; checked against the reference when it is pinned.
    pub digest: Digest,
}

/// Fetches manifests and blobs of one image's repository.
pub trait Source: Send + Sync {
    /// `reference` is a tag or a digest (`Reference::manifest_ref`).
    fn manifest(
        &self,
        image: &Reference,
        reference: &str,
        creds: Option<&Credentials>,
    ) -> Result<Fetched, String>;
    /// A blob's raw bytes; the caller checks size and digest.
    fn blob(
        &self,
        image: &Reference,
        digest: &Digest,
        creds: Option<&Credentials>,
    ) -> Result<Box<dyn Read + Send>, String>;
}

fn read_limited(r: impl Read, limit: u64) -> io::Result<Vec<u8>> {
    let mut buf = Vec::new();
    r.take(limit + 1).read_to_end(&mut buf)?;
    if buf.len() as u64 > limit {
        return Err(io::Error::other(format!(
            "document larger than {limit} bytes"
        )));
    }
    Ok(buf)
}

fn check_pinned(reference: &str, digest: &Digest) -> Result<(), String> {
    match Digest::parse(reference) {
        Ok(want) if &want != digest => {
            Err(format!("manifest digest {digest} does not match {want}"))
        }
        _ => Ok(()),
    }
}

/// An OCI image layout directory (`oci-layout`, `index.json`,
/// `blobs/sha256/`), as `skopeo copy oci:` or `docker buildx --output
/// type=oci` write. Tags come from `org.opencontainers.image.ref.name`
/// annotations in `index.json`, matched against the reference's tag; a
/// digest reference reads the blob directly. The repository is ignored.
#[derive(Debug)]
pub struct OciLayout {
    root: PathBuf,
}

impl OciLayout {
    pub fn open(root: impl Into<PathBuf>) -> Result<Self, String> {
        let root = root.into();
        let layout = fs::read(&root.join("oci-layout"))
            .map_err(|e| format!("{}: not an OCI layout: {e}", root.display()))?;
        let v: Value = serde_json::from_slice(&layout).map_err(|e| e.to_string())?;
        if v.get("imageLayoutVersion").and_then(Value::as_str) != Some("1.0.0") {
            return Err(format!(
                "{}: unsupported OCI layout version",
                root.display()
            ));
        }
        Ok(Self { root })
    }

    fn blob_path(&self, d: &Digest) -> PathBuf {
        self.root.join("blobs/sha256").join(d.hex())
    }
}

impl Source for OciLayout {
    fn manifest(
        &self,
        _image: &Reference,
        reference: &str,
        _creds: Option<&Credentials>,
    ) -> Result<Fetched, String> {
        let digest = match Digest::parse(reference) {
            Ok(d) => d,
            Err(_) => {
                let index = fs::read(&self.root.join("index.json")).map_err(|e| e.to_string())?;
                let v: Value = serde_json::from_slice(&index).map_err(|e| e.to_string())?;
                let found = v
                    .get("manifests")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                    .find(|m| {
                        m.pointer("/annotations/org.opencontainers.image.ref.name")
                            .and_then(Value::as_str)
                            == Some(reference)
                    })
                    .and_then(|m| m.get("digest").and_then(Value::as_str))
                    .ok_or_else(|| {
                        format!("{}: no image tagged {reference:?}", self.root.display())
                    })?;
                Digest::parse(found)?
            }
        };
        let f =
            fs::open(&self.blob_path(&digest)).map_err(|e| format!("manifest {digest}: {e}"))?;
        let bytes = read_limited(f, MAX_MANIFEST_BYTES).map_err(|e| e.to_string())?;
        let actual = Digest::of(&bytes);
        if actual != digest {
            return Err(format!("manifest blob {digest} has digest {actual}"));
        }
        Ok(Fetched {
            bytes,
            content_type: None,
            digest,
        })
    }

    fn blob(
        &self,
        _image: &Reference,
        digest: &Digest,
        _creds: Option<&Credentials>,
    ) -> Result<Box<dyn Read + Send>, String> {
        let f = fs::open(&self.blob_path(digest)).map_err(|e| format!("blob {digest}: {e}"))?;
        Ok(Box::new(f))
    }
}

/// A registry client (OCI distribution spec, pull only). Anonymous, Basic
/// and bearer-token auth; tokens are cached per repository and user, and
/// refetched on a 401. Blocking: run it off the async runtime.
#[derive(Debug)]
pub struct Registry {
    client: http::Client,
    /// Registries that speak plain HTTP besides loopback ones.
    insecure: Vec<Insecure>,
    /// Whether `kubemu up --insecure-registry` configures this client, so
    /// a plain-HTTP hint can suggest it.
    up: bool,
    /// `Authorization` header per `registry/repository` and user.
    tokens: Mutex<BTreeMap<(String, String), String>>,
}

const USER_AGENT: &str = concat!("kubemu/", env!("CARGO_PKG_VERSION"));

impl Registry {
    /// Dials every registry from the host.
    pub fn new() -> Self {
        Self {
            client: http::Client::new(USER_AGENT, None),
            insecure: Vec::new(),
            up: false,
            tokens: Mutex::default(),
        }
    }

    /// A cluster's client (ADR 0043): registries at literal IPs in the
    /// cluster's networks (`cluster`, its pod and Service CIDRs) are dialed
    /// with `dialer`, from the cluster's network namespace, and those
    /// `insecure` matches speak plain HTTP.
    pub fn in_cluster(
        dialer: Arc<dyn Dialer>,
        cluster: Vec<Cidr>,
        insecure: Vec<Insecure>,
    ) -> Self {
        let route = http::Route {
            dialer,
            through: Box::new(move |ip| hosts::in_cluster(ip, &cluster)),
        };
        Self {
            client: http::Client::new(USER_AGENT, Some(route)),
            insecure,
            up: true,
            tokens: Mutex::default(),
        }
    }

    /// GET with auth: tries the cached authorization, answers one challenge,
    /// retries once.
    fn get(
        &self,
        image: &Reference,
        url: &str,
        accept: Option<&str>,
        creds: Option<&Credentials>,
    ) -> Result<http::Response, String> {
        let key = (
            format!("{}/{}", image.registry, image.repository),
            creds.map(|c| c.username.clone()).unwrap_or_default(),
        );
        let cached = self.tokens.lock().expect("token cache").get(&key).cloned();
        let mut authz = cached;
        for attempt in 0..2 {
            let mut headers = Vec::new();
            if let Some(a) = &authz {
                headers.push(("Authorization", a.as_str()));
            }
            if let Some(a) = accept {
                headers.push(("Accept", a));
            }
            let res = self.client.get(url, &headers).map_err(|e| {
                let hint = if http::plain_http_reply(&e) {
                    self.plain_http_hint(&image.registry)
                } else {
                    String::new()
                };
                format!("GET {url}: {e}{hint}")
            })?;
            if res.status != 401 || attempt == 1 {
                return Ok(res);
            }
            let challenge = res
                .headers
                .iter()
                .filter(|(k, _)| k == "www-authenticate")
                .find_map(|(_, v)| auth::parse_challenge(v))
                .ok_or_else(|| format!("GET {url}: 401 without a usable challenge"))?;
            let next = match challenge {
                Challenge::Basic => creds
                    .ok_or_else(|| format!("{}: needs credentials", image.registry))?
                    .basic_header(),
                Challenge::Bearer { realm, service } => {
                    let token_url = auth::token_url(&realm, service.as_deref(), &image.repository);
                    let basic = creds.map(Credentials::basic_header);
                    let headers: Vec<(&str, &str)> = basic
                        .iter()
                        .map(|b| ("Authorization", b.as_str()))
                        .collect();
                    let res = self
                        .client
                        .get(&token_url, &headers)
                        .map_err(|e| format!("token {token_url}: {e}"))?;
                    let status = res.status;
                    let body = read_limited(res.body, 1 << 20).map_err(|e| e.to_string())?;
                    if status != 200 {
                        return Err(format!(
                            "token {token_url}: HTTP {status}: {}",
                            String::from_utf8_lossy(&body).trim()
                        ));
                    }
                    format!("Bearer {}", auth::parse_token_response(&body)?)
                }
            };
            self.tokens
                .lock()
                .expect("token cache")
                .insert(key.clone(), next.clone());
            authz = Some(next);
        }
        unreachable!("the second attempt returns")
    }

    /// Why an HTTPS GET failed when the registry answered in plain HTTP.
    /// Only a hint: ADR 0043 rules out falling back to HTTP.
    fn plain_http_hint(&self, registry: &str) -> String {
        if !self.up {
            return " (the registry seems to speak plain HTTP; only localhost and 127.* \
                    registries are pulled over plain HTTP)"
                .into();
        }
        let or_cidr = if matches!(hosts::host_ip(registry), Some(IpAddr::V4(_))) {
            " or a CIDR covering it"
        } else {
            ""
        };
        format!(
            " (the registry seems to speak plain HTTP; start kubemu up with \
             --insecure-registry {registry}{or_cidr})"
        )
    }

    fn error(url: &str, res: http::Response) -> String {
        let status = res.status;
        let body = read_limited(res.body, 64 * 1024).unwrap_or_default();
        format!(
            "GET {url}: HTTP {status}: {}",
            String::from_utf8_lossy(&body).trim()
        )
    }
}

impl Default for Registry {
    fn default() -> Self {
        Self::new()
    }
}

impl Source for Registry {
    fn manifest(
        &self,
        image: &Reference,
        reference: &str,
        creds: Option<&Credentials>,
    ) -> Result<Fetched, String> {
        let url = format!(
            "{}/v2/{}/manifests/{reference}",
            image.api_base(&self.insecure),
            image.repository
        );
        let res = self.get(image, &url, Some(manifest::ACCEPT), creds)?;
        if res.status != 200 {
            return Err(Self::error(&url, res));
        }
        let content_type = res
            .headers
            .iter()
            .find(|(k, _)| k == "content-type")
            .map(|(_, v)| v.clone());
        let bytes =
            read_limited(res.body, MAX_MANIFEST_BYTES).map_err(|e| format!("GET {url}: {e}"))?;
        let digest = Digest::of(&bytes);
        check_pinned(reference, &digest)?;
        Ok(Fetched {
            bytes,
            content_type,
            digest,
        })
    }

    fn blob(
        &self,
        image: &Reference,
        digest: &Digest,
        creds: Option<&Credentials>,
    ) -> Result<Box<dyn Read + Send>, String> {
        let url = format!(
            "{}/v2/{}/blobs/{digest}",
            image.api_base(&self.insecure),
            image.repository
        );
        let res = self.get(image, &url, None, creds)?;
        if res.status != 200 {
            return Err(Self::error(&url, res));
        }
        Ok(res.body)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Only `kubemu up` has `--insecure-registry`; a CIDR matches literal
    /// IPs only.
    #[test]
    fn plain_http_hint_suggests_the_flag_only_where_it_exists() {
        let up = Registry::in_cluster(Arc::new(kubemu_env_real::net::Host), vec![], vec![]);
        assert!(
            up.plain_http_hint("10.128.0.50:5000")
                .ends_with("--insecure-registry 10.128.0.50:5000 or a CIDR covering it)")
        );
        assert!(
            up.plain_http_hint("myreg:5000")
                .ends_with("--insecure-registry myreg:5000)")
        );
        let hint = Registry::new().plain_http_hint("10.128.0.50:5000");
        assert!(hint.contains("plain HTTP"), "{hint}");
        assert!(!hint.contains("--insecure-registry"), "{hint}");
    }
}
