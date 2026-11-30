//! Node IPAM (upstream `pkg/controller/nodeipam`, the range allocator,
//! v1.37.3): every Node without a `spec.podCIDR` gets the first free
//! slice of the cluster's pod CIDR ([`Cidr::node_prefix`] bits), so each
//! kubelet allocates pod IPs from its own slice and two kubelets never
//! hand out the same IP. Slices in use are read from the Nodes, so a
//! deleted Node frees its slice. A full pod CIDR leaves the Node without
//! one (upstream records a `CIDRNotAvailable` event; there are no Events).

use kubemu_api::{Cidr, object};
use kubemu_env::MonoTime;
use serde_json::json;

use crate::{Action, Controller, View, res};

#[derive(Debug)]
pub struct NodeIpamController {
    pod_cidr: Cidr,
}

impl NodeIpamController {
    pub fn new(pod_cidr: Cidr) -> Self {
        Self { pod_cidr }
    }
}

/// A Node's `spec.podCIDR`, if it has a valid one.
pub fn node_pod_cidr(node: &serde_json::Value) -> Option<Cidr> {
    node["spec"]["podCIDR"].as_str()?.parse().ok()
}

impl Controller for NodeIpamController {
    fn name(&self) -> &'static str {
        "node-ipam"
    }

    fn reconcile(&mut self, view: View<'_>, _now: MonoTime) -> Vec<Action> {
        let r = res("", "nodes");
        let nodes = view.list(r, None);
        let mut used: Vec<Cidr> = nodes.iter().filter_map(|n| node_pod_cidr(n)).collect();
        let mut out = Vec::new();
        for n in nodes {
            if n["spec"]["podCIDR"].as_str().is_some_and(|s| !s.is_empty())
                || object::is_deleting(n)
            {
                continue;
            }
            let Some(slice) = self
                .pod_cidr
                .free_subnet(self.pod_cidr.node_prefix(), &used)
            else {
                break;
            };
            used.push(slice);
            let mut node = n.clone();
            node["spec"]["podCIDR"] = json!(slice.to_string());
            node["spec"]["podCIDRs"] = json!([slice.to_string()]);
            out.push(Action::update(r, &node, None));
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Manager;
    use crate::kubelet::Kubelet;
    use kubemu_api::{Api, HttpRequest};
    use kubemu_env_sim::SimEnv;

    /// Two nodes get disjoint slices; each node's IP is its slice's first
    /// host, and its pods' IPs (and `hostIP`) come from its own slice.
    #[test]
    fn nodes_get_own_slices_and_ips() {
        let sim = SimEnv::new(3);
        let mut api = Api::new(sim.env.clone());
        api.add_cluster("c");
        let cidr: Cidr = "10.244.0.0/24".parse().unwrap();
        let mut m = Manager::new(vec![
            Box::new(crate::serviceaccount::ServiceAccountController),
            Box::new(crate::rootca::RootCaPublisher),
            Box::new(NodeIpamController::new(cidr)),
            Box::new(Kubelet::sim(sim.env.clone(), "n1")),
            Box::new(Kubelet::sim(sim.env.clone(), "n2")),
        ]);
        m.settle(&mut api, "c", 10);
        for (name, node, host) in [("a", "n1", false), ("b", "n2", false), ("h", "n2", true)] {
            let body = json!({"metadata": {"name": name}, "spec": {"nodeName": node,
                "hostNetwork": host, "containers": [{"name": "c", "image": "i"}]}});
            let r = HttpRequest::new("POST", "/api/v1/namespaces/default/pods").json(&body);
            assert_eq!(api.handle("c", &r).status(), 201);
        }
        m.settle(&mut api, "c", 20);
        let get = |api: &mut Api, p: &str| {
            api.handle("c", &HttpRequest::new("GET", p))
                .response()
                .value()
                .unwrap()
        };
        let n1 = get(&mut api, "/api/v1/nodes/n1");
        let n2 = get(&mut api, "/api/v1/nodes/n2");
        assert_eq!(n1["spec"]["podCIDR"], "10.244.0.0/26");
        assert_eq!(n2["spec"]["podCIDR"], "10.244.0.64/26");
        assert_eq!(n2["spec"]["podCIDRs"], json!(["10.244.0.64/26"]));
        assert_eq!(
            n1["status"]["addresses"][0],
            json!({"type": "InternalIP", "address": "10.244.0.1"})
        );
        assert_eq!(
            n2["status"]["addresses"][0],
            json!({"type": "InternalIP", "address": "10.244.0.65"})
        );
        let pod = |api: &mut Api, n: &str| {
            get(api, &format!("/api/v1/namespaces/default/pods/{n}"))["status"].clone()
        };
        let (a, b, h) = (pod(&mut api, "a"), pod(&mut api, "b"), pod(&mut api, "h"));
        let ip = |s: &serde_json::Value| s["podIP"].as_str().unwrap().parse().unwrap();
        assert!(node_pod_cidr(&n1).unwrap().contains(ip(&a)), "{a}");
        assert!(node_pod_cidr(&n2).unwrap().contains(ip(&b)), "{b}");
        assert_ne!(a["podIP"], "10.244.0.1");
        assert_eq!(a["hostIP"], "10.244.0.1");
        assert_eq!(b["hostIP"], "10.244.0.65");
        assert_eq!(h["podIP"], "10.244.0.65");
    }
}
