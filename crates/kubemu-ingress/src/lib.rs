//! The built-in Ingress controller's routing (PLAN.md §6,
//! ADR 0022): which Ingresses kubemu owns, the routing table built from
//! them and the Services, EndpointSlices and Secrets they name, which rule
//! and backend a request matches, and which certificate a TLS client gets.
//! The shell (`kubemu_runtime::ingress`) only accepts connections,
//! terminates TLS and copies requests; the controller
//! (`kubemu_controllers::ingress`) builds the table and writes status.
//!
//! Routing follows the Ingress API, and ingress-nginx where the API is
//! silent:
//! - **Ownership.** An Ingress is kubemu's when its class
//!   (`spec.ingressClassName`, else the deprecated
//!   `kubernetes.io/ingress.class` annotation) is an IngressClass with
//!   controller [`CONTROLLER`], or it names no class and the default class
//!   (the newest one marked default, as upstream's admission picks) is
//!   kubemu's. Others are left to their controllers.
//! - **Hosts.** A request's host picks one group of rules: the exact host,
//!   else a `*.` wildcard covering exactly its first label, else the rules
//!   without a host. A host group whose paths do not match does not fall
//!   back to the host-less rules (each host is one nginx `server`).
//! - **Paths.** Within a group the longest path wins, `Exact` before
//!   `Prefix` at equal length. `Prefix` matches whole `/`-separated
//!   elements and ignores a trailing slash; `ImplementationSpecific` is
//!   `Prefix`; a missing path is `/`.
//! - **Conflicts.** Rules from all owned Ingresses merge; for the same
//!   host, path and type, and for `spec.defaultBackend` and TLS hosts, the
//!   oldest Ingress wins (creation timestamp, then namespace and name).
//! - **No rule matches:** the default backend, else no route (404).
//! - **Backends** are a Service port, by number or name, resolved to the
//!   ready endpoints of the Service's EndpointSlices
//!   ([`kubemu_net::proxy::backends`]); the shell picks one per request.
//!   A missing Service or port, an `ExternalName` Service or a `resource`
//!   backend is [`Target::Unavailable`] (503).
//! - **Certificates** come from `spec.tls[].secretName` in the Ingress's
//!   namespace (`tls.crt` and `tls.key`, PEM): the exact SNI name, else its
//!   wildcard, else an entry without hosts (the default certificate).
//!   A missing or malformed Secret counts as absent and is reported in
//!   [`Table::warnings`].
//!
//! Gateway API's HTTPRoutes (ADR 0040, [`gateway`]) share the table and
//! the port. A request on a TLS or plain connection is routed, in order,
//! by the HTTPRoutes of a Gateway listener serving its exact host or a
//! wildcard covering it, else by an Ingress host group, else by the
//! HTTPRoutes serving any host, else by the Ingress rules without a host
//! and the default backend. Certificates are picked in the same order. So
//! a catch-all Gateway listener does not hide Ingresses with hosts.

pub mod gateway;

use std::collections::{BTreeMap, BTreeSet};
use std::net::SocketAddrV4;

use serde_json::Value;

/// `spec.controller` of the IngressClasses kubemu serves.
pub const CONTROLLER: &str = "kubemu.dev/ingress";
/// Marks an IngressClass as the default.
pub const DEFAULT_CLASS_ANNOTATION: &str = "ingressclass.kubernetes.io/is-default-class";
/// The deprecated per-Ingress class annotation.
pub const CLASS_ANNOTATION: &str = "kubernetes.io/ingress.class";

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum PathType {
    Exact,
    /// Also `ImplementationSpecific`.
    Prefix,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Target {
    /// A Service port and its ready endpoints, sorted.
    Service {
        /// `<namespace>/<name>:<port name or number>`.
        service: String,
        endpoints: Vec<SocketAddrV4>,
    },
    /// What kubemu cannot proxy to, and why.
    Unavailable { reason: String },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Backend {
    /// `<namespace>/<name>` of the Ingress the route came from.
    pub ingress: String,
    pub target: Target,
}

impl Backend {
    /// The Service port, for logs and the `X-Kubemu-Backend` header.
    pub fn service(&self) -> Option<&str> {
        match &self.target {
            Target::Service { service, .. } => Some(service),
            Target::Unavailable { .. } => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PathRule {
    /// `Prefix` paths without a trailing slash (except `/`).
    pub path: String,
    pub path_type: PathType,
    pub backend: Backend,
}

impl PathRule {
    pub fn matches(&self, path: &str) -> bool {
        match self.path_type {
            PathType::Exact => path == self.path,
            PathType::Prefix => {
                self.path == "/"
                    || path
                        .strip_prefix(self.path.as_str())
                        .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Certificate {
    /// `<namespace>/<name>` of the Secret.
    pub secret: String,
    /// The Secret's `uid/resourceVersion`: the shell's cache key.
    pub version: String,
    pub cert_pem: Vec<u8>,
    pub key_pem: Vec<u8>,
}

/// The objects a table is built from (all namespaces).
#[derive(Clone, Debug, Default)]
pub struct Objects<'a> {
    pub ingresses: Vec<&'a Value>,
    pub classes: Vec<&'a Value>,
    pub services: Vec<&'a Value>,
    pub slices: Vec<&'a Value>,
    pub secrets: Vec<&'a Value>,
    pub gateway_classes: Vec<&'a Value>,
    pub gateways: Vec<&'a Value>,
    pub http_routes: Vec<&'a Value>,
    pub reference_grants: Vec<&'a Value>,
    /// For `allowedRoutes` namespace selectors.
    pub namespaces: Vec<&'a Value>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Table {
    /// Rules by host (`foo.example`, `*.example`, or `""` for rules
    /// without one), each group in precedence order, without shadowed
    /// duplicates.
    pub hosts: BTreeMap<String, Vec<PathRule>>,
    pub default_backend: Option<Backend>,
    /// Certificates by host (`foo.example`, `*.example`, or `""` for the
    /// default certificate).
    pub certificates: BTreeMap<String, Certificate>,
    /// `(namespace, name)` of the Ingresses kubemu owns.
    pub owned: BTreeSet<(String, String)>,
    /// HTTPRoutes of kubemu's Gateways (ADR 0040).
    pub gateway: gateway::Routes,
    /// Problems worth a log line: missing Secrets, Services, ports.
    pub warnings: Vec<String>,
}

/// Where a request goes ([`Table::resolve`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Route<'a> {
    /// An HTTPRoute rule.
    Gateway(&'a gateway::Rule),
    /// HTTPRoutes serve the host, but none matches: 404 from the
    /// listener of the group's first rule.
    GatewayNotFound {
        listener: &'a str,
    },
    Ingress(&'a Backend),
}

fn s<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or("")
}

fn deleting(v: &Value) -> bool {
    v["metadata"]["deletionTimestamp"].is_string()
}

/// Oldest first: creation timestamp (RFC 3339 in UTC sorts as text), then
/// namespace and name.
fn age_key(v: &Value) -> (&str, &str, &str) {
    let m = &v["metadata"];
    (s(m, "creationTimestamp"), s(m, "namespace"), s(m, "name"))
}

/// The class an Ingress names, if any.
pub fn class_of(ing: &Value) -> Option<&str> {
    ing["spec"]["ingressClassName"]
        .as_str()
        .or_else(|| ing["metadata"]["annotations"][CLASS_ANNOTATION].as_str())
        .filter(|c| !c.is_empty())
}

/// The default IngressClass: of the classes marked default, the newest
/// (then the first by name), as upstream's `DefaultIngressClass` picks.
pub fn default_class<'a>(classes: &[&'a Value]) -> Option<&'a Value> {
    classes
        .iter()
        .filter(|c| c["metadata"]["annotations"][DEFAULT_CLASS_ANNOTATION] == "true")
        .min_by(|a, b| {
            let (ta, tb) = (
                s(&a["metadata"], "creationTimestamp"),
                s(&b["metadata"], "creationTimestamp"),
            );
            tb.cmp(ta)
                .then_with(|| s(&a["metadata"], "name").cmp(s(&b["metadata"], "name")))
        })
        .copied()
}

fn is_ours(class: &Value) -> bool {
    class["spec"]["controller"] == CONTROLLER
}

/// Whether kubemu serves `ing`, given the IngressClasses.
pub fn owns(ing: &Value, classes: &[&Value]) -> bool {
    match class_of(ing) {
        Some(name) => classes
            .iter()
            .any(|c| s(&c["metadata"], "name") == name && is_ours(c)),
        None => default_class(classes).is_some_and(is_ours),
    }
}

/// Lowercase, without a port or trailing dot: `Foo.Example:8080` ->
/// `foo.example`, `[::1]:80` -> `[::1]`.
pub fn normalize_host(host: &str) -> String {
    let h = if host.starts_with('[') {
        host.find(']').map_or(host, |i| &host[..=i])
    } else {
        host.rsplit_once(':').map_or(host, |(h, _)| h)
    };
    h.trim_end_matches('.').to_ascii_lowercase()
}

/// The wildcard covering `host`'s first label: `a.b.c` -> `*.b.c`.
fn wildcard(host: &str) -> Option<String> {
    let (_, rest) = host.split_once('.')?;
    (!rest.is_empty()).then(|| format!("*.{rest}"))
}

impl Table {
    pub fn build(o: &Objects<'_>) -> Table {
        let mut t = Table::default();
        let mut ings: Vec<&Value> = o
            .ingresses
            .iter()
            .copied()
            .filter(|i| !deleting(i) && owns(i, &o.classes))
            .collect();
        ings.sort_by(|a, b| age_key(a).cmp(&age_key(b)));
        for ing in ings {
            let m = &ing["metadata"];
            let (ns, name) = (s(m, "namespace"), s(m, "name"));
            t.owned.insert((ns.to_owned(), name.to_owned()));
            let key = format!("{ns}/{name}");
            let spec = &ing["spec"];
            if t.default_backend.is_none() && spec["defaultBackend"].is_object() {
                t.default_backend = Some(t.backend(&key, ns, &spec["defaultBackend"], o));
            }
            for rule in spec["rules"].as_array().into_iter().flatten() {
                let host = rule["host"].as_str().unwrap_or("").to_ascii_lowercase();
                for p in rule["http"]["paths"].as_array().into_iter().flatten() {
                    let path_type = if p["pathType"] == "Exact" {
                        PathType::Exact
                    } else {
                        PathType::Prefix
                    };
                    let mut path = p["path"].as_str().unwrap_or("").to_owned();
                    if path_type == PathType::Prefix {
                        path.truncate(path.trim_end_matches('/').len());
                    }
                    if path.is_empty() {
                        path.push('/');
                    }
                    let backend = t.backend(&key, ns, &p["backend"], o);
                    let rules = t.hosts.entry(host.clone()).or_default();
                    // An older Ingress already has this host, path and type.
                    if rules
                        .iter()
                        .any(|r| r.path == path && r.path_type == path_type)
                    {
                        continue;
                    }
                    rules.push(PathRule {
                        path,
                        path_type,
                        backend,
                    });
                }
                // A host with no paths still claims its requests.
                t.hosts.entry(host).or_default();
            }
            for tls in spec["tls"].as_array().into_iter().flatten() {
                let secret = s(tls, "secretName");
                let hosts: Vec<String> = match tls["hosts"].as_array() {
                    Some(h) if !h.is_empty() => h
                        .iter()
                        .filter_map(|h| h.as_str())
                        .map(str::to_ascii_lowercase)
                        .collect(),
                    _ => vec![String::new()],
                };
                if hosts.iter().all(|h| t.certificates.contains_key(h)) {
                    continue;
                }
                let cert = match load_certificate(o, ns, secret) {
                    Ok(c) => c,
                    Err(problem) => {
                        t.warnings
                            .push(format!("ingress {key}: TLS secret {ns}/{secret} {problem}"));
                        continue;
                    }
                };
                for h in hosts {
                    t.certificates.entry(h).or_insert_with(|| cert.clone());
                }
            }
        }
        // Precedence: longer paths first, then Exact; stable, so older
        // Ingresses stay first among equals.
        for rules in t.hosts.values_mut() {
            rules.sort_by(|a, b| {
                b.path
                    .len()
                    .cmp(&a.path.len())
                    .then(a.path_type.cmp(&b.path_type))
            });
        }
        let g = gateway::analyze(o, None);
        t.gateway = g.routes;
        t.warnings.extend(g.warnings);
        t
    }

    fn backend(&mut self, ing: &str, ns: &str, b: &Value, o: &Objects<'_>) -> Backend {
        let target = self.target(ns, b, o);
        if let Target::Unavailable { reason } = &target {
            self.warnings.push(format!("ingress {ing}: {reason}"));
        }
        Backend {
            ingress: ing.to_owned(),
            target,
        }
    }

    fn target(&self, ns: &str, b: &Value, o: &Objects<'_>) -> Target {
        let sb = &b["service"];
        if !sb.is_object() {
            return Target::Unavailable {
                reason: if b["resource"].is_object() {
                    "resource backends are not supported".into()
                } else {
                    "no backend".into()
                },
            };
        }
        service_target(o, ns, s(sb, "name"), &sb["port"])
    }

    /// The rules a request for `host` (normalized) is matched against.
    fn group(&self, host: &str) -> Option<&[PathRule]> {
        self.hosts
            .get(host)
            .or_else(|| wildcard(host).and_then(|w| self.hosts.get(&w)))
            .or_else(|| self.hosts.get(""))
            .map(Vec::as_slice)
    }

    /// The rule a request for `host` (normalized) and `path` (without the
    /// query) matches, if any.
    pub fn rule(&self, host: &str, path: &str) -> Option<&PathRule> {
        let path = if path.is_empty() { "/" } else { path };
        self.group(host)?.iter().find(|r| r.matches(path))
    }

    /// Where a request goes: its rule's backend, else the default
    /// backend; `None` is a 404.
    pub fn route(&self, host: &str, path: &str) -> Option<&Backend> {
        self.rule(host, path)
            .map(|r| &r.backend)
            .or(self.default_backend.as_ref())
    }

    /// Where a request on a TLS (`tls`) or plain connection for `host`
    /// (normalized) goes, Gateway listeners and Ingresses together (see
    /// the module docs); `None` is a 404.
    pub fn resolve<'t>(
        &'t self,
        tls: bool,
        host: &str,
        req: &gateway::Request<'_>,
    ) -> Option<Route<'t>> {
        let gw = |rules: &'t [gateway::Rule]| -> Option<Route<'t>> {
            Some(match rules.iter().find(|r| r.matches.matches(req)) {
                Some(r) => Route::Gateway(r),
                None => Route::GatewayNotFound {
                    listener: rules.first().map_or("", |r| r.listener.as_str()),
                },
            })
        };
        if let Some(rules) = self.gateway.group(tls, host, true) {
            return gw(rules);
        }
        let ingress_host = self.hosts.contains_key(host)
            || wildcard(host).is_some_and(|w| self.hosts.contains_key(&w));
        if !ingress_host && let Some(rules) = self.gateway.group(tls, host, false) {
            return gw(rules);
        }
        self.route(host, req.path).map(Route::Ingress)
    }

    /// The certificate for a TLS client asking for `sni` (normalized), in
    /// the order requests are routed.
    pub fn certificate(&self, sni: Option<&str>) -> Option<&Certificate> {
        let g = &self.gateway.certificates;
        sni.and_then(|h| {
            gateway::lookup(g, h)
                .filter(|_| !h.is_empty())
                .or_else(|| self.certificates.get(h))
                .or_else(|| wildcard(h).and_then(|w| self.certificates.get(&w)))
        })
        .or_else(|| g.get(""))
        .or_else(|| self.certificates.get(""))
    }
}

/// A Service port (`{"number": n}` or `{"name": n}`) in namespace `ns`,
/// with its ready endpoints, or why it cannot be proxied to.
pub(crate) fn service_target(o: &Objects<'_>, ns: &str, name: &str, want: &Value) -> Target {
    let unavailable = |reason: String| Target::Unavailable { reason };
    let Some(svc) = o.services.iter().find(|v| {
        let m = &v["metadata"];
        s(m, "namespace") == ns && s(m, "name") == name && !deleting(v)
    }) else {
        return unavailable(format!("service {ns}/{name} not found"));
    };
    if svc["spec"]["type"] == "ExternalName" {
        return unavailable(format!(
            "service {ns}/{name} is ExternalName, which is not supported"
        ));
    }
    let sp = svc["spec"]["ports"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|p| p["protocol"].as_str().unwrap_or("TCP") == "TCP")
        .find(|p| match want["number"].as_u64() {
            Some(n) => p["port"].as_u64() == Some(n),
            None => want["name"].is_string() && p["name"] == want["name"],
        });
    let Some(sp) = sp else {
        let port = want["number"]
            .as_u64()
            .map_or_else(|| s(want, "name").to_owned(), |n| n.to_string());
        return unavailable(format!("service {ns}/{name} has no TCP port {port}"));
    };
    let port_name = s(sp, "name");
    let label = if port_name.is_empty() {
        sp["port"].to_string()
    } else {
        port_name.to_owned()
    };
    Target::Service {
        service: format!("{ns}/{name}:{label}"),
        endpoints: kubemu_net::proxy::backends(svc, &o.slices, port_name, "TCP"),
    }
}

/// The PEM `tls.crt` and `tls.key` of Secret `ns/secret`, or what is wrong
/// with it.
pub(crate) fn load_certificate(
    o: &Objects<'_>,
    ns: &str,
    secret: &str,
) -> Result<Certificate, &'static str> {
    let Some(sec) = o.secrets.iter().find(|v| {
        let m = &v["metadata"];
        s(m, "namespace") == ns && s(m, "name") == secret
    }) else {
        return Err("not found");
    };
    let pem = |k: &str| {
        sec["data"][k]
            .as_str()
            .and_then(base64_decode)
            .filter(|b| contains(b, b"-----BEGIN "))
    };
    match (pem("tls.crt"), pem("tls.key")) {
        (Some(cert_pem), Some(key_pem)) => {
            let m = &sec["metadata"];
            Ok(Certificate {
                secret: format!("{ns}/{secret}"),
                version: format!("{}/{}", s(m, "uid"), s(m, "resourceVersion")),
                cert_pem,
                key_pem,
            })
        }
        _ => Err("has no PEM tls.crt and tls.key"),
    }
}

fn contains(hay: &[u8], needle: &[u8]) -> bool {
    hay.windows(needle.len()).any(|w| w == needle)
}

/// Standard base64 with padding, as Secret `data` is encoded.
fn base64_decode(s: &str) -> Option<Vec<u8>> {
    let val = |c: u8| -> Option<u32> {
        Some(match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return None,
        } as u32)
    };
    let b = s.as_bytes();
    if !b.len().is_multiple_of(4) {
        return None;
    }
    let mut out = Vec::with_capacity(b.len() / 4 * 3);
    for (i, chunk) in b.chunks(4).enumerate() {
        let last = i == b.len() / 4 - 1;
        let pad = chunk.iter().rev().take_while(|&&c| c == b'=').count();
        if pad > 2 || (pad > 0 && !last) {
            return None;
        }
        let mut n = 0u32;
        for &c in &chunk[..4 - pad] {
            n = n << 6 | val(c)?;
        }
        n <<= 6 * pad as u32;
        let bytes = n.to_be_bytes();
        out.extend_from_slice(&bytes[1..4 - pad]);
    }
    Some(out)
}

#[cfg(test)]
mod tests;
