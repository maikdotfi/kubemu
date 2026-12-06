//! Validation of `networking.k8s.io/v1` Ingresses, IngressClasses and
//! NetworkPolicies (ADR 0013, 0037), from `pkg/apis/networking/validation` at v1.37.3, with
//! the options its update paths derive from the stored object. Metadata
//! is checked by the caller.
//!
//! Ported, for Ingresses: `defaultBackend` or rules; rule hosts (DNS-1123
//! subdomains, `*.` wildcards, no IP addresses); HTTP paths (pathType,
//! absolute paths, the sequences Exact and Prefix paths may not hold);
//! backends (service or resource, service name, port name or number);
//! TLS hosts and secret names; `ingressClassName` and the class
//! annotation; on update, the allowances for stored TLS secret names
//! and wildcard rules that no longer pass; on `/status`, load balancer
//! IPs and hostnames. For IngressClasses: the controller (required,
//! domain-prefixed path, length, immutable) and parameters. For
//! NetworkPolicies: selectors (invalid label values allowed when the
//! stored pod selector has them), ports and `endPort`, peers, `ipBlock`
//! CIDRs (strict, but those the stored policy has) and `except` subsets,
//! and `policyTypes`. What is not
//! ported is in [`crate::validation::UNPORTED`].

use serde_json::{Map, Value};

use crate::field::{
    Cause, forbidden, invalid, invalid_json, invalid_num, not_supported, not_supported_json,
    required,
};
use crate::meta::{NameRule, is_label, name_errors};
use crate::validation::{legacy_ip, port_name_errors, sloppy_ipv4, str_of};
use crate::workloads::{label_selector, label_selector_with};

type Obj = Map<String, Value>;

const INGRESS_CLASS_ANNOTATION: &str = "kubernetes.io/ingress.class";
const MAX_CONTROLLER_LEN: usize = 250;
const PATH_TYPES: [&str; 3] = ["Exact", "ImplementationSpecific", "Prefix"];
const INVALID_PATH_SEQUENCES: [&str; 5] = ["//", "/./", "/../", "%2f", "%2F"];
const INVALID_PATH_SUFFIXES: [&str; 2] = ["/..", "/."];
const SCOPES: [&str; 2] = ["Cluster", "Namespace"];
const WILDCARD_MSG: &str = "a wildcard DNS-1123 subdomain must start with '*.', followed by a valid DNS subdomain, which must consist of lower case alphanumeric characters, '-' or '.' and end with an alphanumeric character (e.g. '*.example.com', regex used for validation is '\\*\\.[a-z0-9]([-a-z0-9]*[a-z0-9])?(\\.[a-z0-9]([-a-z0-9]*[a-z0-9])?)*')";
/// Backend service names on create and update: DNS-1123 labels
/// (`RelaxedServiceNameValidation`, GA in 1.37).
const RELAXED_SERVICE_NAME: NameRule = NameRule::Dns1123Label;
const HTTP_PATH_FMT: &str = r"[A-Za-z0-9/\-._~%!$&'()*+,;=:]+";

/// Upstream's options, from the stored object on update.
#[derive(Clone, Copy, Default)]
struct Options {
    allow_invalid_secret_name: bool,
    allow_invalid_wildcard_host_rule: bool,
}

pub(crate) fn validate(kind: &str, obj: &Value, old: Option<&Value>, c: &mut Vec<Cause>) {
    match kind {
        "Ingress" => {
            let opts = old.map_or(Options::default(), |o| Options {
                allow_invalid_secret_name: allow_invalid_secret_name(o),
                allow_invalid_wildcard_host_rule: allow_invalid_wildcard_host_rule(o),
            });
            ingress_spec(spec(obj), opts, c);
            if old.is_none() {
                class_annotation(obj, c);
            }
        }
        "IngressClass" => {
            if let Some(old) = old {
                let (n, o) = (
                    str_of(spec(obj), "controller"),
                    str_of(spec(old), "controller"),
                );
                if n != o {
                    c.push(invalid("spec.controller", n, "field is immutable"));
                }
            }
            ingress_class_spec(spec(obj), c);
        }
        "NetworkPolicy" => network_policy(spec(obj), old.map(spec), c),
        _ => {}
    }
}

/// `ValidateNetworkPolicySpec` with the options of
/// `ValidationOptionsForNetworking` and, on update,
/// `ValidateNetworkPolicyUpdate` (CIDRs the stored policy has pass).
fn network_policy(spec: &Obj, old: Option<&Obj>, c: &mut Vec<Cause>) {
    // A missing podSelector is `{}` in Go, which is valid.
    let lenient = old.is_some_and(|o| {
        let mut errs = Vec::new();
        label_selector(o.get("podSelector"), "", &mut errs);
        !errs.is_empty()
    });
    let existing: Vec<&str> = old
        .into_iter()
        .flat_map(policy_peers)
        .filter_map(|p| p.get("ipBlock").and_then(Value::as_object))
        .flat_map(|b| {
            let except = b
                .get("except")
                .and_then(Value::as_array)
                .into_iter()
                .flatten();
            std::iter::once(str_of(b, "cidr")).chain(except.map(|v| v.as_str().unwrap_or("")))
        })
        .collect();
    label_selector_with(spec.get("podSelector"), "spec.podSelector", lenient, c);
    for (dir, peers) in [("ingress", "from"), ("egress", "to")] {
        for (i, rule) in objects_of(spec, dir).enumerate() {
            let rp = format!("spec.{dir}[{i}]");
            for (j, port) in objects_of(rule, "ports").enumerate() {
                policy_port(port, &format!("{rp}.ports[{j}]"), c);
            }
            for (j, peer) in objects_of(rule, peers).enumerate() {
                policy_peer(peer, &format!("{rp}.{peers}[{j}]"), lenient, &existing, c);
            }
        }
    }
    let types = spec.get("policyTypes").and_then(Value::as_array);
    let types = types.map(Vec::as_slice).unwrap_or_default();
    if types.len() > 2 {
        c.push(invalid_json(
            "spec.policyTypes",
            &Value::from(types.to_vec()),
            "may not specify more than two policyTypes",
        ));
        return;
    }
    for (i, t) in types.iter().enumerate() {
        if !matches!(t.as_str(), Some("Ingress" | "Egress")) {
            c.push(not_supported_json(
                &format!("spec.policyTypes[{i}]"),
                t,
                &["Ingress", "Egress"],
            ));
        }
    }
}

fn objects_of<'a>(m: &'a Obj, k: &str) -> impl Iterator<Item = &'a Obj> {
    m.get(k)
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_object)
}

/// The peers of every ingress and egress rule.
fn policy_peers(spec: &Obj) -> impl Iterator<Item = &Obj> {
    [("ingress", "from"), ("egress", "to")]
        .into_iter()
        .flat_map(move |(dir, peers)| objects_of(spec, dir).flat_map(move |r| objects_of(r, peers)))
}

/// `ValidateNetworkPolicyPort`.
fn policy_port(port: &Obj, path: &str, c: &mut Vec<Cause>) {
    if let Some(p) = present(port, "protocol") {
        let p = p.as_str().unwrap_or("");
        if !matches!(p, "TCP" | "UDP" | "SCTP") {
            c.push(not_supported(
                &format!("{path}.protocol"),
                p,
                &["TCP", "UDP", "SCTP"],
            ));
        }
    }
    let end = present(port, "endPort").and_then(Value::as_i64);
    let end_path = format!("{path}.endPort");
    match present(port, "port") {
        Some(Value::String(name)) => {
            if let Some(e) = end {
                c.push(invalid_num(
                    &end_path,
                    e,
                    "may not be specified when `port` is non-numeric",
                ));
            }
            for msg in port_name_errors(name) {
                c.push(invalid(&format!("{path}.port"), name, msg));
            }
        }
        Some(n) => {
            let n = n.as_i64().unwrap_or(0);
            port_range(n, &format!("{path}.port"), c);
            if let Some(e) = end {
                if e < n {
                    c.push(invalid_num(
                        &end_path,
                        e,
                        "must be greater than or equal to `port`",
                    ));
                }
                port_range(e, &end_path, c);
            }
        }
        None => {
            if let Some(e) = end {
                c.push(invalid_num(
                    &end_path,
                    e,
                    "may not be specified when `port` is not specified",
                ));
            }
        }
    }
}

/// `validation.IsValidPortNum`.
fn port_range(n: i64, path: &str, c: &mut Vec<Cause>) {
    if !(1..=65535).contains(&n) {
        c.push(invalid_num(
            path,
            n,
            "must be between 1 and 65535, inclusive",
        ));
    }
}

/// `ValidateNetworkPolicyPeer`.
fn policy_peer(peer: &Obj, path: &str, lenient: bool, existing: &[&str], c: &mut Vec<Cause>) {
    let mut n = 0;
    for k in ["podSelector", "namespaceSelector"] {
        if let Some(sel) = present(peer, k) {
            n += 1;
            label_selector_with(Some(sel), &format!("{path}.{k}"), lenient, c);
        }
    }
    let block = present(peer, "ipBlock");
    if let Some(b) = block {
        n += 1;
        ip_block(
            b.as_object().unwrap_or(spec(&Value::Null)),
            &format!("{path}.ipBlock"),
            existing,
            c,
        );
    }
    if n == 0 {
        c.push(required(path, "must specify a peer"));
    } else if n > 1 && block.is_some() {
        c.push(forbidden(
            path,
            "may not specify both ipBlock and another peer",
        ));
    }
}

/// `ValidateIPBlock`.
fn ip_block(b: &Obj, path: &str, existing: &[&str], c: &mut Vec<Cause>) {
    let cidr = str_of(b, "cidr");
    if cidr.is_empty() {
        c.push(required(&format!("{path}.cidr"), ""));
        return;
    }
    let Some(net) = legacy_cidr(&format!("{path}.cidr"), cidr, existing, c) else {
        return;
    };
    for (i, e) in b
        .get("except")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .enumerate()
    {
        let e = e.as_str().unwrap_or("");
        let ep = format!("{path}.except[{i}]");
        let Some(except) = legacy_cidr(&ep, e, existing, c) else {
            continue;
        };
        if !net.contains(&except.ip) || net.ones >= except.ones {
            c.push(invalid(&ep, e, "must be a strict subset of `cidr`"));
        }
    }
}

/// A `net.IPNet` as Go's `netutils.ParseCIDRSloppy` returns it: the
/// masked address (4 bytes for an IPv4 literal, else 16) and the mask's
/// length in bits.
struct GoNet {
    ip: Vec<u8>,
    ones: u32,
    bits: u32,
}

impl GoNet {
    /// `IP.To4`: the IPv4 address of a 4-byte or IPv4-mapped address.
    fn to4(ip: &[u8]) -> Option<&[u8]> {
        match ip.len() {
            4 => Some(ip),
            16 if ip[..10].iter().all(|&b| b == 0) && ip[10] == 0xff && ip[11] == 0xff => {
                Some(&ip[12..])
            }
            _ => None,
        }
    }

    /// `IPNet.Contains`.
    fn contains(&self, ip: &[u8]) -> bool {
        let nn = GoNet::to4(&self.ip).unwrap_or(&self.ip);
        let mut mask = mask_bytes(self.ones, self.bits);
        if mask.len() == 16 && nn.len() == 4 {
            mask.drain(..12);
        }
        if mask.len() != nn.len() {
            return false;
        }
        let ip = GoNet::to4(ip).unwrap_or(ip);
        ip.len() == nn.len() && (0..nn.len()).all(|i| ip[i] & mask[i] == nn[i] & mask[i])
    }
}

fn mask_bytes(ones: u32, bits: u32) -> Vec<u8> {
    (0..bits / 8)
        .map(|i| {
            let left = ones.saturating_sub(i * 8).min(8);
            (0xffu16 << (8 - left)) as u8
        })
        .collect()
}

/// `IsValidCIDRForLegacyField` with strict validation (on by default
/// since 1.36): CIDRs a stored object already had pass unchecked.
/// Returns the network when `ParseCIDRSloppy` accepts it.
fn legacy_cidr(path: &str, value: &str, existing: &[&str], c: &mut Vec<Cause>) -> Option<GoNet> {
    let parsed = parse_cidr_sloppy(value);
    if existing.contains(&value) {
        return parsed;
    }
    let Some(net) = parsed else {
        c.push(invalid(
            path,
            value,
            "must be a valid CIDR value, (e.g. 10.9.8.0/24 or 2001:db8::/64)",
        ));
        return None;
    };
    let (ip, bits) = value.split_once('/').unwrap_or_default();
    let strict = ip.parse::<std::net::IpAddr>().is_ok() && (bits == "0" || !bits.starts_with('0'));
    let detail = if !strict {
        Some("must not have leading 0s in IP or prefix length")
    } else if ip
        .parse::<std::net::Ipv6Addr>()
        .is_ok_and(|a| a.to_ipv4_mapped().is_some())
    {
        Some("must not have an IPv4-mapped IPv6 address")
    } else if !unmasked_zero(ip, net.ones) {
        Some("must not have bits set beyond the prefix length")
    } else {
        None
    };
    if let Some(d) = detail {
        c.push(invalid(path, value, d));
    }
    Some(net)
}

/// Whether `ip`'s bits after the first `ones` are zero.
fn unmasked_zero(ip: &str, ones: u32) -> bool {
    match ip.parse::<std::net::IpAddr>() {
        Ok(std::net::IpAddr::V4(a)) => u32::from(a).checked_shl(ones).unwrap_or(0) == 0,
        Ok(std::net::IpAddr::V6(a)) => u128::from(a).checked_shl(ones).unwrap_or(0) == 0,
        Err(_) => true,
    }
}

/// Go's `net.ParseCIDR` with `ParseIPSloppy`'s IPv4 (leading zeros).
fn parse_cidr_sloppy(s: &str) -> Option<GoNet> {
    let (ip, bits) = s.split_once('/')?;
    let (addr, len): (Vec<u8>, u32) = if sloppy_ipv4(ip) {
        let o: Vec<u8> = ip
            .split('.')
            .map(|p| p.parse::<u16>().unwrap_or(0) as u8)
            .collect();
        (o, 32)
    } else if ip.contains(':') {
        (
            ip.parse::<std::net::Ipv6Addr>().ok()?.octets().to_vec(),
            128,
        )
    } else {
        return None;
    };
    if bits.is_empty() || !bits.bytes().all(|b| b.is_ascii_digit()) || bits.len() > 7 {
        return None;
    }
    let ones: u32 = bits.parse().ok()?;
    if ones > len {
        return None;
    }
    let mask = mask_bytes(ones, len);
    let ip = addr.iter().zip(&mask).map(|(a, m)| a & m).collect();
    Some(GoNet {
        ip,
        ones,
        bits: len,
    })
}

/// `ValidateIngressStatusUpdate`, but metadata.
pub(crate) fn validate_status(obj: &Value, old: &Value, c: &mut Vec<Cause>) {
    let lb = |o: &Value| o.get("status").and_then(|s| s.get("loadBalancer")).cloned();
    let old_lb = lb(old).unwrap_or(Value::Null);
    let existing: Vec<&str> = objects(&old_lb, "ingress")
        .map(|i| str_of(i, "ip"))
        .filter(|ip| !ip.is_empty())
        .collect();
    let new_lb = lb(obj).unwrap_or(Value::Null);
    for (i, ing) in objects(&new_lb, "ingress").enumerate() {
        let p = format!("status.loadBalancer.ingress[{i}]");
        let ip = str_of(ing, "ip");
        if !ip.is_empty() {
            legacy_ip(&format!("{p}.ip"), ip, &existing, c);
        }
        let host = str_of(ing, "hostname");
        if !host.is_empty() {
            let hp = format!("{p}.hostname");
            subdomain(host, &hp, c);
            if is_ip(host) {
                c.push(invalid(&hp, host, "must be a DNS name, not an IP address"));
            }
        }
    }
}

fn spec(obj: &Value) -> &Obj {
    static EMPTY: std::sync::OnceLock<Obj> = std::sync::OnceLock::new();
    obj.get("spec")
        .and_then(Value::as_object)
        .unwrap_or_else(|| EMPTY.get_or_init(Map::new))
}

fn objects<'a>(v: &'a Value, k: &str) -> impl Iterator<Item = &'a Obj> {
    v.get(k)
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_object)
}

fn present<'a>(m: &'a Obj, k: &str) -> Option<&'a Value> {
    m.get(k).filter(|v| !v.is_null())
}

/// `netutils.ParseIPSloppy(s) != nil`.
fn is_ip(s: &str) -> bool {
    s.parse::<std::net::IpAddr>().is_ok() || sloppy_ipv4(s)
}

fn subdomain(value: &str, path: &str, c: &mut Vec<Cause>) {
    for e in name_errors(value, NameRule::Dns1123Subdomain) {
        c.push(invalid(path, value, &e));
    }
}

/// `IsWildcardDNS1123Subdomain`.
fn wildcard(value: &str, path: &str, c: &mut Vec<Cause>) {
    if value.len() > 253 {
        c.push(invalid(path, value, "must be no more than 253 characters"));
    }
    let ok = value
        .strip_prefix("*.")
        .is_some_and(|rest| rest.split('.').all(|l| is_label(l, false)));
    if !ok {
        c.push(invalid(path, value, WILDCARD_MSG));
    }
}

/// `ValidateIngressSpec`.
fn ingress_spec(spec: &Obj, opts: Options, c: &mut Vec<Cause>) {
    let rules: Vec<&Obj> = spec
        .get("rules")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_object)
        .collect();
    let default_backend = present(spec, "defaultBackend");
    if rules.is_empty() && default_backend.is_none() {
        // A nil slice prints as null, an empty one as [].
        let v = match spec.get("rules") {
            Some(Value::Array(_)) => Value::Array(Vec::new()),
            _ => Value::Null,
        };
        c.push(invalid_json(
            "spec",
            &v,
            "either `defaultBackend` or `rules` must be specified",
        ));
    }
    if let Some(b) = default_backend {
        backend(b, "spec.defaultBackend", RELAXED_SERVICE_NAME, c);
    }
    for (i, rule) in rules.iter().enumerate() {
        let p = format!("spec.rules[{i}]");
        let host = str_of(rule, "host");
        let mut wildcard_host = false;
        if !host.is_empty() {
            let hp = format!("{p}.host");
            if is_ip(host) {
                c.push(invalid(&hp, host, "must be a DNS name, not an IP address"));
            }
            if host.contains('*') {
                wildcard(host, &hp, c);
                wildcard_host = true;
            } else {
                subdomain(host, &hp, c);
            }
        }
        if !wildcard_host || !opts.allow_invalid_wildcard_host_rule {
            rule_value(rule, &p, RELAXED_SERVICE_NAME, c);
        }
    }
    for (t, tls) in spec
        .get("tls")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .enumerate()
    {
        let empty = Map::new();
        let tls = tls.as_object().unwrap_or(&empty);
        for (i, host) in tls
            .get("hosts")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .enumerate()
        {
            let host = host.as_str().unwrap_or("");
            let p = format!("spec.tls[{t}].hosts[{i}]");
            if host.contains('*') {
                wildcard(host, &p, c);
            } else {
                subdomain(host, &p, c);
            }
        }
        if !opts.allow_invalid_secret_name {
            let s = str_of(tls, "secretName");
            for e in secret_name_errors(s) {
                c.push(invalid(&format!("spec.tls[{t}].secretName"), s, &e));
            }
        }
    }
    if let Some(Value::String(class)) = spec.get("ingressClassName") {
        subdomain(class, "spec.ingressClassName", c);
    }
}

/// `validateIngressRuleValue`, with backend service names checked by
/// `service_name`.
fn rule_value(rule: &Obj, path: &str, service_name: NameRule, c: &mut Vec<Cause>) {
    let Some(http) = present(rule, "http") else {
        return;
    };
    let paths: Vec<&Obj> = objects(http, "paths").collect();
    let p = format!("{path}.http.paths");
    if paths.is_empty() {
        c.push(required(&p, ""));
    }
    for (i, hp) in paths.into_iter().enumerate() {
        http_path(hp, &format!("{p}[{i}]"), service_name, c);
    }
}

/// `validateHTTPIngressPath`.
fn http_path(hp: &Obj, path: &str, service_name: NameRule, c: &mut Vec<Cause>) {
    let Some(ty) = present(hp, "pathType") else {
        c.push(required(
            &format!("{path}.pathType"),
            "pathType must be specified",
        ));
        return;
    };
    let ty = ty.as_str().unwrap_or("");
    let value = str_of(hp, "path");
    let pp = format!("{path}.path");
    match ty {
        "Exact" | "Prefix" => {
            if !value.starts_with('/') {
                c.push(invalid(&pp, value, "must be an absolute path"));
            }
            if !value.is_empty() {
                for s in INVALID_PATH_SEQUENCES {
                    if value.contains(s) {
                        c.push(invalid(&pp, value, &format!("must not contain '{s}'")));
                    }
                }
                for s in INVALID_PATH_SUFFIXES {
                    if value.ends_with(s) {
                        c.push(invalid(&pp, value, &format!("cannot end with '{s}'")));
                    }
                }
            }
        }
        "ImplementationSpecific" => {
            if !value.is_empty() && !value.starts_with('/') {
                c.push(invalid(&pp, value, "must be an absolute path"));
            }
        }
        other => c.push(not_supported(
            &format!("{path}.pathType"),
            other,
            &PATH_TYPES,
        )),
    }
    let empty = Value::Object(Map::new());
    backend(
        hp.get("backend").unwrap_or(&empty),
        &format!("{path}.backend"),
        service_name,
        c,
    );
}

/// `validateIngressBackend`, with service names checked by `service_name`.
fn backend(b: &Value, path: &str, service_name: NameRule, c: &mut Vec<Cause>) {
    let empty = Map::new();
    let b = b.as_object().unwrap_or(&empty);
    let resource = present(b, "resource");
    let service = present(b, "service");
    match (resource, service) {
        (Some(_), Some(_)) => c.push(invalid(
            path,
            "",
            "cannot set both resource and service backends",
        )),
        (Some(r), None) => typed_reference(
            r.as_object().unwrap_or(&empty),
            &format!("{path}.resource"),
            c,
        ),
        (None, Some(s)) => {
            let s = s.as_object().unwrap_or(&empty);
            let name = str_of(s, "name");
            let np = format!("{path}.service.name");
            if name.is_empty() {
                c.push(required(&np, ""));
            } else {
                for e in name_errors(name, service_name) {
                    c.push(invalid(&np, name, &e));
                }
            }
            let port = s.get("port").and_then(Value::as_object).unwrap_or(&empty);
            let port_name = str_of(port, "name");
            let number = port.get("number").and_then(Value::as_i64).unwrap_or(0);
            match (!port_name.is_empty(), number != 0) {
                (true, true) => {
                    c.push(invalid(path, "", "cannot set both port name & port number"))
                }
                (true, false) => {
                    for e in port_name_errors(port_name) {
                        c.push(invalid(&format!("{path}.service.port.name"), port_name, e));
                    }
                }
                (false, true) => {
                    if !(1..=65535).contains(&number) {
                        c.push(invalid_num(
                            &format!("{path}.service.port.number"),
                            number,
                            "must be between 1 and 65535, inclusive",
                        ));
                    }
                }
                (false, false) => c.push(required(path, "port name or number is required")),
            }
        }
        (None, None) => c.push(invalid(path, "", "resource or service backend is required")),
    }
}

/// `content.IsPathSegmentName`.
fn path_segment_errors(name: &str) -> Vec<String> {
    if name == "." || name == ".." {
        return vec![format!("may not be '{name}'")];
    }
    ["/", "%"]
        .iter()
        .filter(|s| name.contains(*s))
        .map(|s| format!("may not contain '{s}'"))
        .collect()
}

/// The `apiGroup`, `kind` and `name` of a backend resource or class
/// parameters.
fn group_kind_name(r: &Obj, path: &str, c: &mut Vec<Cause>) {
    if let Some(Value::String(g)) = r.get("apiGroup") {
        subdomain(g, &format!("{path}.apiGroup"), c);
    }
    for k in ["kind", "name"] {
        let v = str_of(r, k);
        let p = format!("{path}.{k}");
        if v.is_empty() {
            c.push(required(&p, ""));
        } else {
            for e in path_segment_errors(v) {
                c.push(invalid(&p, v, &e));
            }
        }
    }
}

/// `validateIngressTypedLocalObjectReference`.
fn typed_reference(r: &Obj, path: &str, c: &mut Vec<Cause>) {
    group_kind_name(r, path, c);
}

/// `ValidateSecretName` of a TLS secret name, if set.
fn secret_name_errors(name: &str) -> Vec<String> {
    if name.is_empty() {
        return Vec::new();
    }
    name_errors(name, NameRule::Dns1123Subdomain)
}

/// The class annotation must agree with `ingressClassName` (create only;
/// upstream reports it without the `metadata.` prefix).
fn class_annotation(obj: &Value, c: &mut Vec<Cause>) {
    let ann = obj["metadata"]["annotations"]
        .get(INGRESS_CLASS_ANNOTATION)
        .and_then(Value::as_str);
    if let (Some(a), Some(Value::String(class))) = (ann, spec(obj).get("ingressClassName"))
        && a != class
    {
        c.push(invalid(
            &format!("annotations.{INGRESS_CLASS_ANNOTATION}"),
            a,
            "must match `ingressClassName` when both are specified",
        ));
    }
}

fn allow_invalid_secret_name(old: &Value) -> bool {
    objects(&old["spec"], "tls").any(|t| !secret_name_errors(str_of(t, "secretName")).is_empty())
}

/// Upstream checks the stored rules with zero options, so with strict
/// (DNS-1035) service names: a stored wildcard rule whose backend is
/// `1web` lifts validation of the new wildcard rules.
fn allow_invalid_wildcard_host_rule(old: &Value) -> bool {
    objects(&old["spec"], "rules").any(|r| {
        let mut errs = Vec::new();
        rule_value(r, "", NameRule::Dns1035Label, &mut errs);
        str_of(r, "host").contains('*') && !errs.is_empty()
    })
}

/// `validateIngressClassSpec`.
fn ingress_class_spec(spec: &Obj, c: &mut Vec<Cause>) {
    let ctl = str_of(spec, "controller");
    let p = "spec.controller";
    if ctl.len() > MAX_CONTROLLER_LEN {
        c.push(Cause {
            reason: "FieldValueTooLong",
            message: format!("Too long: may not be more than {MAX_CONTROLLER_LEN} bytes"),
            field: p.into(),
        });
    }
    domain_prefixed_path(ctl, p, c);
    if let Some(params) = present(spec, "parameters") {
        let empty = Map::new();
        parameters(params.as_object().unwrap_or(&empty), c);
    }
}

/// `IsDomainPrefixedPath`.
pub fn domain_prefixed_path(value: &str, path: &str, c: &mut Vec<Cause>) {
    if value.is_empty() {
        c.push(required(path, ""));
        return;
    }
    let Some((host, rest)) = value
        .split_once('/')
        .filter(|(h, r)| !h.is_empty() && !r.is_empty())
    else {
        c.push(invalid(
            path,
            value,
            "must be a domain-prefixed path (such as \"acme.io/foo\")",
        ));
        return;
    };
    subdomain(host, path, c);
    let ok = rest
        .chars()
        .all(|ch| ch.is_ascii_alphanumeric() || "/-._~%!$&'()*+,;=:".contains(ch));
    if !ok {
        c.push(invalid(
            path,
            rest,
            &format!("Invalid path (regex used for validation is '{HTTP_PATH_FMT}')"),
        ));
    }
}

/// `validateIngressClassParametersReference`.
fn parameters(params: &Obj, c: &mut Vec<Cause>) {
    let path = "spec.parameters";
    group_kind_name(params, path, c);
    let Some(scope) = present(params, "scope") else {
        c.push(required(&format!("{path}.scope"), ""));
        return;
    };
    let scope = scope.as_str().unwrap_or("");
    let ns = present(params, "namespace").map(|v| v.as_str().unwrap_or(""));
    let np = format!("{path}.namespace");
    match scope {
        "Namespace" => match ns {
            None => c.push(required(&np, "`parameters.scope` is set to 'Namespace'")),
            Some(n) => {
                for e in name_errors(n, NameRule::Dns1123Label) {
                    c.push(invalid(&np, n, &e));
                }
            }
        },
        "Cluster" => {
            if ns.is_some() {
                c.push(forbidden(&np, "`parameters.scope` is set to 'Cluster'"));
            }
        }
        other => c.push(not_supported(&format!("{path}.scope"), other, &SCOPES)),
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    /// A stored wildcard rule whose service name is a DNS-1123 label but
    /// not a DNS-1035 one (`1web`) counts as invalid for the allowance, so
    /// the new wildcard rule's paths are not checked (nightly fuzz #12).
    #[test]
    fn stored_wildcard_rule_with_strictly_invalid_service_lifts_rule_checks() {
        let ing = |host: &str, path: Value| json!({"spec": {"rules": [{"host": host, "http": {"paths": [path]}}]}});
        let old = |svc: &str| {
            let backend = json!({"service": {"name": svc, "port": {"number": 80}}});
            ing(
                "*.example.com",
                json!({"path": "/", "pathType": "Prefix", "backend": backend}),
            )
        };
        let new = ing("*.example.com", json!({"path": "/", "backend": {}}));
        let causes = |old: &Value| {
            let mut c = Vec::new();
            validate("Ingress", &new, Some(old), &mut c);
            c.into_iter().map(|c| c.field).collect::<Vec<_>>()
        };
        assert_eq!(causes(&old("1web")), Vec::<String>::new());
        assert_eq!(
            causes(&old("web")),
            ["spec.rules[0].http.paths[0].pathType",]
        );
        // Creates still take `1web`.
        let mut c = Vec::new();
        validate("Ingress", &old("1web"), None, &mut c);
        assert!(c.is_empty());
    }
}
