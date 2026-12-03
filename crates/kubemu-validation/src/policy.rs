//! Validation of the kinds M3 step 3 serves (ADR 0013, ADR 0027), from
//! v1.37.3's `pkg/apis/coordination/validation`,
//! `pkg/apis/policy/validation` and `pkg/apis/rbac/validation`. Metadata
//! (names included: RBAC names are path segments) is checked by the
//! caller.
//!
//! - Lease: `leaseDurationSeconds`, `leaseTransitions`, `strategy`,
//!   `preferredHolder`.
//! - PodDisruptionBudget: `minAvailable`/`maxUnavailable`, the selector,
//!   `unhealthyPodEvictionPolicy`; on `/status`, non-negative counts.
//! - Roles, ClusterRoles and bindings: policy rules, aggregation rules,
//!   `roleRef` (and its immutability), subjects.

use serde_json::{Map, Value};

use crate::field::{Cause, forbidden, invalid, invalid_json, not_supported, required};
use crate::meta::{NameRule, name_errors, qualified_name_errors};
use crate::workloads::{at_most_100_percent, label_selector, positive_int_or_percent};

type Obj = Map<String, Value>;

const RBAC_GROUP: &str = "rbac.authorization.k8s.io";

fn spec(obj: &Value) -> &Obj {
    static EMPTY: std::sync::LazyLock<Obj> = std::sync::LazyLock::new(Map::new);
    obj.get("spec").and_then(Value::as_object).unwrap_or(&EMPTY)
}

fn str_at<'a>(o: &'a Value, k: &str) -> &'a str {
    o.get(k).and_then(Value::as_str).unwrap_or("")
}

fn non_empty_list(o: &Value, k: &str) -> bool {
    o.get(k)
        .and_then(Value::as_array)
        .is_some_and(|a| !a.is_empty())
}

pub(crate) fn validate(
    kind: &str,
    obj: &Value,
    old: Option<&Value>,
    status: bool,
    c: &mut Vec<Cause>,
) {
    match kind {
        "Lease" => lease(spec(obj), c),
        "PodDisruptionBudget" if status => pdb_status(obj, c),
        "PodDisruptionBudget" => pdb_spec(spec(obj), c),
        "Role" => rules(obj, true, c),
        "ClusterRole" => {
            rules(obj, false, c);
            aggregation(obj, c);
        }
        "RoleBinding" | "ClusterRoleBinding" => {
            let namespaced = kind == "RoleBinding";
            binding(obj, namespaced, c);
            if let Some(old) = old
                && obj.get("roleRef") != old.get("roleRef")
            {
                c.push(invalid_json(
                    "roleRef",
                    obj.get("roleRef").unwrap_or(&Value::Null),
                    "field is immutable",
                ));
            }
        }
        _ => {}
    }
}

fn lease(spec: &Obj, c: &mut Vec<Cause>) {
    if let Some(d) = spec.get("leaseDurationSeconds").and_then(Value::as_i64)
        && d <= 0
    {
        c.push(invalid(
            "spec.leaseDurationSeconds",
            &d.to_string(),
            "must be greater than 0",
        ));
    }
    if let Some(t) = spec.get("leaseTransitions").and_then(Value::as_i64)
        && t < 0
    {
        c.push(invalid(
            "spec.leaseTransitions",
            &t.to_string(),
            "must be greater than or equal to 0",
        ));
    }
    let strategy = spec.get("strategy").and_then(Value::as_str);
    if let Some(s) = strategy {
        if s.contains('/') {
            for m in qualified_name_errors(s) {
                c.push(invalid("spec.strategy", s, &m));
            }
        } else if s != "OldestEmulationVersion" {
            c.push(not_supported(
                "spec.strategy",
                s,
                &["OldestEmulationVersion"],
            ));
        }
    }
    let preferred = spec
        .get("preferredHolder")
        .and_then(Value::as_str)
        .unwrap_or("");
    if !preferred.is_empty() && strategy.is_none_or(str::is_empty) {
        c.push(forbidden(
            "spec.preferredHolder",
            "may only be specified if `strategy` is defined",
        ));
    }
}

fn pdb_spec(spec: &Obj, c: &mut Vec<Cause>) {
    let min = spec.get("minAvailable").filter(|v| !v.is_null());
    let max = spec.get("maxUnavailable").filter(|v| !v.is_null());
    if min.is_some() && max.is_some() {
        c.push(invalid_json(
            "spec",
            &Value::Object(spec.clone()),
            "minAvailable and maxUnavailable cannot be both set",
        ));
    }
    for (k, v) in [("minAvailable", min), ("maxUnavailable", max)] {
        if let Some(v) = v {
            let p = format!("spec.{k}");
            positive_int_or_percent(v, &p, c);
            at_most_100_percent(v, &p, c);
        }
    }
    let _ = label_selector(spec.get("selector"), "spec.selector", c);
    if let Some(p) = spec
        .get("unhealthyPodEvictionPolicy")
        .and_then(Value::as_str)
        && !matches!(p, "AlwaysAllow" | "IfHealthyBudget")
    {
        c.push(not_supported(
            "spec.unhealthyPodEvictionPolicy",
            p,
            &["AlwaysAllow", "IfHealthyBudget"],
        ));
    }
}

fn pdb_status(obj: &Value, c: &mut Vec<Cause>) {
    let st = &obj["status"];
    for k in [
        "disruptionsAllowed",
        "currentHealthy",
        "desiredHealthy",
        "expectedPods",
    ] {
        if let Some(n) = st[k].as_i64()
            && n < 0
        {
            c.push(invalid(
                &format!("status.{k}"),
                &n.to_string(),
                "must be greater than or equal to 0",
            ));
        }
    }
}

fn rules(obj: &Value, namespaced: bool, c: &mut Vec<Cause>) {
    for (i, r) in obj["rules"].as_array().into_iter().flatten().enumerate() {
        let p = format!("rules[{i}]");
        if !non_empty_list(r, "verbs") {
            c.push(required(
                &format!("{p}.verbs"),
                "verbs must contain at least one value",
            ));
        }
        if non_empty_list(r, "nonResourceURLs") {
            let urls = &r["nonResourceURLs"];
            if namespaced {
                c.push(invalid_json(
                    &format!("{p}.nonResourceURLs"),
                    urls,
                    "namespaced rules cannot apply to non-resource URLs",
                ));
            }
            if non_empty_list(r, "apiGroups")
                || non_empty_list(r, "resources")
                || non_empty_list(r, "resourceNames")
            {
                c.push(invalid_json(
                    &format!("{p}.nonResourceURLs"),
                    urls,
                    "rules cannot apply to both regular resources and non-resource URLs",
                ));
            }
            continue;
        }
        if !non_empty_list(r, "apiGroups") {
            c.push(required(
                &format!("{p}.apiGroups"),
                "resource rules must supply at least one api group",
            ));
        }
        if !non_empty_list(r, "resources") {
            c.push(required(
                &format!("{p}.resources"),
                "resource rules must supply at least one resource",
            ));
        }
    }
}

fn aggregation(obj: &Value, c: &mut Vec<Cause>) {
    let Some(a) = obj.get("aggregationRule").filter(|a| a.is_object()) else {
        return;
    };
    let sels = a["clusterRoleSelectors"].as_array();
    if sels.is_none_or(Vec::is_empty) {
        c.push(required(
            "aggregationRule.clusterRoleSelectors",
            "at least one clusterRoleSelector required if aggregationRule is non-nil",
        ));
    }
    for (i, s) in sels.into_iter().flatten().enumerate() {
        let _ = label_selector(
            Some(s),
            &format!("aggregationRule.clusterRoleSelectors[{i}]"),
            c,
        );
    }
}

fn binding(obj: &Value, namespaced: bool, c: &mut Vec<Cause>) {
    let rr = &obj["roleRef"];
    let group = str_at(rr, "apiGroup");
    if group != RBAC_GROUP {
        c.push(not_supported("roleRef.apiGroup", group, &[RBAC_GROUP]));
    }
    let kind = str_at(rr, "kind");
    let kinds: &[&str] = if namespaced {
        &["Role", "ClusterRole"]
    } else {
        &["ClusterRole"]
    };
    if !kinds.contains(&kind) {
        c.push(not_supported("roleRef.kind", kind, kinds));
    }
    let name = str_at(rr, "name");
    if name.is_empty() {
        c.push(required("roleRef.name", ""));
    } else {
        for m in name_errors(name, NameRule::PathSegment) {
            c.push(invalid("roleRef.name", name, &m));
        }
    }
    for (i, s) in obj["subjects"].as_array().into_iter().flatten().enumerate() {
        let p = format!("subjects[{i}]");
        let name = str_at(s, "name");
        if name.is_empty() {
            c.push(required(&format!("{p}.name"), ""));
        }
        let group = str_at(s, "apiGroup");
        match str_at(s, "kind") {
            "ServiceAccount" => {
                if !name.is_empty() {
                    for m in name_errors(name, NameRule::Dns1123Subdomain) {
                        c.push(invalid(&format!("{p}.name"), name, &m));
                    }
                }
                if !group.is_empty() {
                    c.push(not_supported(&format!("{p}.apiGroup"), group, &[""]));
                }
                if !namespaced && str_at(s, "namespace").is_empty() {
                    c.push(required(&format!("{p}.namespace"), ""));
                }
            }
            "User" | "Group" => {
                if group != RBAC_GROUP {
                    c.push(not_supported(
                        &format!("{p}.apiGroup"),
                        group,
                        &[RBAC_GROUP],
                    ));
                }
            }
            k => c.push(not_supported(
                &format!("{p}.kind"),
                k,
                &["ServiceAccount", "User", "Group"],
            )),
        }
    }
}
