//! The volume controller (ADR 0018), the parts of upstream's
//! `pkg/controller/volume/persistentvolume` (v1.37.3) and its protection
//! controllers that users observe, as `reconcile -> Vec<Action>`.
//!
//! - **Binding:** a claim without `spec.volumeName` binds to a volume
//!   pre-bound to it (`claimRef`), else to the smallest `Available` volume
//!   that matches: same class, same volume mode, access modes a superset,
//!   capacity at least the request, the claim's label selector. The
//!   volume's `claimRef` is written first, then the claim's `volumeName`
//!   and bind annotations, then both statuses (`Bound`, the claim with the
//!   volume's capacity and access modes): one write per object per round.
//! - **Provisioning:** a claim that matches nothing, whose class has the
//!   `kubemu.dev/dir` provisioner and which has no selector, gets a volume
//!   `pvc-<claim uid>`: a `hostPath` at `<root>/pvc-<uid>` with
//!   `DirectoryOrCreate`, pre-bound to it. The path is the only record of
//!   where the volume lives; creating and removing the directory is the
//!   shell's.
//! - **Release:** a bound volume whose claim is gone is `Released`; with
//!   `Delete` a provisioned volume is then deleted, any other `Failed`
//!   (no deleter, as upstream for a plugin that cannot delete); `Retain`
//!   (and `Recycle`) keep it. A claim whose volume is gone is `Lost`.
//! - **Protection:** a deleting claim loses `kubernetes.io/pvc-protection`
//!   once no unfinished pod uses it; a deleting volume loses
//!   `kubernetes.io/pv-protection` once it is not `Bound`.
//!
//! - **Ephemeral volumes** (ADR 0018's M5 amendment): each `ephemeral`
//!   volume of a running pod gets the claim `<pod>-<volume>` from its
//!   template, owned by the pod, so the garbage collector deletes it with
//!   the pod. Everything else treats it as that claim.
//! - **Resize:** a bound claim whose request grows past its provisioned
//!   volume's capacity raises the capacity; the claim's status follows.
//! - **Data sources:** a claim asking to be cloned or restored is not
//!   provisioned, with one `ProvisioningFailed` warning.
//!
//! Access modes, capacity and `WaitForFirstConsumer` are metadata only:
//! matched, never enforced, and every claim binds at once (one node).

use std::collections::BTreeSet;

use kubemu_api::object;
use kubemu_api::storage::{DIR_PROVISIONER, PV_PROTECTION, PVC_PROTECTION};
use kubemu_env::MonoTime;
use kubemu_validation::quantity::Quantity;
use serde_json::{Value, json};

use crate::events::{Event, WARNING};
use crate::workload::{
    controlled_by, controller_ref, is_terminal, labels_of, selector_matches, with_status,
};
use crate::{Action, Controller, View, res};

pub const BIND_COMPLETED: &str = "pv.kubernetes.io/bind-completed";
pub const BOUND_BY_CONTROLLER: &str = "pv.kubernetes.io/bound-by-controller";
pub use kubemu_api::storage::PROVISIONED_BY;
const BETA_CLASS: &str = "volume.beta.kubernetes.io/storage-class";

#[derive(Debug)]
pub struct VolumeController {
    root: String,
    /// Claims already warned about their data source.
    warned: BTreeSet<String>,
}

impl VolumeController {
    /// `root`: the absolute directory this cluster's volumes live under.
    pub fn new(root: &str) -> Self {
        Self {
            root: root.trim_end_matches('/').to_owned(),
            warned: BTreeSet::new(),
        }
    }
}

/// `GetPersistentVolumeClaimClass` / `GetPersistentVolumeClass`: the beta
/// annotation, then `spec.storageClassName`.
fn class_of(obj: &Value) -> &str {
    obj["metadata"]["annotations"][BETA_CLASS]
        .as_str()
        .or_else(|| obj["spec"]["storageClassName"].as_str())
        .unwrap_or("")
}

fn quantity(v: &Value) -> Option<Quantity> {
    v.as_str().and_then(|s| Quantity::parse(s).ok())
}

fn strs(v: &Value) -> Vec<&str> {
    v.as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect()
}

fn mode(obj: &Value) -> &str {
    obj["spec"]["volumeMode"].as_str().unwrap_or("Filesystem")
}

fn phase(obj: &Value) -> &str {
    obj["status"]["phase"].as_str().unwrap_or("")
}

fn has_finalizer(obj: &Value, f: &str) -> bool {
    object::finalizers(obj).iter().any(|x| x == f)
}

fn without_finalizer(obj: &Value, f: &str) -> Value {
    let mut o = obj.clone();
    let rest: Vec<Value> = object::finalizers(obj)
        .into_iter()
        .filter(|x| x != f)
        .map(Value::String)
        .collect();
    object::meta_mut(&mut o).insert("finalizers".into(), Value::Array(rest));
    o
}

/// Whether `pv.spec.claimRef` names `claim` (by namespace and name, and
/// by UID once it has one).
fn refers_to(pv: &Value, claim: &Value) -> bool {
    let r = &pv["spec"]["claimRef"];
    r["namespace"] == object::namespace(claim)
        && r["name"] == object::name(claim)
        && r["uid"]
            .as_str()
            .filter(|u| !u.is_empty())
            .is_none_or(|u| Some(u) == object::uid(claim))
}

fn claim_ref(claim: &Value) -> Value {
    json!({
        "kind": "PersistentVolumeClaim",
        "apiVersion": "v1",
        "namespace": object::namespace(claim),
        "name": object::name(claim),
        "uid": object::uid(claim).unwrap_or(""),
    })
}

/// `checkVolumeSatisfyClaim` plus the selector: whether `pv` can serve
/// `claim`.
fn satisfies(pv: &Value, claim: &Value) -> bool {
    let request = quantity(&claim["spec"]["resources"]["requests"]["storage"]);
    let capacity = quantity(&pv["spec"]["capacity"]["storage"]);
    let big_enough = match (request, capacity) {
        (Some(r), Some(c)) => !c.cmp_value(&r).is_lt(),
        _ => false,
    };
    let modes = strs(&pv["spec"]["accessModes"]);
    let selector = &claim["spec"]["selector"];
    big_enough
        && class_of(pv) == class_of(claim)
        && mode(pv) == mode(claim)
        && strs(&claim["spec"]["accessModes"])
            .iter()
            .all(|m| modes.contains(m))
        && (!selector.is_object() || selector_matches(selector, labels_of(pv)))
}

/// The claim a pod volume uses: its `persistentVolumeClaim`'s, or for a
/// generic ephemeral volume `<pod>-<volume>` (`ephemeral.VolumeClaimName`).
pub fn claim_name(pod: &Value, v: &Value) -> Option<String> {
    if let Some(n) = v["persistentVolumeClaim"]["claimName"].as_str() {
        return Some(n.to_owned());
    }
    v["ephemeral"]
        .is_object()
        .then(|| format!("{}-{}", object::name(pod), v["name"].as_str().unwrap_or("")))
}

/// `ephemeral.VolumeIsForPod`: an ephemeral volume's claim must be the
/// pod's own, never one that happens to have its name.
fn not_pods_own(pod: &Value, v: &Value, claim: &Value) -> bool {
    v["ephemeral"].is_object() && !controlled_by(claim, object::uid(pod).unwrap_or(""))
}

/// Whether an unfinished, scheduled pod in the claim's namespace mounts
/// it (`podUsesPVCForDeletion`): a pod without a node never starts with a
/// deleting claim, so it does not hold one, and an ephemeral volume only
/// uses its own claim, so a same-named claim another pod owns, or no pod
/// does, is not held.
fn in_use(pods: &[&Value], claim: &Value) -> bool {
    pods.iter().any(|p| {
        object::namespace(p) == object::namespace(claim)
            && !is_terminal(p)
            && p["spec"]["nodeName"]
                .as_str()
                .is_some_and(|n| !n.is_empty())
            && p["spec"]["volumes"]
                .as_array()
                .into_iter()
                .flatten()
                .any(|v| {
                    claim_name(p, v).as_deref() == Some(object::name(claim))
                        && !not_pods_own(p, v, claim)
                })
    })
}

/// The claim for an `ephemeral` volume, from its template, owned by the
/// pod (upstream's ephemeral volume controller).
fn ephemeral_claim(pod: &Value, v: &Value, name: &str) -> Value {
    let t = &v["ephemeral"]["volumeClaimTemplate"];
    let mut meta = json!({
        "name": name,
        "ownerReferences": [controller_ref(pod, res("", "pods"))],
    });
    for k in ["labels", "annotations"] {
        if t["metadata"][k].is_object() {
            meta[k] = t["metadata"][k].clone();
        }
    }
    json!({"apiVersion": "v1", "kind": "PersistentVolumeClaim",
        "metadata": meta, "spec": t["spec"]})
}

/// One round's writes, at most one per object.
#[derive(Default)]
struct Plan {
    actions: Vec<Action>,
    written: BTreeSet<String>,
}

impl Plan {
    fn write(&mut self, key: String, a: Action) {
        if self.written.insert(key) {
            self.actions.push(a);
        }
    }

    fn pv(&mut self, pv: &Value, a: Action) {
        self.write(format!("pv/{}", object::name(pv)), a);
    }

    fn claim(&mut self, c: &Value, a: Action) {
        self.write(
            format!("pvc/{}/{}", object::namespace(c), object::name(c)),
            a,
        );
    }

    fn pv_written(&self, name: &str) -> bool {
        self.written.contains(&format!("pv/{name}"))
    }
}

impl VolumeController {
    fn sync_volume(&self, pv: &Value, claims: &[&Value], plan: &mut Plan) {
        let pv_r = res("", "persistentvolumes");
        if object::is_deleting(pv) {
            if has_finalizer(pv, PV_PROTECTION) && phase(pv) != "Bound" {
                plan.pv(
                    pv,
                    Action::update(pv_r, &without_finalizer(pv, PV_PROTECTION), None),
                );
            }
            return;
        }
        let set_phase = |plan: &mut Plan, p: &str, message: Option<&str>| {
            let mut s = pv["status"].clone();
            if !s.is_object() {
                s = json!({});
            }
            s["phase"] = json!(p);
            match message {
                Some(m) => s["message"] = json!(m),
                None => {
                    if let Some(m) = s.as_object_mut() {
                        m.remove("message");
                    }
                }
            }
            if let Some(o) = with_status(pv, s) {
                plan.pv(pv, Action::update(pv_r, &o, Some("status")));
            }
        };
        let r = &pv["spec"]["claimRef"];
        if !r.is_object() {
            return set_phase(plan, "Available", None);
        }
        let uid = r["uid"].as_str().unwrap_or("");
        let claim = claims.iter().find(|c| {
            object::namespace(c) == r["namespace"].as_str().unwrap_or("")
                && object::name(c) == r["name"].as_str().unwrap_or("")
        });
        if uid.is_empty() {
            // Pre-bound by a user; the claim side binds it.
            return set_phase(plan, "Available", None);
        }
        match claim.filter(|c| object::uid(c) == Some(uid)) {
            Some(c) => {
                let vn = c["spec"]["volumeName"].as_str().unwrap_or("");
                if vn.is_empty() || vn == object::name(pv) {
                    set_phase(plan, "Bound", None);
                } else if pv["metadata"]["annotations"][BOUND_BY_CONTROLLER] == "yes" {
                    // The claim went elsewhere: unbind what we bound.
                    let mut o = pv.clone();
                    if let Some(s) = o["spec"].as_object_mut() {
                        s.remove("claimRef");
                    }
                    plan.pv(pv, Action::update(pv_r, &o, None));
                } else {
                    set_phase(plan, "Released", None);
                }
            }
            None => match phase(pv) {
                "Released" => {
                    if pv["spec"]["persistentVolumeReclaimPolicy"] != "Delete" {
                        return;
                    }
                    if pv["metadata"]["annotations"][PROVISIONED_BY] == DIR_PROVISIONER {
                        plan.pv(pv, Action::delete(pv_r, pv, "Background", None));
                    } else {
                        let m = format!(
                            "error getting deleter volume plugin for volume \"{}\": no deletable volume plugin matched",
                            object::name(pv)
                        );
                        set_phase(plan, "Failed", Some(&m));
                    }
                }
                "Failed" => {}
                _ => set_phase(plan, "Released", None),
            },
        }
    }

    fn sync_claim(
        &mut self,
        claim: &Value,
        pvs: &[&Value],
        classes: &[&Value],
        pods: &[&Value],
        plan: &mut Plan,
    ) {
        let pvc_r = res("", "persistentvolumeclaims");
        let pv_r = res("", "persistentvolumes");
        if object::is_deleting(claim) {
            if has_finalizer(claim, PVC_PROTECTION) && !in_use(pods, claim) {
                let o = without_finalizer(claim, PVC_PROTECTION);
                plan.claim(claim, Action::update(pvc_r, &o, None));
            }
            return;
        }
        let set_status = |plan: &mut Plan, s: Value| {
            if let Some(o) = with_status(claim, s) {
                plan.claim(claim, Action::update(pvc_r, &o, Some("status")));
            }
        };
        let vn = claim["spec"]["volumeName"].as_str().unwrap_or("");
        if !vn.is_empty() {
            let Some(pv) = pvs.iter().find(|p| object::name(p) == vn) else {
                if phase(claim) == "Bound" {
                    set_status(plan, json!({"phase": "Lost"}));
                }
                return;
            };
            if refers_to(pv, claim) {
                if pv["spec"]["claimRef"]["uid"]
                    .as_str()
                    .unwrap_or("")
                    .is_empty()
                {
                    let mut o = (*pv).clone();
                    o["spec"]["claimRef"] = claim_ref(claim);
                    plan.pv(pv, Action::update(pv_r, &o, None));
                } else if claim["metadata"]["annotations"][BIND_COMPLETED] != "yes" {
                    let mut o = claim.clone();
                    object::meta_mut(&mut o)
                        .entry("annotations")
                        .or_insert_with(|| json!({}))[BIND_COMPLETED] = json!("yes");
                    plan.claim(claim, Action::update(pvc_r, &o, None));
                } else {
                    let request = &claim["spec"]["resources"]["requests"]["storage"];
                    let grown = match (
                        quantity(request),
                        quantity(&pv["spec"]["capacity"]["storage"]),
                    ) {
                        (Some(r), Some(c)) => r.cmp_value(&c).is_gt(),
                        _ => false,
                    };
                    if grown
                        && pv["metadata"]["annotations"][PROVISIONED_BY] == DIR_PROVISIONER
                        && !plan.pv_written(vn)
                    {
                        let mut o = (*pv).clone();
                        o["spec"]["capacity"]["storage"] = request.clone();
                        plan.pv(pv, Action::update(pv_r, &o, None));
                    }
                    let mut s = claim["status"].clone();
                    if !s.is_object() {
                        s = json!({});
                    }
                    s["phase"] = json!("Bound");
                    s["accessModes"] = pv["spec"]["accessModes"].clone();
                    s["capacity"] = pv["spec"]["capacity"].clone();
                    set_status(plan, s);
                }
            } else if !pv["spec"]["claimRef"].is_object() {
                // Pre-bound claim, free volume.
                if satisfies(pv, claim) && !plan.pv_written(vn) {
                    let mut o = (*pv).clone();
                    o["spec"]["claimRef"] = claim_ref(claim);
                    plan.pv(pv, Action::update(pv_r, &o, None));
                }
            } else if phase(claim) == "Bound" {
                set_status(plan, json!({"phase": "Lost"}));
            }
            return;
        }

        // Not bound: a volume already pointing at it, the best free one,
        // or a new one.
        if let Some(pv) = pvs
            .iter()
            .find(|p| refers_to(p, claim) && !object::is_deleting(p))
        {
            if pv["spec"]["claimRef"]["uid"]
                .as_str()
                .unwrap_or("")
                .is_empty()
            {
                if satisfies(pv, claim) {
                    let mut o = (*pv).clone();
                    o["spec"]["claimRef"] = claim_ref(claim);
                    plan.pv(pv, Action::update(pv_r, &o, None));
                }
                return;
            }
            let mut o = claim.clone();
            o["spec"]["volumeName"] = json!(object::name(pv));
            let a = object::meta_mut(&mut o)
                .entry("annotations")
                .or_insert_with(|| json!({}));
            a[BIND_COMPLETED] = json!("yes");
            if pv["metadata"]["annotations"][PROVISIONED_BY].is_null() {
                a[BOUND_BY_CONTROLLER] = json!("yes");
            }
            plan.claim(claim, Action::update(pvc_r, &o, None));
            return;
        }
        let best = pvs
            .iter()
            .filter(|p| {
                !p["spec"]["claimRef"].is_object()
                    && !object::is_deleting(p)
                    && matches!(phase(p), "Available" | "Pending")
                    && !plan.pv_written(object::name(p))
                    && satisfies(p, claim)
            })
            .min_by(|a, b| {
                let c = |p: &Value| quantity(&p["spec"]["capacity"]["storage"]);
                match (c(a), c(b)) {
                    (Some(x), Some(y)) => x.cmp_value(&y),
                    _ => std::cmp::Ordering::Equal,
                }
                .then_with(|| object::name(a).cmp(object::name(b)))
            });
        if let Some(pv) = best {
            let mut o = (*pv).clone();
            o["spec"]["claimRef"] = claim_ref(claim);
            object::meta_mut(&mut o)
                .entry("annotations")
                .or_insert_with(|| json!({}))[BOUND_BY_CONTROLLER] = json!("yes");
            plan.pv(pv, Action::update(pv_r, &o, None));
            return;
        }
        if claim["spec"]["selector"].is_object() {
            return;
        }
        let class_name = class_of(claim);
        let Some(class) = classes
            .iter()
            .find(|c| !class_name.is_empty() && object::name(c) == class_name)
        else {
            return;
        };
        if class["provisioner"] != DIR_PROVISIONER {
            return;
        }
        let uid = object::uid(claim).unwrap_or("");
        let source = ["dataSourceRef", "dataSource"]
            .into_iter()
            .find(|k| claim["spec"][k].is_object());
        if let Some(k) = source {
            if self.warned.insert(uid.to_owned()) {
                let m = format!(
                    "{DIR_PROVISIONER} cannot clone or restore volumes: spec.{k} ({} {:?}) is not supported by kubemu",
                    claim["spec"][k]["kind"].as_str().unwrap_or(""),
                    claim["spec"][k]["name"].as_str().unwrap_or("")
                );
                plan.actions.push(Action::Event(Event::about(
                    "persistentvolume-controller",
                    claim,
                    WARNING,
                    "ProvisioningFailed",
                    m,
                )));
            }
            return;
        }
        let name = format!("pvc-{uid}");
        if pvs.iter().any(|p| object::name(p) == name) || plan.pv_written(&name) {
            return;
        }
        let mut spec = json!({
            "accessModes": claim["spec"]["accessModes"],
            "capacity": {"storage": claim["spec"]["resources"]["requests"]["storage"]},
            "claimRef": claim_ref(claim),
            "persistentVolumeReclaimPolicy": class["reclaimPolicy"].as_str().unwrap_or("Delete"),
            "storageClassName": class_name,
            "volumeMode": mode(claim),
            "hostPath": {"path": format!("{}/{name}", self.root), "type": "DirectoryOrCreate"},
        });
        if class["mountOptions"].is_array() {
            spec["mountOptions"] = class["mountOptions"].clone();
        }
        let pv = json!({
            "apiVersion": "v1", "kind": "PersistentVolume",
            "metadata": {"name": name, "annotations": {PROVISIONED_BY: DIR_PROVISIONER}},
            "spec": spec,
        });
        plan.write(format!("pv/{name}"), Action::create(pv_r, "", &pv));
    }
}

impl Controller for VolumeController {
    fn name(&self) -> &'static str {
        "volume"
    }

    fn reconcile(&mut self, view: View<'_>, _now: MonoTime) -> Vec<Action> {
        let pvs = view.list(res("", "persistentvolumes"), None);
        let claims = view.list(res("", "persistentvolumeclaims"), None);
        let classes = view.list(res("storage.k8s.io", "storageclasses"), None);
        let pods = view.list(res("", "pods"), None);
        let mut plan = Plan::default();
        let pvc_r = res("", "persistentvolumeclaims");
        for p in &pods {
            if object::is_deleting(p) || is_terminal(p) {
                continue;
            }
            let ns = object::namespace(p);
            for v in p["spec"]["volumes"].as_array().into_iter().flatten() {
                if !v["ephemeral"].is_object() {
                    continue;
                }
                let name = claim_name(p, v).unwrap_or_default();
                if claims
                    .iter()
                    .any(|c| object::namespace(c) == ns && object::name(c) == name)
                {
                    continue;
                }
                let claim = ephemeral_claim(p, v, &name);
                plan.write(
                    format!("pvc/{ns}/{name}"),
                    Action::create(pvc_r, ns, &claim),
                );
            }
        }
        for c in &claims {
            self.sync_claim(c, &pvs, &classes, &pods, &mut plan);
        }
        for pv in &pvs {
            self.sync_volume(pv, &claims, &mut plan);
        }
        plan.actions
    }
}

/// The shell's half of reclaiming (ADR 0018): removes the directories
/// under the volume root that no volume references.
pub trait VolumeDirs: Send + std::fmt::Debug {
    /// Every `hostPath` path a stored volume holds. Called on the first
    /// round and whenever the set changes, within the round, so a volume
    /// created later cannot lose a directory to a stale set.
    fn keep(&mut self, paths: &BTreeSet<String>);
}

/// Hands the volumes' `hostPath`s to a [`VolumeDirs`]: deleting a volume
/// whose reclaim policy is `Delete` then deletes its data.
#[derive(Debug)]
pub struct VolumeSweepController {
    dirs: Box<dyn VolumeDirs>,
    seen: Option<BTreeSet<String>>,
}

impl VolumeSweepController {
    pub fn new(dirs: Box<dyn VolumeDirs>) -> Self {
        Self { dirs, seen: None }
    }
}

impl Controller for VolumeSweepController {
    fn name(&self) -> &'static str {
        "volume-sweep"
    }

    fn reconcile(&mut self, view: View<'_>, _now: MonoTime) -> Vec<Action> {
        let paths: BTreeSet<String> = view
            .list(res("", "persistentvolumes"), None)
            .iter()
            .filter_map(|pv| pv["spec"]["hostPath"]["path"].as_str())
            .map(|p| p.trim_end_matches('/').to_owned())
            .collect();
        if self.seen.as_ref() != Some(&paths) {
            self.dirs.keep(&paths);
            self.seen = Some(paths);
        }
        Vec::new()
    }
}

/// The pod as its sandbox sees it: each `persistentVolumeClaim` volume
/// replaced by its bound volume's source (ADR 0018), or `None` while a
/// claim is missing, deleting, or not bound.
pub fn resolve_claims(view: View<'_>, pod: &Value) -> Option<Value> {
    let Some(vols) = pod["spec"]["volumes"].as_array().filter(|vs| {
        vs.iter()
            .any(|v| v["persistentVolumeClaim"].is_object() || v["ephemeral"].is_object())
    }) else {
        return Some(pod.clone());
    };
    let ns = object::namespace(pod);
    let mut out = Vec::with_capacity(vols.len());
    for v in vols {
        let Some(name) = claim_name(pod, v) else {
            out.push(v.clone());
            continue;
        };
        let claim = view.get(res("", "persistentvolumeclaims"), ns, &name)?;
        if not_pods_own(pod, v, claim) {
            return None;
        }
        let vn = claim["spec"]["volumeName"]
            .as_str()
            .filter(|s| !s.is_empty())?;
        if object::is_deleting(claim) || phase(claim) != "Bound" {
            return None;
        }
        let pv = view.get(res("", "persistentvolumes"), "", vn)?;
        if !refers_to(pv, claim) {
            return None;
        }
        let mut nv = json!({"name": v["name"]});
        if let Some(h) = pv["spec"].get("hostPath").filter(|h| h.is_object()) {
            nv["hostPath"] = h.clone();
        } else if let Some(l) = pv["spec"].get("local").filter(|l| l.is_object()) {
            nv["hostPath"] = json!({"path": l["path"], "type": "Directory"});
        } else {
            // Another source: passed through for the executor to refuse.
            for (k, s) in pv["spec"].as_object()? {
                if !matches!(
                    k.as_str(),
                    "accessModes"
                        | "capacity"
                        | "claimRef"
                        | "persistentVolumeReclaimPolicy"
                        | "storageClassName"
                        | "volumeMode"
                        | "mountOptions"
                        | "nodeAffinity"
                        | "volumeAttributesClassName"
                ) {
                    nv[k] = s.clone();
                }
            }
        }
        out.push(nv);
    }
    let mut p = pod.clone();
    p["spec"]["volumes"] = Value::Array(out);
    Some(p)
}

/// Why the scheduler cannot place `pod` yet, from its claims (the
/// VolumeBinding plugin's PreFilter messages), if it cannot.
pub fn unschedulable_claims(view: View<'_>, pod: &Value) -> Option<String> {
    let ns = object::namespace(pod);
    let mut unbound = false;
    for v in pod["spec"]["volumes"].as_array().into_iter().flatten() {
        let Some(name) = claim_name(pod, v) else {
            continue;
        };
        match view.get(res("", "persistentvolumeclaims"), ns, &name) {
            None if v["ephemeral"].is_object() => {
                return Some(format!(
                    "waiting for ephemeral volume controller to create the persistentvolumeclaim \"{name}\""
                ));
            }
            None => return Some(format!("persistentvolumeclaim \"{name}\" not found")),
            Some(c) if not_pods_own(pod, v, c) => {
                return Some(format!(
                    "PVC {ns}/{name} was not created for pod {ns}/{} (pod is not owner)",
                    object::name(pod)
                ));
            }
            Some(c) if object::is_deleting(c) => {
                return Some(format!("persistentvolumeclaim \"{name}\" is being deleted"));
            }
            Some(c) if phase(c) != "Bound" => unbound = true,
            Some(_) => {}
        }
    }
    unbound.then(|| "pod has unbound immediate PersistentVolumeClaims".to_owned())
}

#[cfg(test)]
mod tests;
