//! Validating- and MutatingWebhookConfigurations (ADR 0028): defaults
//! from v1.37.3's `pkg/apis/admissionregistration/v1/defaults.go` and
//! validation from `pkg/apis/admissionregistration/validation` and
//! `k8s.io/apiserver/pkg/util/webhook/validation.go`. Metadata is checked
//! by the caller.
//!
//! matchConditions compile with [`crate::crd_cel::Condition`]; an
//! expression kubemu's CEL environment cannot check is refused here
//! rather than accepted unevaluated. `authorizer` checks always allow.

use serde_json::{Map, Value, json};

use crate::field::{Cause, duplicate, invalid, invalid_json, invalid_num, not_supported, required};
use crate::meta::{NameRule, name_errors, qualified_name_errors};
use crate::workloads::label_selector;

type Obj = Map<String, Value>;

/// Defaults a webhook configuration's webhooks in place.
pub(crate) fn default(mutating: bool, m: &mut Obj) {
    let Some(hooks) = m.get_mut("webhooks").and_then(Value::as_array_mut) else {
        return;
    };
    for h in hooks.iter_mut().filter_map(Value::as_object_mut) {
        let mut put = |k: &str, v: Value| {
            if h.get(k).is_none_or(Value::is_null) {
                h.insert(k.into(), v);
            }
        };
        put("failurePolicy", json!("Fail"));
        put("matchPolicy", json!("Equivalent"));
        put("namespaceSelector", json!({}));
        put("objectSelector", json!({}));
        put("timeoutSeconds", json!(10));
        if mutating {
            put("reinvocationPolicy", json!("Never"));
        }
        for r in h
            .get_mut("rules")
            .and_then(Value::as_array_mut)
            .into_iter()
            .flatten()
            .filter_map(Value::as_object_mut)
        {
            if r.get("scope").is_none_or(Value::is_null) {
                r.insert("scope".into(), json!("*"));
            }
        }
        if let Some(svc) = h
            .get_mut("clientConfig")
            .and_then(|c| c.get_mut("service"))
            .and_then(Value::as_object_mut)
            && svc.get("port").is_none_or(Value::is_null)
        {
            svc.insert("port".into(), json!(443));
        }
    }
}

fn strs(v: &Value) -> Vec<&str> {
    v.as_array()
        .into_iter()
        .flatten()
        .map(|s| s.as_str().unwrap_or(""))
        .collect()
}

fn str_list_json(v: &[&str]) -> Value {
    json!(v)
}

/// The options upstream relaxes on update when the old object already
/// broke a rule.
struct Opts {
    ignore_match_conditions: bool,
    require_no_side_effects: bool,
    require_recognized_versions: bool,
    require_unique_names: bool,
}

const ACCEPTED_VERSIONS: [&str; 2] = ["v1", "v1beta1"];
const NO_SIDE_EFFECTS: [&str; 2] = ["None", "NoneOnDryRun"];
const SIDE_EFFECTS: [&str; 4] = ["None", "NoneOnDryRun", "Some", "Unknown"];
const OPERATIONS: [&str; 5] = ["*", "CONNECT", "CREATE", "DELETE", "UPDATE"];

fn hooks(obj: &Value) -> Vec<&Value> {
    obj["webhooks"].as_array().into_iter().flatten().collect()
}

pub(crate) fn validate(mutating: bool, obj: &Value, old: Option<&Value>, c: &mut Vec<Cause>) {
    let opts = match old {
        None => Opts {
            ignore_match_conditions: false,
            require_no_side_effects: true,
            require_recognized_versions: true,
            require_unique_names: true,
        },
        Some(old) => {
            let (new_h, old_h) = (hooks(obj), hooks(old));
            Opts {
                ignore_match_conditions: new_h.len() == old_h.len()
                    && new_h
                        .iter()
                        .zip(&old_h)
                        .all(|(a, b)| a["matchConditions"] == b["matchConditions"]),
                require_no_side_effects: old_h.iter().all(|h| {
                    h["sideEffects"]
                        .as_str()
                        .is_some_and(|s| NO_SIDE_EFFECTS.contains(&s))
                }),
                // An old webhook without versions does not relax the rule.
                require_recognized_versions: old_h.iter().all(|h| {
                    let v = strs(&h["admissionReviewVersions"]);
                    v.is_empty() || v.iter().any(|v| ACCEPTED_VERSIONS.contains(v))
                }),
                require_unique_names: {
                    let mut seen = Vec::new();
                    old_h.iter().all(|h| {
                        let n = h["name"].as_str().unwrap_or("");
                        let fresh = !seen.contains(&n);
                        seen.push(n);
                        fresh
                    })
                },
            }
        }
    };
    let mut names: Vec<&str> = Vec::new();
    for (i, h) in hooks(obj).into_iter().enumerate() {
        let p = format!("webhooks[{i}]");
        webhook(mutating, h, &opts, &p, c);
        review_versions(
            &h["admissionReviewVersions"],
            opts.require_recognized_versions,
            &format!("{p}.admissionReviewVersions"),
            c,
        );
        let name = h["name"].as_str().unwrap_or("");
        if opts.require_unique_names && !name.is_empty() {
            if names.contains(&name) {
                c.push(duplicate(&format!("{p}.name"), name));
            } else {
                names.push(name);
            }
        }
    }
}

fn review_versions(v: &Value, require: bool, path: &str, c: &mut Vec<Cause>) {
    let versions = strs(v);
    if versions.is_empty() {
        c.push(required(path, "must specify one of v1, v1beta1"));
        return;
    }
    let mut seen = Vec::new();
    let mut accepted = false;
    for (i, v) in versions.iter().enumerate() {
        let p = format!("{path}[{i}]");
        if seen.contains(v) {
            c.push(invalid(&p, v, "duplicate version"));
            continue;
        }
        seen.push(v);
        for e in name_errors(v, NameRule::Dns1035Label) {
            c.push(invalid(&p, v, &e));
        }
        accepted |= ACCEPTED_VERSIONS.contains(v);
    }
    if require && !accepted {
        c.push(invalid_json(
            path,
            &str_list_json(&versions),
            "must include at least one of v1, v1beta1",
        ));
    }
}

/// `IsFullyQualifiedName`: a DNS-1123 subdomain with at least three
/// segments.
fn fully_qualified_name(path: &str, name: &str, c: &mut Vec<Cause>) {
    if name.is_empty() {
        c.push(required(path, ""));
        return;
    }
    let errs = name_errors(name, NameRule::Dns1123Subdomain);
    if !errs.is_empty() {
        for e in errs {
            c.push(invalid(path, name, &e));
        }
        return;
    }
    if name.split('.').count() < 3 {
        c.push(invalid(
            path,
            name,
            "should be a domain with at least three segments separated by dots",
        ));
    }
}

fn webhook(mutating: bool, h: &Value, opts: &Opts, p: &str, c: &mut Vec<Cause>) {
    fully_qualified_name(&format!("{p}.name"), h["name"].as_str().unwrap_or(""), c);
    for (i, r) in h["rules"].as_array().into_iter().flatten().enumerate() {
        rule(r, &format!("{p}.rules[{i}]"), c);
    }
    let one_of = |k: &str, allowed: &[&str], c: &mut Vec<Cause>| {
        if let Some(v) = h[k].as_str()
            && !allowed.contains(&v)
        {
            c.push(not_supported(&format!("{p}.{k}"), v, allowed));
        }
    };
    one_of("failurePolicy", &["Fail", "Ignore"], c);
    one_of("matchPolicy", &["Equivalent", "Exact"], c);
    let allowed: &[&str] = if opts.require_no_side_effects {
        &NO_SIDE_EFFECTS
    } else {
        &SIDE_EFFECTS
    };
    match h["sideEffects"].as_str() {
        None => c.push(required(
            &format!("{p}.sideEffects"),
            &format!("must specify one of {}", allowed.join(", ")),
        )),
        Some(s) if !allowed.contains(&s) => {
            c.push(not_supported(&format!("{p}.sideEffects"), s, allowed))
        }
        Some(_) => {}
    }
    if let Some(t) = h["timeoutSeconds"].as_i64()
        && !(1..=30).contains(&t)
    {
        c.push(invalid_num(
            &format!("{p}.timeoutSeconds"),
            t,
            "the timeout value must be between 1 and 30 seconds",
        ));
    }
    for k in ["namespaceSelector", "objectSelector"] {
        if h[k].is_object() {
            label_selector(Some(&h[k]), &format!("{p}.{k}"), c);
        }
    }
    if mutating {
        one_of("reinvocationPolicy", &["IfNeeded", "Never"], c);
    }
    let cc = &h["clientConfig"];
    let cp = format!("{p}.clientConfig");
    match (cc["url"].as_str(), cc["service"].as_object()) {
        (Some(u), None) => webhook_url(&format!("{cp}.url"), u, c),
        (None, Some(s)) => webhook_service(&format!("{cp}.service"), s, c),
        _ => c.push(required(&cp, "exactly one of url or service is required")),
    }
    if !opts.ignore_match_conditions {
        match_conditions(&h["matchConditions"], &format!("{p}.matchConditions"), c);
    }
}

fn rule(r: &Value, p: &str, c: &mut Vec<Cause>) {
    let ops = strs(&r["operations"]);
    if ops.is_empty() {
        c.push(required(&format!("{p}.operations"), ""));
    }
    if ops.len() > 1 && ops.contains(&"*") {
        c.push(invalid_json(
            &format!("{p}.operations"),
            &str_list_json(&ops),
            "if '*' is present, must not specify other operations",
        ));
    }
    for (i, op) in ops.iter().enumerate() {
        if !OPERATIONS.contains(op) {
            c.push(not_supported(
                &format!("{p}.operations[{i}]"),
                op,
                &OPERATIONS,
            ));
        }
    }
    let groups = strs(&r["apiGroups"]);
    if groups.is_empty() {
        c.push(required(&format!("{p}.apiGroups"), ""));
    }
    if groups.len() > 1 && groups.contains(&"*") {
        c.push(invalid_json(
            &format!("{p}.apiGroups"),
            &str_list_json(&groups),
            "if '*' is present, must not specify other API groups",
        ));
    }
    let versions = strs(&r["apiVersions"]);
    if versions.is_empty() {
        c.push(required(&format!("{p}.apiVersions"), ""));
    }
    if versions.len() > 1 && versions.contains(&"*") {
        c.push(invalid_json(
            &format!("{p}.apiVersions"),
            &str_list_json(&versions),
            "if '*' is present, must not specify other API versions",
        ));
    }
    for (i, v) in versions.iter().enumerate() {
        if v.is_empty() {
            c.push(required(&format!("{p}.apiVersions[{i}]"), ""));
        }
    }
    resources(&strs(&r["resources"]), &format!("{p}.resources"), c);
    if let Some(s) = r["scope"].as_str()
        && !["*", "Cluster", "Namespaced"].contains(&s)
    {
        c.push(not_supported(
            &format!("{p}.scope"),
            s,
            &["*", "Cluster", "Namespaced"],
        ));
    }
}

fn resources(res: &[&str], p: &str, c: &mut Vec<Cause>) {
    if res.is_empty() {
        c.push(required(p, ""));
    }
    let mut res_with_wild_sub: Vec<&str> = Vec::new();
    let mut sub_with_wild_res: Vec<&str> = Vec::new();
    let (mut double, mut single, mut plain) = (false, false, false);
    for (i, rs) in res.iter().enumerate() {
        let ip = format!("{p}[{i}]");
        if rs.is_empty() {
            c.push(required(&ip, ""));
            continue;
        }
        double |= *rs == "*/*";
        single |= *rs == "*";
        let Some((r, sub)) = rs.split_once('/') else {
            plain = *rs != "*";
            continue;
        };
        if res_with_wild_sub.contains(&r) {
            c.push(invalid(
                &ip,
                rs,
                &format!("if '{r}/*' is present, must not specify {rs}"),
            ));
        }
        if sub_with_wild_res.contains(&sub) {
            c.push(invalid(
                &ip,
                rs,
                &format!("if '*/{sub}' is present, must not specify {rs}"),
            ));
        }
        if sub == "*" {
            res_with_wild_sub.push(r);
        }
        if r == "*" {
            sub_with_wild_res.push(sub);
        }
    }
    if res.len() > 1 && double {
        c.push(invalid_json(
            p,
            &str_list_json(res),
            "if '*/*' is present, must not specify other resources",
        ));
    }
    if single && plain {
        c.push(invalid_json(
            p,
            &str_list_json(res),
            "if '*' is present, must not specify other resources without subresources",
        ));
    }
}

/// `ValidateWebhookURL` with https forced.
fn webhook_url(p: &str, url: &str, c: &mut Vec<Cause>) {
    const FORM: &str = "; desired format: https://host[/path]";
    // Without `scheme://`, Go's url.Parse reads everything as the path.
    let (scheme, rest) = url.split_once("://").unwrap_or(("", ""));
    if scheme != "https" {
        c.push(invalid(
            p,
            scheme,
            &format!("'https' is the only allowed URL scheme{FORM}"),
        ));
    }
    let (rest, fragment) = rest.split_once('#').unwrap_or((rest, ""));
    let (rest, query) = rest.split_once('?').unwrap_or((rest, ""));
    let authority = rest.split('/').next().unwrap_or("");
    let (user, host) = match authority.rsplit_once('@') {
        Some((u, h)) => (Some(u), h),
        None => (None, authority),
    };
    if scheme.is_empty() || host.is_empty() {
        c.push(invalid(p, host, &format!("host must be specified{FORM}")));
    }
    if let Some(u) = user {
        c.push(invalid(
            p,
            u,
            "user information is not permitted in the URL",
        ));
    }
    if !fragment.is_empty() {
        c.push(invalid(
            p,
            fragment,
            "fragments are not permitted in the URL",
        ));
    }
    if !query.is_empty() {
        c.push(invalid(
            p,
            query,
            "query parameters are not permitted in the URL",
        ));
    }
}

fn webhook_service(p: &str, s: &Obj, c: &mut Vec<Cause>) {
    let get = |k: &str| s.get(k).and_then(Value::as_str).unwrap_or("");
    // Upstream passes the Service's name and namespace to
    // `ValidateWebhookService(fldPath, namespace, name, ...)` swapped, so
    // an empty name is reported at `.namespace` and vice versa.
    if get("namespace").is_empty() {
        c.push(required(&format!("{p}.name"), ""));
    }
    if get("name").is_empty() {
        c.push(required(&format!("{p}.namespace"), ""));
    }
    let port = s.get("port").and_then(Value::as_i64).unwrap_or(443);
    if !(1..=65535).contains(&port) {
        c.push(invalid_num(
            &format!("{p}.port"),
            port,
            "port is not valid: must be between 1 and 65535, inclusive",
        ));
    }
    let Some(path) = s.get("path").and_then(Value::as_str) else {
        return;
    };
    let pp = format!("{p}.path");
    if path == "/" || path.is_empty() {
        return;
    }
    if path == "//" {
        c.push(invalid(&pp, path, "segment[0] may not be empty"));
        return;
    }
    if !path.starts_with('/') {
        c.push(invalid(&pp, path, "must start with a '/'"));
    }
    let check = path.get(1..).unwrap_or("");
    let check = check.strip_suffix('/').unwrap_or(check);
    for (i, step) in check.split('/').enumerate() {
        if step.is_empty() {
            c.push(invalid(
                &pp,
                path,
                &format!("segment[{i}] may not be empty"),
            ));
            continue;
        }
        for e in name_errors(step, NameRule::Dns1123Subdomain) {
            c.push(invalid(&pp, path, &format!("segment[{i}]: {e}")));
        }
    }
}

fn match_conditions(v: &Value, p: &str, c: &mut Vec<Cause>) {
    let conds: Vec<&Value> = v.as_array().into_iter().flatten().collect();
    if conds.len() > 64 {
        c.push(Cause {
            reason: "FieldValueTooMany",
            message: format!("Too many: {}: must have at most 64 items", conds.len()),
            field: p.into(),
        });
    }
    let mut names: Vec<&str> = Vec::new();
    for (i, m) in conds.into_iter().enumerate() {
        let ip = format!("{p}[{i}]");
        let expr = m["expression"].as_str().unwrap_or("").trim();
        if expr.is_empty() {
            c.push(required(&format!("{ip}.expression"), ""));
        } else if let Err(e) = crate::crd_cel::Condition::compile(expr) {
            c.push(invalid(&format!("{ip}.expression"), expr, &e));
        }
        let name = m["name"].as_str().unwrap_or("");
        if name.is_empty() {
            c.push(required(&format!("{ip}.name"), ""));
        } else {
            for e in qualified_name_errors(name) {
                c.push(invalid(&format!("{ip}.name"), name, &e));
            }
            if names.contains(&name) {
                c.push(duplicate(&format!("{ip}.name"), name));
            } else {
                names.push(name);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hook(extra: Value) -> Value {
        let mut h = json!({
            "name": "webhook.cert-manager.io",
            "rules": [{"apiGroups": ["cert-manager.io"], "apiVersions": ["v1"],
                "operations": ["CREATE"], "resources": ["certificaterequests"]}],
            "admissionReviewVersions": ["v1"],
            "sideEffects": "None",
            "clientConfig": {"service": {"name": "w", "namespace": "cm", "path": "/mutate"}},
        });
        for (k, v) in extra.as_object().unwrap() {
            h[k] = v.clone();
        }
        h
    }

    fn check(h: Value) -> Vec<String> {
        let mut obj = json!({"webhooks": [h]});
        default(true, obj.as_object_mut().unwrap());
        let mut c = Vec::new();
        validate(true, &obj, None, &mut c);
        c.into_iter()
            .map(|c| format!("{}: {}", c.field, c.message))
            .collect()
    }

    #[test]
    fn defaults_as_upstream() {
        let mut obj = json!({"webhooks": [hook(json!({}))]});
        default(true, obj.as_object_mut().unwrap());
        let h = &obj["webhooks"][0];
        assert_eq!(h["failurePolicy"], "Fail");
        assert_eq!(h["timeoutSeconds"], 10);
        assert_eq!(h["reinvocationPolicy"], "Never");
        assert_eq!(h["rules"][0]["scope"], "*");
        assert_eq!(h["clientConfig"]["service"]["port"], 443);
        let mut v = json!({"webhooks": [hook(json!({}))]});
        default(false, v.as_object_mut().unwrap());
        assert!(v["webhooks"][0].get("reinvocationPolicy").is_none());
    }

    #[test]
    fn updates_relax_only_rules_the_old_object_broke() {
        let mut old = json!({"webhooks": [hook(json!({"admissionReviewVersions": []}))]});
        default(true, old.as_object_mut().unwrap());
        let mut new = old.clone();
        new["webhooks"][0]["admissionReviewVersions"] = json!(["v2"]);
        let mut c = Vec::new();
        validate(true, &new, Some(&old), &mut c);
        let fields: Vec<&str> = c.iter().map(|c| c.field.as_str()).collect();
        assert_eq!(fields, ["webhooks[0].admissionReviewVersions"]);
        old["webhooks"][0]["admissionReviewVersions"] = json!(["v3"]);
        c.clear();
        validate(true, &new, Some(&old), &mut c);
        assert!(c.is_empty(), "{c:?}");
    }

    #[test]
    fn cert_manager_webhook_is_valid() {
        assert_eq!(check(hook(json!({}))), Vec::<String>::new());
    }

    #[test]
    fn upstream_messages() {
        assert_eq!(
            check(hook(json!({"name": "two.parts"}))),
            [
                "webhooks[0].name: Invalid value: \"two.parts\": should be a domain with at least three segments separated by dots"
            ]
        );
        assert_eq!(
            check(hook(json!({"sideEffects": "Some"}))),
            [
                "webhooks[0].sideEffects: Unsupported value: \"Some\": supported values: \"None\", \"NoneOnDryRun\""
            ]
        );
        assert_eq!(
            check(hook(json!({"timeoutSeconds": 31}))),
            [
                "webhooks[0].timeoutSeconds: Invalid value: 31: the timeout value must be between 1 and 30 seconds"
            ]
        );
        assert_eq!(
            check(hook(json!({"clientConfig": {"url": "http://x/y?z=1"}}))),
            [
                "webhooks[0].clientConfig.url: Invalid value: \"http\": 'https' is the only allowed URL scheme; desired format: https://host[/path]",
                "webhooks[0].clientConfig.url: Invalid value: \"z=1\": query parameters are not permitted in the URL"
            ]
        );
        assert_eq!(
            check(hook(json!({"admissionReviewVersions": ["v2"]}))),
            [
                "webhooks[0].admissionReviewVersions: Invalid value: [\"v2\"]: must include at least one of v1, v1beta1"
            ]
        );
        // As upstream: no scheme, no host; the Service's name and namespace
        // swapped in the messages.
        assert_eq!(
            check(hook(json!({"clientConfig": {"url": "hook.example.com"}}))),
            [
                "webhooks[0].clientConfig.url: Invalid value: \"\": 'https' is the only allowed URL scheme; desired format: https://host[/path]",
                "webhooks[0].clientConfig.url: Invalid value: \"\": host must be specified; desired format: https://host[/path]"
            ]
        );
        assert_eq!(
            check(hook(
                json!({"clientConfig": {"service": {"name": "", "namespace": "cm"}}})
            )),
            ["webhooks[0].clientConfig.service.namespace: Required value"]
        );
        assert_eq!(
            check(hook(
                json!({"matchConditions": [{"name": "a/b/c", "expression": "true"}]})
            )),
            [
                "webhooks[0].matchConditions[0].name: Invalid value: \"a/b/c\": a valid label key must consist of alphanumeric characters, '-', '_' or '.', and must start and end with an alphanumeric character (e.g. 'MyName',  or 'my.name',  or '123-abc', regex used for validation is '([A-Za-z0-9][-A-Za-z0-9_.]*)?[A-Za-z0-9]') with an optional DNS subdomain prefix and '/' (e.g. 'example.com/MyName')"
            ]
        );
        let errs = check(hook(
            json!({"matchConditions": [{"name": "a", "expression": "object.metadata.name =="}]}),
        ));
        assert_eq!(errs.len(), 1);
        assert!(errs[0].starts_with("webhooks[0].matchConditions[0].expression: Invalid value"));
        assert_eq!(
            check(hook(
                json!({"matchConditions": [{"name": "a", "expression": "has(object.metadata.labels)"}]})
            )),
            Vec::<String>::new()
        );
    }
}
