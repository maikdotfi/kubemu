//! The built-in Gateway API controller (ADR 0040): creates GatewayClass
//! `kubemu` once Gateway API's CRDs are installed, and writes the status
//! of kubemu's GatewayClasses and Gateways and kubemu's entries in
//! HTTPRoutes' `status.parents`, as [`kubemu_ingress::gateway::analyze`]
//! decides them. Routing is the ingress controller's
//! ([`crate::ingress`]), which serves HTTPRoutes and Ingresses from one
//! table on the cluster's ingress port.
//!
//! The class is created when the `gatewayclasses` CRD is `Established`
//! and no GatewayClass `kubemu` exists, and the CRD is then marked with
//! [`CLASS_CREATED`], so a class the user deletes is not recreated until
//! the CRD itself is deleted and installed again. Objects of other
//! controllers are never written.

use kubemu_api::HttpRequest;
use kubemu_api::meta;
use kubemu_api::object;
use kubemu_env::{Env, MonoTime};
use kubemu_ingress::Objects;
use kubemu_ingress::gateway::{self, CLASS, CONTROLLER, Condition, GROUP};
use serde_json::{Value, json};

use crate::workload::wall_secs;
use crate::{Action, Controller, View, res};

/// Marks the `gatewayclasses` CRD once kubemu created its class.
pub const CLASS_CREATED: &str = "kubemu.dev/gateway-class-created";
const CLASSES_CRD: &str = "gatewayclasses.gateway.networking.k8s.io";
/// The CRD annotation naming the Gateway API bundle version.
const BUNDLE_VERSION: &str = "gateway.networking.k8s.io/bundle-version";

/// The objects the routing table and status are built from.
pub(crate) fn objects<'a>(view: &View<'a>) -> Objects<'a> {
    Objects {
        ingresses: view.list(res("networking.k8s.io", "ingresses"), None),
        classes: view.list(res("networking.k8s.io", "ingressclasses"), None),
        services: view.list(res("", "services"), None),
        slices: view.list(res("discovery.k8s.io", "endpointslices"), None),
        secrets: view.list(res("", "secrets"), None),
        gateway_classes: view.list_custom(GROUP, "gatewayclasses"),
        gateways: view.list_custom(GROUP, "gateways"),
        http_routes: view.list_custom(GROUP, "httproutes"),
        reference_grants: view.list_custom(GROUP, "referencegrants"),
        namespaces: view.list(res("", "namespaces"), None),
    }
}

#[derive(Debug)]
pub struct GatewayController {
    env: Env,
    /// Where the ingress port is reachable, if the cluster has one.
    address: Option<String>,
}

impl GatewayController {
    pub fn new(env: Env, address: Option<&str>) -> Self {
        Self {
            env,
            address: address.map(str::to_owned),
        }
    }
}

fn established(crd: &Value) -> bool {
    crd["status"]["conditions"]
        .as_array()
        .into_iter()
        .flatten()
        .any(|c| c["type"] == "Established" && c["status"] == "True")
}

/// `SupportedVersion`: bundles v1.5 to v1.7, the ones kubemu was checked
/// against.
fn supported_version(crd: Option<&Value>) -> Condition {
    let v = crd.and_then(|c| c["metadata"]["annotations"][BUNDLE_VERSION].as_str());
    let minor = v
        .and_then(|v| v.strip_prefix("v1."))
        .and_then(|r| r.split('.').next())
        .and_then(|m| m.parse::<u32>().ok());
    match minor {
        Some(5..=7) => Condition {
            type_: "SupportedVersion",
            status: true,
            reason: "SupportedVersion",
            message: format!("Gateway API {} is supported", v.unwrap_or_default()),
        },
        _ => Condition {
            type_: "SupportedVersion",
            status: false,
            reason: "UnsupportedVersion",
            message: format!(
                "Gateway API {} is not supported; kubemu supports v1.5 to v1.7",
                v.unwrap_or("of unknown version")
            ),
        },
    }
}

/// `conditions` as stored: the transition time moves only with the
/// status.
fn conditions(want: &[Condition], old: &Value, generation: i64, now: &str) -> Value {
    want.iter()
        .map(|c| {
            let status = if c.status { "True" } else { "False" };
            let since = old
                .as_array()
                .into_iter()
                .flatten()
                .find(|o| o["type"] == c.type_ && o["status"] == status)
                .and_then(|o| o["lastTransitionTime"].as_str())
                .unwrap_or(now);
            json!({"type": c.type_, "status": status, "reason": c.reason, "message": c.message,
                   "observedGeneration": generation, "lastTransitionTime": since})
        })
        .collect()
}

fn generation(obj: &Value) -> i64 {
    obj["metadata"]["generation"].as_i64().unwrap_or(0)
}

/// PUT `status` to `obj`'s status subresource, if it differs.
fn put_status(plural: &str, obj: &Value, status: Value) -> Option<Action> {
    if obj["status"] == status {
        return None;
    }
    let (ns, name) = (object::namespace(obj), object::name(obj));
    let path = if ns.is_empty() {
        format!("/apis/{GROUP}/v1/{plural}/{name}/status")
    } else {
        format!("/apis/{GROUP}/v1/namespaces/{ns}/{plural}/{name}/status")
    };
    let mut body = obj.clone();
    body["apiVersion"] = json!(format!("{GROUP}/v1"));
    body["status"] = status;
    Some(Action::Request(HttpRequest::new("PUT", &path).json(&body)))
}

impl Controller for GatewayController {
    fn name(&self) -> &'static str {
        "gateway"
    }

    fn reconcile(&mut self, view: View<'_>, _now: MonoTime) -> Vec<Action> {
        let crds = res("apiextensions.k8s.io", "customresourcedefinitions");
        let Some(crd) = view
            .get(crds, "", CLASSES_CRD)
            .filter(|c| established(c) && !object::is_deleting(c))
        else {
            return Vec::new();
        };
        let mut actions = Vec::new();
        if crd["metadata"]["annotations"][CLASS_CREATED].is_null() {
            if view
                .get_custom(GROUP, "gatewayclasses", "", CLASS)
                .is_none()
            {
                let body = json!({"apiVersion": format!("{GROUP}/v1"), "kind": "GatewayClass",
                    "metadata": {"name": CLASS}, "spec": {"controllerName": CONTROLLER}});
                actions.push(Action::Request(
                    HttpRequest::new("POST", &format!("/apis/{GROUP}/v1/gatewayclasses"))
                        .json(&body),
                ));
            } else {
                let mut c = crd.clone();
                c["metadata"]["annotations"][CLASS_CREATED] = json!("true");
                actions.push(Action::update(crds, &c, None));
            }
        }

        let o = objects(&view);
        let a = gateway::analyze(&o, self.address.as_deref());
        let now = meta::rfc3339(wall_secs(&self.env));
        let version = supported_version(Some(crd));
        for c in &o.gateway_classes {
            let Some(want) = a.classes.get(object::name(c)) else {
                continue;
            };
            let mut want = want.clone();
            want.push(version.clone());
            let mut status = c["status"].clone();
            if !status.is_object() {
                status = json!({});
            }
            status["conditions"] =
                conditions(&want, &c["status"]["conditions"], generation(c), &now);
            actions.extend(put_status("gatewayclasses", c, status));
        }
        for g in &o.gateways {
            let key = (object::namespace(g).to_owned(), object::name(g).to_owned());
            let Some(want) = a.gateways.get(&key) else {
                continue;
            };
            let observed = generation(g);
            let old = &g["status"];
            let mut status = if old.is_object() {
                old.clone()
            } else {
                json!({})
            };
            match &self.address {
                Some(addr) => {
                    let ty = if addr.parse::<std::net::IpAddr>().is_ok() {
                        "IPAddress"
                    } else {
                        "Hostname"
                    };
                    status["addresses"] = json!([{"type": ty, "value": addr}]);
                }
                None => {
                    status.as_object_mut().map(|m| m.remove("addresses"));
                }
            }
            status["conditions"] = conditions(&want.conditions, &old["conditions"], observed, &now);
            status["listeners"] = want
                .listeners
                .iter()
                .map(|l| {
                    let prev = old["listeners"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .find(|p| p["name"] == l.name.as_str())
                        .map_or(&Value::Null, |p| &p["conditions"]);
                    let kinds: Vec<Value> = l.supported_kinds.iter().map(|k| json!({"group": GROUP, "kind": k})).collect();
                    json!({"name": l.name, "supportedKinds": kinds, "attachedRoutes": l.attached_routes,
                           "conditions": conditions(&l.conditions, prev, observed, &now)})
                })
                .collect();
            actions.extend(put_status("gateways", g, status));
        }
        for r in &o.http_routes {
            let key = (object::namespace(r).to_owned(), object::name(r).to_owned());
            let old: Vec<&Value> = r["status"]["parents"]
                .as_array()
                .into_iter()
                .flatten()
                .collect();
            let want = a.http_routes.get(&key);
            let had = old.iter().any(|p| p["controllerName"] == CONTROLLER);
            if want.is_none() && !had {
                continue;
            }
            let observed = generation(r);
            // Other controllers' entries stay as they are.
            let mut parents: Vec<Value> = old
                .iter()
                .filter(|p| p["controllerName"] != CONTROLLER)
                .map(|p| (*p).clone())
                .collect();
            for p in want.into_iter().flatten() {
                let prev = old
                    .iter()
                    .find(|o| o["controllerName"] == CONTROLLER && o["parentRef"] == p.parent_ref)
                    .map_or(&Value::Null, |o| &o["conditions"]);
                parents.push(
                    json!({"parentRef": p.parent_ref, "controllerName": CONTROLLER,
                    "conditions": conditions(&p.conditions, prev, observed, &now)}),
                );
            }
            let mut status = if r["status"].is_object() {
                r["status"].clone()
            } else {
                json!({})
            };
            status["parents"] = json!(parents);
            actions.extend(put_status("httproutes", r, status));
        }
        actions
    }
}

#[cfg(test)]
mod tests;
