//! Image references as Docker and the kubelet normalize them
//! (`distribution/reference`'s `ParseNormalizedNamed`). Core logic: no I/O.

use std::fmt;

use crate::digest::Digest;
use crate::hosts;

/// A normalized image reference: `nginx` is `docker.io/library/nginx:latest`.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Reference {
    /// `docker.io`, `ghcr.io`, `localhost:5000`.
    pub registry: String,
    /// `library/nginx`.
    pub repository: String,
    /// The tag, `latest` when neither a tag nor a digest is given.
    pub tag: Option<String>,
    pub digest: Option<Digest>,
}

const MAX_NAME_LEN: usize = 255;

impl Reference {
    pub fn parse(s: &str) -> Result<Self, String> {
        let err = |why: &str| Err(format!("invalid image reference {s:?}: {why}"));
        if s.is_empty() {
            return err("empty");
        }
        if s.len() == 64 && s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')) {
            return err("cannot specify 64-byte hexadecimal strings");
        }
        let (name_tag, digest) = match s.split_once('@') {
            Some((n, d)) => (
                n,
                Some(Digest::parse(d).map_err(|e| format!("invalid image reference {s:?}: {e}"))?),
            ),
            None => (s, None),
        };
        let (name, tag) = match name_tag.rfind(':') {
            Some(i) if !name_tag[i..].contains('/') => (&name_tag[..i], Some(&name_tag[i + 1..])),
            _ => (name_tag, None),
        };
        if let Some(t) = tag
            && !valid_tag(t)
        {
            return err("invalid tag");
        }
        let (registry, path) = match name.split_once('/') {
            Some((first, rest))
                if first.contains(['.', ':'])
                    || first == "localhost"
                    || first.to_lowercase() != first =>
            {
                (first, rest.to_owned())
            }
            _ => ("docker.io", name.to_owned()),
        };
        if !valid_domain(registry) {
            return err("invalid registry host");
        }
        let registry = if registry == "index.docker.io" {
            "docker.io"
        } else {
            registry
        };
        let repository = if registry == "docker.io" && !path.contains('/') {
            format!("library/{path}")
        } else {
            path
        };
        if repository.to_lowercase() != repository {
            return err("repository name must be lowercase");
        }
        if !repository.split('/').all(valid_path_component) {
            return err("invalid repository name");
        }
        if registry.len() + 1 + repository.len() > MAX_NAME_LEN {
            return err("repository name must not be more than 255 characters");
        }
        let tag = match (tag, &digest) {
            (Some(t), _) => Some(t.to_owned()),
            (None, None) => Some("latest".to_owned()),
            (None, Some(_)) => None,
        };
        Ok(Self {
            registry: registry.to_owned(),
            repository,
            tag,
            digest,
        })
    }

    /// What to ask the registry for: the digest when pinned, else the tag.
    pub fn manifest_ref(&self) -> String {
        match (&self.digest, &self.tag) {
            (Some(d), _) => d.to_string(),
            (None, Some(t)) => t.clone(),
            (None, None) => unreachable!("parse sets a tag or a digest"),
        }
    }

    /// Base URL of the registry API. Docker Hub's API lives on
    /// `registry-1.docker.io`; loopback registries and those `insecure`
    /// matches speak plain HTTP ([`hosts::plain_http`]).
    pub fn api_base(&self, insecure: &[hosts::Insecure]) -> String {
        let host = match self.registry.as_str() {
            "docker.io" => "registry-1.docker.io",
            r => r,
        };
        let scheme = if hosts::plain_http(host, insecure) {
            "http"
        } else {
            "https"
        };
        format!("{scheme}://{host}")
    }
}

impl fmt::Display for Reference {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}/{}", self.registry, self.repository)?;
        if let Some(t) = &self.tag {
            write!(f, ":{t}")?;
        }
        if let Some(d) = &self.digest {
            write!(f, "@{d}")?;
        }
        Ok(())
    }
}

/// `[\w][\w.-]{0,127}`
fn valid_tag(t: &str) -> bool {
    let word = |b: u8| b.is_ascii_alphanumeric() || b == b'_';
    let b = t.as_bytes();
    !b.is_empty()
        && b.len() <= 128
        && word(b[0])
        && b[1..].iter().all(|&c| word(c) || c == b'.' || c == b'-')
}

/// `[a-z0-9]+(?:(?:[._]|__|[-]+)[a-z0-9]+)*`
fn valid_path_component(c: &str) -> bool {
    let alnum = |b: u8| b.is_ascii_lowercase() || b.is_ascii_digit();
    let b = c.as_bytes();
    let mut i = 0;
    loop {
        let start = i;
        while i < b.len() && alnum(b[i]) {
            i += 1;
        }
        if i == start {
            return false;
        }
        if i == b.len() {
            return true;
        }
        let sep = i;
        while i < b.len() && !alnum(b[i]) {
            i += 1;
        }
        match &c[sep..i] {
            "." | "_" | "__" => {}
            s if s.bytes().all(|x| x == b'-') => {}
            _ => return false,
        }
    }
}

/// Host names, IPv4 and bracketed IPv6 addresses, with an optional port.
fn valid_domain(d: &str) -> bool {
    let (host, port) = if let Some(rest) = d.strip_prefix('[') {
        let Some((v6, after)) = rest.split_once(']') else {
            return false;
        };
        if v6.is_empty() || !v6.bytes().all(|b| b.is_ascii_hexdigit() || b == b':') {
            return false;
        }
        match after {
            "" => return true,
            p => ("", p.strip_prefix(':').unwrap_or("x")),
        }
    } else {
        match d.split_once(':') {
            Some((h, p)) => (h, p),
            None => (d, "0"),
        }
    };
    let label = |l: &str| {
        !l.is_empty()
            && l.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
            && !l.starts_with('-')
            && !l.ends_with('-')
    };
    (host.is_empty() && d.starts_with('[') || host.split('.').all(label))
        && !port.is_empty()
        && port.bytes().all(|b| b.is_ascii_digit())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn norm(s: &str) -> String {
        Reference::parse(s).unwrap().to_string()
    }

    #[test]
    fn normalizes_like_docker() {
        let d = format!("sha256:{}", "ab".repeat(32));
        for (input, want) in [
            ("nginx", "docker.io/library/nginx:latest".to_owned()),
            ("nginx:1.27", "docker.io/library/nginx:1.27".to_owned()),
            ("bitnami/redis", "docker.io/bitnami/redis:latest".to_owned()),
            (
                "index.docker.io/nginx",
                "docker.io/library/nginx:latest".to_owned(),
            ),
            ("docker.io/a/b/c:t", "docker.io/a/b/c:t".to_owned()),
            (
                "registry.k8s.io/pause:3.10",
                "registry.k8s.io/pause:3.10".to_owned(),
            ),
            (
                "localhost:5000/team/app",
                "localhost:5000/team/app:latest".to_owned(),
            ),
            ("localhost/app", "localhost/app:latest".to_owned()),
            ("myhost:5000/app:v1", "myhost:5000/app:v1".to_owned()),
            ("[::1]:5000/app", "[::1]:5000/app:latest".to_owned()),
            // A first component without '.' or ':' is a path, not a host.
            ("team/app:v1", "docker.io/team/app:v1".to_owned()),
            // An uppercase first component is a host.
            ("Registry/app", "Registry/app:latest".to_owned()),
            (
                "a__b/c-d--e.f_g",
                "docker.io/a__b/c-d--e.f_g:latest".to_owned(),
            ),
            (
                &*format!("nginx@{d}"),
                format!("docker.io/library/nginx@{d}"),
            ),
            (
                &*format!("nginx:1.27@{d}"),
                format!("docker.io/library/nginx:1.27@{d}"),
            ),
        ] {
            assert_eq!(norm(input), want, "{input}");
        }
    }

    #[test]
    fn rejects_what_docker_rejects() {
        for bad in [
            "",
            "Nginx",
            "docker.io/Library/nginx",
            "nginx:",
            "nginx:-tag",
            &format!("nginx:{}", "a".repeat(129)),
            "nginx@sha256:abc",
            &format!("nginx@md5:{}", "a".repeat(32)),
            "a/-b",
            "a/b-",
            "a/b...c",
            "a/b___c",
            "-host.io/app",
            "host.io:port/app",
            &"a".repeat(64),
            &format!("{}/{}", "h.io", "a".repeat(251)),
        ] {
            assert!(Reference::parse(bad).is_err(), "{bad:?} should be rejected");
        }
    }

    #[test]
    fn manifest_ref_prefers_the_digest() {
        let d = format!("sha256:{}", "cd".repeat(32));
        let r = Reference::parse(&format!("app:v1@{d}")).unwrap();
        assert_eq!(r.manifest_ref(), d);
        assert_eq!(Reference::parse("app").unwrap().manifest_ref(), "latest");
    }

    #[test]
    fn api_base() {
        let base = |s| Reference::parse(s).unwrap().api_base(&[]);
        assert_eq!(base("nginx"), "https://registry-1.docker.io");
        assert_eq!(base("ghcr.io/a/b"), "https://ghcr.io");
        assert_eq!(base("localhost:5000/a"), "http://localhost:5000");
        assert_eq!(base("127.0.0.1:5000/a"), "http://127.0.0.1:5000");
        assert_eq!(base("myhost:5000/a"), "https://myhost:5000");
        let insecure = ["10.128.0.0/16".parse().unwrap()];
        let base = |s| Reference::parse(s).unwrap().api_base(&insecure);
        assert_eq!(base("10.128.0.10:5000/a"), "http://10.128.0.10:5000");
        assert_eq!(base("10.64.0.10:5000/a"), "https://10.64.0.10:5000");
    }
}
