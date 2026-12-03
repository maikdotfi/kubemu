//! The API server's bootstrap controller (upstream
//! `pkg/controlplane/controller/kubernetesservice`, v1.37.3): the
//! `kubernetes` Service in `default` is recreated when deleted, with the
//! Service CIDR's first IP ([`kubemu_api::kubernetes_service`]). Its
//! Endpoints and EndpointSlice point at the address the shell advertises
//! ([`kubemu_api::Api::advertise`], ADR 0027), as upstream's endpoint
//! reconciler (`pkg/controlplane/reconcilers`) writes them: one address,
//! port `https`, the Endpoints marked `skip-mirror`.

use std::net::SocketAddr;

use kubemu_api::ClusterNetwork;
use kubemu_env::MonoTime;
use serde_json::{Value, json};

use crate::{Action, Controller, View, active_namespaces, res};

/// The `kubernetes` Endpoints and EndpointSlice for `addr`.
fn endpoints(addr: SocketAddr) -> (Value, Value) {
    let (ip, port) = (addr.ip().to_string(), addr.port());
    let ports = json!([{"name": "https", "port": port, "protocol": "TCP"}]);
    let ep = json!({
        "apiVersion": "v1", "kind": "Endpoints",
        "metadata": {"name": "kubernetes", "namespace": "default",
            "labels": {"endpointslice.kubernetes.io/skip-mirror": "true"}},
        "subsets": [{"addresses": [{"ip": ip}], "ports": ports}],
    });
    let slice = json!({
        "apiVersion": "discovery.k8s.io/v1", "kind": "EndpointSlice",
        "metadata": {"name": "kubernetes", "namespace": "default",
            "labels": {"kubernetes.io/service-name": "kubernetes"}},
        "addressType": if addr.is_ipv6() { "IPv6" } else { "IPv4" },
        "endpoints": [{"addresses": [ip], "conditions": {"ready": true}}],
        "ports": ports,
    });
    (ep, slice)
}

/// Creates `want`, or updates `have` when one of `fields` differs.
fn keep(
    r: &'static kubemu_api_types::ResourceInfo,
    have: Option<&Value>,
    want: Value,
    fields: &[&str],
) -> Option<Action> {
    let Some(have) = have else {
        return Some(Action::create(r, "default", &want));
    };
    let labels = &want["metadata"]["labels"];
    let same = fields.iter().all(|f| have[*f] == want[*f])
        && labels
            .as_object()
            .into_iter()
            .flatten()
            .all(|(k, v)| have["metadata"]["labels"][k] == *v);
    if same {
        return None;
    }
    let mut obj = have.clone();
    for f in fields {
        obj[*f] = want[*f].clone();
    }
    for (k, v) in labels.as_object().into_iter().flatten() {
        obj["metadata"]["labels"][k] = v.clone();
    }
    Some(Action::update(r, &obj, None))
}

#[derive(Debug)]
pub struct KubernetesServiceController {
    net: ClusterNetwork,
}

impl KubernetesServiceController {
    pub fn new(net: ClusterNetwork) -> Self {
        Self { net }
    }
}

impl Controller for KubernetesServiceController {
    fn name(&self) -> &'static str {
        "kubernetes-service"
    }

    fn reconcile(&mut self, view: View<'_>, _now: MonoTime) -> Vec<Action> {
        let svcs = res("", "services");
        let default_active = active_namespaces(view)
            .iter()
            .any(|ns| kubemu_api::object::name(ns) == "default");
        if !default_active {
            return Vec::new();
        }
        let mut actions = Vec::new();
        if view.get(svcs, "default", "kubernetes").is_none() {
            actions.push(Action::create(
                svcs,
                "default",
                &kubemu_api::kubernetes_service(&self.net),
            ));
        }
        if let Some(addr) = view.advertised() {
            let (ep, slice) = endpoints(addr);
            let (epr, slr) = (
                res("", "endpoints"),
                res("discovery.k8s.io", "endpointslices"),
            );
            actions.extend(keep(
                epr,
                view.get(epr, "default", "kubernetes"),
                ep,
                &["subsets"],
            ));
            actions.extend(keep(
                slr,
                view.get(slr, "default", "kubernetes"),
                slice,
                &["addressType", "endpoints", "ports"],
            ));
        }
        actions
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Manager;
    use kubemu_api::{Api, HttpRequest};
    use kubemu_env_sim::SimEnv;

    #[test]
    fn recreates_the_kubernetes_service() {
        let sim = SimEnv::new(1);
        let mut api = Api::new(sim.env.clone());
        api.add_cluster("c");
        let net = *api.network("c").unwrap();
        let mut m = Manager::new(vec![Box::new(KubernetesServiceController::new(net))]);
        assert_eq!(
            m.step(&mut api, "c").requests,
            0,
            "created with the cluster"
        );
        let path = "/api/v1/namespaces/default/services/kubernetes";
        assert_eq!(
            api.handle("c", &HttpRequest::new("DELETE", path)).status(),
            200
        );
        m.settle(&mut api, "c", 3);
        let svc = api
            .handle("c", &HttpRequest::new("GET", path))
            .response()
            .value()
            .unwrap();
        assert_eq!(
            svc["spec"]["clusterIP"],
            net.service_cidr.first_host().to_string()
        );
        assert_eq!(svc["metadata"]["labels"]["component"], "apiserver");
    }

    #[test]
    fn keeps_the_kubernetes_endpoints_at_the_advertised_address() {
        let sim = SimEnv::new(1);
        let mut api = Api::new(sim.env.clone());
        api.add_cluster("c");
        let net = *api.network("c").unwrap();
        let mut m = Manager::new(vec![Box::new(KubernetesServiceController::new(net))]);
        let ep = "/api/v1/namespaces/default/endpoints/kubernetes";
        let slice = "/apis/discovery.k8s.io/v1/namespaces/default/endpointslices/kubernetes";
        let get = |api: &mut Api, p: &str| api.handle("c", &HttpRequest::new("GET", p)).response();
        m.settle(&mut api, "c", 3);
        assert_eq!(get(&mut api, ep).status, 404, "nothing advertised yet");

        api.advertise("c", "10.70.0.1:6443".parse().unwrap());
        m.settle(&mut api, "c", 5);
        let e = get(&mut api, ep).value().unwrap();
        assert_eq!(e["subsets"][0]["addresses"][0]["ip"], "10.70.0.1");
        assert_eq!(e["subsets"][0]["ports"][0]["port"], 6443);
        let s = get(&mut api, slice).value().unwrap();
        assert_eq!(s["endpoints"][0]["addresses"][0], "10.70.0.1");
        assert_eq!(s["ports"][0]["name"], "https");
        assert_eq!(
            s["metadata"]["labels"]["kubernetes.io/service-name"],
            "kubernetes"
        );
        assert_eq!(m.step(&mut api, "c").requests, 0, "settled: no rewrites");

        // A new address moves both; a deleted slice comes back.
        api.advertise("c", "[fd00::1]:7443".parse().unwrap());
        assert_eq!(
            api.handle("c", &HttpRequest::new("DELETE", slice)).status(),
            200
        );
        m.settle(&mut api, "c", 5);
        let e = get(&mut api, ep).value().unwrap();
        assert_eq!(e["subsets"][0]["addresses"][0]["ip"], "fd00::1");
        let s = get(&mut api, slice).value().unwrap();
        assert_eq!(
            (s["addressType"].as_str(), s["ports"][0]["port"].as_i64()),
            (Some("IPv6"), Some(7443))
        );
        assert_eq!(m.step(&mut api, "c").requests, 0);
    }
}
