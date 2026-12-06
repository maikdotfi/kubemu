//! The ClusterRole aggregation controller (upstream
//! `pkg/controller/clusterroleaggregation`, v1.37.3): a ClusterRole with an
//! `aggregationRule` gets the rules of every other ClusterRole its
//! selectors match, in name order and without duplicates, written by
//! server-side apply as `clusterrole-aggregation-controller` with `force`.
//! The authorizer reads the aggregated rules (ADR 0036).

use kubemu_api::{HttpRequest, object};
use kubemu_env::MonoTime;
use serde_json::{Map, Value, json};

use crate::workload::{labels_of, selector_matches};
use crate::{Action, Controller, View, res};

#[derive(Debug, Default)]
pub struct ClusterRoleAggregationController;

/// A rule without null or empty fields, so rules compare as Go's
/// `equality.Semantic` compares them (nil and empty slices are equal).
fn normalized(rule: &Value) -> Value {
    let mut m = Map::new();
    for (k, v) in rule.as_object().into_iter().flatten() {
        let empty = v.is_null() || v.as_array().is_some_and(Vec::is_empty);
        if !empty {
            m.insert(k.clone(), v.clone());
        }
    }
    Value::Object(m)
}

impl Controller for ClusterRoleAggregationController {
    fn name(&self) -> &'static str {
        "clusterrole-aggregation"
    }

    fn reconcile(&mut self, view: View<'_>, _now: MonoTime) -> Vec<Action> {
        let r = res("rbac.authorization.k8s.io", "clusterroles");
        let roles = view.list(r, None);
        let mut actions = Vec::new();
        for role in &roles {
            let Some(selectors) = role["aggregationRule"]["clusterRoleSelectors"].as_array() else {
                continue;
            };
            let mut rules: Vec<Value> = Vec::new();
            for sel in selectors {
                // The list is in key order, which is name order.
                for other in &roles {
                    if object::name(other) == object::name(role)
                        || !selector_matches(sel, labels_of(other))
                    {
                        continue;
                    }
                    for rule in other["rules"].as_array().into_iter().flatten() {
                        let rule = normalized(rule);
                        if !rules.contains(&rule) {
                            rules.push(rule);
                        }
                    }
                }
            }
            let have: Vec<Value> = role["rules"]
                .as_array()
                .into_iter()
                .flatten()
                .map(normalized)
                .collect();
            if have == rules {
                continue;
            }
            let body = json!({
                "apiVersion": "rbac.authorization.k8s.io/v1", "kind": "ClusterRole",
                "metadata": {"name": object::name(role)}, "rules": rules,
            });
            let path = format!(
                "/apis/rbac.authorization.k8s.io/v1/clusterroles/{}?fieldManager=clusterrole-aggregation-controller&force=true",
                object::name(role)
            );
            let req = HttpRequest::new("PATCH", &path)
                .json(&body)
                .with_content_type("application/apply-patch+yaml");
            actions.push(Action::Request(req));
        }
        actions
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Manager;
    use kubemu_api::Api;
    use kubemu_env_sim::SimEnv;

    const ROLES: &str = "/apis/rbac.authorization.k8s.io/v1/clusterroles";

    fn get(api: &mut Api, name: &str) -> Value {
        api.handle("c", &HttpRequest::new("GET", &format!("{ROLES}/{name}")))
            .response()
            .value()
            .unwrap()
    }

    #[test]
    fn aggregates_the_bootstrap_roles_and_new_ones() {
        let sim = SimEnv::new(1);
        let mut api = Api::new(sim.env.clone());
        api.add_cluster("c");
        let mut m = Manager::new(vec![Box::new(ClusterRoleAggregationController)]);
        m.settle(&mut api, "c", 5);
        assert_eq!(m.step(&mut api, "c").requests, 0, "settled");

        // As on kind: view < edit < admin, each from the aggregate-to roles.
        let rules =
            |api: &mut Api, n: &str| get(api, n)["rules"].as_array().cloned().unwrap_or_default();
        let (view, edit, admin) = (
            rules(&mut api, "view"),
            rules(&mut api, "edit"),
            rules(&mut api, "admin"),
        );
        assert!(!view.is_empty());
        assert!(view.iter().all(|r| edit.contains(r)), "edit includes view");
        assert!(
            edit.iter().all(|r| admin.contains(r)),
            "admin includes edit"
        );
        assert!(admin.len() > edit.len() && edit.len() > view.len());
        let mf = get(&mut api, "admin")["metadata"]["managedFields"].clone();
        assert!(
            mf.as_array()
                .unwrap()
                .iter()
                .any(|e| e["manager"] == "clusterrole-aggregation-controller"
                    && e["operation"] == "Apply"),
            "{mf}"
        );

        // An operator's aggregated role reaches view, then edit and admin.
        let crd_viewer = json!({"metadata": {"name": "widgets-view",
            "labels": {"rbac.authorization.k8s.io/aggregate-to-view": "true"}},
            "rules": [{"apiGroups": ["example.org"], "resources": ["widgets"], "verbs": ["get", "list", "watch"]}]});
        let s = api
            .handle("c", &HttpRequest::new("POST", ROLES).json(&crd_viewer))
            .status();
        assert_eq!(s, 201);
        m.settle(&mut api, "c", 5);
        let want = json!({"apiGroups": ["example.org"], "resources": ["widgets"], "verbs": ["get", "list", "watch"]});
        for n in ["view", "edit", "admin"] {
            assert!(rules(&mut api, n).contains(&want), "{n}");
        }
        let s = api
            .handle(
                "c",
                &HttpRequest::new("DELETE", &format!("{ROLES}/widgets-view")),
            )
            .status();
        assert_eq!(s, 200);
        m.settle(&mut api, "c", 5);
        assert!(
            !rules(&mut api, "view").contains(&want),
            "removed with its role"
        );
        assert_eq!(rules(&mut api, "view"), view);
    }
}
