//! Kubernetes CEL library overloads used by CRD validation.
use std::{
    any::Any,
    collections::BTreeMap,
    net::{IpAddr, Ipv4Addr, Ipv6Addr},
};

use crate::{
    meta::{NameRule, name_errors},
    quantity::Quantity,
};
use cel_core::{
    CelType as T, Env, EvalError, FunctionDecl, MessageValue, OverloadDecl, Value as V,
};

#[derive(Debug, Clone)]
enum Object {
    Quantity(Quantity),
    Url {
        url: url::Url,
        absolute_path: bool,
    },
    Format(String),
    /// `net.IP`: an address without a zone, never IPv4-mapped IPv6.
    Ip(IpAddr),
    /// `net.CIDR`: an address and a prefix length, not masked.
    Cidr(IpAddr, u8),
    /// `kubernetes.authorization.*` (ADR 0028): checks against kubemu's
    /// allow-all authorization (ADR 0027), so every decision allows.
    Authz(&'static str),
}

const AUTHORIZER: &str = "kubernetes.authorization.Authorizer";
const PATH_CHECK: &str = "kubernetes.authorization.PathCheck";
const GROUP_CHECK: &str = "kubernetes.authorization.GroupCheck";
const RESOURCE_CHECK: &str = "kubernetes.authorization.ResourceCheck";
const DECISION: &str = "kubernetes.authorization.Decision";

/// The `authorizer` binding of webhook matchConditions.
pub(super) fn authorizer() -> V {
    value(Object::Authz(AUTHORIZER))
}

/// The `authorizer.requestResource` binding.
pub(super) fn request_resource() -> V {
    value(Object::Authz(RESOURCE_CHECK))
}

/// `kubernetes.authorization.Authorizer`'s type.
pub(super) fn authorizer_type() -> T {
    T::message(AUTHORIZER)
}

/// `kubernetes.authorization.ResourceCheck`'s type.
pub(super) fn resource_check_type() -> T {
    T::message(RESOURCE_CHECK)
}

impl MessageValue for Object {
    fn type_name(&self) -> &str {
        match self {
            Self::Quantity(_) => "kubernetes.Quantity",
            Self::Url { .. } => "kubernetes.URL",
            Self::Format(_) => "kubernetes.NamedFormat",
            Self::Ip(_) => "net.IP",
            Self::Cidr(..) => "net.CIDR",
            Self::Authz(t) => t,
        }
    }
    fn eq_message(&self, other: &dyn MessageValue) -> bool {
        match (self, other.as_any().downcast_ref::<Self>()) {
            (Self::Quantity(a), Some(Self::Quantity(b))) => a.cmp_value(b).is_eq(),
            (
                Self::Url {
                    url: a,
                    absolute_path: x,
                },
                Some(Self::Url {
                    url: b,
                    absolute_path: y,
                }),
            ) => a == b && x == y,
            (Self::Format(a), Some(Self::Format(b))) => a == b,
            (Self::Ip(a), Some(Self::Ip(b))) => a == b,
            (Self::Cidr(a, x), Some(Self::Cidr(b, y))) => a == b && x == y,
            (Self::Authz(a), Some(Self::Authz(b))) => a == b,
            _ => false,
        }
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
    fn clone_boxed(&self) -> Box<dyn MessageValue> {
        Box::new(self.clone())
    }
}

/// The size the cost model gives a value of this library: an IP's bytes,
/// a CIDR's prefix bytes (`IP.Size`, `CIDR.Size`).
pub(super) fn size(v: &V) -> Option<i64> {
    match object(v)? {
        Object::Ip(ip) => Some(if ip.is_ipv4() { 4 } else { 16 }),
        Object::Cidr(_, bits) => Some(i64::from(bits.div_ceil(8))),
        _ => None,
    }
}

fn value(obj: Object) -> V {
    V::Message(Box::new(obj))
}
fn error(msg: impl Into<String>) -> V {
    V::error(EvalError::invalid_argument(msg))
}
fn object(v: &V) -> Option<&Object> {
    if let V::Message(m) = v {
        m.as_any().downcast_ref()
    } else {
        None
    }
}

fn parse_url(input: &str) -> Result<Object, String> {
    if input.bytes().any(|b| b.is_ascii_control()) {
        return Err("invalid control character in URL".into());
    }
    let path = input.starts_with('/');
    let url = if path {
        url::Url::parse("http://localhost/").unwrap().join(input)
    } else {
        url::Url::parse(input)
    }
    .map_err(|e| e.to_string())?;
    Ok(Object::Url {
        url,
        absolute_path: path,
    })
}

/// `parseIPAddr` of the Kubernetes IP library: Go's `netip.ParseAddr`
/// (no leading zeros in IPv4 octets), without a zone, not IPv4-mapped.
/// A parse error gives no reason (Go names the offending part); the
/// `crd-cel` fuzz op compares the rest of the message.
fn parse_ip(raw: &str) -> Result<IpAddr, String> {
    if raw.contains('%') {
        return Err(format!("IP address {raw:?} with zone value is not allowed"));
    }
    let addr: IpAddr = raw.parse().map_err(|_| {
        format!("IP Address {raw:?} parse error during conversion from string: ParseAddr({raw:?}): unable to parse IP")
    })?;
    if let IpAddr::V6(v6) = addr
        && v6.to_ipv4_mapped().is_some()
    {
        return Err(format!("IPv4-mapped IPv6 address {raw:?} is not allowed"));
    }
    Ok(addr)
}

/// `parseCIDR`: Go's `netip.ParsePrefix` (decimal bits, no sign or
/// leading zero, at most the address length), not IPv4-mapped.
fn parse_cidr(raw: &str) -> Result<(IpAddr, u8), String> {
    let bad = || {
        format!(
            "network address parse error during conversion from string: netip.ParsePrefix({raw:?}): bad prefix"
        )
    };
    let (addr, bits) = raw.rsplit_once('/').ok_or_else(bad)?;
    if addr.contains('%') {
        return Err(bad());
    }
    let addr: IpAddr = addr.parse().map_err(|_| bad())?;
    if bits.is_empty()
        || !bits.bytes().all(|b| b.is_ascii_digit())
        || (bits.len() > 1 && bits.starts_with('0'))
    {
        return Err(bad());
    }
    let max = if addr.is_ipv4() { 32 } else { 128 };
    let bits: u8 = bits.parse().ok().filter(|b| *b <= max).ok_or_else(bad)?;
    if let IpAddr::V6(v6) = addr
        && v6.to_ipv4_mapped().is_some()
    {
        return Err(format!("IPv4-mapped IPv6 address {raw:?} is not allowed"));
    }
    Ok((addr, bits))
}

/// Go's `netip.Addr.String`: IPv6 per RFC 5952, with no dotted IPv4 tail
/// (Rust's `Display` writes one for IPv4-compatible addresses).
fn ip_string(ip: &IpAddr) -> String {
    match ip {
        IpAddr::V4(v4) => v4.to_string(),
        IpAddr::V6(v6) => {
            let seg = v6.segments();
            // The longest run of two or more zero groups, the first on a tie.
            let (mut best, mut run) = ((0, 0), (0, 0));
            for (i, s) in seg.iter().enumerate() {
                if *s == 0 {
                    if run.1 == 0 {
                        run.0 = i;
                    }
                    run.1 += 1;
                    if run.1 > best.1 {
                        best = run;
                    }
                } else {
                    run.1 = 0;
                }
            }
            let hex = |r: &[u16]| {
                r.iter()
                    .map(|s| format!("{s:x}"))
                    .collect::<Vec<_>>()
                    .join(":")
            };
            if best.1 < 2 {
                hex(&seg)
            } else {
                format!("{}::{}", hex(&seg[..best.0]), hex(&seg[best.0 + best.1..]))
            }
        }
    }
}

fn mask(ip: &IpAddr, bits: u8) -> IpAddr {
    match ip {
        IpAddr::V4(v4) => {
            let m = u32::MAX.checked_shl(32 - u32::from(bits)).unwrap_or(0);
            IpAddr::V4(Ipv4Addr::from(u32::from(*v4) & m))
        }
        IpAddr::V6(v6) => {
            let m = u128::MAX.checked_shl(128 - u32::from(bits)).unwrap_or(0);
            IpAddr::V6(Ipv6Addr::from(u128::from(*v6) & m))
        }
    }
}

fn cidr_contains(net: (&IpAddr, u8), ip: &IpAddr) -> bool {
    net.0.is_ipv4() == ip.is_ipv4() && mask(net.0, net.1) == mask(ip, net.1)
}

/// `netip.Addr`'s predicates, as Go defines them.
fn ip_op(name: &str, ip: &IpAddr) -> V {
    let multicast = match ip {
        IpAddr::V4(v4) => v4.octets()[0] & 0xf0 == 224,
        IpAddr::V6(v6) => v6.octets()[0] == 0xff,
    };
    let link_local_unicast = match ip {
        IpAddr::V4(v4) => v4.octets()[..2] == [169, 254],
        IpAddr::V6(v6) => v6.segments()[0] & 0xffc0 == 0xfe80,
    };
    match name {
        "family" => V::Int(if ip.is_ipv4() { 4 } else { 6 }),
        "isUnspecified" => V::Bool(ip.is_unspecified()),
        "isLoopback" => V::Bool(ip.is_loopback()),
        "isLinkLocalMulticast" => V::Bool(match ip {
            IpAddr::V4(v4) => v4.octets()[..3] == [224, 0, 0],
            IpAddr::V6(v6) => v6.segments()[0] & 0xff0f == 0xff02,
        }),
        "isLinkLocalUnicast" => V::Bool(link_local_unicast),
        "isGlobalUnicast" => V::Bool(
            *ip != IpAddr::V4(Ipv4Addr::BROADCAST)
                && !ip.is_unspecified()
                && !ip.is_loopback()
                && !multicast
                && !link_local_unicast,
        ),
        "string" => V::from(ip_string(ip)),
        _ => error("no matching IP overload"),
    }
}

const FORMATS: &[&str] = &[
    "dns1123Label",
    "dns1123LabelPrefix",
    "dns1123Subdomain",
    "dns1123SubdomainPrefix",
    "dns1035Label",
    "dns1035LabelPrefix",
    "qualifiedName",
    "labelValue",
    "uri",
    "uuid",
    "byte",
    "date",
    "datetime",
];

fn validate_format(name: &str, text: &str) -> Vec<String> {
    let dns = match name.trim_end_matches("Prefix") {
        "dns1123Label" => Some(NameRule::Dns1123Label),
        "dns1123Subdomain" => Some(NameRule::Dns1123Subdomain),
        "dns1035Label" => Some(NameRule::Dns1035Label),
        _ => None,
    };
    if let Some(rule) = dns {
        let prefix;
        let s = if name.ends_with("Prefix") && text.ends_with('-') {
            prefix = format!("{text}a");
            &prefix
        } else {
            text
        };
        return name_errors(s, rule);
    }
    let valid = match name {
        "uri" => parse_url(text).is_ok(),
        "qualifiedName" => crate::meta::is_label_requirement(text, &[]),
        "labelValue" => crate::meta::is_label_requirement("x", &[text]),
        "byte" => {
            use base64::Engine;
            base64::engine::general_purpose::STANDARD
                .decode(text)
                .is_ok()
        }
        "uuid" => {
            text.len() == 36
                && text.bytes().enumerate().all(|(i, b)| {
                    if matches!(i, 8 | 13 | 18 | 23) {
                        b == b'-'
                    } else {
                        b.is_ascii_hexdigit()
                    }
                })
        }
        "date" => chrono::NaiveDate::parse_from_str(text, "%Y-%m-%d").is_ok(),
        "datetime" => chrono::DateTime::parse_from_rfc3339(text).is_ok(),
        _ => false,
    };
    if valid {
        vec![]
    } else {
        vec![format!("invalid {name}")]
    }
}

fn run(name: &str, args: &[V]) -> V {
    match args {
        [] if name.starts_with("format.") => value(Object::Format(name[7..].into())),
        [V::String(s)] => match name {
            "quantity" => Quantity::parse(s).map_or_else(error, |q| value(Object::Quantity(q))),
            "isQuantity" => V::Bool(Quantity::parse(s).is_ok()),
            "url" => parse_url(s).map_or_else(error, value),
            "isURL" => V::Bool(parse_url(s).is_ok()),
            "ip" => parse_ip(s).map_or_else(error, |ip| value(Object::Ip(ip))),
            "isIP" => V::Bool(parse_ip(s).is_ok()),
            "ip.isCanonical" => parse_ip(s).map_or_else(error, |ip| V::Bool(ip_string(&ip) == **s)),
            // `stringToCIDR` wraps `parseCIDR`'s error once more.
            "cidr" => parse_cidr(s).map_or_else(
                |e| {
                    error(format!(
                        "network address parse error during conversion from string: {e}"
                    ))
                },
                |(ip, b)| value(Object::Cidr(ip, b)),
            ),
            "isCIDR" => V::Bool(parse_cidr(s).is_ok()),
            "format.named" => {
                if FORMATS.contains(&s.as_ref()) {
                    V::optional_some(value(Object::Format(s.to_string())))
                } else {
                    V::optional_none()
                }
            }
            _ => error("no matching overload"),
        },
        [V::String(text), V::String(pattern), rest @ ..] if matches!(name, "find" | "findAll") => {
            let re = match regex::Regex::new(pattern) {
                Ok(re) => re,
                Err(e) => return error(format!("Illegal regex: {e}")),
            };
            if name == "find" {
                return V::from(re.find(text).map_or("", |m| m.as_str()));
            }
            let limit = match rest {
                [] => usize::MAX,
                [V::Int(n)] => usize::try_from(*n).unwrap_or(usize::MAX),
                _ => return error("expected integer limit"),
            };
            V::list(re.find_iter(text).take(limit).map(|m| V::from(m.as_str())))
        }
        [receiver, rest @ ..] => match object(receiver) {
            Some(Object::Quantity(q)) => quantity_op(name, q, rest),
            Some(Object::Url { url, absolute_path }) => match name {
                "getScheme" => V::from(if *absolute_path { "" } else { url.scheme() }),
                "getHostname" => V::from(if *absolute_path {
                    ""
                } else {
                    url.host_str().unwrap_or("").trim_matches(['[', ']'])
                }),
                "getHost" => V::from(if *absolute_path {
                    ""
                } else {
                    &url[url::Position::BeforeHost..url::Position::AfterPort]
                }),
                "getPort" => V::from(url.port().map_or_else(String::new, |p| p.to_string())),
                "getEscapedPath" => V::from(url.path()),
                "getQuery" => {
                    let mut map = BTreeMap::<String, Vec<String>>::new();
                    for (k, v) in url.query_pairs() {
                        map.entry(k.into_owned()).or_default().push(v.into_owned());
                    }
                    V::map(map.into_iter().map(|(k, vals)| (k, V::list(vals))))
                }
                _ => error("no matching URL overload"),
            },
            Some(Object::Ip(ip)) => match rest {
                [] => ip_op(name, ip),
                _ => error("no matching IP overload"),
            },
            Some(Object::Cidr(net, bits)) => match (name, rest) {
                ("prefixLength", []) => V::Int(i64::from(*bits)),
                ("ip", []) => value(Object::Ip(*net)),
                ("masked", []) => value(Object::Cidr(mask(net, *bits), *bits)),
                ("string", []) => V::from(format!("{}/{bits}", ip_string(net))),
                ("containsIP", [arg]) => {
                    let ip = match arg {
                        V::String(s) => match parse_ip(s) {
                            Ok(ip) => ip,
                            Err(e) => return error(e),
                        },
                        v => match object(v) {
                            Some(Object::Ip(ip)) => *ip,
                            _ => return error("expected IP"),
                        },
                    };
                    V::Bool(cidr_contains((net, *bits), &ip))
                }
                ("containsCIDR", [arg]) => {
                    let (other, other_bits) = match arg {
                        V::String(s) => match parse_cidr(s) {
                            Ok(c) => c,
                            Err(e) => {
                                return error(format!(
                                    "network address parse error during conversion from string: {e}"
                                ));
                            }
                        },
                        v => match object(v) {
                            Some(Object::Cidr(ip, b)) => (*ip, *b),
                            _ => return error("expected CIDR"),
                        },
                    };
                    // `Overlaps` and a prefix no longer than the other's.
                    V::Bool(*bits <= other_bits && cidr_contains((net, *bits), &other))
                }
                _ => error("no matching CIDR overload"),
            },
            Some(Object::Format(fmt)) => match rest {
                [V::String(s)] if name == "validate" => {
                    let errors = validate_format(fmt, s);
                    if errors.is_empty() {
                        V::optional_none()
                    } else {
                        V::optional_some(V::list(errors))
                    }
                }
                _ => error("expected string"),
            },
            Some(Object::Authz(_)) => match name {
                "path" => value(Object::Authz(PATH_CHECK)),
                "group" => value(Object::Authz(GROUP_CHECK)),
                "serviceAccount" => value(Object::Authz(AUTHORIZER)),
                "resource" | "subresource" | "namespace" | "name" | "fieldSelector"
                | "labelSelector" => value(Object::Authz(RESOURCE_CHECK)),
                "check" => value(Object::Authz(DECISION)),
                "allowed" => V::Bool(true),
                "errored" => V::Bool(false),
                "error" | "reason" => V::from(""),
                _ => error("no matching authorization overload"),
            },
            None => error("no matching overload"),
        },
        _ => error("no matching overload"),
    }
}

fn quantity_op(name: &str, q: &Quantity, args: &[V]) -> V {
    if args.is_empty() {
        return match name {
            "sign" => V::Int(q.cmp_value(&Quantity::parse("0").unwrap()) as i64),
            "asInteger" => q
                .exact_integer()
                .map_or_else(|| error("cannot convert value to integer"), V::Int),
            "isInteger" => V::Bool(q.exact_integer().is_some()),
            "asApproximateFloat" => V::Double(q.approximate_float()),
            _ => error("no matching quantity overload"),
        };
    }
    let number;
    let rhs = match &args[0] {
        V::Int(i) => {
            number = Quantity::parse(&i.to_string()).unwrap();
            &number
        }
        v => match object(v) {
            Some(Object::Quantity(rhs)) => rhs,
            _ => return error("expected quantity"),
        },
    };
    match name {
        "add" | "sub" => value(Object::Quantity(q.combine(rhs, name == "sub"))),
        "isGreaterThan" => V::Bool(q.cmp_value(rhs).is_gt()),
        "isLessThan" => V::Bool(q.cmp_value(rhs).is_lt()),
        "compareTo" => V::Int(q.cmp_value(rhs) as i64),
        _ => error("no matching quantity overload"),
    }
}

pub(super) fn environment() -> Env {
    let mut env = Env::with_standard_library().with_all_extensions();
    let mut add = |name: &str, member: bool, params: Vec<T>, result: T| {
        let id = format!("kubernetes_{name}_{params:?}");
        let overload = if member {
            OverloadDecl::method(id, params, result)
        } else {
            OverloadDecl::function(id, params, result)
        };
        let function = name.to_owned();
        env.add_function(
            FunctionDecl::new(name)
                .with_overload(overload.with_impl(move |args| run(&function, args))),
        );
    };
    let q = T::message("kubernetes.Quantity");
    let u = T::message("kubernetes.URL");
    let f = T::message("kubernetes.NamedFormat");
    let (ip, cidr) = (T::message("net.IP"), T::message("net.CIDR"));
    for (name, result) in [
        ("ip", ip.clone()),
        ("isIP", T::Bool),
        ("ip.isCanonical", T::Bool),
        ("cidr", cidr.clone()),
        ("isCIDR", T::Bool),
    ] {
        add(name, false, vec![T::String], result);
    }
    add("family", true, vec![ip.clone()], T::Int);
    for name in [
        "isUnspecified",
        "isLoopback",
        "isLinkLocalMulticast",
        "isLinkLocalUnicast",
        "isGlobalUnicast",
    ] {
        add(name, true, vec![ip.clone()], T::Bool);
    }
    add("string", false, vec![ip.clone()], T::String);
    add("string", false, vec![cidr.clone()], T::String);
    add("containsIP", true, vec![cidr.clone(), T::String], T::Bool);
    add("containsIP", true, vec![cidr.clone(), ip.clone()], T::Bool);
    add("containsCIDR", true, vec![cidr.clone(), T::String], T::Bool);
    add(
        "containsCIDR",
        true,
        vec![cidr.clone(), cidr.clone()],
        T::Bool,
    );
    add("ip", true, vec![cidr.clone()], ip);
    add("prefixLength", true, vec![cidr.clone()], T::Int);
    add("masked", true, vec![cidr.clone()], cidr);
    for (name, result) in [
        ("quantity", q.clone()),
        ("url", u.clone()),
        ("isQuantity", T::Bool),
        ("isURL", T::Bool),
        ("format.named", T::optional(f.clone())),
    ] {
        add(name, false, vec![T::String], result);
    }
    for (name, result) in [
        ("sign", T::Int),
        ("asInteger", T::Int),
        ("isInteger", T::Bool),
        ("asApproximateFloat", T::Double),
    ] {
        add(name, name != "sign", vec![q.clone()], result);
    }
    for (name, result) in [
        ("isGreaterThan", T::Bool),
        ("isLessThan", T::Bool),
        ("compareTo", T::Int),
        ("add", q.clone()),
        ("sub", q.clone()),
    ] {
        add(name, true, vec![q.clone(), q.clone()], result.clone());
        if matches!(name, "add" | "sub") {
            add(name, true, vec![q.clone(), T::Int], result);
        }
    }
    for name in [
        "getScheme",
        "getHost",
        "getHostname",
        "getPort",
        "getEscapedPath",
    ] {
        add(name, true, vec![u.clone()], T::String);
    }
    add(
        "getQuery",
        true,
        vec![u],
        T::map(T::String, T::list(T::String)),
    );
    add("find", true, vec![T::String, T::String], T::String);
    for args in [
        vec![T::String, T::String],
        vec![T::String, T::String, T::Int],
    ] {
        add("findAll", true, args, T::list(T::String));
    }
    for name in FORMATS {
        add(&format!("format.{name}"), false, vec![], f.clone());
    }
    add(
        "validate",
        true,
        vec![f, T::String],
        T::optional(T::list(T::String)),
    );
    let (az, path, group, res, dec) = (
        T::message(AUTHORIZER),
        T::message(PATH_CHECK),
        T::message(GROUP_CHECK),
        T::message(RESOURCE_CHECK),
        T::message(DECISION),
    );
    add("path", true, vec![az.clone(), T::String], path.clone());
    add("group", true, vec![az.clone(), T::String], group.clone());
    add(
        "serviceAccount",
        true,
        vec![az.clone(), T::String, T::String],
        az,
    );
    add("resource", true, vec![group, T::String], res.clone());
    for name in [
        "subresource",
        "namespace",
        "name",
        "fieldSelector",
        "labelSelector",
    ] {
        add(name, true, vec![res.clone(), T::String], res.clone());
    }
    add("check", true, vec![path, T::String], dec.clone());
    add("check", true, vec![res, T::String], dec.clone());
    for (name, result) in [
        ("allowed", T::Bool),
        ("errored", T::Bool),
        ("error", T::String),
        ("reason", T::String),
    ] {
        add(name, true, vec![dec.clone()], result);
    }
    env
}
