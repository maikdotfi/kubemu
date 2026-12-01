//! Registry authentication: `WWW-Authenticate` challenges, Basic headers,
//! the token request, and credentials from a Docker config (an
//! `imagePullSecrets` Secret). Core logic: no I/O.

use serde_json::Value;

/// A username and password (or token) for one registry.
#[derive(Clone, PartialEq, Eq)]
pub struct Credentials {
    pub username: String,
    pub password: String,
}

impl std::fmt::Debug for Credentials {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Credentials")
            .field("username", &self.username)
            .finish_non_exhaustive()
    }
}

impl Credentials {
    /// `Basic <base64(user:password)>`.
    pub fn basic_header(&self) -> String {
        format!(
            "Basic {}",
            base64_encode(format!("{}:{}", self.username, self.password).as_bytes())
        )
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Challenge {
    Basic,
    Bearer {
        realm: String,
        service: Option<String>,
    },
}

/// Parses `Bearer realm="https://auth.docker.io/token",service="registry.docker.io",scope="..."`.
pub fn parse_challenge(header: &str) -> Option<Challenge> {
    let (scheme, rest) = header.trim().split_once(' ').unwrap_or((header.trim(), ""));
    let params = parse_params(rest);
    let get = |k: &str| {
        params
            .iter()
            .find(|(n, _)| n.eq_ignore_ascii_case(k))
            .map(|(_, v)| v.clone())
    };
    match scheme.to_ascii_lowercase().as_str() {
        "basic" => Some(Challenge::Basic),
        "bearer" => Some(Challenge::Bearer {
            realm: get("realm")?,
            service: get("service"),
        }),
        _ => None,
    }
}

/// `k=v, k="quoted, with \"escapes\""` pairs.
fn parse_params(s: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut chars = s.chars().peekable();
    loop {
        while chars.peek().is_some_and(|c| *c == ',' || c.is_whitespace()) {
            chars.next();
        }
        let key: String = std::iter::from_fn(|| chars.next_if(|c| *c != '=' && *c != ','))
            .collect::<String>()
            .trim()
            .to_owned();
        if key.is_empty() || chars.next() != Some('=') {
            return out;
        }
        let mut value = String::new();
        if chars.next_if_eq(&'"').is_some() {
            while let Some(c) = chars.next() {
                match c {
                    '\\' => value.extend(chars.next()),
                    '"' => break,
                    c => value.push(c),
                }
            }
        } else {
            value = std::iter::from_fn(|| chars.next_if(|c| *c != ','))
                .collect::<String>()
                .trim()
                .to_owned();
        }
        out.push((key, value));
    }
}

/// The token endpoint URL for pulling `repository`.
pub fn token_url(realm: &str, service: Option<&str>, repository: &str) -> String {
    let mut url = realm.to_owned();
    let mut sep = if realm.contains('?') { '&' } else { '?' };
    if let Some(s) = service {
        url.push_str(&format!("{sep}service={}", query_escape(s)));
        sep = '&';
    }
    url.push_str(&format!(
        "{sep}scope={}",
        query_escape(&format!("repository:{repository}:pull"))
    ));
    url
}

/// The token from a token endpoint's JSON response (`token`, or OAuth2's
/// `access_token`).
pub fn parse_token_response(body: &[u8]) -> Result<String, String> {
    let v: Value =
        serde_json::from_slice(body).map_err(|e| format!("token response is not JSON: {e}"))?;
    ["token", "access_token"]
        .iter()
        .find_map(|k| v.get(k).and_then(Value::as_str).filter(|t| !t.is_empty()))
        .map(str::to_owned)
        .ok_or_else(|| "token response has no token".to_owned())
}

/// Credentials for `registry` (as in [`crate::Reference::registry`]) from a
/// Docker config: `.dockerconfigjson` (`{"auths": {...}}`) or the legacy
/// `.dockercfg` (the `auths` map alone). Keys match by host, so
/// `https://index.docker.io/v1/` matches `docker.io`. Not supported yet:
/// the kubelet's path-scoped and wildcard (`*.example.com`) keys.
pub fn credentials_from_docker_config(
    json: &[u8],
    registry: &str,
) -> Result<Option<Credentials>, String> {
    let v: Value =
        serde_json::from_slice(json).map_err(|e| format!("docker config is not JSON: {e}"))?;
    let auths = v.get("auths").unwrap_or(&v);
    let Some(auths) = auths.as_object() else {
        return Err("docker config has no auths".to_owned());
    };
    let Some(entry) = auths
        .iter()
        .find(|(k, _)| config_host(k) == registry)
        .map(|(_, e)| e)
    else {
        return Ok(None);
    };
    let s = |k: &str| entry.get(k).and_then(Value::as_str).unwrap_or_default();
    if !s("username").is_empty() {
        return Ok(Some(Credentials {
            username: s("username").to_owned(),
            password: s("password").to_owned(),
        }));
    }
    let decoded = base64_decode(s("auth")).ok_or("docker config auth is not base64")?;
    let decoded = String::from_utf8(decoded).map_err(|_| "docker config auth is not UTF-8")?;
    let (u, p) = decoded
        .split_once(':')
        .ok_or("docker config auth is not user:password")?;
    Ok(Some(Credentials {
        username: u.to_owned(),
        password: p.to_owned(),
    }))
}

/// The credentials for `image`'s registry in `configs` (the Docker
/// configs of a pod's pull secrets, in order), as the kubelet's keyring
/// lookup: every match, to be tried in turn; none means an anonymous pull.
/// A config that cannot be read fails the pull, as upstream's
/// `MakeDockerKeyring`.
pub fn pull_credentials(image: &str, configs: &[Vec<u8>]) -> Result<Vec<Credentials>, String> {
    let registry = crate::Reference::parse(image)?.registry;
    let mut out = Vec::new();
    for c in configs {
        out.extend(credentials_from_docker_config(c, &registry)?);
    }
    Ok(out)
}

fn config_host(key: &str) -> &str {
    let k = key
        .strip_prefix("https://")
        .or_else(|| key.strip_prefix("http://"))
        .unwrap_or(key);
    match k.split('/').next().unwrap_or(k) {
        "index.docker.io" | "registry-1.docker.io" => "docker.io",
        h => h,
    }
}

fn query_escape(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                (b as char).to_string()
            }
            b => format!("%{b:02X}"),
        })
        .collect()
}

const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

fn base64_encode(input: &[u8]) -> String {
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let n = chunk
            .iter()
            .enumerate()
            .fold(0u32, |n, (i, &b)| n | u32::from(b) << (16 - 8 * i));
        for i in 0..4 {
            if i <= chunk.len() {
                out.push(B64[(n >> (18 - 6 * i) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

fn base64_decode(s: &str) -> Option<Vec<u8>> {
    let s = s.trim_end_matches('=');
    let mut out = Vec::with_capacity(s.len() * 3 / 4);
    let (mut acc, mut bits) = (0u32, 0);
    for c in s.bytes() {
        acc = acc << 6 | B64.iter().position(|&b| b == c)? as u32;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_challenges() {
        assert_eq!(
            parse_challenge(
                r#"Bearer realm="https://auth.docker.io/token",service="registry.docker.io",scope="repository:library/busybox:pull,push""#
            ),
            Some(Challenge::Bearer {
                realm: "https://auth.docker.io/token".to_owned(),
                service: Some("registry.docker.io".to_owned()),
            })
        );
        assert_eq!(
            parse_challenge(r#"bearer service=x, realm="https://a/t\"q""#),
            Some(Challenge::Bearer {
                realm: r#"https://a/t"q"#.to_owned(),
                service: Some("x".to_owned()),
            })
        );
        assert_eq!(
            parse_challenge(r#"Basic realm="Registry Realm""#),
            Some(Challenge::Basic)
        );
        assert_eq!(parse_challenge("Bearer service=x"), None);
        assert_eq!(parse_challenge("Negotiate"), None);
    }

    #[test]
    fn token_url_escapes_the_scope() {
        assert_eq!(
            token_url(
                "https://auth.docker.io/token",
                Some("registry.docker.io"),
                "library/busybox"
            ),
            "https://auth.docker.io/token?service=registry.docker.io&scope=repository%3Alibrary%2Fbusybox%3Apull"
        );
        assert_eq!(
            token_url("https://h/t?x=1", None, "a"),
            "https://h/t?x=1&scope=repository%3Aa%3Apull"
        );
    }

    #[test]
    fn base64_round_trips() {
        // RFC 4648 test vectors.
        for (plain, enc) in [
            ("", ""),
            ("f", "Zg=="),
            ("fo", "Zm8="),
            ("foo", "Zm9v"),
            ("foob", "Zm9vYg=="),
            ("fooba", "Zm9vYmE="),
            ("foobar", "Zm9vYmFy"),
        ] {
            assert_eq!(base64_encode(plain.as_bytes()), enc);
            assert_eq!(base64_decode(enc).unwrap(), plain.as_bytes());
        }
        let c = Credentials {
            username: "Aladdin".to_owned(),
            password: "open sesame".to_owned(),
        };
        assert_eq!(c.basic_header(), "Basic QWxhZGRpbjpvcGVuIHNlc2FtZQ==");
    }

    #[test]
    fn credentials_from_docker_configs() {
        let cfg = br#"{"auths":{
            "https://index.docker.io/v1/":{"auth":"dXNlcjpwYTpzcw=="},
            "ghcr.io":{"username":"u2","password":"p2"},
            "localhost:5000":{"auth":"!!"}}}"#;
        let get = |r| credentials_from_docker_config(cfg, r);
        let hub = get("docker.io").unwrap().unwrap();
        assert_eq!(
            (hub.username.as_str(), hub.password.as_str()),
            ("user", "pa:ss")
        );
        assert_eq!(get("ghcr.io").unwrap().unwrap().username, "u2");
        assert_eq!(get("quay.io").unwrap(), None);
        assert!(get("localhost:5000").is_err());
        // Legacy .dockercfg: no "auths" wrapper.
        let legacy = br#"{"quay.io":{"auth":"YTpi"}}"#;
        let q = credentials_from_docker_config(legacy, "quay.io")
            .unwrap()
            .unwrap();
        assert_eq!((q.username.as_str(), q.password.as_str()), ("a", "b"));
    }

    #[test]
    fn pull_credentials_in_order() {
        let a = br#"{"auths":{"ghcr.io":{"username":"a","password":"1"}}}"#.to_vec();
        let b = br#"{"auths":{"docker.io":{"username":"b","password":"2"}}}"#.to_vec();
        let c = br#"{"ghcr.io":{"username":"c","password":"3"}}"#.to_vec();
        let names = |image, cfgs: &[Vec<u8>]| -> Vec<String> {
            pull_credentials(image, cfgs)
                .unwrap()
                .into_iter()
                .map(|c| c.username)
                .collect()
        };
        let all = [a.clone(), b.clone(), c.clone()];
        assert_eq!(names("ghcr.io/x/y:1", &all), ["a", "c"]);
        assert_eq!(names("busybox", &all), ["b"]);
        assert!(names("quay.io/x", &all).is_empty());
        assert!(pull_credentials("ghcr.io/x", &[b"nope".to_vec()]).is_err());
    }

    #[test]
    fn token_response() {
        assert_eq!(parse_token_response(br#"{"token":"t"}"#).unwrap(), "t");
        assert_eq!(
            parse_token_response(br#"{"token":"","access_token":"a"}"#).unwrap(),
            "a"
        );
        assert!(parse_token_response(b"{}").is_err());
    }
}
