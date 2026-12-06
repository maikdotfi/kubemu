//! A cluster's PKI (ADR 0027): its CA, the API server's serving
//! certificate, and the ServiceAccount signing key, all ECDSA P-256.
//!
//! Keys are scalars drawn from `Env::rng` and certificates are dated by
//! `Env::clock.wall()`, and ECDSA signs with RFC 6979 nonces, so a seed
//! reproduces a cluster's whole PKI. That is deliberate: kubemu is a test
//! tool and requests without credentials are cluster-admin (ADR 0027), so
//! the keys protect nothing a seed should hide.

use std::fmt;
use std::net::IpAddr;
use std::str::FromStr;
use std::time::Duration;

use kubemu_env::Env;
use p256::ecdsa::signature::{Signer, Verifier};
use p256::ecdsa::{DerSignature, Signature, SigningKey, VerifyingKey};
use p256::pkcs8::EncodePrivateKey;
use sha2::{Digest, Sha256};
use x509_cert::builder::profile::BuilderProfile;
use x509_cert::builder::{Builder, CertificateBuilder};
use x509_cert::certificate::TbsCertificate;
use x509_cert::der::asn1::{Ia5String, OctetString};
use x509_cert::der::{DateTime, Encode};
use x509_cert::ext::Extension;
use x509_cert::ext::pkix::name::GeneralName;
use x509_cert::ext::pkix::{
    AuthorityKeyIdentifier, BasicConstraints, ExtendedKeyUsage, KeyUsage, KeyUsages,
    SubjectAltName, SubjectKeyIdentifier,
};
use x509_cert::name::Name;
use x509_cert::serial_number::SerialNumber;
use x509_cert::spki::{SubjectPublicKeyInfoOwned, SubjectPublicKeyInfoRef};
use x509_cert::time::{Time, Validity};

use crate::base64::encode_url;

/// The CA's lifetime, as kubeadm's.
const CA_VALIDITY: Duration = Duration::from_secs(10 * 365 * 24 * 3600);
/// The serving certificate's lifetime, as kubeadm's.
const SERVING_VALIDITY: Duration = Duration::from_secs(365 * 24 * 3600);
/// Certificates start this long before they are made, so a client whose
/// clock is a little behind the host's still accepts them.
const BACKDATE: Duration = Duration::from_secs(3600);

/// One cluster's keys and certificates. Cheap to clone: forks share
/// their parent's PKI (ADR 0027).
#[derive(Clone)]
pub struct Pki {
    ca_key: SigningKey,
    ca_name: Name,
    ca_der: Vec<u8>,
    ca_pem: String,
    sa_key: SigningKey,
    sa_kid: String,
    serving: Serving,
}

/// The API server's TLS identity: the leaf certificate and the CA, in DER,
/// and the leaf's key as PKCS#8 DER.
#[derive(Clone, PartialEq, Eq)]
pub struct Serving {
    pub chain: Vec<Vec<u8>>,
    pub key: Vec<u8>,
    /// The IP addresses in its subject alternative names.
    pub ips: Vec<IpAddr>,
}

impl fmt::Debug for Pki {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Pki")
            .field("sa_kid", &self.sa_kid)
            .finish_non_exhaustive()
    }
}

impl fmt::Debug for Serving {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Serving")
            .field("ips", &self.ips)
            .finish_non_exhaustive()
    }
}

/// A key from `Env::rng`: 32 random bytes, redrawn in the negligible case
/// that they are not a valid scalar.
fn key(env: &Env) -> SigningKey {
    loop {
        let mut b = [0u8; 32];
        for c in b.chunks_mut(8) {
            c.copy_from_slice(&env.rng.next_u64().to_be_bytes());
        }
        if let Ok(k) = SigningKey::from_slice(&b) {
            return k;
        }
    }
}

/// A positive 16-byte serial number from `Env::rng`.
fn serial(env: &Env) -> SerialNumber {
    let mut b = [0u8; 16];
    for c in b.chunks_mut(8) {
        c.copy_from_slice(&env.rng.next_u64().to_be_bytes());
    }
    b[0] = (b[0] & 0x7f) | 0x01;
    SerialNumber::new(&b).expect("16 bytes is a valid serial")
}

fn validity(env: &Env, lifetime: Duration) -> Validity {
    let now = Duration::from_secs(env.clock.wall().0 / 1_000_000_000);
    let start = now.saturating_sub(BACKDATE);
    let t =
        |d: Duration| Time::from(DateTime::from_unix_duration(d).expect("wall time is after 1970"));
    Validity::new(t(start), t(start + lifetime))
}

fn spki(k: &VerifyingKey) -> SubjectPublicKeyInfoOwned {
    SubjectPublicKeyInfoOwned::from_key(k).expect("P-256 keys encode")
}

/// A key identifier: the first 20 bytes of the SHA-256 of the public key.
fn key_id(spk: &SubjectPublicKeyInfoRef<'_>) -> OctetString {
    let h = Sha256::digest(spk.subject_public_key.raw_bytes());
    OctetString::new(&h[..20]).expect("20 bytes")
}

/// A profile that adds the extensions kubeadm's certificates carry.
struct Profile {
    subject: Name,
    issuer: Name,
    sans: Option<Vec<GeneralName>>,
}

impl BuilderProfile for Profile {
    fn get_issuer(&self, _subject: &Name) -> Name {
        self.issuer.clone()
    }

    fn get_subject(&self) -> Name {
        self.subject.clone()
    }

    fn build_extensions(
        &self,
        spk: SubjectPublicKeyInfoRef<'_>,
        issuer_spk: SubjectPublicKeyInfoRef<'_>,
        tbs: &TbsCertificate,
    ) -> x509_cert::builder::Result<Vec<Extension>> {
        use x509_cert::ext::ToExtension;
        let subject = tbs.subject();
        let none = Vec::new();
        let mut out = Vec::new();
        let ca = self.sans.is_none();
        out.push(
            BasicConstraints {
                ca,
                path_len_constraint: None,
            }
            .to_extension(subject, &none)?,
        );
        let usage = if ca {
            KeyUsages::DigitalSignature | KeyUsages::KeyCertSign | KeyUsages::CRLSign
        } else {
            KeyUsages::DigitalSignature.into()
        };
        out.push(KeyUsage(usage).to_extension(subject, &none)?);
        out.push(SubjectKeyIdentifier(key_id(&spk)).to_extension(subject, &none)?);
        if let Some(sans) = &self.sans {
            out.push(
                ExtendedKeyUsage(vec![x509_cert::der::oid::db::rfc5280::ID_KP_SERVER_AUTH])
                    .to_extension(subject, &none)?,
            );
            out.push(
                AuthorityKeyIdentifier {
                    key_identifier: Some(key_id(&issuer_spk)),
                    authority_cert_issuer: None,
                    authority_cert_serial_number: None,
                }
                .to_extension(subject, &none)?,
            );
            out.push(SubjectAltName(sans.clone()).to_extension(subject, &none)?);
        }
        Ok(out)
    }
}

fn sign(
    env: &Env,
    profile: Profile,
    lifetime: Duration,
    key: &VerifyingKey,
    issuer: &SigningKey,
) -> Vec<u8> {
    let b = CertificateBuilder::new(profile, serial(env), validity(env, lifetime), spki(key))
        .expect("certificate fields are valid");
    b.build::<_, DerSignature>(issuer)
        .expect("signing cannot fail")
        .to_der()
        .expect("certificates encode")
}

/// The names the serving certificate covers besides its IPs, as
/// kube-apiserver's: the `kubernetes` Service's DNS names and localhost.
fn dns_names(domain: &str) -> Vec<String> {
    let mut v: Vec<String> = ["kubernetes", "kubernetes.default", "kubernetes.default.svc"]
        .iter()
        .map(|s| (*s).to_owned())
        .collect();
    v.push(format!("kubernetes.default.svc.{domain}"));
    v.push("localhost".to_owned());
    v
}

impl Pki {
    /// A new PKI. `ips` are the serving certificate's IP SANs (loopback
    /// is always added).
    pub fn new(env: &Env, domain: &str, ips: &[IpAddr]) -> Self {
        let ca_key = key(env);
        let ca_name = Name::from_str("CN=kubernetes").expect("valid name");
        let ca_der = sign(
            env,
            Profile {
                subject: ca_name.clone(),
                issuer: ca_name.clone(),
                sans: None,
            },
            CA_VALIDITY,
            ca_key.verifying_key(),
            &ca_key,
        );
        let ca_pem = pem("CERTIFICATE", &ca_der);
        let sa_key = key(env);
        let sa_kid = thumbprint(sa_key.verifying_key());
        let mut pki = Self {
            ca_key,
            ca_name,
            ca_der,
            ca_pem,
            sa_key,
            sa_kid,
            serving: Serving {
                chain: Vec::new(),
                key: Vec::new(),
                ips: Vec::new(),
            },
        };
        pki.serving = pki.issue_serving(env, domain, ips);
        pki
    }

    fn issue_serving(&self, env: &Env, domain: &str, ips: &[IpAddr]) -> Serving {
        let mut ips: Vec<IpAddr> = ips.to_vec();
        ips.push(IpAddr::from([127, 0, 0, 1]));
        ips.push(IpAddr::from([0u16, 0, 0, 0, 0, 0, 0, 1]));
        ips.sort();
        ips.dedup();
        let mut sans: Vec<GeneralName> = dns_names(domain)
            .into_iter()
            .map(|n| GeneralName::DnsName(Ia5String::new(&n).expect("ASCII names")))
            .collect();
        for ip in &ips {
            let bytes = match ip {
                IpAddr::V4(a) => a.octets().to_vec(),
                IpAddr::V6(a) => a.octets().to_vec(),
            };
            sans.push(GeneralName::IpAddress(
                OctetString::new(bytes).expect("short"),
            ));
        }
        let leaf = key(env);
        let der = sign(
            env,
            Profile {
                subject: Name::from_str("CN=kube-apiserver").expect("valid name"),
                issuer: self.ca_name.clone(),
                sans: Some(sans),
            },
            SERVING_VALIDITY,
            leaf.verifying_key(),
            &self.ca_key,
        );
        Serving {
            chain: vec![der, self.ca_der.clone()],
            key: leaf
                .to_pkcs8_der()
                .expect("P-256 keys encode")
                .as_bytes()
                .to_vec(),
            ips,
        }
    }

    /// Reissues the serving certificate if `ips` adds addresses it lacks.
    /// Returns whether it changed.
    pub fn cover(&mut self, env: &Env, domain: &str, ips: &[IpAddr]) -> bool {
        if ips.iter().all(|ip| self.serving.ips.contains(ip)) {
            return false;
        }
        let mut all = self.serving.ips.clone();
        all.extend_from_slice(ips);
        self.serving = self.issue_serving(env, domain, &all);
        true
    }

    /// The CA certificate, PEM: `kube-root-ca.crt`'s `ca.crt` and
    /// kubeconfigs' `certificate-authority-data`.
    pub fn ca_pem(&self) -> &str {
        &self.ca_pem
    }

    pub fn serving(&self) -> &Serving {
        &self.serving
    }

    /// The ServiceAccount signing key's id: its RFC 7638 thumbprint.
    pub fn key_id(&self) -> &str {
        &self.sa_kid
    }

    /// `/openid/v1/jwks`: the ServiceAccount signing key as a JWK set, as
    /// upstream's `publicJWKSFromKeys` (`use`, `kty`, `kid`, `crv`, `alg`, `x`, `y`).
    pub fn jwks(&self) -> serde_json::Value {
        let p = self.sa_key.verifying_key().to_sec1_point(false);
        serde_json::json!({"keys": [{
            "use": "sig",
            "kty": "EC",
            "kid": self.sa_kid,
            "crv": "P-256",
            "alg": "ES256",
            "x": encode_url(p.x().expect("uncompressed")),
            "y": encode_url(p.y().expect("uncompressed")),
        }]})
    }

    /// Signs a JWT's `header.payload` with ES256; returns the signature,
    /// base64url (R || S, as JWS).
    pub(crate) fn sign_jwt(&self, signing_input: &str) -> String {
        let sig: Signature = self.sa_key.sign(signing_input.as_bytes());
        encode_url(&sig.to_bytes())
    }

    /// Whether `sig` (base64url R || S) is this cluster's ES256 signature
    /// of `signing_input`.
    pub(crate) fn verify_jwt(&self, signing_input: &str, sig: &[u8]) -> bool {
        Signature::from_slice(sig).is_ok_and(|s| {
            self.sa_key
                .verifying_key()
                .verify(signing_input.as_bytes(), &s)
                .is_ok()
        })
    }
}

/// PEM with 64-column lines and a trailing newline.
fn pem(label: &str, der: &[u8]) -> String {
    let b64 = crate::base64::encode(der);
    let mut s = format!("-----BEGIN {label}-----\n");
    for line in b64.as_bytes().chunks(64) {
        s.push_str(std::str::from_utf8(line).expect("base64 is ASCII"));
        s.push('\n');
    }
    s.push_str(&format!("-----END {label}-----\n"));
    s
}

/// RFC 7638: the SHA-256 of `{"crv","kty","x","y"}`, base64url, as
/// kube-apiserver's key ids (it hashes the PKIX DER instead; any stable
/// id works, clients only match it).
fn thumbprint(k: &VerifyingKey) -> String {
    let p = k.to_sec1_point(false);
    let x = encode_url(p.x().expect("uncompressed"));
    let y = encode_url(p.y().expect("uncompressed"));
    let jwk = format!(r#"{{"crv":"P-256","kty":"EC","x":"{x}","y":"{y}"}}"#);
    encode_url(&Sha256::digest(jwk.as_bytes()))
}
