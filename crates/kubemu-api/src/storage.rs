//! Storage admission (ADR 0018), as upstream's plugins do it on create:
//! `DefaultStorageClass` gives a claim without a class the default one,
//! and `StorageObjectInUseProtection` adds the protection finalizers.
//! Plus the default StorageClass each cluster starts with.

use serde_json::{Value, json};

use crate::object::{self as o, meta_mut};

/// The provisioner of kubemu's dir-backed volumes.
pub const DIR_PROVISIONER: &str = "kubemu.dev/dir";
/// The annotation naming a PersistentVolume's provisioner.
pub const PROVISIONED_BY: &str = "pv.kubernetes.io/provisioned-by";
pub const DEFAULT_CLASS_ANNOTATION: &str = "storageclass.kubernetes.io/is-default-class";
const BETA_DEFAULT_CLASS_ANNOTATION: &str = "storageclass.beta.kubernetes.io/is-default-class";
const BETA_CLASS_ANNOTATION: &str = "volume.beta.kubernetes.io/storage-class";
pub const PVC_PROTECTION: &str = "kubernetes.io/pvc-protection";
pub const PV_PROTECTION: &str = "kubernetes.io/pv-protection";

/// The StorageClass `standard` every cluster is created with (kind's
/// default class is also `standard`).
pub fn default_class() -> Value {
    json!({
        "apiVersion": "storage.k8s.io/v1", "kind": "StorageClass",
        "metadata": {"name": "standard", "annotations": {DEFAULT_CLASS_ANNOTATION: "true"}},
        "provisioner": DIR_PROVISIONER,
        "reclaimPolicy": "Delete",
        "volumeBindingMode": "Immediate",
    })
}

/// `IsDefaultAnnotation`.
pub fn is_default(class: &Value) -> bool {
    let a = &class["metadata"]["annotations"];
    a[DEFAULT_CLASS_ANNOTATION] == "true" || a[BETA_DEFAULT_CLASS_ANNOTATION] == "true"
}

/// `GetDefaultClass`: of the default classes, the newest (then the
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

/// `DefaultStorageClass`: a claim with neither `spec.storageClassName`
/// nor the beta annotation gets the default class, if there is one.
pub fn admit_claim<'a>(claim: &mut Value, classes: impl Iterator<Item = &'a Value>) {
    let unset = claim["spec"]
        .get("storageClassName")
        .is_none_or(Value::is_null)
        && claim["metadata"]["annotations"]
            .get(BETA_CLASS_ANNOTATION)
            .is_none();
    if unset
        && claim["spec"].is_object()
        && let Some(n) = default_class_name(classes)
    {
        claim["spec"]["storageClassName"] = json!(n);
    }
}

/// `StorageObjectInUseProtection`: the protection finalizer of a new
/// claim or volume.
pub fn add_protection(obj: &mut Value, finalizer: &str) {
    let m = meta_mut(obj);
    let f = m.entry("finalizers").or_insert_with(|| json!([]));
    if !f.is_array() {
        *f = json!([]);
    }
    let list = f.as_array_mut().expect("set above");
    if !list.iter().any(|x| x == finalizer) {
        list.push(json!(finalizer));
    }
}
