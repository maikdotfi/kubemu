//! Validation of PersistentVolumeClaims, PersistentVolumes and
//! StorageClasses (ADR 0013, ADR 0018), from `pkg/apis/core/validation`
//! and `pkg/apis/storage/validation` at v1.37.3, with the registry
//! strategies' update rules. Metadata is checked by the caller.

use serde_json::{Map, Value};

use crate::field::{Cause, forbidden, invalid, invalid_json, invalid_num, not_supported, required};
use crate::meta::{NameRule, name_errors, qualified_name_errors};
use crate::quantity::Quantity;
use crate::validation::str_of;

type Obj = Map<String, Value>;

const ACCESS_MODES: [&str; 4] = [
    "ReadOnlyMany",
    "ReadWriteMany",
    "ReadWriteOnce",
    "ReadWriteOncePod",
];
const VOLUME_MODES: [&str; 2] = ["Block", "Filesystem"];
const STORAGE_CLASS_ANNOTATION: &str = "volume.beta.kubernetes.io/storage-class";
const MOUNT_OPTIONS_ANNOTATION: &str = "volume.beta.kubernetes.io/mount-options";

/// The persistent volume sources in the order upstream checks them, with
/// the path its "more than 1 volume type" error names.
const PV_SOURCES: [(&str, &str); 22] = [
    ("hostPath", "hostPath"),
    ("gcePersistentDisk", "gcePersistentDisk"),
    ("awsElasticBlockStore", "awsElasticBlockStore"),
    ("glusterfs", "glusterfs"),
    ("flocker", "flocker"),
    ("nfs", "nfs"),
    ("rbd", "rbd"),
    ("quobyte", "quobyte"),
    ("cephfs", "cephFS"),
    ("iscsi", "iscsi"),
    ("cinder", "cinder"),
    ("fc", "fc"),
    ("flexVolume", "flexVolume"),
    ("azureFile", "azureFile"),
    ("vsphereVolume", "vsphereVolume"),
    ("photonPersistentDisk", "photonPersistentDisk"),
    ("portworxVolume", "portworxVolume"),
    ("azureDisk", "azureDisk"),
    ("scaleIO", "scaleIO"),
    ("local", "local"),
    ("storageos", "storageos"),
    ("csi", "csi"),
];

const HOST_PATH_TYPES: [&str; 8] = [
    "",
    "BlockDevice",
    "CharDevice",
    "Directory",
    "DirectoryOrCreate",
    "File",
    "FileOrCreate",
    "Socket",
];

pub(crate) fn validate(kind: &str, obj: &Value, old: Option<&Value>, c: &mut Vec<Cause>) {
    match kind {
        "PersistentVolumeClaim" => {
            claim_spec(spec(obj), "spec", c);
            if let Some(old) = old {
                claim_update(obj, old, c);
            }
        }
        "PersistentVolume" => {
            volume_spec(obj, c);
            if let Some(old) = old {
                volume_update(obj, old, c);
            }
        }
        "StorageClass" => {
            storage_class(obj, c);
            if let Some(old) = old {
                storage_class_update(obj, old, c);
            }
        }
        _ => {}
    }
}

fn spec(obj: &Value) -> &Obj {
    static EMPTY: std::sync::OnceLock<Obj> = std::sync::OnceLock::new();
    obj.get("spec")
        .and_then(Value::as_object)
        .unwrap_or_else(|| EMPTY.get_or_init(Map::new))
}

fn strs<'a>(m: &'a Obj, k: &str) -> Vec<&'a str> {
    m.get(k)
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect()
}

fn quantity(v: Option<&Value>) -> Option<Quantity> {
    v.and_then(Value::as_str)
        .and_then(|s| Quantity::parse(s).ok())
}

fn zero() -> Quantity {
    Quantity::parse("0").expect("zero parses")
}

/// Access modes of a claim or volume: supported, and `ReadWriteOncePod`
/// alone.
fn access_modes(m: &Obj, path: &str, detail: &str, c: &mut Vec<Cause>) {
    let modes = strs(m, "accessModes");
    let p = format!("{path}.accessModes");
    if modes.is_empty() {
        c.push(required(&p, detail));
    }
    let (mut rwop, mut other) = (false, false);
    for mode in modes {
        if !ACCESS_MODES.contains(&mode) {
            c.push(not_supported(&p, mode, &ACCESS_MODES));
        }
        if mode == "ReadWriteOncePod" {
            rwop = true;
        } else if ACCESS_MODES.contains(&mode) {
            other = true;
        }
    }
    if rwop && other {
        c.push(forbidden(
            &p,
            "may not use ReadWriteOncePod with other access modes",
        ));
    }
}

fn class_name(value: &str, path: &str, c: &mut Vec<Cause>) {
    for e in name_errors(value, NameRule::Dns1123Subdomain) {
        c.push(invalid(path, value, &e));
    }
}

fn volume_mode(m: &Obj, path: &str, c: &mut Vec<Cause>) {
    if let Some(v) = m.get("volumeMode").and_then(Value::as_str)
        && !VOLUME_MODES.contains(&v)
    {
        c.push(not_supported(
            &format!("{path}.volumeMode"),
            v,
            &VOLUME_MODES,
        ));
    }
}

/// `ValidatePositiveQuantityValue`.
fn positive(v: &Value, path: &str, c: &mut Vec<Cause>) {
    if let Some(q) = quantity(Some(v))
        && !q.cmp_value(&zero()).is_gt()
    {
        c.push(invalid(path, &q.canonical(), "must be greater than zero"));
    }
}

/// `ValidatePersistentVolumeClaimSpec`, also run on a StatefulSet's claim
/// templates. Data sources and volume attributes classes are not ported.
pub(crate) fn claim_spec(spec: &Obj, path: &str, c: &mut Vec<Cause>) {
    access_modes(spec, path, "at least 1 access mode is required", c);
    if spec.get("selector").is_some_and(Value::is_object) {
        crate::workloads::label_selector(spec.get("selector"), &format!("{path}.selector"), c);
    }
    let storage_path = format!("{path}.resources[storage]");
    match spec
        .get("resources")
        .and_then(|r| r.get("requests"))
        .and_then(|r| r.get("storage"))
    {
        None => c.push(required(&storage_path, "")),
        Some(v) => positive(v, &storage_path, c),
    }
    let sc = str_of(spec, "storageClassName");
    if !sc.is_empty() {
        class_name(sc, &format!("{path}.storageClassName"), c);
    }
    volume_mode(spec, path, c);
}

fn annotation<'a>(obj: &'a Value, k: &str) -> Option<&'a str> {
    obj["metadata"]["annotations"]
        .get(k)
        .and_then(Value::as_str)
}

/// `ValidatePersistentVolumeClaimUpdate`: the spec is immutable but for
/// setting `volumeName` once, setting a storage class that was unset, and
/// growing a bound claim's request.
fn claim_update(obj: &Value, old: &Value, c: &mut Vec<Cause>) {
    let mut new_spec = spec(obj).clone();
    let mut old_spec = spec(old).clone();
    if str_of(&old_spec, "volumeName").is_empty() {
        match new_spec.get("volumeName") {
            Some(v) => old_spec.insert("volumeName".into(), v.clone()),
            None => old_spec.remove("volumeName"),
        };
    }
    let new_sc = new_spec.get("storageClassName").and_then(Value::as_str);
    let old_sc = old_spec.get("storageClassName").and_then(Value::as_str);
    let old_ann = annotation(old, STORAGE_CLASS_ANNOTATION);
    let new_ann = annotation(obj, STORAGE_CLASS_ANNOTATION);
    let from_annotation = old_ann.is_some()
        && old_sc.is_none()
        && new_sc.is_some()
        && new_sc == old_ann
        && (new_ann.is_none() || new_ann == old_ann);
    if from_annotation {
        new_spec.remove("storageClassName");
    } else {
        if new_ann.unwrap_or("") != old_ann.unwrap_or("") {
            c.push(invalid(
                &format!("metadata.annotations.{STORAGE_CLASS_ANNOTATION}"),
                new_ann.unwrap_or(""),
                "field is immutable",
            ));
        }
        let from_nil =
            new_sc.is_some() && old_sc.is_none() && (old_ann.is_none() || new_sc == old_ann);
        if from_nil {
            new_spec.remove("storageClassName");
        }
    }
    let bound = obj["status"]["phase"] == "Bound";
    let requests = |s: &Obj| s.get("resources").and_then(|r| r.get("requests")).cloned();
    if bound && requests(&new_spec).is_some_and(|r| !r.is_null()) {
        let old_storage = spec(old)
            .get("resources")
            .and_then(|r| r.get("requests"))
            .and_then(|r| r.get("storage"))
            .cloned();
        let r = new_spec
            .get_mut("resources")
            .and_then(|r| r.get_mut("requests"))
            .and_then(Value::as_object_mut)
            .expect("checked above");
        match old_storage {
            Some(s) => r.insert("storage".into(), s),
            // Go writes the zero Quantity, which marshals as "0".
            None => r.insert("storage".into(), Value::String("0".into())),
        };
    }
    if bound {
        match old_spec.get("volumeAttributesClassName") {
            Some(v) => new_spec.insert("volumeAttributesClassName".into(), v.clone()),
            None => new_spec.remove("volumeAttributesClassName"),
        };
    }
    if new_spec != old_spec {
        c.push(forbidden(
            "spec",
            "spec is immutable after creation except resources.requests and volumeAttributesClassName for bound claims",
        ));
    }
    let storage = |o: &Value| {
        quantity(
            o["spec"]
                .get("resources")
                .and_then(|r| r.get("requests"))
                .and_then(|r| r.get("storage")),
        )
        .unwrap_or_else(zero)
    };
    let (new_size, old_size) = (storage(obj), storage(old));
    let status_size = quantity(old["status"]["capacity"].get("storage")).unwrap_or_else(zero);
    // RecoverVolumeExpansionFailure (GA): shrinking is allowed down to
    // just above the recorded capacity.
    if new_size.cmp_value(&old_size).is_lt() && !new_size.cmp_value(&status_size).is_gt() {
        c.push(forbidden(
            "spec.resources.requests.storage",
            "field can not be less than status.capacity",
        ));
    }
    immutable_mode(obj, old, c);
}

/// `ValidateImmutableField(spec.volumeMode)`, reported at `volumeMode`.
fn immutable_mode(obj: &Value, old: &Value, c: &mut Vec<Cause>) {
    let mode = |o: &Value| {
        o["spec"]
            .get("volumeMode")
            .filter(|v| !v.is_null())
            .cloned()
    };
    if mode(obj) != mode(old) {
        c.push(invalid_json(
            "volumeMode",
            &mode(obj).unwrap_or(Value::Null),
            "field is immutable",
        ));
    }
}

/// `validatePathNoBacksteps`.
fn no_backsteps(p: &str, path: &str, c: &mut Vec<Cause>) {
    if p.split('/').any(|s| s == "..") {
        c.push(invalid(path, p, "must not contain '..'"));
    }
}

/// `ValidatePersistentVolume` (core validation and the volume plugin's
/// mount option check). Of the sources' own fields, only `hostPath`,
/// `local` and `nfs` are checked.
fn volume_spec(obj: &Value, c: &mut Vec<Cause>) {
    let spec = spec(obj);
    access_modes(spec, "spec", "", c);
    let capacity = spec.get("capacity").and_then(Value::as_object);
    if capacity.is_none_or(Map::is_empty) {
        c.push(required("spec.capacity", ""));
    }
    if capacity.is_none_or(|m| !m.contains_key("storage") || m.len() > 1) {
        let v = capacity.map_or(Value::Null, |m| Value::Object(m.clone()));
        c.push(crate::field::not_supported_json(
            "spec.capacity",
            &v,
            &["storage"],
        ));
    }
    for (k, v) in capacity.into_iter().flatten() {
        let p = format!("spec.capacity[{k}]");
        if let Some(q) = quantity(Some(v))
            && q.is_negative()
        {
            c.push(invalid_num(
                &p,
                q.int_value(),
                "must be a valid resource quantity",
            ));
        }
        positive(v, &p, c);
    }
    let reclaim = str_of(spec, "persistentVolumeReclaimPolicy");
    if !reclaim.is_empty() && !["Delete", "Recycle", "Retain"].contains(&reclaim) {
        c.push(not_supported(
            "spec.persistentVolumeReclaimPolicy",
            reclaim,
            &["Delete", "Recycle", "Retain"],
        ));
    }
    let affinity = spec
        .get("nodeAffinity")
        .is_some_and(|a| a.get("required").is_some_and(|r| !r.is_null()));
    let mut n = 0;
    for (key, name) in PV_SOURCES {
        let Some(src) = spec.get(key).filter(|v| !v.is_null()) else {
            continue;
        };
        // Upstream never counts flexVolume as a second type.
        if n > 0 && key != "flexVolume" {
            c.push(forbidden(
                &format!("spec.{name}"),
                "may not specify more than 1 volume type",
            ));
            continue;
        }
        n += 1;
        let empty = Map::new();
        let s = src.as_object().unwrap_or(&empty);
        match key {
            "hostPath" | "local" => {
                let p = str_of(s, "path");
                if p.is_empty() {
                    c.push(required(&format!("spec.{key}.path"), ""));
                } else {
                    no_backsteps(p, &format!("spec.{key}.path"), c);
                    if key == "hostPath"
                        && let Some(t) = s.get("type").and_then(Value::as_str)
                        && !HOST_PATH_TYPES.contains(&t)
                    {
                        c.push(not_supported("spec.hostPath.type", t, &HOST_PATH_TYPES));
                    }
                }
                if key == "local" && !affinity {
                    c.push(required(
                        "spec.nodeAffinity",
                        "Local volume requires node affinity",
                    ));
                }
            }
            "nfs" => {
                let p = str_of(s, "path");
                if str_of(s, "server").is_empty() {
                    c.push(required("spec.nfs.server", ""));
                }
                if p.is_empty() {
                    c.push(required("spec.nfs.path", ""));
                }
                if !p.starts_with('/') {
                    c.push(invalid("spec.nfs.path", p, "must be an absolute path"));
                }
            }
            _ => {}
        }
    }
    if n == 0 {
        c.push(required("spec", "must specify a volume type"));
    }
    if let Some(h) = spec.get("hostPath").and_then(Value::as_object)
        && clean(str_of(h, "path")) == "/"
        && reclaim == "Recycle"
    {
        c.push(forbidden(
            "spec.persistentVolumeReclaimPolicy",
            "may not be 'recycle' for a hostPath mount of '/'",
        ));
    }
    let sc = str_of(spec, "storageClassName");
    if !sc.is_empty() {
        class_name(sc, "spec.storageClassName", c);
    }
    volume_mode(spec, "spec", c);
    if let Some(vac) = spec
        .get("volumeAttributesClassName")
        .and_then(Value::as_str)
    {
        if vac.is_empty() {
            c.push(required(
                "spec.volumeAttributesClassName",
                "an empty string is disallowed",
            ));
        } else {
            class_name(vac, "spec.volumeAttributesClassName", c);
        }
        if spec.get("csi").is_none_or(Value::is_null) {
            c.push(required(
                "spec.csi",
                "has to be specified when using volumeAttributesClassName",
            ));
        }
    }
    let mount_options_ok = [
        "gcePersistentDisk",
        "awsElasticBlockStore",
        "glusterfs",
        "nfs",
        "rbd",
        "quobyte",
        "iscsi",
        "cinder",
        "cephfs",
        "azureFile",
        "vsphereVolume",
        "azureDisk",
        "photonPersistentDisk",
    ]
    .iter()
    .any(|k| spec.get(*k).is_some_and(|v| !v.is_null()));
    if !mount_options_ok && annotation(obj, MOUNT_OPTIONS_ANNOTATION).is_some() {
        c.push(forbidden(
            &format!("metadata.annotations.{MOUNT_OPTIONS_ANNOTATION}"),
            "may not specify mount options for this volume type",
        ));
    }
}

/// Go's `path.Clean`, enough to tell whether a path is the root.
fn clean(p: &str) -> &str {
    if p.starts_with('/') && p.split('/').all(|s| s.is_empty() || s == "." || s == "..") {
        "/"
    } else {
        p
    }
}

/// `ValidatePersistentVolumeUpdate`: the source and volume mode are
/// immutable (node affinity changes are not ported).
fn volume_update(obj: &Value, old: &Value, c: &mut Vec<Cause>) {
    let source = |o: &Value| -> Obj {
        spec(o)
            .iter()
            .filter(|(k, v)| PV_SOURCES.iter().any(|(s, _)| s == k) && !v.is_null())
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect()
    };
    let (mut new_src, old_src) = (source(obj), source(old));
    // A CSI source may gain a controllerExpandSecretRef.
    if let (Some(Value::Object(n)), Some(Value::Object(o))) =
        (new_src.get_mut("csi"), old_src.get("csi"))
        && o.get("controllerExpandSecretRef")
            .is_none_or(Value::is_null)
    {
        n.remove("controllerExpandSecretRef");
    }
    if new_src != old_src {
        c.push(forbidden(
            "spec.persistentvolumesource",
            "spec.persistentvolumesource is immutable after creation",
        ));
    }
    immutable_mode(obj, old, c);
}

const RECLAIM_POLICIES: [&str; 2] = ["Delete", "Retain"];
const BINDING_MODES: [&str; 2] = ["Immediate", "WaitForFirstConsumer"];

/// `ValidateStorageClass`; allowed topologies and parameter size limits
/// are not ported.
fn storage_class(obj: &Value, c: &mut Vec<Cause>) {
    let empty = Map::new();
    let m = obj.as_object().unwrap_or(&empty);
    let prov = str_of(m, "provisioner");
    if prov.is_empty() {
        c.push(required("provisioner", ""));
    } else {
        let lower = prov.to_lowercase();
        for e in qualified_name_errors(&lower) {
            // Declarative validation (format=k8s-label-key) words the
            // too-many-slashes error as a label key.
            let e = e.replacen("a qualified name must", "a valid label key must", 1);
            c.push(invalid("provisioner", &lower, &e));
        }
    }
    for k in m
        .get("parameters")
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
        .map(|(k, _)| k)
    {
        if k.is_empty() {
            c.push(invalid("parameters", k, "field can not be empty."));
        }
    }
    if let Some(p) = m.get("reclaimPolicy").and_then(Value::as_str)
        && !p.is_empty()
        && !RECLAIM_POLICIES.contains(&p)
    {
        c.push(not_supported("reclaimPolicy", p, &RECLAIM_POLICIES));
    }
    match m.get("volumeBindingMode").and_then(Value::as_str) {
        None => c.push(required("volumeBindingMode", "")),
        Some(b) if !BINDING_MODES.contains(&b) => {
            c.push(not_supported("volumeBindingMode", b, &BINDING_MODES))
        }
        Some(_) => {}
    }
}

/// `ValidateStorageClassUpdate`: parameters, provisioner, reclaim policy
/// and binding mode are immutable. Declarative validation reports these,
/// without the value (`null`).
fn storage_class_update(obj: &Value, old: &Value, c: &mut Vec<Cause>) {
    let get = |o: &Value, k: &str| -> Value {
        match o.get(k) {
            // An empty map is nil to Go.
            Some(Value::Object(m)) if m.is_empty() => Value::Null,
            Some(v) => v.clone(),
            None => Value::Null,
        }
    };
    for k in [
        "parameters",
        "provisioner",
        "reclaimPolicy",
        "volumeBindingMode",
    ] {
        let (n, o) = (get(obj, k), get(old, k));
        let same = match k {
            "provisioner" => n.as_str().unwrap_or("") == o.as_str().unwrap_or(""),
            _ => n == o,
        };
        if same {
            continue;
        }
        c.push(invalid_json(k, &Value::Null, "field is immutable"));
    }
}
