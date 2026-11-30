//! `ValidatePodUpdate` (`pkg/apis/core/validation`, v1.37.3): what may
//! change in a pod's spec after creation. The comparisons are Go's
//! `apiequality.Semantic.DeepEqual` over the decoded structs, done on JSON
//! with the wire table's facts about each Go field (pointer or value), so
//! an absent field equals its zero value only where Go cannot tell them
//! apart.
//!
//! Not ported: the checks on node affinity changes of gated pods (any
//! change is allowed), `ValidateTolerations` on the new tolerations, and
//! the exact diff upstream appends to the "may not change fields" message
//! (go-cmp's, deliberately unstable); kubemu appends its own, one line per
//! changed path.

use serde_json::{Map, Value, json};

use crate::field::{Cause, forbidden, invalid_json, invalid_num, required};

const UPDATABLE: &str = "`spec.containers[*].image`,`spec.initContainers[*].image`,`spec.activeDeadlineSeconds`,`spec.tolerations` (only additions to existing tolerations),`spec.terminationGracePeriodSeconds` (allow it to be set to 1 if it was previously negative)";

const APPARMOR_PREFIX: &str = "container.apparmor.security.beta.kubernetes.io/";
const MIRROR: &str = "kubernetes.io/config.mirror";

/// `validateContainersOnlyForPod`: rules for pods, not pod templates.
pub(crate) fn pod_only(spec: &Map<String, Value>, c: &mut Vec<Cause>) {
    for k in ["containers", "initContainers"] {
        for (i, ctr) in list_of(spec, k).iter().enumerate() {
            let image = ctr.get("image").and_then(Value::as_str).unwrap_or("");
            if image.trim() != image {
                c.push(crate::field::invalid(
                    &format!("spec.{k}[{i}].image"),
                    image,
                    "must not have leading or trailing whitespace",
                ));
            }
        }
    }
}

pub(crate) fn validate(obj: &Value, old: &Value, c: &mut Vec<Cause>) {
    annotations(obj, old, c);
    let empty = Map::new();
    let spec = obj.get("spec").and_then(Value::as_object).unwrap_or(&empty);
    let old_spec = old.get("spec").and_then(Value::as_object).unwrap_or(&empty);
    for k in ["containers", "initContainers"] {
        let (new, old) = (list_of(spec, k), list_of(old_spec, k));
        if new.len() != old.len() {
            c.push(forbidden(
                &format!("spec.{k}"),
                "pod updates may not add or remove containers",
            ));
            return;
        }
        for (i, ctr) in new.iter().enumerate() {
            let image = ctr.get("image").and_then(Value::as_str).unwrap_or("");
            let f = format!("spec.{k}[{i}].image");
            if image.is_empty() {
                c.push(required(&f, ""));
            }
            if image.trim() != image {
                c.push(crate::field::invalid(
                    &f,
                    image,
                    "must not have leading or trailing whitespace",
                ));
            }
        }
    }

    let deadline = |s: &Map<String, Value>| s.get("activeDeadlineSeconds").and_then(Value::as_i64);
    match (deadline(spec), deadline(old_spec)) {
        (Some(n), _) if !(0..=i64::from(i32::MAX)).contains(&n) => {
            c.push(invalid_num(
                "spec.activeDeadlineSeconds",
                n,
                "must be between 0 and 2147483647, inclusive",
            ));
            return;
        }
        (Some(n), Some(o)) if o < n => {
            c.push(invalid_num(
                "spec.activeDeadlineSeconds",
                n,
                "must be less than or equal to previous value",
            ));
            return;
        }
        (None, Some(_)) => c.push(invalid_json(
            "spec.activeDeadlineSeconds",
            &Value::Null,
            "must not update from a positive integer to nil value",
        )),
        _ => {}
    }

    // Only additions to tolerations; tolerationSeconds may change.
    let toleration =
        kubemu_proto::message("core/v1.Toleration").expect("wire table has Toleration");
    let new_tol = list_of(spec, "tolerations");
    for o in list_of(old_spec, "tolerations") {
        let found = new_tol.iter().any(|n| {
            let mut o = o.clone();
            match n.get("tolerationSeconds") {
                Some(s) => o["tolerationSeconds"] = s.clone(),
                None => {
                    o.as_object_mut().map(|m| m.remove("tolerationSeconds"));
                }
            }
            msg_eq(toleration, o.as_object(), n.as_object())
        });
        if !found {
            c.push(forbidden(
                "spec.tolerations",
                "existing toleration can not be modified except its tolerationSeconds",
            ));
            break;
        }
    }

    // Only deletions of scheduling gates.
    let gate_names = |s: &Map<String, Value>| -> Vec<String> {
        list_of(s, "schedulingGates")
            .iter()
            .map(|g| {
                g.get("name")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_owned()
            })
            .collect()
    };
    let old_gates = gate_names(old_spec);
    let new_gates = gate_names(spec);
    // The last index of each new name, as upstream's map keeps it.
    for (i, g) in new_gates.iter().enumerate() {
        if !old_gates.contains(g) && !new_gates[i + 1..].contains(g) {
            c.push(forbidden(
                &format!("spec.schedulingGates[{i}].name"),
                &format!("only deletion is allowed, but found new scheduling gate '{g}'"),
            ));
        }
    }

    let pod_spec = kubemu_proto::message("core/v1.PodSpec").expect("wire table has PodSpec");
    if msg_eq(pod_spec, Some(spec), Some(old_spec)) {
        return;
    }
    // Munge the updatable fields to their old values, then compare.
    let mut munged = spec.clone();
    for k in ["containers", "initContainers"] {
        if let Some(Value::Array(cs)) = munged.get_mut(k) {
            for (ctr, o) in cs.iter_mut().zip(list_of(old_spec, k)) {
                match o.get("image") {
                    Some(img) => ctr["image"] = img.clone(),
                    None => {
                        ctr.as_object_mut().map(|m| m.remove("image"));
                    }
                }
            }
        }
    }
    for k in ["activeDeadlineSeconds", "schedulingGates", "tolerations"] {
        copy_field(&mut munged, old_spec, k);
    }
    let grace = |s: &Map<String, Value>| {
        s.get("terminationGracePeriodSeconds")
            .and_then(Value::as_i64)
    };
    if grace(old_spec).is_some_and(|g| g < 0) && grace(&munged) == Some(1) {
        copy_field(&mut munged, old_spec, "terminationGracePeriodSeconds");
    }
    if !old_gates.is_empty() {
        let ns = |s: &Map<String, Value>| {
            s.get("nodeSelector")
                .and_then(Value::as_object)
                .cloned()
                .unwrap_or_default()
        };
        let (new_sel, old_sel) = (ns(&munged), ns(old_spec));
        if new_sel != old_sel {
            if old_sel.iter().any(|(k, v)| new_sel.get(k) != Some(v)) {
                c.push(invalid_json(
                    "spec.nodeSelector",
                    &munged.get("nodeSelector").cloned().unwrap_or(Value::Null),
                    "only additions to spec.nodeSelector are allowed (no mutations or deletions)",
                ));
            }
            copy_field(&mut munged, old_spec, "nodeSelector");
        }
        // Node affinity changes of gated pods: allowed, unchecked.
        let node_affinity = |s: &Map<String, Value>| {
            s.get("affinity")
                .and_then(|a| a.get("nodeAffinity"))
                .cloned()
        };
        let old_na = node_affinity(old_spec);
        let has_other = |s: &Map<String, Value>| {
            s.get("affinity").is_some_and(|a| {
                a.get("podAffinity").is_some_and(|v| !v.is_null())
                    || a.get("podAntiAffinity").is_some_and(|v| !v.is_null())
            })
        };
        if node_affinity(&munged) != old_na {
            match (munged.get("affinity").filter(|a| !a.is_null()), &old_na) {
                (None, None) => {}
                (None, Some(na)) => {
                    munged.insert("affinity".into(), json!({"nodeAffinity": na}));
                }
                (Some(_), _)
                    if old_spec.get("affinity").is_none_or(Value::is_null)
                        && !has_other(&munged) =>
                {
                    munged.remove("affinity");
                }
                (Some(_), _) => {
                    if let Some(a) = munged.get_mut("affinity").and_then(Value::as_object_mut) {
                        match &old_na {
                            Some(na) => a.insert("nodeAffinity".into(), na.clone()),
                            None => a.remove("nodeAffinity"),
                        };
                    }
                }
            }
        }
    }
    if !msg_eq(pod_spec, Some(&munged), Some(old_spec)) {
        let mut diff = String::new();
        json_diff(
            "spec",
            &Value::Object(old_spec.clone()),
            &Value::Object(munged),
            &mut diff,
        );
        c.push(forbidden(
            "spec",
            &format!("pod updates may not change fields other than {UPDATABLE}\n{diff}"),
        ));
    }
}

/// `ValidatePodSpecificAnnotationUpdates`: the mirror pod and AppArmor
/// annotations cannot change.
fn annotations(obj: &Value, old: &Value, c: &mut Vec<Cause>) {
    let ann = |v: &Value| {
        v.pointer("/metadata/annotations")
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default()
    };
    let (new, old) = (ann(obj), ann(old));
    let protected = |k: &str| k.starts_with(APPARMOR_PREFIX) || k == MIRROR;
    for (k, v) in &old {
        if new.get(k) == Some(v) || !protected(k) {
            continue;
        }
        let what = if k == MIRROR {
            "mirror pod annotation"
        } else {
            "AppArmor annotations"
        };
        c.push(forbidden(
            &format!("metadata.annotations[{k}]"),
            &format!("may not remove or update {what}"),
        ));
    }
    for k in new.keys() {
        if old.contains_key(k) || !protected(k) {
            continue;
        }
        let what = if k == MIRROR {
            "mirror pod annotation"
        } else {
            "AppArmor annotations"
        };
        c.push(forbidden(
            &format!("metadata.annotations[{k}]"),
            &format!("may not add {what}"),
        ));
    }
}

fn list_of<'a>(s: &'a Map<String, Value>, k: &str) -> &'a [Value] {
    s.get(k)
        .and_then(Value::as_array)
        .map_or(&[], Vec::as_slice)
}

fn copy_field(to: &mut Map<String, Value>, from: &Map<String, Value>, k: &str) {
    match from.get(k) {
        Some(v) => {
            to.insert(k.into(), v.clone());
        }
        None => {
            to.remove(k);
        }
    }
}

/// `Semantic.DeepEqual` of two decoded structs of message `m` (`None` and
/// JSON `null` are the zero struct).
fn msg_eq<'a>(
    m: &kubemu_proto::Message,
    a: Option<&'a Map<String, Value>>,
    b: Option<&'a Map<String, Value>>,
) -> bool {
    m.fields.iter().all(|f| {
        if f.json.is_empty() {
            // An embedded struct: its fields sit in the parent object.
            return match &f.ty {
                kubemu_proto::FieldType::Msg(i) => msg_eq(kubemu_proto::message_at(*i), a, b),
                _ => true,
            };
        }
        let get = |o: Option<&'a Map<String, Value>>| -> Option<&'a Value> {
            o.and_then(|o| o.get(&f.json)).filter(|v| !v.is_null())
        };
        let (x, y) = (get(a), get(b));
        if f.pointer {
            match (x, y) {
                (None, None) => true,
                (Some(x), Some(y)) => value_eq(&f.ty, Some(x), Some(y)),
                _ => false,
            }
        } else {
            value_eq(&f.ty, x, y)
        }
    })
}

/// Go equality of two values of type `ty`; `None` is the zero value, and
/// empty and nil slices and maps are equal (as `Semantic.DeepEqual`).
fn value_eq(ty: &kubemu_proto::FieldType, x: Option<&Value>, y: Option<&Value>) -> bool {
    use kubemu_proto::FieldType as T;
    match ty {
        T::Msg(i) => msg_eq(
            kubemu_proto::message_at(*i),
            x.and_then(Value::as_object),
            y.and_then(Value::as_object),
        ),
        T::List(t) | T::Wrap(t) => {
            fn items(v: Option<&Value>) -> &[Value] {
                v.and_then(Value::as_array).map_or(&[][..], Vec::as_slice)
            }
            let (a, b) = (items(x), items(y));
            a.len() == b.len()
                && a.iter().zip(b).all(|(p, q)| {
                    value_eq(
                        t,
                        Some(p).filter(|v| !v.is_null()),
                        Some(q).filter(|v| !v.is_null()),
                    )
                })
        }
        T::Map(t) => {
            let entries =
                |v: Option<&Value>| v.and_then(Value::as_object).cloned().unwrap_or_default();
            let (a, b) = (entries(x), entries(y));
            a.len() == b.len()
                && a.iter().all(|(k, v)| {
                    b.get(k).is_some_and(|w| {
                        value_eq(
                            t,
                            Some(v).filter(|v| !v.is_null()),
                            Some(w).filter(|v| !v.is_null()),
                        )
                    })
                })
        }
        T::Quantity => {
            let q = |v: Option<&Value>| {
                v.and_then(Value::as_str).map_or_else(
                    || crate::quantity::Quantity::parse("0"),
                    crate::quantity::Quantity::from_json_str,
                )
            };
            match (q(x), q(y)) {
                (Ok(a), Ok(b)) => a.cmp_value(&b).is_eq(),
                _ => x == y,
            }
        }
        T::String | T::Bytes | T::Time | T::MicroTime => {
            x.and_then(Value::as_str).unwrap_or("") == y.and_then(Value::as_str).unwrap_or("")
        }
        T::Bool => {
            x.and_then(Value::as_bool).unwrap_or(false)
                == y.and_then(Value::as_bool).unwrap_or(false)
        }
        T::Int32 | T::Int64 | T::Uint32 | T::Uint64 | T::Double => {
            x.and_then(Value::as_f64).unwrap_or(0.0) == y.and_then(Value::as_f64).unwrap_or(0.0)
        }
        T::IntOrString => x.unwrap_or(&json!(0)) == y.unwrap_or(&json!(0)),
        T::RawExtension | T::FieldsV1 => x == y,
    }
}

/// The paths where `old` and `new` differ, one `-`/`+` line pair each.
fn json_diff(path: &str, old: &Value, new: &Value, out: &mut String) {
    match (old, new) {
        (Value::Object(a), Value::Object(b)) => {
            let mut keys: Vec<&String> = a.keys().chain(b.keys()).collect();
            keys.sort();
            keys.dedup();
            for k in keys {
                let (x, y) = (
                    a.get(k).unwrap_or(&Value::Null),
                    b.get(k).unwrap_or(&Value::Null),
                );
                json_diff(&format!("{path}.{k}"), x, y, out);
            }
        }
        (Value::Array(a), Value::Array(b)) if a.len() == b.len() => {
            for (i, (x, y)) in a.iter().zip(b).enumerate() {
                json_diff(&format!("{path}[{i}]"), x, y, out);
            }
        }
        (a, b) if a != b => {
            out.push_str(&format!("- {path}: {a}\n+ {path}: {b}\n"));
        }
        _ => {}
    }
}
