//! ServiceAccount tokens and the cluster CA, as placeholders until the API
//! server has TLS and authentication (ADR 0020).
//!
//! A token is a JWT carrying upstream's claims (`pkg/serviceaccount`'s
//! `Claims`, v1.37.3) but **unsigned**: header `{"alg":"none"}` and an
//! empty signature. Nothing verifies it, since the API server authenticates
//! nobody (ADR 0011). [`ROOT_CA_CRT`] is a fixed, valid self-signed CA
//! certificate whose key was discarded; it parses, and signs nothing.

use std::collections::BTreeMap;

use kubemu_env::Env;
use serde_json::{Value, json};

use crate::base64::encode_url;
use crate::meta;

/// The API server's audience and issuer, as kind's.
pub const API_AUDIENCE: &str = "https://kubernetes.default.svc.cluster.local";

/// `kube-root-ca.crt`'s `ca.crt` (ADR 0020).
pub const ROOT_CA_CRT: &str = include_str!("root-ca.crt");

/// `WarnOnlyBoundTokenExpirationSeconds`: the admission-injected token's
/// lifetime, extended to [`EXTENDED_EXPIRATION`] for pod-bound tokens.
pub const WARN_ONLY_EXPIRATION: u64 = 3607;

/// `ExpirationExtensionSeconds`: one year.
pub const EXTENDED_EXPIRATION: u64 = 24 * 365 * 60 * 60;

/// An object a token is bound to: `(name, uid)`.
pub type Ref<'a> = (&'a str, &'a str);

/// What a token says.
#[derive(Clone, Debug, Default)]
pub struct Claims<'a> {
    pub namespace: &'a str,
    pub service_account: Ref<'a>,
    pub audiences: &'a [String],
    pub pod: Option<Ref<'a>>,
    pub secret: Option<Ref<'a>>,
    pub node: Option<Ref<'a>>,
    /// The token's lifetime from now.
    pub expiration: u64,
    /// `kubernetes.io.warnafter`, from now.
    pub warn_after: Option<u64>,
}

/// Every object key sorted, as go-jose marshals the merged claims.
fn sorted(v: Value) -> Value {
    match v {
        Value::Object(m) => {
            let b: BTreeMap<String, Value> = m.into_iter().map(|(k, v)| (k, sorted(v))).collect();
            Value::Object(b.into_iter().collect())
        }
        v => v,
    }
}

/// Mints a token at the env's wall time; `jti` from its rng.
pub fn mint(env: &Env, c: &Claims<'_>) -> String {
    let now = env.clock.wall().0 / 1_000_000_000;
    let r = |(name, uid): Ref<'_>| json!({"name": name, "uid": uid});
    let mut k8s = json!({
        "namespace": c.namespace,
        "serviceaccount": r(c.service_account),
    });
    if let Some(p) = c.pod {
        k8s["pod"] = r(p);
    }
    if let Some(s) = c.secret {
        k8s["secret"] = r(s);
    }
    if let Some(n) = c.node {
        k8s["node"] = r(n);
    }
    if let Some(w) = c.warn_after {
        k8s["warnafter"] = json!(now + w);
    }
    // go-jose writes a single audience as a string.
    let aud = match c.audiences {
        [one] => json!(one),
        many => json!(many),
    };
    let claims = sorted(json!({
        "aud": aud,
        "exp": now + c.expiration,
        "iat": now,
        "iss": API_AUDIENCE,
        "jti": meta::uuid_v4(env),
        "kubernetes.io": k8s,
        "nbf": now,
        "sub": format!("system:serviceaccount:{}:{}", c.namespace, c.service_account.0),
    }));
    format!(
        "{}.{}.",
        encode_url(br#"{"alg":"none","typ":"JWT"}"#),
        encode_url(claims.to_string().as_bytes())
    )
}

/// The claims of a token minted by [`mint`].
pub fn claims(token: &str) -> Option<Value> {
    let body = token.split('.').nth(1)?;
    serde_json::from_slice(&crate::base64::decode_url(body)?).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use kubemu_env_sim::SimEnv;

    #[test]
    fn tokens_carry_upstreams_claims_unsigned() {
        let sim = SimEnv::new(1);
        let auds = vec![API_AUDIENCE.to_owned()];
        let t = mint(
            &sim.env,
            &Claims {
                namespace: "ns",
                service_account: ("default", "sa-uid"),
                audiences: &auds,
                pod: Some(("web", "pod-uid")),
                node: Some(("n", "node-uid")),
                expiration: EXTENDED_EXPIRATION,
                warn_after: Some(WARN_ONLY_EXPIRATION),
                ..Claims::default()
            },
        );
        let parts: Vec<&str> = t.split('.').collect();
        assert_eq!(parts.len(), 3);
        assert_eq!(parts[2], "");
        let h: Value =
            serde_json::from_slice(&crate::base64::decode_url(parts[0]).unwrap()).unwrap();
        assert_eq!(h["alg"], "none");
        let c = claims(&t).unwrap();
        let iat = c["iat"].as_u64().unwrap();
        assert_eq!(c["sub"], "system:serviceaccount:ns:default");
        assert_eq!(c["aud"], API_AUDIENCE);
        assert_eq!(c["iss"], API_AUDIENCE);
        assert_eq!(c["nbf"], iat);
        assert_eq!(c["exp"].as_u64().unwrap(), iat + EXTENDED_EXPIRATION);
        let k = &c["kubernetes.io"];
        assert_eq!(k["warnafter"].as_u64().unwrap(), iat + WARN_ONLY_EXPIRATION);
        assert_eq!(k["pod"], json!({"name": "web", "uid": "pod-uid"}));
        assert_eq!(k["node"]["uid"], "node-uid");
        assert_eq!(k["serviceaccount"]["uid"], "sa-uid");
        assert!(k.get("secret").is_none());
        // Keys sorted, as go-jose writes them.
        let body = String::from_utf8(crate::base64::decode_url(parts[1]).unwrap()).unwrap();
        assert!(body.starts_with(r#"{"aud":"#), "{body}");
    }

    #[test]
    fn the_ca_is_one_pem_certificate() {
        assert!(ROOT_CA_CRT.starts_with("-----BEGIN CERTIFICATE-----\n"));
        assert_eq!(ROOT_CA_CRT.matches("BEGIN CERTIFICATE").count(), 1);
    }
}
