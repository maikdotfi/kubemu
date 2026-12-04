//! Kubernetes CEL library overloads used by CRD validation.
use std::{any::Any, collections::BTreeMap};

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
