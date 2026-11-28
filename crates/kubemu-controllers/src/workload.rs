//! What the workload controllers share (upstream `pkg/controller`
//! `controller_utils.go`, `ref_manager.go`, `pkg/api/v1/pod`): controller
//! references and claiming, label selectors, pod readiness and
//! availability, pods from templates, template hashes.

use std::cmp::Ordering;

use kubemu_api::object::{self, owner_refs};
use kubemu_api_types::ResourceInfo;
use kubemu_env::{Env, MonoTime};
use serde_json::{Map, Value, json};

use crate::Action;

/// The owner reference with `controller: true`, if any.
pub fn controller_of(obj: &Value) -> Option<&Value> {
    owner_refs(obj).iter().find(|r| r["controller"] == true)
}

/// Whether `obj`'s controller is the object with UID `uid`.
pub fn controlled_by(obj: &Value, uid: &str) -> bool {
    controller_of(obj).is_some_and(|r| r["uid"] == uid)
}

/// `metav1.NewControllerRef`.
pub fn controller_ref(owner: &Value, r: &ResourceInfo) -> Value {
    json!({
        "apiVersion": r.api_version(),
        "kind": r.kind,
        "name": object::name(owner),
        "uid": object::uid(owner).unwrap_or(""),
        "controller": true,
        "blockOwnerDeletion": true,
    })
}

/// A `metav1.LabelSelector` against labels: none matches nothing, `{}`
/// matches everything.
pub fn selector_matches(sel: &Value, labels: Option<&Map<String, Value>>) -> bool {
    if !sel.is_object() {
        return false;
    }
    let empty = Map::new();
    let l = labels.unwrap_or(&empty);
    let by_labels = sel["matchLabels"]
        .as_object()
        .into_iter()
        .flatten()
        .all(|(k, v)| l.get(k) == Some(v));
    let by_exprs = sel["matchExpressions"]
        .as_array()
        .into_iter()
        .flatten()
        .all(|e| {
            let k = e["key"].as_str().unwrap_or("");
            let has = |v: &Value| {
                e["values"]
                    .as_array()
                    .is_some_and(|vs| vs.iter().any(|x| x == v))
            };
            match e["operator"].as_str().unwrap_or("") {
                "In" => l.get(k).is_some_and(has),
                "NotIn" => !l.get(k).is_some_and(has),
                "Exists" => l.contains_key(k),
                "DoesNotExist" => !l.contains_key(k),
                _ => false,
            }
        });
    by_labels && by_exprs
}

pub fn labels_of(obj: &Value) -> Option<&Map<String, Value>> {
    object::labels(obj).and_then(Value::as_object)
}

/// Succeeded or Failed: its containers will not run again.
pub fn is_terminal(pod: &Value) -> bool {
    matches!(
        pod["status"]["phase"].as_str(),
        Some("Succeeded" | "Failed")
    )
}

/// `controller.IsPodActive`: not terminal and not being deleted.
pub fn is_active(pod: &Value) -> bool {
    !is_terminal(pod) && !object::is_deleting(pod)
}

fn ready_condition(pod: &Value) -> Option<&Value> {
    pod["status"]["conditions"]
        .as_array()?
        .iter()
        .find(|c| c["type"] == "Ready")
}

pub fn is_ready(pod: &Value) -> bool {
    ready_condition(pod).is_some_and(|c| c["status"] == "True")
}

/// Unix seconds since which the pod has been Ready.
fn ready_since(pod: &Value) -> Option<u64> {
    ready_condition(pod)
        .filter(|c| c["status"] == "True")
        .and_then(|c| c["lastTransitionTime"].as_str())
        .and_then(object::parse_rfc3339)
}

/// The Env's wall clock in Unix seconds.
pub fn wall_secs(env: &Env) -> u64 {
    env.clock.wall().0 / 1_000_000_000
}

/// `podutil.IsPodAvailable`: Ready for at least `min_ready` seconds.
pub fn is_available(pod: &Value, min_ready: i64, now: u64) -> bool {
    is_ready(pod)
        && (min_ready <= 0 || ready_since(pod).is_some_and(|t| t + min_ready.unsigned_abs() <= now))
}

/// When a Ready pod that is not yet available becomes so, as a monotonic
/// time to requeue at.
pub fn available_at(pod: &Value, min_ready: i64, env: &Env, now: MonoTime) -> Option<MonoTime> {
    if min_ready <= 0 || !is_ready(pod) {
        return None;
    }
    let at = ready_since(pod)? + min_ready.unsigned_abs();
    let wall = wall_secs(env);
    (at > wall).then(|| MonoTime(now.0 + (at - wall) * 1_000_000_000))
}

/// The earlier of two optional wake-ups.
pub fn earliest(a: Option<MonoTime>, b: Option<MonoTime>) -> Option<MonoTime> {
    match (a, b) {
        (Some(a), Some(b)) => Some(a.min(b)),
        (a, b) => a.or(b),
    }
}

/// `controller.GetPodFromTemplate`: a pod (body for a create) from
/// `template`, named `name` or generated from `<owner>-`.
pub fn pod_from_template(
    template: &Value,
    name: Option<&str>,
    prefix: &str,
    owner_ref: Value,
) -> Value {
    let md = &template["metadata"];
    let mut meta = json!({"ownerReferences": [owner_ref]});
    match name {
        Some(n) => meta["name"] = json!(n),
        None => meta["generateName"] = json!(prefix),
    }
    for k in ["labels", "annotations", "finalizers"] {
        if let Some(v) = md.get(k).filter(|v| !v.is_null()) {
            meta[k] = v.clone();
        }
    }
    json!({
        "apiVersion": "v1",
        "kind": "Pod",
        "metadata": meta,
        "spec": template["spec"].clone(),
    })
}

/// `getPodsPrefix`: `<name>-`.
pub fn pods_prefix(owner: &Value) -> String {
    format!("{}-", object::name(owner))
}

/// `rand.SafeEncodeString` of a 32-bit FNV-1a over the template's
/// canonical JSON (and the collision count). Upstream hashes Go's
/// in-memory struct; the value differs, its use (a stable name suffix
/// and label per template) does not.
pub fn template_hash(template: &Value, collision_count: Option<i64>) -> String {
    let mut h: u32 = 0x811c_9dc5;
    let mut feed = |bytes: &[u8]| {
        for b in bytes {
            h ^= u32::from(*b);
            h = h.wrapping_mul(0x0100_0193);
        }
    };
    feed(template.to_string().as_bytes());
    if let Some(c) = collision_count {
        let mut b = [0u8; 8];
        b[..4].copy_from_slice(&(c as u32).to_le_bytes());
        feed(&b);
    }
    const ALPHANUMS: &[u8] = b"bcdfghjklmnpqrstvwxz2456789";
    h.to_string()
        .bytes()
        .map(|c| char::from(ALPHANUMS[usize::from(c) % ALPHANUMS.len()]))
        .collect()
}

/// What claiming found: the objects the owner controls (after adoption
/// and release), and the writes that adopt or release.
#[derive(Debug)]
pub struct Claimed<'a> {
    pub owned: Vec<&'a Value>,
    pub actions: Vec<Action>,
}

/// `ClaimObjects` of `ref_manager.go`: of `candidates`, those `owner`
/// controls and still selects; orphans it selects are adopted (unless it
/// is being deleted); those it controls but no longer selects are
/// released. An adopted object counts as owned at once, as upstream's
/// claim returns it.
pub fn claim<'a>(
    owner: &Value,
    owner_r: &ResourceInfo,
    selector: &Value,
    candidates: impl Iterator<Item = &'a Value>,
    candidate_r: &ResourceInfo,
) -> Claimed<'a> {
    let uid = object::uid(owner).unwrap_or("");
    let deleting = object::is_deleting(owner);
    let mut owned = Vec::new();
    let mut actions = Vec::new();
    for c in candidates {
        let matches = selector_matches(selector, labels_of(c));
        match controller_of(c) {
            Some(r) if r["uid"] == uid => {
                if matches {
                    owned.push(c);
                } else if !deleting && !object::is_deleting(c) {
                    let refs: Vec<Value> = owner_refs(c)
                        .iter()
                        .filter(|r| r["uid"] != uid)
                        .cloned()
                        .collect();
                    actions.push(Action::update(candidate_r, &with_owner_refs(c, refs), None));
                }
            }
            Some(_) => {}
            None => {
                if matches && !deleting && !object::is_deleting(c) {
                    let mut refs = owner_refs(c).to_vec();
                    refs.push(controller_ref(owner, owner_r));
                    actions.push(Action::update(candidate_r, &with_owner_refs(c, refs), None));
                    owned.push(c);
                }
            }
        }
    }
    Claimed { owned, actions }
}

fn with_owner_refs(obj: &Value, refs: Vec<Value>) -> Value {
    let mut o = obj.clone();
    let m = object::meta_mut(&mut o);
    if refs.is_empty() {
        m.remove("ownerReferences");
    } else {
        m.insert("ownerReferences".into(), Value::Array(refs));
    }
    o
}

fn creation(obj: &Value) -> &str {
    obj["metadata"]["creationTimestamp"].as_str().unwrap_or("")
}

/// `controller.ActivePods` order: the pods to delete first come first.
/// Unassigned before assigned; Pending, Unknown, Running; not ready
/// before ready; ready for less time first; more restarts first; newer
/// first. Names break ties, for determinism.
pub fn deletion_order(a: &Value, b: &Value) -> Ordering {
    let assigned = |p: &Value| {
        p["spec"]["nodeName"]
            .as_str()
            .is_some_and(|n| !n.is_empty())
    };
    let phase = |p: &Value| match p["status"]["phase"].as_str() {
        Some("Pending") => 0,
        Some("Unknown") => 1,
        Some("Running") => 2,
        _ => 3,
    };
    let restarts = |p: &Value| -> i64 {
        p["status"]["containerStatuses"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|c| c["restartCount"].as_i64().unwrap_or(0))
            .max()
            .unwrap_or(0)
    };
    assigned(a)
        .cmp(&assigned(b))
        .then(phase(a).cmp(&phase(b)))
        .then(is_ready(a).cmp(&is_ready(b)))
        .then_with(|| match (ready_since(a), ready_since(b)) {
            (Some(x), Some(y)) => y.cmp(&x),
            _ => Ordering::Equal,
        })
        .then(restarts(b).cmp(&restarts(a)))
        .then(creation(b).cmp(creation(a)))
        .then(object::name(a).cmp(object::name(b)))
}

/// Objects by creation, oldest first (names break ties).
pub fn by_creation(a: &&Value, b: &&Value) -> Ordering {
    creation(a)
        .cmp(creation(b))
        .then(object::name(a).cmp(object::name(b)))
}

/// `spec.replicas` (defaulted, so present on stored objects).
pub fn replicas(obj: &Value) -> i64 {
    obj["spec"]["replicas"].as_i64().unwrap_or(1)
}

pub fn status_i64(obj: &Value, field: &str) -> i64 {
    obj["status"][field].as_i64().unwrap_or(0)
}

/// `obj` with `status` replaced, for a `/status` update; `None` when it
/// would not change.
pub fn with_status(obj: &Value, status: Value) -> Option<Value> {
    if obj.get("status") == Some(&status) {
        return None;
    }
    let mut o = obj.clone();
    o["status"] = status;
    Some(o)
}

/// Sets a condition of `type` in `status.conditions`, keeping its
/// `lastTransitionTime` when its status does not change. Returns the
/// conditions.
pub fn set_condition(conds: &mut Vec<Value>, mut cond: Value, now: &str) {
    let ty = cond["type"].clone();
    match conds.iter_mut().find(|c| c["type"] == ty) {
        Some(c) => {
            if c["status"] == cond["status"] && c["reason"] == cond["reason"] {
                cond["lastTransitionTime"] = c["lastTransitionTime"].clone();
                cond["lastUpdateTime"] = c
                    .get("lastUpdateTime")
                    .cloned()
                    .unwrap_or_else(|| json!(now));
                if c["message"] != cond["message"] {
                    cond["lastUpdateTime"] = json!(now);
                }
            } else if c["status"] == cond["status"] {
                cond["lastTransitionTime"] = c["lastTransitionTime"].clone();
            }
            *c = cond;
        }
        None => conds.push(cond),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selectors() {
        let l = json!({"app": "web", "tier": "fe"});
        let l = l.as_object();
        assert!(selector_matches(&json!({}), l));
        assert!(!selector_matches(&Value::Null, l));
        assert!(selector_matches(&json!({"matchLabels": {"app": "web"}}), l));
        assert!(!selector_matches(&json!({"matchLabels": {"app": "db"}}), l));
        assert!(selector_matches(
            &json!({"matchExpressions": [{"key": "tier", "operator": "In", "values": ["fe", "be"]},
                                         {"key": "x", "operator": "DoesNotExist"}]}),
            l
        ));
        assert!(!selector_matches(
            &json!({"matchExpressions": [{"key": "tier", "operator": "NotIn", "values": ["fe"]}]}),
            l
        ));
    }

    #[test]
    fn hashes_are_stable_and_safe() {
        let t = json!({"spec": {"containers": [{"name": "a", "image": "nginx"}]}});
        let h = template_hash(&t, None);
        assert_eq!(h, template_hash(&t, None));
        assert_ne!(h, template_hash(&t, Some(1)));
        assert!(
            h.bytes()
                .all(|c| b"bcdfghjklmnpqrstvwxz2456789".contains(&c))
        );
    }
}
