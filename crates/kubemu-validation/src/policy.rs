//! Validation of the kinds M3 step 3 serves (ADR 0013, ADR 0027), from
//! v1.37.3's `pkg/apis/coordination/validation`,
//! `pkg/apis/policy/validation` and `pkg/apis/rbac/validation`. Metadata
//! (names included: RBAC names are path segments) is checked by the
//! caller.
//!
//! - Lease: `leaseDurationSeconds`, `leaseTransitions` (`strategy` and
//!   `preferredHolder` are dropped by the strategy while
//!   CoordinatedLeaderElection is off, so never validated).
//! - PodDisruptionBudget: `minAvailable`/`maxUnavailable`, the selector,
//!   `unhealthyPodEvictionPolicy`; on `/status`, non-negative counts.
//! - Roles, ClusterRoles and bindings: policy rules, aggregation rules,
//!   `roleRef` (and its immutability), subjects.

use serde_json::{Map, Value};

use crate::field::{
    Cause, invalid, invalid_json, invalid_num, invalid_raw, not_supported, required,
};
use crate::meta::{NameRule, name_errors};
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
                // Go prints the internal RoleRef struct.
                let rr = &obj["roleRef"];
                let f = |k: &str| rr.get(k).and_then(Value::as_str).unwrap_or("");
                let raw = format!(
                    "{{\"APIGroup\":{:?},\"Kind\":{:?},\"Name\":{:?}}}",
                    f("apiGroup"),
                    f("kind"),
                    f("name")
                );
                c.push(invalid_raw("roleRef", &raw, "field is immutable"));
            }
        }
        _ => {}
    }
}

fn lease(spec: &Obj, c: &mut Vec<Cause>) {
    if let Some(d) = spec.get("leaseDurationSeconds").and_then(Value::as_i64)
        && d <= 0
    {
        c.push(invalid_num(
            "spec.leaseDurationSeconds",
            d,
            "must be greater than 0",
        ));
    }
    if let Some(t) = spec.get("leaseTransitions").and_then(Value::as_i64)
        && t < 0
    {
        c.push(invalid_num(
            "spec.leaseTransitions",
            t,
            "must be greater than or equal to 0",
        ));
    }
}

fn pdb_spec(spec: &Obj, c: &mut Vec<Cause>) {
    let min = spec.get("minAvailable").filter(|v| !v.is_null());
    let max = spec.get("maxUnavailable").filter(|v| !v.is_null());
    if let (Some(min), Some(max)) = (min, max) {
        // Go prints the internal spec struct: its field names, in order.
        let opt = |k: &str| {
            spec.get(k)
                .filter(|v| !v.is_null())
                .map_or("null".to_owned(), Value::to_string)
        };
        let sel = match spec.get("selector").filter(|v| v.is_object()) {
            Some(s) => {
                let mut parts = Vec::new();
                for k in ["matchLabels", "matchExpressions"] {
                    if let Some(v) = s.get(k).filter(|v| !v.is_null()) {
                        let v = match v.as_array() {
                            Some(reqs) => {
                                let reqs: Vec<String> =
                                    reqs.iter()
                                        .map(|r| {
                                            let mut f = vec![
                                                format!(
                                                    "\"key\":{}",
                                                    r.get("key").unwrap_or(&Value::Null)
                                                ),
                                                format!(
                                                    "\"operator\":{}",
                                                    r.get("operator").unwrap_or(&Value::Null)
                                                ),
                                            ];
                                            if let Some(vs) = r.get("values").filter(|v| {
                                                v.as_array().is_some_and(|a| !a.is_empty())
                                            }) {
                                                f.push(format!("\"values\":{vs}"));
                                            }
                                            format!("{{{}}}", f.join(","))
                                        })
                                        .collect();
                                format!("[{}]", reqs.join(","))
                            }
                            None => v.to_string(),
                        };
                        parts.push(format!("\"{k}\":{v}"));
                    }
                }
                format!("{{{}}}", parts.join(","))
            }
            None => "null".to_owned(),
        };
        let raw = format!(
            "{{\"MinAvailable\":{min},\"Selector\":{sel},\"MaxUnavailable\":{max},\"UnhealthyPodEvictionPolicy\":{}}}",
            opt("unhealthyPodEvictionPolicy")
        );
        c.push(invalid_raw(
            "spec",
            &raw,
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
            c.push(invalid_num(
                &format!("status.{k}"),
                n,
                "must be greater than or equal to 0",
            ));
        }
    }
}

fn rules(obj: &Value, namespaced: bool, c: &mut Vec<Cause>) {
    for (i, r) in obj["rules"].as_array().into_iter().flatten().enumerate() {
        let p = format!("rules[{i}]");
        // Declarative validation's message, which upstream now reports.
        if !non_empty_list(r, "verbs") {
            c.push(required(&format!("{p}.verbs"), ""));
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

#[cfg(test)]
mod tests {
    use serde_json::Value;

    /// Lease, PodDisruptionBudget and RBAC objects with mistakes, and the
    /// causes the Go oracle (`testing/oracle-go`'s `validate` op, v1.37.3)
    /// answered for them, after defaulting.
    #[test]
    fn matches_the_oracle() {
        let cases: Vec<Value> =
            serde_json::from_str(include_str!("../testdata/policy-oracle.json")).unwrap();
        for c in &cases {
            let r = kubemu_api_types::resource(
                c["group"].as_str().unwrap(),
                "v1",
                c["plural"].as_str().unwrap(),
            )
            .unwrap();
            let defaulted = |v: &Value| {
                let mut v = v.clone();
                crate::default(r.group, r.kind, &mut v);
                v
            };
            let obj = defaulted(&c["object"]);
            let causes = match c["old"].is_object() {
                true => crate::validate_update(r, &obj, &defaulted(&c["old"])),
                false => crate::validate(r, &obj),
            };
            let mut got: Vec<(String, String, String)> = causes
                .into_iter()
                .map(|c| (c.reason.to_owned(), c.field, c.message))
                .collect();
            got.sort();
            let want: Vec<(String, String, String)> =
                serde_json::from_value(c["want"].clone()).unwrap();
            assert_eq!(got, want, "{}", c["name"]);
        }
    }

    #[test]
    fn status_counts_are_not_negative() {
        let r = kubemu_api_types::resource("policy", "v1", "poddisruptionbudgets").unwrap();
        let old = serde_json::json!({"metadata": {"name": "p", "namespace": "d"}, "spec": {"minAvailable": 1}});
        let mut new = old.clone();
        new["status"] = serde_json::json!({"disruptionsAllowed": -1, "currentHealthy": 0, "desiredHealthy": 0, "expectedPods": -3});
        let fields: Vec<String> = crate::validate_status_update(r, &new, &old)
            .into_iter()
            .map(|c| c.field)
            .collect();
        assert_eq!(fields, ["status.disruptionsAllowed", "status.expectedPods"]);
    }
}
