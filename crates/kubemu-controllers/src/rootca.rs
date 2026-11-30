//! The root CA publisher (upstream `rootcacertpublisher`, v1.37.3): a
//! `kube-root-ca.crt` ConfigMap in every active namespace, recreated when
//! deleted and reset when edited. Its `ca.crt` is the placeholder CA of
//! ADR 0020 ([`kubemu_api::token::ROOT_CA_CRT`]).

use kubemu_api::object;
use kubemu_api::token::ROOT_CA_CRT;
use kubemu_env::MonoTime;
use serde_json::json;

use crate::{Action, Controller, View, active_namespaces, res};

pub const NAME: &str = "kube-root-ca.crt";
const DESCRIPTION_ANNOTATION: &str = "kubernetes.io/description";
const DESCRIPTION: &str = "Contains a CA bundle that can be used to verify the kube-apiserver when using internal endpoints such as the internal service IP or kubernetes.default.svc. No other usage is guaranteed across distributions of Kubernetes clusters.";

#[derive(Debug, Default)]
pub struct RootCaPublisher;

impl Controller for RootCaPublisher {
    fn name(&self) -> &'static str {
        "root-ca-cert-publisher"
    }

    fn reconcile(&mut self, view: View<'_>, _now: MonoTime) -> Vec<Action> {
        let cms = res("", "configmaps");
        let data = json!({"ca.crt": ROOT_CA_CRT});
        let mut out = Vec::new();
        for ns in active_namespaces(view) {
            let ns = object::name(ns);
            match view.get(cms, ns, NAME) {
                None => out.push(Action::create(
                    cms,
                    ns,
                    &json!({
                        "metadata": {"name": NAME,
                            "annotations": {DESCRIPTION_ANNOTATION: DESCRIPTION}},
                        "data": data,
                    }),
                )),
                Some(cm) => {
                    let described = cm["metadata"]["annotations"][DESCRIPTION_ANNOTATION]
                        .as_str()
                        .is_some_and(|d| !d.is_empty());
                    if cm["data"] == data && described {
                        continue;
                    }
                    let mut cm = cm.clone();
                    cm["data"] = data.clone();
                    if !cm["metadata"]["annotations"].is_object() {
                        cm["metadata"]["annotations"] = json!({});
                    }
                    cm["metadata"]["annotations"][DESCRIPTION_ANNOTATION] = json!(DESCRIPTION);
                    out.push(Action::update(cms, &cm, None));
                }
            }
        }
        out
    }
}
