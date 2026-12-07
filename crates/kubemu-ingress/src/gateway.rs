//! The built-in Gateway API implementation's core (ADR 0040): which
//! GatewayClasses and Gateways kubemu owns, the status upstream's API docs
//! ask of an implementation, and the HTTPRoute rules the shell serves on
//! the ingress port next to Ingress routing ([`crate::Table`]).
//!
//! - **Ownership.** A GatewayClass is kubemu's when its `controllerName`
//!   is [`CONTROLLER`]; a Gateway when its class is one of those and has no
//!   `parametersRef` (kubemu takes no parameters). Nothing else is read
//!   for status or routing. On an HTTPRoute only the parents that are
//!   kubemu's Gateways get status.
//! - **Listeners.** `HTTP` and `HTTPS` (certificates from `tls.certificateRefs`,
//!   Secrets in the Gateway's namespace or allowed by a ReferenceGrant);
//!   other protocols are not accepted (`UnsupportedProtocol`). Listeners on
//!   one port with different protocols conflict (`ProtocolConflict`), with
//!   the same protocol and hostname too (`HostnameConflict`). A listener is
//!   served when it is accepted, not conflicted and its references
//!   resolve; its `port` is not bound, every listener shares the ingress
//!   port, `HTTPS` listeners for TLS connections and `HTTP` ones for plain.
//! - **Attachment.** A parentRef attaches a route to the named listener
//!   (`sectionName`) or to every listener of the Gateway that allows it
//!   (`allowedRoutes`: namespaces `Same`, `All` or `Selector`, kinds
//!   `HTTPRoute`) and whose hostname intersects the route's. `port` is
//!   ignored.
//! - **Rules.** Path matches `Exact` and `PathPrefix` (whole elements),
//!   header (`Exact`, names case-insensitive), query parameter (`Exact`)
//!   and method matches; filters `RequestHeaderModifier`,
//!   `ResponseHeaderModifier`, `RequestRedirect` and `URLRewrite`. A rule
//!   using anything else is dropped and reported (`UnsupportedValue`).
//!   `backendRefs` name Service ports, in other namespaces only with a
//!   ReferenceGrant; a reference that does not resolve gets its share of
//!   requests answered 500, as upstream specifies.
//! - **Precedence.** Rules are grouped by the hostname they serve (the
//!   intersection of listener and route hostnames). A request picks the
//!   group of its exact host, else of the longest wildcard suffix, else
//!   the group without a hostname, and does not fall back from the group
//!   it picked. In a group: `Exact` paths, then longer prefixes, then a
//!   method, more headers, more query parameters, then the oldest route
//!   (creation timestamp, namespace, name) and rule order.

use std::collections::{BTreeMap, BTreeSet};

use kubemu_env::Rng;
use serde_json::Value;

use crate::{Certificate, Objects, Target, age_key, deleting, load_certificate, s, service_target};

/// `spec.controllerName` of the GatewayClasses kubemu serves.
pub const CONTROLLER: &str = "kubemu.dev/gateway";
/// The GatewayClass kubemu creates once Gateway API's CRDs are installed.
pub const CLASS: &str = "kubemu";
pub const GROUP: &str = "gateway.networking.k8s.io";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PathMatch {
    Exact(String),
    /// Without a trailing slash (except `/`).
    Prefix(String),
}

/// One `HTTPRouteMatch`; every part must match.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Match {
    pub path: PathMatch,
    pub method: Option<String>,
    /// Lowercase names, first entry per name.
    pub headers: Vec<(String, String)>,
    pub query: Vec<(String, String)>,
}

/// What a request offers for matching.
#[derive(Clone, Copy, Debug)]
pub struct Request<'a> {
    pub method: &'a str,
    /// Without the query.
    pub path: &'a str,
    /// The raw query string, without `?`.
    pub query: &'a str,
    pub headers: &'a [(&'a str, &'a str)],
}

impl Match {
    pub fn matches(&self, r: &Request<'_>) -> bool {
        let path_ok = match &self.path {
            PathMatch::Exact(p) => r.path == p,
            PathMatch::Prefix(p) => {
                p == "/"
                    || r.path
                        .strip_prefix(p.as_str())
                        .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
            }
        };
        let query = |name: &str| {
            r.query
                .split('&')
                .filter(|kv| !kv.is_empty())
                .map(|kv| kv.split_once('=').unwrap_or((kv, "")))
                .find(|(k, _)| *k == name)
                .map(|(_, v)| v)
        };
        path_ok
            && self.method.as_deref().is_none_or(|m| m == r.method)
            && self.headers.iter().all(|(n, v)| {
                r.headers
                    .iter()
                    .find(|(k, _)| k.eq_ignore_ascii_case(n))
                    .is_some_and(|(_, x)| x == v)
            })
            && self.query.iter().all(|(n, v)| query(n) == Some(v.as_str()))
    }

    /// Precedence among matches of one hostname, smallest first.
    fn rank(
        &self,
    ) -> (
        u8,
        std::cmp::Reverse<usize>,
        bool,
        std::cmp::Reverse<usize>,
        std::cmp::Reverse<usize>,
    ) {
        let (kind, len) = match &self.path {
            PathMatch::Exact(p) => (0, p.len()),
            PathMatch::Prefix(p) => (1, p.len()),
        };
        (
            kind,
            std::cmp::Reverse(len),
            self.method.is_none(),
            std::cmp::Reverse(self.headers.len()),
            std::cmp::Reverse(self.query.len()),
        )
    }
}

/// `HTTPHeaderFilter`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HeaderFilter {
    pub set: Vec<(String, String)>,
    pub add: Vec<(String, String)>,
    pub remove: Vec<String>,
}

/// `HTTPPathModifier`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PathRewrite {
    Full(String),
    Prefix(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Filter {
    RequestHeaders(HeaderFilter),
    ResponseHeaders(HeaderFilter),
    Redirect {
        scheme: Option<String>,
        hostname: Option<String>,
        path: Option<PathRewrite>,
        port: Option<u16>,
        status: u16,
    },
    Rewrite {
        hostname: Option<String>,
        path: Option<PathRewrite>,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WeightedBackend {
    pub weight: u32,
    /// `Err`: a reference that does not resolve, answered 500.
    pub target: Result<Target, String>,
}

/// One match of one HTTPRoute rule on one listener.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rule {
    /// `<namespace>/<gateway>/<listener>`, for `X-Kubemu-Gateway`.
    pub listener: String,
    /// The listener's `port`, which redirects derive theirs from.
    pub listener_port: u16,
    /// `<namespace>/<httproute>/<rule index>`, for `X-Kubemu-Route`.
    pub route: String,
    pub matches: Match,
    pub filters: Vec<Filter>,
    pub backends: Vec<WeightedBackend>,
}

impl Rule {
    /// The backend for one request, by weight; `None` when there are no
    /// backends or every weight is zero (500, unless a filter answers).
    pub fn pick(&self, rng: &dyn Rng) -> Option<&WeightedBackend> {
        let total: u64 = self.backends.iter().map(|b| u64::from(b.weight)).sum();
        if total == 0 {
            return None;
        }
        let mut n = rng.below(total);
        self.backends.iter().find(|b| {
            let w = u64::from(b.weight);
            if n < w {
                true
            } else {
                n -= w;
                false
            }
        })
    }

    /// `path` with `rw` applied: a full replacement, or the matched prefix
    /// replaced as upstream's `ReplacePrefixMatch` table specifies
    /// (`/foo/bar` with prefix `/foo` and `/xyz/` is `/xyz/bar`).
    fn rewritten(&self, rw: &PathRewrite, path: &str) -> String {
        match rw {
            PathRewrite::Full(p) => p.clone(),
            PathRewrite::Prefix(with) => {
                let prefix = match &self.matches.path {
                    PathMatch::Prefix(p) | PathMatch::Exact(p) => p.trim_end_matches('/'),
                };
                let rest = path.strip_prefix(prefix).unwrap_or(path);
                let out = format!("{}{rest}", with.trim_end_matches('/'));
                if out.is_empty() { "/".into() } else { out }
            }
        }
    }

    /// The status and `Location` of the rule's `RequestRedirect`, for a
    /// request on a TLS (`tls`) or plain connection for `host`
    /// (normalized), `path` and `query` (without `?`). As upstream
    /// specifies: the port is the filter's, else the scheme's well-known
    /// one when it sets a scheme, else the listener's, and is left out
    /// when it is the scheme's default.
    pub fn redirect(
        &self,
        tls: bool,
        host: &str,
        path: &str,
        query: &str,
    ) -> Option<(u16, String)> {
        self.filters.iter().find_map(|f| {
            let Filter::Redirect {
                scheme,
                hostname,
                path: rw,
                port,
                status,
            } = f
            else {
                return None;
            };
            let explicit = scheme.is_some();
            let scheme = scheme
                .clone()
                .unwrap_or_else(|| if tls { "https" } else { "http" }.into());
            let port = port.unwrap_or(match (explicit, scheme.as_str()) {
                (true, "http") => 80,
                (true, "https") => 443,
                _ => self.listener_port,
            });
            let host = hostname.as_deref().unwrap_or(host);
            let default = matches!((scheme.as_str(), port), ("http", 80) | ("https", 443));
            let port = if default || port == 0 {
                String::new()
            } else {
                format!(":{port}")
            };
            let path = rw
                .as_ref()
                .map_or_else(|| path.to_owned(), |rw| self.rewritten(rw, path));
            let query = if query.is_empty() {
                String::new()
            } else {
                format!("?{query}")
            };
            Some((*status, format!("{scheme}://{host}{port}{path}{query}")))
        })
    }

    /// The Host and path the rule's `URLRewrite` forwards a request for
    /// `path` with, where it changes them.
    pub fn rewrite(&self, path: &str) -> (Option<&str>, Option<String>) {
        self.filters
            .iter()
            .find_map(|f| match f {
                Filter::Rewrite { hostname, path: rw } => Some((
                    hostname.as_deref(),
                    rw.as_ref().map(|rw| self.rewritten(rw, path)),
                )),
                _ => None,
            })
            .unwrap_or((None, None))
    }
}

/// What the shell serves from Gateways.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Routes {
    /// Rules of `HTTP` listeners by the hostname they serve (`foo.example`,
    /// `*.example`, `""` for any), each group in precedence order.
    pub http: BTreeMap<String, Vec<Rule>>,
    /// The same for `HTTPS` listeners.
    pub https: BTreeMap<String, Vec<Rule>>,
    /// Certificates of `HTTPS` listeners by hostname (`""`: none).
    pub certificates: BTreeMap<String, Certificate>,
    /// `(namespace, name)` of the Gateways kubemu owns.
    pub owned: BTreeSet<(String, String)>,
}

/// Whether `pattern` (a hostname, or `*.suffix`, which covers any number
/// of labels before the suffix) matches `host`.
pub fn host_matches(pattern: &str, host: &str) -> bool {
    match pattern.strip_prefix("*.") {
        Some(suffix) => host
            .strip_suffix(suffix)
            .is_some_and(|rest| rest.len() > 1 && rest.ends_with('.')),
        None => pattern == host,
    }
}

/// The entry of `map` for `host`: exact, else the longest wildcard suffix.
pub fn lookup<'a, T>(map: &'a BTreeMap<String, T>, host: &str) -> Option<&'a T> {
    map.get(host).or_else(|| {
        host.match_indices('.')
            .find_map(|(i, _)| map.get(&format!("*{}", &host[i..])))
    })
}

impl Routes {
    /// The group a request on a TLS (`tls`) or plain connection picks,
    /// without the hostname-less group when `specific`.
    pub fn group(&self, tls: bool, host: &str, specific: bool) -> Option<&[Rule]> {
        let m = if tls { &self.https } else { &self.http };
        let g = if specific { lookup(m, host) } else { m.get("") };
        g.map(Vec::as_slice)
    }
}

/// The hostnames a route serves on a listener: their intersection.
fn intersect(listener: Option<&str>, route: &[String]) -> Vec<String> {
    let Some(l) = listener else {
        return if route.is_empty() {
            vec![String::new()]
        } else {
            route.to_vec()
        };
    };
    if route.is_empty() {
        return vec![l.to_owned()];
    }
    // The narrower of the two, when one covers the other.
    let one = |r: &String| -> Option<String> {
        let narrower = match (l.strip_prefix("*."), r.strip_prefix("*.")) {
            (None, None) => l == r,
            (Some(_), None) => host_matches(l, r),
            (None, Some(_)) => return host_matches(r, l).then(|| l.to_owned()),
            (Some(lsuf), Some(rsuf)) => {
                if l == r || host_matches(l, rsuf) {
                    true
                } else {
                    return host_matches(r, lsuf).then(|| l.to_owned());
                }
            }
        };
        narrower.then(|| r.clone())
    };
    let mut out: Vec<String> = route.iter().filter_map(one).collect();
    out.sort();
    out.dedup();
    out
}

/// A condition as upstream's API docs name it; the controller adds the
/// times and generation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Condition {
    pub type_: &'static str,
    pub status: bool,
    pub reason: &'static str,
    pub message: String,
}

fn cond(
    type_: &'static str,
    status: bool,
    reason: &'static str,
    message: impl Into<String>,
) -> Condition {
    Condition {
        type_,
        status,
        reason,
        message: message.into(),
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ListenerStatus {
    pub name: String,
    /// `HTTPRoute`, when the listener takes it.
    pub supported_kinds: Vec<&'static str>,
    pub attached_routes: u32,
    pub conditions: Vec<Condition>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GatewayStatus {
    pub conditions: Vec<Condition>,
    pub listeners: Vec<ListenerStatus>,
}

/// One of kubemu's entries in an HTTPRoute's `status.parents`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParentStatus {
    /// The parentRef as the route gives it.
    pub parent_ref: Value,
    pub conditions: Vec<Condition>,
}

/// Status and routes of the Gateway API objects kubemu owns.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Analysis {
    pub routes: Routes,
    /// Conditions of kubemu's GatewayClasses, by name (without
    /// `SupportedVersion`, which comes from the CRD).
    pub classes: BTreeMap<String, Vec<Condition>>,
    pub gateways: BTreeMap<(String, String), GatewayStatus>,
    /// kubemu's parent entries per HTTPRoute that names a kubemu Gateway.
    pub http_routes: BTreeMap<(String, String), Vec<ParentStatus>>,
    pub warnings: Vec<String>,
}

struct Listener<'a> {
    name: &'a str,
    hostname: Option<String>,
    port: u16,
    tls: bool,
    supported: bool,
    /// Takes HTTPRoutes; `invalid_kinds`: names other kinds too.
    takes_routes: bool,
    invalid_kinds: bool,
    allowed: &'a Value,
    conflict: Option<&'static str>,
    refs: Result<Option<Certificate>, (&'static str, String)>,
    attached: u32,
}

impl Listener<'_> {
    fn valid(&self) -> bool {
        self.supported && self.conflict.is_none()
    }

    fn served(&self) -> bool {
        self.valid() && !self.invalid_kinds && self.refs.is_ok()
    }
}

/// Whether a ReferenceGrant in `to_ns` lets a `from_kind` in `from_ns`
/// refer to the core `to_kind` named `to_name`.
fn granted(
    o: &Objects<'_>,
    from_kind: &str,
    from_ns: &str,
    to_kind: &str,
    to_ns: &str,
    to_name: &str,
) -> bool {
    o.reference_grants.iter().any(|g| {
        s(&g["metadata"], "namespace") == to_ns
            && !deleting(g)
            && g["spec"]["from"].as_array().into_iter().flatten().any(|f| {
                s(f, "group") == GROUP && s(f, "kind") == from_kind && s(f, "namespace") == from_ns
            })
            && g["spec"]["to"].as_array().into_iter().flatten().any(|t| {
                s(t, "group").is_empty()
                    && s(t, "kind") == to_kind
                    && t["name"].as_str().is_none_or(|n| n == to_name)
            })
    })
}

fn lower(v: &Value) -> Option<String> {
    v.as_str()
        .filter(|h| !h.is_empty())
        .map(str::to_ascii_lowercase)
}

fn pairs(v: &Value) -> Vec<(String, String)> {
    v.as_array()
        .into_iter()
        .flatten()
        .map(|h| (s(h, "name").to_owned(), s(h, "value").to_owned()))
        .collect()
}

fn header_filter(v: &Value) -> HeaderFilter {
    HeaderFilter {
        set: pairs(&v["set"]),
        add: pairs(&v["add"]),
        remove: v["remove"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|n| n.as_str().map(str::to_owned))
            .collect(),
    }
}

fn path_rewrite(v: &Value) -> Option<PathRewrite> {
    match s(v, "type") {
        "ReplaceFullPath" => Some(PathRewrite::Full(s(v, "replaceFullPath").to_owned())),
        "ReplacePrefixMatch" => Some(PathRewrite::Prefix(s(v, "replacePrefixMatch").to_owned())),
        _ => None,
    }
}

fn compile_filter(f: &Value) -> Result<Filter, String> {
    let opt = |v: &Value| v.as_str().map(str::to_owned);
    Ok(match s(f, "type") {
        "RequestHeaderModifier" => {
            Filter::RequestHeaders(header_filter(&f["requestHeaderModifier"]))
        }
        "ResponseHeaderModifier" => {
            Filter::ResponseHeaders(header_filter(&f["responseHeaderModifier"]))
        }
        "RequestRedirect" => {
            let r = &f["requestRedirect"];
            Filter::Redirect {
                scheme: opt(&r["scheme"]),
                hostname: opt(&r["hostname"]),
                path: path_rewrite(&r["path"]),
                port: r["port"].as_u64().and_then(|p| u16::try_from(p).ok()),
                status: r["statusCode"]
                    .as_u64()
                    .and_then(|c| u16::try_from(c).ok())
                    .unwrap_or(302),
            }
        }
        "URLRewrite" => {
            let r = &f["urlRewrite"];
            Filter::Rewrite {
                hostname: opt(&r["hostname"]),
                path: path_rewrite(&r["path"]),
            }
        }
        other => return Err(format!("filter {other} is not supported")),
    })
}

fn compile_match(m: &Value) -> Result<Match, String> {
    let p = &m["path"];
    let value = p["value"].as_str().unwrap_or("/");
    let path = match p["type"].as_str().unwrap_or("PathPrefix") {
        "Exact" => PathMatch::Exact(value.to_owned()),
        "PathPrefix" => {
            let t = value.trim_end_matches('/');
            PathMatch::Prefix(if t.is_empty() { "/".into() } else { t.into() })
        }
        other => return Err(format!("path match type {other} is not supported")),
    };
    // Only the first entry per name counts, as upstream specifies.
    let entries = |v: &Value, what: &str, fold: bool| -> Result<Vec<(String, String)>, String> {
        let mut out: Vec<(String, String)> = Vec::new();
        for h in v.as_array().into_iter().flatten() {
            let ty = h["type"].as_str().unwrap_or("Exact");
            if ty != "Exact" {
                return Err(format!("{what} match type {ty} is not supported"));
            }
            let mut name = s(h, "name").to_owned();
            if fold {
                name.make_ascii_lowercase();
            }
            if !out.iter().any(|(n, _)| *n == name) {
                out.push((name, s(h, "value").to_owned()));
            }
        }
        Ok(out)
    };
    Ok(Match {
        path,
        method: m["method"].as_str().map(str::to_owned),
        headers: entries(&m["headers"], "header", true)?,
        query: entries(&m["queryParams"], "query parameter", false)?,
    })
}

struct Compiled {
    matches: Vec<Match>,
    filters: Vec<Filter>,
    backends: Vec<WeightedBackend>,
}

/// A rule as served, or why it is not; and the first backend reference
/// that does not resolve, with its reason.
fn compile_rule(
    o: &Objects<'_>,
    ns: &str,
    rule: &Value,
    refs: &mut Option<(&'static str, String)>,
) -> Result<Compiled, String> {
    for unsupported in ["timeouts", "retry", "sessionPersistence"] {
        if !rule[unsupported].is_null() {
            return Err(format!("{unsupported} is not supported"));
        }
    }
    let matches = match rule["matches"].as_array() {
        Some(ms) if !ms.is_empty() => ms.iter().map(compile_match).collect::<Result<_, _>>()?,
        _ => vec![Match {
            path: PathMatch::Prefix("/".into()),
            method: None,
            headers: Vec::new(),
            query: Vec::new(),
        }],
    };
    let filters = rule["filters"]
        .as_array()
        .into_iter()
        .flatten()
        .map(compile_filter)
        .collect::<Result<_, _>>()?;
    let mut backends = Vec::new();
    for b in rule["backendRefs"].as_array().into_iter().flatten() {
        if b["filters"].as_array().is_some_and(|f| !f.is_empty()) {
            return Err("filters on backendRefs are not supported".into());
        }
        let weight = b["weight"]
            .as_u64()
            .map_or(1, |w| u32::try_from(w).unwrap_or(u32::MAX));
        let target = backend_target(o, ns, b);
        if let Err((reason, msg)) = &target
            && refs.is_none()
        {
            *refs = Some((reason, msg.clone()));
        }
        backends.push(WeightedBackend {
            weight,
            target: target.map_err(|(_, m)| m),
        });
    }
    Ok(Compiled {
        matches,
        filters,
        backends,
    })
}

fn backend_target(
    o: &Objects<'_>,
    route_ns: &str,
    b: &Value,
) -> Result<Target, (&'static str, String)> {
    let (group, kind) = (s(b, "group"), b["kind"].as_str().unwrap_or("Service"));
    let name = s(b, "name");
    if !group.is_empty() || kind != "Service" {
        let g = if group.is_empty() { "core" } else { group };
        return Err((
            "InvalidKind",
            format!("backendRef {name}: kind {kind} of group {g} is not supported"),
        ));
    }
    let ns = b["namespace"].as_str().unwrap_or(route_ns);
    if ns != route_ns && !granted(o, "HTTPRoute", route_ns, "Service", ns, name) {
        return Err((
            "RefNotPermitted",
            format!("backendRef to Service {ns}/{name} is not permitted by any ReferenceGrant"),
        ));
    }
    let Some(svc) = o.services.iter().find(|v| {
        let m = &v["metadata"];
        s(m, "namespace") == ns && s(m, "name") == name && !deleting(v)
    }) else {
        return Err(("BackendNotFound", format!("Service {ns}/{name} not found")));
    };
    let Some(port) = b["port"].as_u64() else {
        return Err((
            "BackendNotFound",
            format!("backendRef to Service {ns}/{name} has no port"),
        ));
    };
    let has_port = svc["spec"]["ports"]
        .as_array()
        .into_iter()
        .flatten()
        .any(|p| {
            p["port"].as_u64() == Some(port) && p["protocol"].as_str().unwrap_or("TCP") == "TCP"
        });
    if !has_port && svc["spec"]["type"] != "ExternalName" {
        return Err((
            "BackendNotFound",
            format!("Service {ns}/{name} has no TCP port {port}"),
        ));
    }
    Ok(service_target(
        o,
        ns,
        name,
        &serde_json::json!({"number": port}),
    ))
}

/// The listeners of Gateway `gw` (namespace `ns`), with their own
/// conditions decided.
fn listeners<'a>(
    o: &Objects<'a>,
    ns: &str,
    gw: &'a Value,
    warnings: &mut Vec<String>,
) -> Vec<Listener<'a>> {
    let mut out: Vec<Listener<'a>> = Vec::new();
    let specs: Vec<&Value> = gw["spec"]["listeners"]
        .as_array()
        .into_iter()
        .flatten()
        .collect();
    for l in &specs {
        let protocol = s(l, "protocol");
        let supported = matches!(protocol, "HTTP" | "HTTPS");
        let kinds = l["allowedRoutes"]["kinds"]
            .as_array()
            .filter(|k| !k.is_empty());
        let (takes_routes, invalid_kinds) = match kinds {
            None => (supported, false),
            Some(ks) => {
                let ok = |k: &Value| {
                    k["group"].as_str().unwrap_or(GROUP) == GROUP && k["kind"] == "HTTPRoute"
                };
                (
                    supported && ks.iter().any(ok),
                    ks.iter().any(|k| !ok(k)) || !supported,
                )
            }
        };
        let tls = protocol == "HTTPS";
        let refs = if tls && supported {
            listener_certificate(o, ns, l)
        } else {
            Ok(None)
        };
        if let Err((_, m)) = &refs {
            warnings.push(format!(
                "gateway {ns}/{} listener {}: {m}",
                s(&gw["metadata"], "name"),
                s(l, "name")
            ));
        }
        out.push(Listener {
            name: s(l, "name"),
            hostname: lower(&l["hostname"]),
            port: l["port"]
                .as_u64()
                .and_then(|p| u16::try_from(p).ok())
                .unwrap_or(0),
            tls,
            supported,
            takes_routes,
            invalid_kinds,
            allowed: &l["allowedRoutes"]["namespaces"],
            conflict: None,
            refs,
            attached: 0,
        });
    }
    // Conflicts among listeners on one port.
    for i in 0..out.len() {
        let port = &specs[i]["port"];
        let same_port: Vec<usize> = (0..out.len())
            .filter(|&j| specs[j]["port"] == *port)
            .collect();
        let protocols: BTreeSet<&str> =
            same_port.iter().map(|&j| s(specs[j], "protocol")).collect();
        out[i].conflict = if protocols.len() > 1 {
            Some("ProtocolConflict")
        } else if same_port
            .iter()
            .any(|&j| j != i && out[j].hostname == out[i].hostname)
        {
            Some("HostnameConflict")
        } else {
            None
        };
    }
    out
}

fn listener_certificate(
    o: &Objects<'_>,
    ns: &str,
    l: &Value,
) -> Result<Option<Certificate>, (&'static str, String)> {
    let refs: Vec<&Value> = l["tls"]["certificateRefs"]
        .as_array()
        .into_iter()
        .flatten()
        .collect();
    if refs.is_empty() {
        return Err((
            "InvalidCertificateRef",
            "an HTTPS listener needs tls.certificateRefs".into(),
        ));
    }
    let mut first = None;
    for r in refs {
        let (group, kind, name) = (
            s(r, "group"),
            r["kind"].as_str().unwrap_or("Secret"),
            s(r, "name"),
        );
        if !group.is_empty() || kind != "Secret" {
            return Err((
                "InvalidCertificateRef",
                format!("certificateRef {name}: kind {kind} is not supported"),
            ));
        }
        let sns = r["namespace"].as_str().unwrap_or(ns);
        if sns != ns && !granted(o, "Gateway", ns, "Secret", sns, name) {
            return Err((
                "RefNotPermitted",
                format!(
                    "certificateRef to Secret {sns}/{name} is not permitted by any ReferenceGrant"
                ),
            ));
        }
        match load_certificate(o, sns, name) {
            Ok(c) => {
                first.get_or_insert(c);
            }
            Err(p) => return Err(("InvalidCertificateRef", format!("Secret {sns}/{name} {p}"))),
        }
    }
    Ok(first)
}

/// Whether a listener's `allowedRoutes.namespaces` lets routes from
/// `route_ns` attach to a Gateway in `gw_ns`.
fn allows(o: &Objects<'_>, allowed: &Value, gw_ns: &str, route_ns: &str) -> bool {
    match allowed["from"].as_str().unwrap_or("Same") {
        "All" => true,
        "Selector" => o.namespaces.iter().any(|n| {
            s(&n["metadata"], "name") == route_ns
                && kubemu_net::selector_matches(
                    &allowed["selector"],
                    n["metadata"]["labels"].as_object(),
                )
        }),
        _ => gw_ns == route_ns,
    }
}

fn key(v: &Value) -> (String, String) {
    let m = &v["metadata"];
    (s(m, "namespace").to_owned(), s(m, "name").to_owned())
}

/// Ownership, status and routes; `address` is where the ingress port is
/// reachable, if the cluster has one.
pub fn analyze(o: &Objects<'_>, address: Option<&str>) -> Analysis {
    let mut a = Analysis::default();
    let ours: BTreeSet<&str> = o
        .gateway_classes
        .iter()
        .filter(|c| c["spec"]["controllerName"] == CONTROLLER && !deleting(c))
        .map(|c| s(&c["metadata"], "name"))
        .collect();
    for c in &o.gateway_classes {
        let name = s(&c["metadata"], "name");
        if !ours.contains(name) {
            continue;
        }
        let accepted = if c["spec"]["parametersRef"].is_null() {
            cond(
                "Accepted",
                true,
                "Accepted",
                "kubemu serves this class on the cluster's ingress port",
            )
        } else {
            cond(
                "Accepted",
                false,
                "InvalidParameters",
                "kubemu's GatewayClasses take no parametersRef",
            )
        };
        a.classes.insert(name.to_owned(), vec![accepted]);
    }
    let accepted_class = |n: &str| a.classes.get(n).is_some_and(|c| c[0].status);
    let mut gws: Vec<&Value> = o
        .gateways
        .iter()
        .copied()
        .filter(|g| !deleting(g) && accepted_class(s(&g["spec"], "gatewayClassName")))
        .collect();
    gws.sort_by(|x, y| age_key(x).cmp(&age_key(y)));
    let mut ls: Vec<Vec<Listener<'_>>> = gws
        .iter()
        .map(|g| listeners(o, s(&g["metadata"], "namespace"), g, &mut a.warnings))
        .collect();
    for g in &gws {
        a.routes.owned.insert(key(g));
    }

    let mut routes: Vec<&Value> = o
        .http_routes
        .iter()
        .copied()
        .filter(|r| !deleting(r))
        .collect();
    routes.sort_by(|x, y| age_key(x).cmp(&age_key(y)));
    // (listener key, tls, hostname, rule) in route order, sorted per group below.
    let mut served: Vec<(bool, String, Rule)> = Vec::new();
    for r in routes {
        let (ns, name) = key(r);
        let hostnames: Vec<String> = r["spec"]["hostnames"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(lower)
            .collect();
        // Rules first: their validity is the same for every parent.
        let mut refs = None;
        let mut invalid = Vec::new();
        let mut rules = Vec::new();
        let specs: Vec<&Value> = r["spec"]["rules"]
            .as_array()
            .into_iter()
            .flatten()
            .collect();
        for (i, rule) in specs.iter().enumerate() {
            match compile_rule(o, &ns, rule, &mut refs) {
                Ok(c) => rules.push((i, c)),
                Err(e) => invalid.push(format!("rule {i}: {e}")),
            }
        }
        if let Some((_, m)) = &refs {
            a.warnings.push(format!("httproute {ns}/{name}: {m}"));
        }
        let mut parents = Vec::new();
        let mut attached: BTreeSet<(usize, usize)> = BTreeSet::new();
        for p in r["spec"]["parentRefs"].as_array().into_iter().flatten() {
            if p["group"].as_str().unwrap_or(GROUP) != GROUP
                || p["kind"].as_str().unwrap_or("Gateway") != "Gateway"
            {
                continue;
            }
            let pns = p["namespace"].as_str().unwrap_or(&ns);
            let Some(gi) = gws
                .iter()
                .position(|g| key(g) == (pns.to_owned(), s(p, "name").to_owned()))
            else {
                continue;
            };
            let section = p["sectionName"].as_str();
            let named: Vec<usize> = (0..ls[gi].len())
                .filter(|&li| section.is_none_or(|n| ls[gi][li].name == n))
                .collect();
            let allowed: Vec<usize> = named
                .iter()
                .copied()
                .filter(|&li| ls[gi][li].takes_routes && allows(o, ls[gi][li].allowed, pns, &ns))
                .collect();
            let hosted: Vec<(usize, Vec<String>)> = allowed
                .iter()
                .map(|&li| (li, intersect(ls[gi][li].hostname.as_deref(), &hostnames)))
                .filter(|(_, h)| !h.is_empty())
                .collect();
            let accepted = if named.is_empty() {
                cond(
                    "Accepted",
                    false,
                    "NoMatchingParent",
                    format!(
                        "Gateway {pns}/{} has no listener {}",
                        s(p, "name"),
                        section.unwrap_or("")
                    ),
                )
            } else if allowed.is_empty() {
                cond(
                    "Accepted",
                    false,
                    "NotAllowedByListeners",
                    "no listener of the Gateway allows this route",
                )
            } else if hosted.is_empty() {
                cond(
                    "Accepted",
                    false,
                    "NoMatchingListenerHostname",
                    "no listener hostname matches the route's hostnames",
                )
            } else if !specs.is_empty() && rules.is_empty() {
                cond("Accepted", false, "UnsupportedValue", invalid.join("; "))
            } else {
                cond("Accepted", true, "Accepted", "the route is accepted")
            };
            let resolved = match &refs {
                Some((reason, m)) => cond("ResolvedRefs", false, reason, m.clone()),
                None => cond(
                    "ResolvedRefs",
                    true,
                    "ResolvedRefs",
                    "all references are resolved",
                ),
            };
            let mut conditions = vec![accepted, resolved];
            if !invalid.is_empty() && !rules.is_empty() {
                conditions.push(cond(
                    "PartiallyInvalid",
                    true,
                    "UnsupportedValue",
                    invalid.join("; "),
                ));
            }
            parents.push(ParentStatus {
                parent_ref: p.clone(),
                conditions,
            });
            for (li, hosts) in hosted {
                if !attached.insert((gi, li)) {
                    continue;
                }
                let l = &mut ls[gi][li];
                l.attached += 1;
                if !l.served() {
                    continue;
                }
                let lkey = format!("{pns}/{}/{}", s(p, "name"), l.name);
                for (ri, c) in &rules {
                    for m in &c.matches {
                        for h in &hosts {
                            served.push((
                                l.tls,
                                h.clone(),
                                Rule {
                                    listener: lkey.clone(),
                                    listener_port: l.port,
                                    route: format!("{ns}/{name}/{ri}"),
                                    matches: m.clone(),
                                    filters: c.filters.clone(),
                                    backends: c.backends.clone(),
                                },
                            ));
                        }
                    }
                }
            }
        }
        if !parents.is_empty() {
            a.http_routes.insert((ns, name), parents);
        }
    }
    for (tls, host, rule) in served {
        let m = if tls {
            &mut a.routes.https
        } else {
            &mut a.routes.http
        };
        m.entry(host).or_default().push(rule);
    }
    for rules in a
        .routes
        .http
        .values_mut()
        .chain(a.routes.https.values_mut())
    {
        // Stable: route age and rule order break ties.
        rules.sort_by_key(|r| r.matches.rank());
    }

    for (g, ls) in gws.iter().zip(&ls) {
        for l in ls.iter().filter(|l| l.served()) {
            if let Ok(Some(c)) = &l.refs {
                a.routes
                    .certificates
                    .entry(l.hostname.clone().unwrap_or_default())
                    .or_insert_with(|| c.clone());
            }
        }
        a.gateways.insert(key(g), gateway_status(ls, address));
    }
    a
}

fn gateway_status(ls: &[Listener<'_>], address: Option<&str>) -> GatewayStatus {
    let bad: Vec<&str> = ls.iter().filter(|l| !l.served()).map(|l| l.name).collect();
    let valid = ls.iter().any(Listener::valid);
    let accepted = match (bad.is_empty(), valid) {
        (true, _) => cond("Accepted", true, "Accepted", "the Gateway is accepted"),
        (false, v) => cond(
            "Accepted",
            v,
            "ListenersNotValid",
            format!("listeners not valid: {}", bad.join(", ")),
        ),
    };
    let programmed = match (accepted.status, address) {
        (false, _) => cond(
            "Programmed",
            false,
            "Invalid",
            "the Gateway is not accepted",
        ),
        (true, None) => cond(
            "Programmed",
            false,
            "AddressNotAssigned",
            "the cluster has no ingress port (kubemu up --ingress-port)",
        ),
        (true, Some(a)) => cond(
            "Programmed",
            true,
            "Programmed",
            format!("served on the cluster's ingress port at {a}"),
        ),
    };
    let listeners = ls
        .iter()
        .map(|l| {
            let accepted = if l.supported {
                cond("Accepted", true, "Accepted", "the listener is accepted")
            } else {
                cond(
                    "Accepted",
                    false,
                    "UnsupportedProtocol",
                    "kubemu serves HTTP and HTTPS listeners only",
                )
            };
            let resolved = if l.invalid_kinds {
                cond(
                    "ResolvedRefs",
                    false,
                    "InvalidRouteKinds",
                    "kubemu's listeners take HTTPRoutes only",
                )
            } else {
                match &l.refs {
                    Ok(_) => cond(
                        "ResolvedRefs",
                        true,
                        "ResolvedRefs",
                        "all references are resolved",
                    ),
                    Err((reason, m)) => cond("ResolvedRefs", false, reason, m.clone()),
                }
            };
            let conflicted = match l.conflict {
                Some(reason) => cond(
                    "Conflicted",
                    true,
                    reason,
                    "another listener on this port conflicts",
                ),
                None => cond("Conflicted", false, "NoConflicts", "no conflicts"),
            };
            let programmed = match (l.served(), address) {
                (false, _) => cond("Programmed", false, "Invalid", "the listener is not valid"),
                (true, None) => cond(
                    "Programmed",
                    false,
                    "Pending",
                    "the cluster has no ingress port",
                ),
                (true, Some(_)) => cond(
                    "Programmed",
                    true,
                    "Programmed",
                    "served on the cluster's ingress port",
                ),
            };
            ListenerStatus {
                name: l.name.to_owned(),
                supported_kinds: if l.takes_routes {
                    vec!["HTTPRoute"]
                } else {
                    Vec::new()
                },
                attached_routes: l.attached,
                conditions: vec![accepted, programmed, resolved, conflicted],
            }
        })
        .collect();
    GatewayStatus {
        conditions: vec![accepted, programmed],
        listeners,
    }
}

#[cfg(test)]
mod tests;
