//! The Service data plane's controller (ADR 0003): from the stored
//! Services and EndpointSlices it computes what the userspace proxy
//! serves ([`kubemu_net::proxy::plan`]) and hands that, with the objects
//! cluster DNS answers from and those NetworkPolicy decisions are made
//! from (ADR 0037), to a [`Dataplane`]. The shell
//! (`kubemu-runtime`) binds the listeners and answers queries; every
//! decision is made here or in `kubemu-net`.
//!
//! `kubemu up --executor real` registers it; the DST harness does too,
//! with a dataplane that records what it is handed (ADR 0037's
//! invariant).

use std::net::Ipv4Addr;

use kubemu_env::MonoTime;
use kubemu_net::policy::{self, Verdict};
use kubemu_net::proxy::{self, Plan};
use serde_json::Value;

use crate::{Action, Controller, View, res};

/// The objects the proxy and DNS act on.
#[derive(Debug, Default)]
pub struct Objects {
    /// What the plan came from, and what DNS answers from.
    pub services: Vec<Value>,
    pub slices: Vec<Value>,
    /// What NetworkPolicy decisions are made from
    /// (`kubemu_net::policy::View`).
    pub pods: Vec<Value>,
    pub namespaces: Vec<Value>,
    pub policies: Vec<Value>,
}

impl Objects {
    /// The NetworkPolicy decision `decide` makes over these objects, with
    /// `node` (the cluster's gateway) as the node (ADR 0037).
    pub fn decide(
        &self,
        node: Ipv4Addr,
        decide: impl FnOnce(&policy::View<'_>) -> Verdict,
    ) -> Verdict {
        fn refs(v: &[Value]) -> Vec<&Value> {
            v.iter().collect()
        }
        let (pods, nss, nps) = (
            refs(&self.pods),
            refs(&self.namespaces),
            refs(&self.policies),
        );
        decide(&policy::View::new(node, &pods, &nss, &nps))
    }
}

/// What carries the plan out.
pub trait Dataplane: Send + std::fmt::Debug {
    /// The new plan and the objects. Called only when one of them changed.
    fn apply(&mut self, plan: &Plan, objects: Objects);
}

#[derive(Debug)]
pub struct ServiceProxyController {
    dataplane: Box<dyn Dataplane>,
    /// Keys and resourceVersions of the objects last applied.
    seen: Option<Vec<(String, String)>>,
    /// Why NodePorts are not served on the host, when they are not (a
    /// fork, whose parent holds the same ports; ADR 0033).
    no_node_ports: Option<String>,
    /// UIDs of the Services already warned about that.
    warned: std::collections::BTreeSet<String>,
}

impl ServiceProxyController {
    pub fn new(dataplane: Box<dyn Dataplane>) -> Self {
        Self {
            dataplane,
            seen: None,
            no_node_ports: None,
            warned: std::collections::BTreeSet::new(),
        }
    }

    /// The dataplane does not serve NodePorts on the host: each Service
    /// with one gets a `NodePortNotServed` warning saying `why`, once.
    pub fn without_node_ports(mut self, why: impl Into<String>) -> Self {
        self.no_node_ports = Some(why.into());
        self
    }
}

fn versions(objs: &[&Value]) -> impl Iterator<Item = (String, String)> {
    objs.iter().map(|o| {
        let m = &o["metadata"];
        let s = |k: &str| m[k].as_str().unwrap_or("").to_owned();
        (s("uid"), s("resourceVersion"))
    })
}

impl Controller for ServiceProxyController {
    fn name(&self) -> &'static str {
        "service-proxy"
    }

    fn reconcile(&mut self, view: View<'_>, _now: MonoTime) -> Vec<Action> {
        let services = view.list(res("", "services"), None);
        let slices = view.list(res("discovery.k8s.io", "endpointslices"), None);
        let pods = view.list(res("", "pods"), None);
        let namespaces = view.list(res("", "namespaces"), None);
        let policies = view.list(res("networking.k8s.io", "networkpolicies"), None);
        let seen: Vec<(String, String)> = [&services, &slices, &pods, &namespaces, &policies]
            .into_iter()
            .flat_map(|objs| versions(objs))
            .collect();
        if self.seen.as_ref() == Some(&seen) {
            return Vec::new();
        }
        let plan = proxy::plan(&services, &slices);
        let owned = |objs: &[&Value]| objs.iter().copied().cloned().collect();
        self.dataplane.apply(
            &plan,
            Objects {
                services: owned(&services),
                slices: owned(&slices),
                pods: owned(&pods),
                namespaces: owned(&namespaces),
                policies: owned(&policies),
            },
        );
        self.seen = Some(seen);
        let Some(why) = &self.no_node_ports else {
            return Vec::new();
        };
        let mut events = Vec::new();
        for svc in &services {
            let uid = svc["metadata"]["uid"].as_str().unwrap_or("");
            let has_node_port = svc["spec"]["ports"]
                .as_array()
                .into_iter()
                .flatten()
                .any(|p| p["nodePort"].as_i64().is_some_and(|n| n > 0));
            if has_node_port && self.warned.insert(uid.to_owned()) {
                events.push(Action::Event(crate::events::Event::about(
                    "kube-proxy",
                    svc,
                    crate::events::WARNING,
                    "NodePortNotServed",
                    why.clone(),
                )));
            }
        }
        events
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Manager, standard};
    use kubemu_api::{Api, HttpRequest};
    use kubemu_env_sim::SimEnv;
    use serde_json::json;
    use std::sync::{Arc, Mutex};

    #[derive(Debug, Default)]
    struct Recorder(Arc<Mutex<Vec<Plan>>>);
    impl Dataplane for Recorder {
        fn apply(&mut self, plan: &Plan, _: Objects) {
            self.0.lock().unwrap().push(plan.clone());
        }
    }

    /// A Service over a running pod gets its cluster IP listener with the
    /// pod as backend, applied once per change, not once per round.
    #[test]
    fn plans_follow_services_and_endpoints() {
        let sim = SimEnv::new(7);
        let env = sim.env.clone();
        let mut api = Api::new(env.clone());
        api.add_cluster("c");
        let net = kubemu_net::ClusterNetwork::default();
        let plans = Arc::new(Mutex::new(Vec::new()));
        let mut ctrls = standard(&env, "c", net, "/kubemu-test/volumes/c");
        ctrls.push(Box::new(ServiceProxyController::new(Box::new(Recorder(
            plans.clone(),
        )))));
        let mut m = Manager::new(ctrls);
        let post = |api: &mut Api, path: &str, body: Value| {
            let r = api.handle("c", &HttpRequest::new("POST", path).json(&body));
            let s = r.status();
            assert!(s < 300, "{path}: {s}");
        };
        post(
            &mut api,
            "/api/v1/namespaces/default/services",
            json!({
                "metadata": {"name": "web"},
                "spec": {"selector": {"app": "web"}, "ports": [{"port": 80, "targetPort": 8080}]},
            }),
        );
        post(
            &mut api,
            "/api/v1/namespaces/default/pods",
            json!({
                "metadata": {"name": "w", "labels": {"app": "web"}},
                // Bound already, so no scheduler is needed.
                "spec": {"nodeName": "c-node", "containers": [{"name": "c", "image": "x"}]},
            }),
        );
        for _ in 0..200 {
            m.step(&mut api, "c");
            sim.clock.advance(std::time::Duration::from_millis(100));
        }
        let plans = plans.lock().unwrap();
        let last = plans.last().expect("a plan");
        let (l, route) = last
            .listeners
            .iter()
            .find(|(l, _)| l.port == 80)
            .expect("a listener on port 80");
        assert!(net.service_cidr.contains(l.ip.unwrap()));
        assert_eq!(route.service, "default/web:80");
        assert_eq!(route.backends.len(), 1);
        assert!(net.pod_cidr.contains(*route.backends[0].ip()));
        assert_eq!(route.backends[0].port(), 8080);
        // The `kubernetes` Service and the new one, then a few endpoint
        // changes; not one apply per round.
        assert!(plans.len() < 20, "{} applies", plans.len());
    }
}
