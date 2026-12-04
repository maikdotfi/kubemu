//! The APIService availability controller (ADR 0030), after kube-
//! aggregator v0.37.3's `pkg/controllers/status/remote`: an APIService
//! naming a Service gets `Available: False` with upstream's reason when
//! the Service, its port or its ready endpoints are missing, and otherwise
//! `FailedDiscoveryCheck`, since kubemu never proxies to aggregated APIs.
//! Local APIServices are marked available on create by the strategy.

use kubemu_api::meta;
use kubemu_env::Env;
use kubemu_env::MonoTime;
use serde_json::{Value, json};

use crate::workload::wall_secs;
use crate::{Action, Controller, View, res};

pub const NOT_PROXIED: &str =
    "kubemu does not proxy aggregated APIs (ADR 0030): requests to this group are not served";

#[derive(Debug)]
pub struct ApiServiceController {
    env: Env,
}

impl ApiServiceController {
    pub fn new(env: Env) -> Self {
        Self { env }
    }
}

/// Upstream's checks before its discovery probe: `(reason, message)`.
fn availability(view: View<'_>, svc_ref: &Value) -> (&'static str, String) {
    let (ns, name) = (
        svc_ref["namespace"].as_str().unwrap_or(""),
        svc_ref["name"].as_str().unwrap_or(""),
    );
    let Some(svc) = view.get(res("", "services"), ns, name) else {
        return (
            "ServiceNotFound",
            format!("service/{name} in {ns:?} is not present"),
        );
    };
    if svc["spec"]["type"].as_str().unwrap_or("ClusterIP") == "ClusterIP" {
        let port = svc_ref["port"].as_i64().unwrap_or(443);
        let Some(p) = svc["spec"]["ports"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|p| p["port"].as_i64() == Some(port))
        else {
            return (
                "ServicePortError",
                format!("service/{name} in {ns:?} is not listening on port {port}"),
            );
        };
        let port_name = p["name"].as_str().unwrap_or("");
        let slices: Vec<&Value> = view
            .list(res("discovery.k8s.io", "endpointslices"), Some(ns))
            .into_iter()
            .filter(|s| s["metadata"]["labels"]["kubernetes.io/service-name"] == name)
            .collect();
        if slices.is_empty() {
            return (
                "EndpointsNotFound",
                format!("cannot find endpointslices for service/{name} in {ns:?}"),
            );
        }
        let available = slices.iter().any(|s| {
            let ready = s["endpoints"].as_array().into_iter().flatten().any(|e| {
                let r = &e["conditions"]["ready"];
                r.is_null() || *r == true
            });
            let has_port =
                s["ports"].as_array().into_iter().flatten().any(|p| {
                    p["name"].as_str().unwrap_or("") == port_name && p["port"].is_number()
                });
            ready && has_port
        });
        if !available {
            return (
                "MissingEndpoints",
                format!(
                    "endpointslices for service/{name} in {ns:?} have no addresses with port name {port_name:?}"
                ),
            );
        }
    }
    ("FailedDiscoveryCheck", NOT_PROXIED.to_owned())
}

impl Controller for ApiServiceController {
    fn name(&self) -> &'static str {
        "apiservice-availability"
    }

    fn reconcile(&mut self, view: View<'_>, _now: MonoTime) -> Vec<Action> {
        let r = res("apiregistration.k8s.io", "apiservices");
        let mut actions = Vec::new();
        for api in view.list(r, None) {
            let svc_ref = &api["spec"]["service"];
            if svc_ref.is_null() {
                continue;
            }
            let (reason, message) = availability(view, svc_ref);
            // `SetAPIServiceCondition`: the transition time moves only
            // with the status.
            let mut obj = api.clone();
            let mut conds: Vec<Value> = obj["status"]["conditions"]
                .as_array()
                .cloned()
                .unwrap_or_default();
            match conds.iter_mut().find(|c| c["type"] == "Available") {
                Some(c) => {
                    if c["status"] != "False" {
                        c["status"] = json!("False");
                        c["lastTransitionTime"] = json!(meta::rfc3339(wall_secs(&self.env)));
                    }
                    c["reason"] = json!(reason);
                    c["message"] = json!(message);
                }
                None => conds.push(json!({
                    "type": "Available", "status": "False",
                    "lastTransitionTime": meta::rfc3339(wall_secs(&self.env)),
                    "reason": reason, "message": message,
                })),
            }
            obj["status"]["conditions"] = json!(conds);
            if obj["status"] != api["status"] {
                actions.push(Action::update(r, &obj, Some("status")));
            }
        }
        actions
    }
}

#[cfg(test)]
mod tests {
    use kubemu_api::{Api, HttpRequest};
    use kubemu_env_sim::SimEnv;
    use serde_json::{Value, json};

    use super::{ApiServiceController, NOT_PROXIED};
    use crate::Manager;

    const APIS: &str = "/apis/apiregistration.k8s.io/v1/apiservices";

    fn condition(api: &mut Api, name: &str) -> Value {
        let r = api
            .handle("c", &HttpRequest::new("GET", &format!("{APIS}/{name}")))
            .response();
        r.value().unwrap()["status"]["conditions"][0].clone()
    }

    #[test]
    fn local_is_available_and_remote_says_why_not() {
        let sim = SimEnv::new(4);
        let mut api = Api::new(sim.env.clone());
        api.add_cluster("c");
        let mut m = Manager::new(vec![Box::new(ApiServiceController::new(sim.env.clone()))]);
        let post = |api: &mut Api, path: &str, body: Value| {
            let r = api
                .handle("c", &HttpRequest::new("POST", path).json(&body))
                .response();
            assert_eq!(r.status, 201, "{:?}", r.value());
        };
        let svc = |name: &str| {
            json!({"apiVersion": "apiregistration.k8s.io/v1", "kind": "APIService",
            "metadata": {"name": name}, "spec": {"group": name.split_once('.').unwrap().1,
            "version": name.split_once('.').unwrap().0, "groupPriorityMinimum": 100, "versionPriority": 100}})
        };
        post(&mut api, APIS, svc("v1.local.example.com"));
        let mut remote = svc("v1beta1.metrics.k8s.io");
        remote["spec"]["service"] = json!({"namespace": "kube-system", "name": "metrics-server"});
        post(&mut api, APIS, remote);
        m.settle(&mut api, "c", 10);
        let local = condition(&mut api, "v1.local.example.com");
        assert_eq!(
            (&local["status"], &local["reason"]),
            (&json!("True"), &json!("Local"))
        );
        let c = condition(&mut api, "v1beta1.metrics.k8s.io");
        assert_eq!(
            (&c["status"], &c["reason"]),
            (&json!("False"), &json!("ServiceNotFound"))
        );
        assert_eq!(
            c["message"],
            "service/metrics-server in \"kube-system\" is not present"
        );

        // A Service without endpoints, then one with a ready endpoint.
        post(
            &mut api,
            "/api/v1/namespaces/kube-system/services",
            json!({"metadata": {"name": "metrics-server"}, "spec": {"ports": [{"name": "https", "port": 443}]}}),
        );
        m.settle(&mut api, "c", 10);
        assert_eq!(
            condition(&mut api, "v1beta1.metrics.k8s.io")["reason"],
            "EndpointsNotFound"
        );
        post(
            &mut api,
            "/apis/discovery.k8s.io/v1/namespaces/kube-system/endpointslices",
            json!({"metadata": {"name": "metrics-server-1", "labels": {"kubernetes.io/service-name": "metrics-server"}},
                "addressType": "IPv4", "endpoints": [{"addresses": ["10.0.0.9"]}],
                "ports": [{"name": "https", "port": 4443}]}),
        );
        m.settle(&mut api, "c", 10);
        let c = condition(&mut api, "v1beta1.metrics.k8s.io");
        assert_eq!(
            (&c["reason"], &c["message"]),
            (&json!("FailedDiscoveryCheck"), &json!(NOT_PROXIED))
        );
    }
}
