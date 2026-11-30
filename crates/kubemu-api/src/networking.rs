//! Ingress admission, as upstream's `DefaultIngressClass` plugin does it
//! on create: an Ingress without a class gets the default one. Plus the
//! IngressClass each cluster starts with, served by kubemu's ingress.

use serde_json::{Value, json};

use crate::object as o;

/// The IngressClass every cluster is created with.
pub const DEFAULT_CLASS: &str = "kubemu";
/// The controller of kubemu's IngressClass.
pub const CONTROLLER: &str = "kubemu.dev/ingress";
pub const DEFAULT_CLASS_ANNOTATION: &str = "ingressclass.kubernetes.io/is-default-class";
/// The deprecated class annotation, honoured in place of
/// `spec.ingressClassName`.
pub const CLASS_ANNOTATION: &str = "kubernetes.io/ingress.class";

/// The IngressClass `kubemu`, the cluster's default.
pub fn default_class() -> Value {
    json!({
        "apiVersion": "networking.k8s.io/v1", "kind": "IngressClass",
        "metadata": {"name": DEFAULT_CLASS, "annotations": {DEFAULT_CLASS_ANNOTATION: "true"}},
        "spec": {"controller": CONTROLLER},
    })
}

/// Whether `class` is marked the default (only the GA annotation, as
/// upstream's plugin reads it).
pub fn is_default(class: &Value) -> bool {
    class["metadata"]["annotations"][DEFAULT_CLASS_ANNOTATION] == "true"
}

/// `getDefaultClass`: of the default classes, the newest (then the
/// first by name).
fn default_class_name<'a>(classes: impl Iterator<Item = &'a Value>) -> Option<&'a str> {
    classes
        .filter(|c| is_default(c))
        .max_by(|a, b| {
            let t = |c: &Value| {
                c["metadata"]["creationTimestamp"]
                    .as_str()
                    .unwrap_or("")
                    .to_owned()
            };
            t(a).cmp(&t(b)).then_with(|| o::name(b).cmp(o::name(a)))
        })
        .map(o::name)
}

/// `DefaultIngressClass`: an Ingress with neither `spec.ingressClassName`
/// nor the class annotation gets the default class, if there is one.
pub fn admit_ingress<'a>(ingress: &mut Value, classes: impl Iterator<Item = &'a Value>) {
    let unset = ingress["spec"]
        .get("ingressClassName")
        .is_none_or(Value::is_null)
        && ingress["metadata"]["annotations"]
            .get(CLASS_ANNOTATION)
            .is_none();
    if unset
        && ingress["spec"].is_object()
        && let Some(n) = default_class_name(classes)
    {
        ingress["spec"]["ingressClassName"] = json!(n);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn class(name: &str, created: &str, default: bool) -> Value {
        let mut c = json!({"metadata": {"name": name, "creationTimestamp": created}});
        if default {
            c["metadata"]["annotations"] = json!({DEFAULT_CLASS_ANNOTATION: "true"});
        }
        c
    }

    #[test]
    fn newest_default_wins_then_name() {
        let classes = [
            class("a", "2026-01-01T00:00:00Z", true),
            class("c", "2026-01-02T00:00:00Z", true),
            class("b", "2026-01-02T00:00:00Z", true),
            class("z", "2026-01-03T00:00:00Z", false),
        ];
        let mut ing = json!({"metadata": {"name": "x"}, "spec": {}});
        admit_ingress(&mut ing, classes.iter());
        assert_eq!(ing["spec"]["ingressClassName"], "b");

        let mut annotated = json!({"metadata": {"name": "x", "annotations": {CLASS_ANNOTATION: "nginx"}}, "spec": {}});
        admit_ingress(&mut annotated, classes.iter());
        assert!(annotated["spec"].get("ingressClassName").is_none());
    }
}
