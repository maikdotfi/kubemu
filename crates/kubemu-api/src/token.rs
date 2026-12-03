//! ServiceAccount tokens (ADR 0027): JWTs with upstream's claims
//! (`pkg/serviceaccount`'s `Claims`, v1.37.3), signed ES256 with the
//! cluster's key ([`Pki`]), and checked as upstream's
//! `jwtTokenAuthenticator` and `validator.Validate` check them, for
//! request authentication and `TokenReview`.

use std::collections::BTreeMap;

use kubemu_env::Env;
use kubemu_store::ClusterStore;
use serde_json::{Value, json};

use crate::base64::{decode_url, encode_url};
use crate::meta;
use crate::object::{Obj, key};
use crate::pki::Pki;

/// The API server's audience and issuer, as kind's.
pub const API_AUDIENCE: &str = "https://kubernetes.default.svc.cluster.local";

/// `WarnOnlyBoundTokenExpirationSeconds`: the admission-injected token's
/// lifetime, extended to [`EXTENDED_EXPIRATION`] for pod-bound tokens.
pub const WARN_ONLY_EXPIRATION: u64 = 3607;

/// `ExpirationExtensionSeconds`: one year.
pub const EXTENDED_EXPIRATION: u64 = 24 * 365 * 60 * 60;

/// The bearer token kubeconfigs carry for the admin (ADR 0027 amendment),
/// as an entry of kube-apiserver's `--token-auth-file`. Not a secret:
/// requests without credentials are the admin too, but client-go prompts
/// for a password when an https kubeconfig's user has no credentials.
pub const ADMIN_TOKEN: &str = "kubemu-admin";

/// go-jose's `jwt.DefaultLeeway`.
const LEEWAY: u64 = 60;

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

/// An authenticated user, as `user.Info`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct User {
    pub name: String,
    pub uid: String,
    pub groups: Vec<String>,
    pub extra: BTreeMap<String, Vec<String>>,
}

impl User {
    /// Who a request without credentials, or with [`ADMIN_TOKEN`], is
    /// (ADR 0027): an admin, as a kind kubeconfig's client certificate.
    pub fn admin() -> Self {
        Self {
            name: "kubernetes-admin".into(),
            uid: String::new(),
            groups: vec!["system:masters".into(), "system:authenticated".into()],
            extra: BTreeMap::new(),
        }
    }

    /// `authentication.k8s.io/v1` `UserInfo`.
    pub fn to_json(&self) -> Value {
        let mut v = json!({"username": self.name, "groups": self.groups});
        if !self.uid.is_empty() {
            v["uid"] = json!(self.uid);
        }
        if !self.extra.is_empty() {
            v["extra"] = json!(self.extra);
        }
        v
    }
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

/// Mints a token at the env's wall time, signed with the cluster's key;
/// `jti` from the env's rng.
pub fn mint(env: &Env, pki: &Pki, c: &Claims<'_>) -> String {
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
    let header = json!({"alg": "ES256", "kid": pki.key_id()});
    let input = format!(
        "{}.{}",
        encode_url(header.to_string().as_bytes()),
        encode_url(claims.to_string().as_bytes())
    );
    let sig = pki.sign_jwt(&input);
    format!("{input}.{sig}")
}

/// The claims of a token, unverified.
pub fn claims(token: &str) -> Option<Value> {
    let body = token.split('.').nth(1)?;
    serde_json::from_slice(&decode_url(body)?).ok()
}

/// Whether `token` looks like one of ours: three parts, and a payload
/// whose `iss` is the API server's (upstream's `hasCorrectIssuer`).
/// Tokens that are not are not ServiceAccount tokens at all.
fn has_our_issuer(token: &str) -> bool {
    !token.trim_start().starts_with('{')
        && token.split('.').count() == 3
        && claims(token).is_some_and(|c| c["iss"] == API_AUDIENCE)
}

/// Checks `token` against the cluster's key and objects at Unix time
/// `now`, for `audiences` (the API server's when empty). Returns the user
/// and the audiences it was accepted for, or why it was not, in
/// upstream's words (empty when it is not a ServiceAccount token).
pub fn authenticate(
    pki: &Pki,
    cs: &ClusterStore<Obj>,
    token: &str,
    audiences: &[String],
    now: u64,
) -> Result<(User, Vec<String>), String> {
    // The static admin token, audience-agnostic as upstream's token file
    // (`WrapAudienceAgnosticToken`): only for the API server's audience.
    if token == ADMIN_TOKEN {
        if audiences.is_empty() || audiences.iter().any(|a| a == API_AUDIENCE) {
            return Ok((User::admin(), vec![API_AUDIENCE.to_owned()]));
        }
        return Err(String::new());
    }
    // Not a ServiceAccount token at all: no error, as upstream.
    if !has_our_issuer(token) {
        return Err(String::new());
    }
    let mut parts = token.split('.');
    let (Some(h), Some(p), Some(s)) = (parts.next(), parts.next(), parts.next()) else {
        return Err(String::new());
    };
    let header: Value = decode_url(h)
        .and_then(|b| serde_json::from_slice(&b).ok())
        .ok_or_else(String::new)?;
    let kid = header["kid"].as_str().unwrap_or("");
    if !kid.is_empty() && kid != pki.key_id() {
        return Err("invalid signature, no keys found".into());
    }
    let sig = decode_url(s).unwrap_or_default();
    if header["alg"] != "ES256" || !pki.verify_jwt(&format!("{h}.{p}"), &sig) {
        return Err("square/go-jose: error in cryptographic primitive".into());
    }
    let c = claims(token).ok_or_else(String::new)?;
    let token_auds: Vec<String> = match &c["aud"] {
        Value::String(a) => vec![a.clone()],
        Value::Array(a) => a
            .iter()
            .filter_map(|a| a.as_str().map(str::to_owned))
            .collect(),
        _ => Vec::new(),
    };
    let implicit = [API_AUDIENCE.to_owned()];
    let token_auds = if token_auds.is_empty() {
        implicit.to_vec()
    } else {
        token_auds
    };
    let requested = if audiences.is_empty() {
        &implicit[..]
    } else {
        audiences
    };
    let auds: Vec<String> = token_auds
        .iter()
        .filter(|a| requested.contains(a))
        .cloned()
        .collect();
    if auds.is_empty() {
        return Err(format!(
            "token audiences {token_auds:?} is invalid for the target audiences {requested:?}"
        ));
    }
    let t = |k: &str| c[k].as_u64();
    if t("exp").is_some_and(|e| now.saturating_sub(LEEWAY) > e) {
        return Err("service account token has expired".into());
    }
    if t("nbf").is_some_and(|n| now + LEEWAY < n) {
        return Err("service account token is not valid yet".into());
    }
    if t("iat").is_some_and(|i| now + LEEWAY < i) {
        return Err("service account token is issued in the future".into());
    }
    let k = &c["kubernetes.io"];
    let ns = k["namespace"].as_str().unwrap_or("");
    let rf = |o: &Value| -> Option<(String, String)> {
        let n = o["name"].as_str()?;
        Some((n.to_owned(), o["uid"].as_str().unwrap_or("").to_owned()))
    };
    let (sa_name, sa_uid) = rf(&k["serviceaccount"]).ok_or_else(String::new)?;
    // Things deleted before now - leeway no longer back a token.
    let deleted = |o: &Value| {
        o["metadata"]["deletionTimestamp"]
            .as_str()
            .and_then(meta::parse_rfc3339)
            .is_some_and(|d| d + LEEWAY < now)
    };
    let get = |group: &str, plural: &str, ns: &str, name: &str| {
        let r = kubemu_api_types::resource(group, "v1", plural).expect("served");
        cs.get(&key(r, ns, name)).map(|o| o.value.clone())
    };
    let invalidated = || "service account token has been invalidated".to_owned();
    let sa = get("", "serviceaccounts", ns, &sa_name)
        .ok_or_else(|| format!("serviceaccounts \"{sa_name}\" not found"))?;
    let uid_of = |o: &Value| o["metadata"]["uid"].as_str().unwrap_or("").to_owned();
    if uid_of(&sa) != sa_uid {
        return Err(format!(
            "service account UID ({}) does not match claim ({sa_uid})",
            uid_of(&sa)
        ));
    }
    if deleted(&sa) {
        return Err(format!("service account {ns}/{sa_name} has been deleted"));
    }
    if let Some((name, uid)) = rf(&k["secret"]) {
        let s = get("", "secrets", ns, &name).ok_or_else(invalidated)?;
        if uid_of(&s) != uid {
            return Err(format!(
                "secret UID ({}) does not match service account secret ref claim ({uid})",
                uid_of(&s)
            ));
        }
        if deleted(&s) {
            return Err(invalidated());
        }
    }
    let mut extra = BTreeMap::new();
    let pod = rf(&k["pod"]);
    if let Some((name, uid)) = &pod {
        let p = get("", "pods", ns, name).ok_or_else(invalidated)?;
        if &uid_of(&p) != uid {
            return Err(format!(
                "pod UID ({}) does not match service account pod ref claim ({uid})",
                uid_of(&p)
            ));
        }
        if deleted(&p) {
            return Err(invalidated());
        }
        extra.insert(
            "authentication.kubernetes.io/pod-name".into(),
            vec![name.clone()],
        );
        extra.insert(
            "authentication.kubernetes.io/pod-uid".into(),
            vec![uid.clone()],
        );
    }
    if let Some((name, uid)) = rf(&k["node"]) {
        if pod.is_none() {
            let n = get("", "nodes", "", &name).ok_or_else(invalidated)?;
            if uid_of(&n) != uid {
                return Err(format!(
                    "node UID ({}) does not match service account node ref claim ({uid})",
                    uid_of(&n)
                ));
            }
            if deleted(&n) {
                return Err(invalidated());
            }
        }
        extra.insert("authentication.kubernetes.io/node-name".into(), vec![name]);
        extra.insert("authentication.kubernetes.io/node-uid".into(), vec![uid]);
    }
    if let Some(jti) = c["jti"].as_str().filter(|j| !j.is_empty()) {
        extra.insert(
            "authentication.kubernetes.io/credential-id".into(),
            vec![format!("JTI={jti}")],
        );
    }
    let user = User {
        name: format!("system:serviceaccount:{ns}:{sa_name}"),
        uid: sa_uid,
        groups: vec![
            "system:serviceaccounts".into(),
            format!("system:serviceaccounts:{ns}"),
            "system:authenticated".into(),
        ],
        extra,
    };
    Ok((user, auds))
}
