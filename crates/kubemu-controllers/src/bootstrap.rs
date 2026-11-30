//! The API server's bootstrap controller (upstream
//! `pkg/controlplane/controller/kubernetesservice`, v1.37.3): the
//! `kubernetes` Service in `default` is recreated when deleted, with the
//! Service CIDR's first IP ([`kubemu_api::kubernetes_service`]). Its
//! endpoints are not written yet (README §12.4).

use kubemu_api::ClusterNetwork;
use kubemu_env::MonoTime;

use crate::{Action, Controller, View, active_namespaces, res};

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
        if !default_active || view.get(svcs, "default", "kubernetes").is_some() {
            return Vec::new();
        }
        vec![Action::create(
            svcs,
            "default",
            &kubemu_api::kubernetes_service(&self.net),
        )]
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
}
