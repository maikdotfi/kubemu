//! The built-in Ingress controller (README §6, §12.3 step 8, ADR 0022):
//! from the stored Ingresses, IngressClasses, Services, EndpointSlices and
//! Secrets it builds the routing table ([`kubemu_ingress::Table`]), hands
//! it to an [`IngressDataplane`] when one of them changed, and writes the
//! `status.loadBalancer` of the Ingresses kubemu owns. The shell
//! (`kubemu_runtime::ingress`) serves the table on the cluster's ingress
//! port; every routing decision is made here or in `kubemu-ingress`.
//!
//! `kubemu up --ingress-port` registers it, under either executor.
//! Ingresses of other classes are left alone; a status this controller
//! wrote is cleared when kubemu stops owning the Ingress.

use kubemu_env::MonoTime;
use kubemu_ingress::{Objects, Table};
use serde_json::{Value, json};

use crate::{Action, Controller, View, res};

/// What serves the table.
pub trait IngressDataplane: Send + std::fmt::Debug {
    /// The new table. Called only when an object it is built from changed.
    fn apply(&mut self, table: &Table);
}

#[derive(Debug)]
pub struct IngressController {
    dataplane: Box<dyn IngressDataplane>,
    /// `status.loadBalancer.ingress` of owned Ingresses: the listener's
    /// address.
    status: Value,
    /// Keys and resourceVersions of the objects last applied.
    seen: Option<Vec<(String, String)>>,
}

impl IngressController {
    /// `address` is where the ingress port is reachable: an IP goes in
    /// `ip`, anything else in `hostname`.
    pub fn new(dataplane: Box<dyn IngressDataplane>, address: &str) -> Self {
        let entry = if address.parse::<std::net::IpAddr>().is_ok() {
            json!({"ip": address})
        } else {
            json!({"hostname": address})
        };
        Self {
            dataplane,
            status: json!([entry]),
            seen: None,
        }
    }
}

fn versions<'a>(objs: &'a [&'a Value]) -> impl Iterator<Item = (String, String)> + 'a {
    objs.iter().map(|o| {
        let m = &o["metadata"];
        let s = |k: &str| m[k].as_str().unwrap_or("").to_owned();
        (s("uid"), s("resourceVersion"))
    })
}

impl Controller for IngressController {
    fn name(&self) -> &'static str {
        "ingress"
    }

    fn reconcile(&mut self, view: View<'_>, _now: MonoTime) -> Vec<Action> {
        let ingresses = res("networking.k8s.io", "ingresses");
        let o = Objects {
            ingresses: view.list(ingresses, None),
            classes: view.list(res("networking.k8s.io", "ingressclasses"), None),
            services: view.list(res("", "services"), None),
            slices: view.list(res("discovery.k8s.io", "endpointslices"), None),
            secrets: view.list(res("", "secrets"), None),
        };
        let seen: Vec<(String, String)> = [&o.ingresses, &o.classes, &o.services, &o.slices]
            .into_iter()
            .chain([&o.secrets])
            .flat_map(|l| versions(l))
            .collect();
        if self.seen.as_ref() == Some(&seen) {
            return Vec::new();
        }
        let table = Table::build(&o);
        self.dataplane.apply(&table);
        self.seen = Some(seen);

        let mut actions = Vec::new();
        for ing in &o.ingresses {
            let m = &ing["metadata"];
            let key = (
                m["namespace"].as_str().unwrap_or("").to_owned(),
                m["name"].as_str().unwrap_or("").to_owned(),
            );
            let current = &ing["status"]["loadBalancer"]["ingress"];
            let want = if table.owned.contains(&key) {
                &self.status
            } else if *current == self.status {
                // Ours from before; another controller may write its own.
                &Value::Null
            } else {
                continue;
            };
            if current == want || (want.is_null() && current.as_array().is_some_and(Vec::is_empty))
            {
                continue;
            }
            let mut obj = (*ing).clone();
            obj["status"]["loadBalancer"] = if want.is_null() {
                json!({})
            } else {
                json!({"ingress": want})
            };
            actions.push(Action::update(ingresses, &obj, Some("status")));
        }
        actions
    }
}

#[cfg(test)]
mod tests;
