//! The StatefulSet controller (upstream `pkg/controller/statefulset`):
//! pods with stable ordinal identities, rolled out in order.
//!
//! - Pods are named `<set>-<ordinal>` for ordinals `spec.ordinals.start`
//!   up to `start + replicas - 1`, labeled with their name, index and
//!   revision, with `hostname` and `subdomain` (`spec.serviceName`) set.
//! - **OrderedReady** creates one pod at a time and waits for it to be
//!   Running, Ready (and available) before the next; it scales down from
//!   the highest ordinal, one at a time. **Parallel** does both at once.
//! - Every pod template is a ControllerRevision `<set>-<hash>` with a
//!   revision number. **RollingUpdate** deletes pods not at the update
//!   revision, highest ordinal first, at most `maxUnavailable` at a time
//!   and none below `partition`; they come back at the update revision.
//!   **OnDelete** only uses the update revision for pods it recreates.
//!   Unused revisions beyond `revisionHistoryLimit` are deleted.
//! - Each `volumeClaimTemplates` entry becomes a volume of the pod backed
//!   by the claim `<claim>-<set>-<ordinal>`, created before the pod (the
//!   scheduler and kubelet wait for it to bind, ADR 0018).
//!   `persistentVolumeClaimRetentionPolicy` is carried out as upstream
//!   does, through owner references the garbage collector acts on:
//!   `whenDeleted: Delete` makes the set the claims' controller,
//!   `whenScaled: Delete` makes a scaled-down pod the controller of its
//!   claims; claims another controller owns are left alone.
//!
//! Upstream remembers what it wrote until its informers catch up
//! ("consistency store"); here every round reads a consistent view taken
//! after the last round's writes, so it needs none. One write per object
//! per round: the next round carries on from what it sees.

use std::collections::BTreeSet;

use kubemu_api::object;
use kubemu_api_types::ResourceInfo;
use kubemu_env::{Env, MonoTime};
use serde_json::{Value, json};

use crate::workload::{
    available_at, claim, controlled_by, controller_of, controller_ref, earliest, is_available,
    is_ready, is_terminal, pod_from_template, replicas, template_hash, wall_secs, with_status,
};
use crate::{Action, Controller, View, res};

pub const POD_NAME_LABEL: &str = "statefulset.kubernetes.io/pod-name";
pub const POD_INDEX_LABEL: &str = "apps.kubernetes.io/pod-index";
/// `apps.StatefulSetRevisionLabel` (`ControllerRevisionHashLabelKey`).
pub const REVISION_LABEL: &str = "controller-revision-hash";

#[derive(Debug)]
pub struct StatefulSetController {
    env: Env,
}

impl StatefulSetController {
    pub fn new(env: Env) -> Self {
        Self { env }
    }
}

/// `getParentNameAndOrdinal`: `(.*)-([0-9]+)$`.
fn parent_and_ordinal(pod: &Value) -> Option<(&str, i64)> {
    let (parent, digits) = object::name(pod).rsplit_once('-')?;
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let ord = digits.parse::<i32>().map_or(-1, i64::from);
    Some((parent, ord))
}

fn ordinal(pod: &Value) -> i64 {
    parent_and_ordinal(pod).map_or(-1, |(_, o)| o)
}

fn is_member_of(set: &Value, pod: &Value) -> bool {
    parent_and_ordinal(pod).is_some_and(|(p, _)| p == object::name(set))
}

fn start_ordinal(set: &Value) -> i64 {
    set["spec"]["ordinals"]["start"].as_i64().unwrap_or(0)
}

fn pod_name(set: &Value, ord: i64) -> String {
    format!("{}-{ord}", object::name(set))
}

fn claim_templates(set: &Value) -> impl Iterator<Item = &Value> {
    set["spec"]["volumeClaimTemplates"]
        .as_array()
        .into_iter()
        .flatten()
}

/// `getPersistentVolumeClaimName`.
fn claim_name(set: &Value, claim: &Value, ord: i64) -> String {
    format!("{}-{}-{ord}", object::name(claim), object::name(set))
}

fn revision_of(pod: &Value) -> &str {
    pod["metadata"]["labels"][REVISION_LABEL]
        .as_str()
        .unwrap_or("")
}

/// `isRunningAndReady`.
fn running_and_ready(pod: &Value) -> bool {
    pod["status"]["phase"] == "Running" && is_ready(pod)
}

/// `identityMatches`.
fn identity_matches(set: &Value, pod: &Value) -> bool {
    parent_and_ordinal(pod).is_some_and(|(parent, ord)| {
        ord >= 0
            && parent == object::name(set)
            && object::name(pod) == pod_name(set, ord)
            && object::namespace(pod) == object::namespace(set)
            && pod["metadata"]["labels"][POD_NAME_LABEL] == object::name(pod)
    })
}

/// `storageMatches`: a volume per claim template, backed by its claim.
fn storage_matches(set: &Value, pod: &Value) -> bool {
    let ord = ordinal(pod);
    if ord < 0 {
        return false;
    }
    let volumes = pod["spec"]["volumes"].as_array();
    claim_templates(set).all(|c| {
        volumes
            .into_iter()
            .flatten()
            .find(|v| v["name"].as_str() == Some(object::name(c)))
            .is_some_and(|v| {
                v["persistentVolumeClaim"]["claimName"].as_str()
                    == Some(claim_name(set, c, ord).as_str())
            })
    })
}

/// `updateIdentity`.
fn update_identity(set: &Value, pod: &mut Value) {
    let ord = ordinal(pod);
    let name = pod_name(set, ord);
    let labels = &mut pod["metadata"]["labels"];
    labels[POD_NAME_LABEL] = json!(name);
    labels[POD_INDEX_LABEL] = json!(ord.to_string());
}

/// `updateStorage`: the claim volumes first, in template order, then the
/// pod's other volumes.
fn update_storage(set: &Value, pod: &mut Value) {
    let ord = ordinal(pod);
    let names: Vec<&str> = claim_templates(set).map(object::name).collect();
    let mut volumes: Vec<Value> = claim_templates(set)
        .map(|c| {
            json!({
                "name": object::name(c),
                "persistentVolumeClaim": {"claimName": claim_name(set, c, ord)},
            })
        })
        .collect();
    volumes.extend(
        pod["spec"]["volumes"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|v| !names.contains(&v["name"].as_str().unwrap_or("")))
            .cloned(),
    );
    if !volumes.is_empty() {
        pod["spec"]["volumes"] = Value::Array(volumes);
    }
}

/// `getPersistentVolumeClaims`: the claims of ordinal `ord`.
fn claims_for(set: &Value, ord: i64) -> Vec<Value> {
    claim_templates(set)
        .map(|t| {
            let mut c = t.clone();
            if let Some(m) = c.as_object_mut() {
                m.remove("status");
            }
            c["apiVersion"] = json!("v1");
            c["kind"] = json!("PersistentVolumeClaim");
            c["metadata"]["name"] = json!(claim_name(set, t, ord));
            c["metadata"]["namespace"] = json!(object::namespace(set));
            if let Some(sel) = set["spec"]["selector"]["matchLabels"].as_object() {
                for (k, v) in sel {
                    c["metadata"]["labels"][k] = v.clone();
                }
            }
            c
        })
        .collect()
}

/// `updateClaimOwnerRefForSetAndPod`: `claim`'s owner references as
/// the retention policy wants them for `pod`, `scaled_down` when its
/// ordinal is out of range.
fn retention_refs(set: &Value, pod: &Value, claim: &Value, scaled_down: bool) -> Vec<Value> {
    let p = &set["spec"]["persistentVolumeClaimRetentionPolicy"];
    let when_deleted = p["whenDeleted"] == "Delete";
    let when_scaled = p["whenScaled"] == "Delete";
    let is = |r: &Value, api: &str, kind: &str, o: &Value| {
        r["apiVersion"] == api && r["kind"] == kind && r["name"] == object::name(o)
    };
    let refs: Vec<Value> = claim["metadata"]["ownerReferences"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    let uid = |o: &Value| object::uid(o).unwrap_or("").to_owned();
    let unexpected = (when_deleted || when_scaled)
        && refs.iter().any(|r| {
            if is(r, "apps/v1", "StatefulSet", set) {
                r["uid"] != uid(set).as_str()
            } else if is(r, "v1", "Pod", pod) {
                r["uid"] != uid(pod).as_str()
            } else {
                r["controller"] == true
            }
        });
    let mut out: Vec<Value> = refs
        .into_iter()
        .filter(|r| !is(r, "apps/v1", "StatefulSet", set) && !is(r, "v1", "Pod", pod))
        .collect();
    if !unexpected {
        if when_scaled && scaled_down {
            out.push(controller_ref(pod, res("", "pods")));
        } else if when_deleted {
            out.push(controller_ref(set, res("apps", "statefulsets")));
        }
    }
    out
}

/// `newStatefulSetPod` at `revision`: the template's pod with its
/// identity and storage.
fn new_pod(set: &Value, template: &Value, ord: i64, revision: &str) -> Value {
    let name = pod_name(set, ord);
    let mut pod = pod_from_template(
        template,
        Some(&name),
        "",
        controller_ref(set, res("apps", "statefulsets")),
    );
    pod["metadata"]["namespace"] = json!(object::namespace(set));
    update_identity(set, &mut pod);
    pod["spec"]["hostname"] = json!(name);
    match set["spec"]["serviceName"]
        .as_str()
        .filter(|s| !s.is_empty())
    {
        Some(s) => pod["spec"]["subdomain"] = json!(s),
        None => {
            if let Some(s) = pod["spec"].as_object_mut() {
                s.remove("subdomain");
            }
        }
    }
    update_storage(set, &mut pod);
    pod["metadata"]["labels"][REVISION_LABEL] = json!(revision);
    pod
}

/// The revision's data (`getPatch`): the template, replacing the set's.
fn revision_data(set: &Value) -> Value {
    let mut t = set["spec"]["template"].clone();
    t["$patch"] = json!("replace");
    json!({"spec": {"template": t}})
}

/// `ApplyRevision`: the template a revision holds.
fn revision_template(rev: &Value) -> Value {
    let mut t = rev["data"]["spec"]["template"].clone();
    if let Some(m) = t.as_object_mut() {
        m.remove("$patch");
    }
    t
}

fn revision_number(rev: &Value) -> i64 {
    rev["revision"].as_i64().unwrap_or(0)
}

/// `intstr.GetScaledValueFromIntOrPercent`, rounding down, at least 1.
fn max_unavailable(set: &Value) -> i64 {
    let n = replicas(set);
    let v = &set["spec"]["updateStrategy"]["rollingUpdate"]["maxUnavailable"];
    let m = match v {
        Value::String(s) => s.trim_end_matches('%').parse::<i64>().unwrap_or(0) * n / 100,
        Value::Null => 1,
        v => v.as_i64().unwrap_or(1),
    };
    m.max(1)
}

/// A replica slot: a pod that exists, or the one to create.
enum Slot<'a> {
    Pod(&'a Value),
    New(Value),
}

impl Slot<'_> {
    fn get(&self) -> &Value {
        match self {
            Slot::Pod(p) => p,
            Slot::New(p) => p,
        }
    }
}

/// How processing a pod ends: go on, stop when ordered, or stop.
#[derive(PartialEq, Eq)]
enum Flow {
    Continue,
    Wait,
    Error,
}

/// One round's writes, at most one per object.
struct Plan {
    actions: Vec<Action>,
    pods: BTreeSet<String>,
    claims: BTreeSet<String>,
    revisions: BTreeSet<String>,
}

impl Plan {
    fn write_pod(&mut self, pod: &Value, a: Action) -> bool {
        if !self.pods.insert(object::name(pod).to_owned()) {
            return false;
        }
        self.actions.push(a);
        true
    }

    fn delete_pod(&mut self, slot: &Slot<'_>) -> bool {
        match slot {
            Slot::Pod(p) => {
                self.write_pod(p, Action::delete(res("", "pods"), p, "Background", None))
            }
            Slot::New(_) => false,
        }
    }
}

/// Names of the objects `claim` adopts this round.
fn adopted(owned: &[&Value]) -> BTreeSet<String> {
    owned
        .iter()
        .filter(|o| controller_of(o).is_none())
        .map(|o| object::name(o).to_owned())
        .collect()
}

/// What one StatefulSet's round works with.
struct Sync<'a, 'v> {
    view: View<'v>,
    set: &'a Value,
    pvc_r: Option<&'static ResourceInfo>,
    min_ready: i64,
    wall: u64,
}

impl Sync<'_, '_> {
    fn unavailable(&self, pod: &Value) -> bool {
        !is_available(pod, self.min_ready, self.wall) || object::is_deleting(pod)
    }

    /// `createPersistentVolumeClaims`: the missing claims of `ord`;
    /// an error when one is being deleted.
    fn create_claims(&self, ord: i64, plan: &mut Plan) -> Flow {
        let Some(pvc_r) = self.pvc_r else {
            return Flow::Continue;
        };
        let ns = object::namespace(self.set);
        let mut flow = Flow::Continue;
        for c in claims_for(self.set, ord) {
            let name = object::name(&c).to_owned();
            match self.view.get(pvc_r, ns, &name) {
                None => {
                    if plan.claims.insert(name) {
                        plan.actions.push(Action::create(pvc_r, ns, &c));
                    }
                }
                Some(p) if object::is_deleting(p) => flow = Flow::Error,
                Some(_) => {}
            }
        }
        flow
    }

    /// `UpdatePodClaimForRetentionPolicy`: the existing claims of `pod`
    /// get the owner references its retention policy wants.
    fn fix_claims(&self, pod: &Value, plan: &mut Plan) {
        let Some(pvc_r) = self.pvc_r else {
            return;
        };
        let ord = ordinal(pod);
        let start = start_ordinal(self.set);
        let scaled_down = ord < start || ord >= start + replicas(self.set).max(0);
        let ns = object::namespace(self.set);
        for t in claim_templates(self.set) {
            let name = claim_name(self.set, t, ord);
            let Some(c) = self.view.get(pvc_r, ns, &name) else {
                continue;
            };
            let want = retention_refs(self.set, pod, c, scaled_down);
            let have = c["metadata"]["ownerReferences"]
                .as_array()
                .cloned()
                .unwrap_or_default();
            if want == have || object::is_deleting(c) || !plan.claims.insert(name) {
                continue;
            }
            let mut u = c.clone();
            let m = object::meta_mut(&mut u);
            if want.is_empty() {
                m.remove("ownerReferences");
            } else {
                m.insert("ownerReferences".into(), Value::Array(want));
            }
            plan.actions.push(Action::update(pvc_r, &u, None));
        }
    }

    /// `processReplica`.
    fn replica(&self, slot: &Slot<'_>, monotonic: bool, plan: &mut Plan) -> Flow {
        let pods_r = res("", "pods");
        let set = self.set;
        let pod = match slot {
            Slot::New(p) => {
                if self.create_claims(ordinal(p), plan) == Flow::Error {
                    return Flow::Error;
                }
                plan.write_pod(p, Action::create(pods_r, object::namespace(set), p));
                return if monotonic {
                    Flow::Wait
                } else {
                    Flow::Continue
                };
            }
            Slot::Pod(p) => *p,
        };
        if is_terminal(pod) {
            if !object::is_deleting(pod) {
                plan.delete_pod(slot);
            }
            return Flow::Wait;
        }
        if pod["status"]["phase"] == "Pending"
            && self.create_claims(ordinal(pod), plan) == Flow::Error
        {
            return Flow::Error;
        }
        if monotonic
            && (object::is_deleting(pod)
                || !running_and_ready(pod)
                || !is_available(pod, self.min_ready, self.wall))
        {
            return Flow::Wait;
        }
        self.fix_claims(pod, plan);
        if identity_matches(set, pod) && storage_matches(set, pod) {
            return Flow::Continue;
        }
        let mut updated = pod.clone();
        if !identity_matches(set, pod) {
            update_identity(set, &mut updated);
        }
        if !storage_matches(set, pod) {
            update_storage(set, &mut updated);
            if self.create_claims(ordinal(pod), plan) == Flow::Error {
                return Flow::Error;
            }
        }
        plan.write_pod(pod, Action::update(pods_r, &updated, None));
        Flow::Continue
    }

    /// `processCondemned`.
    fn condemned(
        &self,
        pod: &Value,
        first_unavailable: Option<&str>,
        monotonic: bool,
        plan: &mut Plan,
    ) -> Flow {
        // fixPodClaim, before the pod goes.
        self.fix_claims(pod, plan);
        if object::is_deleting(pod) {
            return if monotonic {
                Flow::Wait
            } else {
                Flow::Continue
            };
        }
        let first = first_unavailable == Some(object::name(pod));
        if monotonic
            && !first
            && (!running_and_ready(pod) || !is_available(pod, self.min_ready, self.wall))
        {
            return Flow::Wait;
        }
        plan.delete_pod(&Slot::Pod(pod));
        Flow::Wait
    }
}

impl Controller for StatefulSetController {
    fn name(&self) -> &'static str {
        "statefulset"
    }

    fn reconcile(&mut self, view: View<'_>, now: MonoTime) -> Vec<Action> {
        let sts_r = res("apps", "statefulsets");
        let cr_r = res("apps", "controllerrevisions");
        let pods_r = res("", "pods");
        let mut actions = Vec::new();
        let mut wake = None;
        for set in view.list(sts_r, None) {
            let ns = object::namespace(set);
            let uid = object::uid(set).unwrap_or("");
            let selector = &set["spec"]["selector"];
            let crs = view.list(cr_r, Some(ns));
            let taken: BTreeSet<&str> = crs.iter().map(|c| object::name(c)).collect();
            let revs = claim(set, sts_r, selector, crs.iter().copied(), cr_r);
            let pods: Vec<&Value> = view
                .list(pods_r, Some(ns))
                .into_iter()
                .filter(|p| is_member_of(set, p) || controlled_by(p, uid))
                .collect();
            let pods = claim(set, sts_r, selector, pods.into_iter(), pods_r);
            // Adopted this round: already written.
            let mut plan = Plan {
                actions: Vec::new(),
                pods: adopted(&pods.owned),
                claims: BTreeSet::new(),
                revisions: adopted(&revs.owned),
            };
            actions.extend(revs.actions);
            actions.extend(pods.actions);
            let owned: Vec<&Value> = pods
                .owned
                .into_iter()
                .filter(|p| is_member_of(set, p))
                .collect();
            let w = self.sync(view, set, revs.owned, &taken, &owned, &mut plan, now);
            wake = earliest(wake, w);
            actions.extend(plan.actions);
        }
        actions.extend(wake.map(Action::RequeueAt));
        actions
    }
}

impl StatefulSetController {
    /// `UpdateStatefulSet` for one set: revisions, pods, status, history.
    #[allow(clippy::too_many_arguments)]
    fn sync(
        &self,
        view: View<'_>,
        set: &Value,
        mut revs: Vec<&Value>,
        taken: &BTreeSet<&str>,
        pods: &[&Value],
        plan: &mut Plan,
        now: MonoTime,
    ) -> Option<MonoTime> {
        let cr_r = res("apps", "controllerrevisions");
        let ns = object::namespace(set);
        let s = Sync {
            view,
            set,
            pvc_r: kubemu_api_types::resource("", "v1", "persistentvolumeclaims"),
            min_ready: set["spec"]["minReadySeconds"].as_i64().unwrap_or(0),
            wall: wall_secs(&self.env),
        };

        // getStatefulSetRevisions.
        revs.sort_by(|a, b| {
            revision_number(a)
                .cmp(&revision_number(b))
                .then(object::name(a).cmp(object::name(b)))
        });
        let mut collision = set["status"]["collisionCount"].as_i64().unwrap_or(0);
        let data = revision_data(set);
        let next = revs.last().map_or(1, |r| revision_number(r) + 1);
        let equal: Vec<&Value> = revs.iter().copied().filter(|r| r["data"] == data).collect();
        let update: Value = match equal.last() {
            Some(e) if revs.last().map(|r| object::name(r)) == Some(object::name(e)) => {
                (*e).clone()
            }
            Some(e) => {
                // A rollback to an earlier template: it becomes the latest.
                let mut u = (*e).clone();
                u["revision"] = json!(next);
                if plan.revisions.insert(object::name(e).to_owned()) {
                    plan.actions.push(Action::update(cr_r, &u, None));
                }
                u
            }
            None => {
                let full = object::name(set);
                let prefix = if full.len() > 223 { &full[..223] } else { full };
                let (name, hash) = loop {
                    let hash = template_hash(&data, Some(collision));
                    let name = format!("{prefix}-{hash}");
                    if !taken.contains(name.as_str()) {
                        break (name, hash);
                    }
                    collision += 1;
                };
                let mut labels = set["spec"]["template"]["metadata"]["labels"].clone();
                labels[REVISION_LABEL] = json!(hash);
                let mut meta = json!({
                    "name": name,
                    "namespace": ns,
                    "labels": labels,
                    "ownerReferences": [controller_ref(set, res("apps", "statefulsets"))],
                });
                if let Some(a) = set["metadata"].get("annotations").filter(|a| a.is_object()) {
                    meta["annotations"] = a.clone();
                }
                let cr = json!({
                    "apiVersion": "apps/v1",
                    "kind": "ControllerRevision",
                    "metadata": meta,
                    "data": data,
                    "revision": next,
                });
                // A set being deleted makes nothing new: garbage
                // collection would delete it again, round after round.
                if !object::is_deleting(set) {
                    plan.revisions.insert(name);
                    plan.actions.push(Action::create(cr_r, ns, &cr));
                }
                cr
            }
        };
        let current: Value = set["status"]["currentRevision"]
            .as_str()
            .and_then(|n| revs.iter().find(|r| object::name(r) == n))
            .map_or_else(|| update.clone(), |r| (*r).clone());
        let cur_name = object::name(&current).to_owned();
        let upd_name = object::name(&update).to_owned();
        let cur_tpl = revision_template(&current);
        let upd_tpl = revision_template(&update);

        // updateStatefulSet: the replicas and the condemned.
        let n = replicas(set).max(0);
        let start = start_ordinal(set);
        let mut existing: Vec<Option<&Value>> = vec![None; n as usize];
        let mut condemned: Vec<&Value> = Vec::new();
        for p in pods {
            let ord = ordinal(p);
            if ord >= start && ord < start + n {
                existing[(ord - start) as usize] = Some(p);
            } else if ord >= 0 {
                condemned.push(p);
            }
        }
        condemned.sort_by(|a, b| {
            ordinal(b)
                .cmp(&ordinal(a))
                .then(object::name(a).cmp(object::name(b)))
        });
        let strategy = &set["spec"]["updateStrategy"];
        let ru = &strategy["rollingUpdate"];
        let partition = ru["partition"].as_i64().unwrap_or(0);
        let rolling = strategy["type"] == "RollingUpdate";
        let current_replicas = set["status"]["currentReplicas"].as_i64().unwrap_or(0);
        let slots: Vec<Slot<'_>> = existing
            .into_iter()
            .enumerate()
            .map(|(i, p)| match p {
                Some(p) => Slot::Pod(p),
                None => {
                    // newVersionedStatefulSetPod.
                    let ord = start + i as i64;
                    let at_current = (rolling && ru.is_null() && ord < start + current_replicas)
                        || (!ru.is_null() && ord < start + partition);
                    Slot::New(if at_current {
                        new_pod(set, &cur_tpl, ord, &cur_name)
                    } else {
                        new_pod(set, &upd_tpl, ord, &upd_name)
                    })
                }
            })
            .collect();
        let first_unavailable: Option<String> = slots
            .iter()
            .map(Slot::get)
            .chain(condemned.iter().rev().copied())
            .find(|p| s.unavailable(p))
            .map(|p| object::name(p).to_owned());

        let mut decrement = 0;
        if !object::is_deleting(set) {
            let monotonic = set["spec"]["podManagementPolicy"] != "Parallel";
            let mut stop = false;
            for slot in &slots {
                match s.replica(slot, monotonic, plan) {
                    Flow::Error => stop = true,
                    Flow::Wait if monotonic => stop = true,
                    _ => {}
                }
                if stop {
                    break;
                }
            }
            if !stop {
                for p in &condemned {
                    match s.condemned(p, first_unavailable.as_deref(), monotonic, plan) {
                        Flow::Error => stop = true,
                        Flow::Wait if monotonic => stop = true,
                        _ => {}
                    }
                    if stop {
                        break;
                    }
                }
            }
            if !stop && rolling {
                decrement = self.roll(&s, &slots, &upd_name, partition, plan);
            }
        }

        // Status (computeReplicaStatus, completeUpdate).
        let all = slots
            .iter()
            .filter_map(|s| match s {
                Slot::Pod(p) => Some(*p),
                Slot::New(_) => None,
            })
            .chain(condemned.iter().copied());
        let (mut count, mut ready, mut available, mut cur, mut upd) = (0, 0, 0, 0i64, 0);
        let mut wake = None;
        for p in all {
            count += 1;
            if running_and_ready(p) {
                ready += 1;
                if is_available(p, s.min_ready, s.wall) {
                    available += 1;
                } else {
                    wake = earliest(wake, available_at(p, s.min_ready, &self.env, now));
                }
            }
            if !object::is_deleting(p) {
                cur += i64::from(revision_of(p) == cur_name);
                upd += i64::from(revision_of(p) == upd_name);
            }
        }
        cur -= decrement;
        let (mut status_cur, mut cur_rev) = (cur, cur_name.clone());
        if upd == n && ready == n && count == n {
            status_cur = upd;
            cur_rev = upd_name.clone();
        }
        let mut status = set["status"].clone();
        if !status.is_object() {
            status = json!({});
        }
        let st = status.as_object_mut().expect("an object");
        let mut put = |k: &str, v: Value, omit: bool| {
            if omit {
                st.remove(k);
            } else {
                st.insert(k.into(), v);
            }
        };
        let generation = set["metadata"]["generation"].clone();
        put(
            "observedGeneration",
            generation.clone(),
            generation.is_null(),
        );
        put("replicas", json!(count), false);
        put("readyReplicas", json!(ready), ready == 0);
        put("currentReplicas", json!(status_cur), status_cur == 0);
        put("updatedReplicas", json!(upd), upd == 0);
        put("availableReplicas", json!(available), false);
        put("currentRevision", json!(cur_rev), false);
        put("updateRevision", json!(upd_name), false);
        put("collisionCount", json!(collision), false);
        if let Some(updated) = with_status(set, status) {
            plan.actions.push(Action::update(
                res("apps", "statefulsets"),
                &updated,
                Some("status"),
            ));
        }

        // truncateHistory.
        let mut live: BTreeSet<&str> = [cur_name.as_str(), upd_name.as_str()].into();
        live.extend(pods.iter().map(|p| revision_of(p)));
        let history: Vec<&Value> = revs
            .iter()
            .copied()
            .filter(|r| !live.contains(object::name(r)))
            .collect();
        let limit = set["spec"]["revisionHistoryLimit"].as_i64().unwrap_or(10);
        if limit >= 0 && history.len() as i64 > limit {
            for r in &history[..history.len() - limit as usize] {
                if plan.revisions.insert(object::name(r).to_owned()) {
                    plan.actions
                        .push(Action::delete(cr_r, r, "Background", None));
                }
            }
        }
        wake
    }

    /// `updateStatefulSetAfterInvariantEstablished` (MaxUnavailableStatefulSet,
    /// on by default in 1.37). Returns how many current pods it deleted.
    fn roll(
        &self,
        s: &Sync<'_, '_>,
        slots: &[Slot<'_>],
        upd_name: &str,
        partition: i64,
        plan: &mut Plan,
    ) -> i64 {
        let parallel = s.set["spec"]["podManagementPolicy"] == "Parallel";
        let max = max_unavailable(s.set);
        let update_min = (partition.max(0) as usize).min(slots.len());
        let old = |p: &Value| revision_of(p) != upd_name;
        let mut unavailable = 0;
        let mut needing_update = 0;
        for slot in slots {
            let p = slot.get();
            if s.unavailable(p) {
                unavailable += 1;
                if parallel && old(p) && !object::is_deleting(p) {
                    needing_update += 1;
                }
            }
        }
        if unavailable >= max && needing_update == 0 {
            return 0;
        }
        let mut deleted = 0;
        if parallel {
            for slot in slots[update_min..].iter().rev() {
                let p = slot.get();
                if old(p)
                    && !is_available(p, s.min_ready, s.wall)
                    && !object::is_deleting(p)
                    && plan.delete_pod(slot)
                {
                    deleted += 1;
                }
            }
            let mut budget = max - unavailable;
            for slot in slots[update_min..].iter().rev() {
                if budget <= 0 {
                    break;
                }
                let p = slot.get();
                if old(p) && !s.unavailable(p) && plan.delete_pod(slot) {
                    budget -= 1;
                    deleted += 1;
                }
            }
            return deleted;
        }
        let to_delete = max - unavailable;
        for slot in slots[update_min..].iter().rev() {
            if deleted >= to_delete {
                break;
            }
            let p = slot.get();
            if old(p) && !object::is_deleting(p) && plan.delete_pod(slot) {
                deleted += 1;
            }
        }
        deleted
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use kubemu_api::{Api, HttpRequest};
    use kubemu_env_sim::SimEnv;

    use super::*;
    use crate::Manager;
    use crate::kubelet::Kubelet;

    const NODE: &str = "n1";
    const STS: &str = "/apis/apps/v1/namespaces/default/statefulsets";
    const PODS: &str = "/api/v1/namespaces/default/pods";
    const CRS: &str = "/apis/apps/v1/namespaces/default/controllerrevisions";

    /// Binds pending pods to the node: the scheduler's part, which lives
    /// in another crate.
    #[derive(Debug)]
    struct Binder;

    impl Controller for Binder {
        fn name(&self) -> &'static str {
            "binder"
        }

        fn reconcile(&mut self, view: View<'_>, _now: MonoTime) -> Vec<Action> {
            let pods_r = res("", "pods");
            view.list(pods_r, None)
                .into_iter()
                .filter(|p| p["spec"]["nodeName"].as_str().is_none_or(str::is_empty))
                .filter(|p| !object::is_deleting(p))
                .map(|p| {
                    let body = json!({"apiVersion": "v1", "kind": "Binding",
                        "metadata": {"name": object::name(p)},
                        "target": {"kind": "Node", "name": NODE}});
                    Action::post(
                        pods_r,
                        object::namespace(p),
                        object::name(p),
                        "binding",
                        &body,
                    )
                })
                .collect()
        }
    }

    struct T {
        sim: SimEnv,
        api: Api,
        m: Manager,
    }

    impl T {
        fn new() -> Self {
            let sim = SimEnv::new(7);
            let mut api = Api::new(sim.env.clone());
            api.add_cluster("c");
            let m = Manager::new(vec![
                Box::new(crate::serviceaccount::ServiceAccountController),
                Box::new(crate::rootca::RootCaPublisher),
                Box::new(StatefulSetController::new(sim.env.clone())),
                Box::new(crate::volume::VolumeController::new("/vols")),
                Box::new(Binder),
                Box::new(crate::nodeipam::NodeIpamController::new(
                    "10.244.0.0/24".parse().unwrap(),
                )),
                Box::new(Kubelet::sim(sim.env.clone(), NODE)),
            ]);
            Self { sim, api, m }
        }

        fn get(&mut self, path: &str) -> Value {
            let r = self
                .api
                .handle("c", &HttpRequest::new("GET", path))
                .response();
            assert_eq!(r.status, 200, "GET {path}");
            r.value().unwrap()
        }

        fn sts(&mut self) -> Value {
            self.get(&format!("{STS}/web"))
        }

        fn create(&mut self, body: Value) {
            let r = self
                .api
                .handle("c", &HttpRequest::new("POST", STS).json(&body));
            assert_eq!(r.status(), 201);
        }

        fn edit(&mut self, f: impl FnOnce(&mut Value)) {
            let mut s = self.sts();
            f(&mut s);
            let r = self.api.handle(
                "c",
                &HttpRequest::new("PUT", &format!("{STS}/web")).json(&s),
            );
            assert_eq!(r.status(), 200);
        }

        /// Pods by ordinal.
        fn pods(&mut self) -> Vec<Value> {
            let mut ps: Vec<Value> = self.get(PODS)["items"].as_array().unwrap().clone();
            ps.sort_by_key(ordinal);
            ps
        }

        /// One step of every controller, or, when nothing changed, time
        /// moved to the next wake-up. False when nothing is left to do:
        /// no wake-up within 10 minutes (the kubelet always has one, to
        /// refresh projected tokens every ~48 min, ADR 0020).
        fn tick(&mut self) -> bool {
            let r = self.m.step(&mut self.api, "c");
            if r.succeeded > 0 {
                return true;
            }
            let horizon = self.sim.env.clock.now().0 + 600_000_000_000;
            match r.next_wake.filter(|w| w.0 <= horizon) {
                Some(w) => {
                    let now = self.sim.env.clock.now().0;
                    self.sim
                        .clock
                        .advance(Duration::from_nanos(w.0.saturating_sub(now).max(1)));
                    true
                }
                None => false,
            }
        }

        /// Ticks until `done`, checking `invariant` after each.
        fn run(&mut self, mut invariant: impl FnMut(&mut T), done: impl Fn(&mut T) -> bool) {
            for _ in 0..500 {
                invariant(self);
                if done(self) {
                    return;
                }
                if !self.tick() {
                    break;
                }
            }
            assert!(done(self), "did not converge: {:#}", self.sts()["status"]);
        }
    }

    /// DST seed 88: a set deleted in the foreground recreated its
    /// ControllerRevision each time garbage collection deleted it, so it
    /// never went away.
    #[test]
    fn foreground_deletion_completes() {
        let mut t = T::new();
        t.m = Manager::new(vec![
            Box::new(crate::serviceaccount::ServiceAccountController),
            Box::new(crate::rootca::RootCaPublisher),
            Box::new(crate::gc::GarbageCollector::default()),
            Box::new(StatefulSetController::new(t.sim.env.clone())),
            Box::new(crate::volume::VolumeController::new("/vols")),
            Box::new(Binder),
            Box::new(crate::nodeipam::NodeIpamController::new(
                "10.244.0.0/24".parse().unwrap(),
            )),
            Box::new(Kubelet::sim(t.sim.env.clone(), NODE)),
        ]);
        t.create(sts(2, "Parallel"));
        t.run(|_| {}, all_ready(2));
        let opts = json!({"propagationPolicy": "Foreground"});
        let r = t.api.handle(
            "c",
            &HttpRequest::new("DELETE", &format!("{STS}/web")).json(&opts),
        );
        assert_eq!(r.status(), 200);
        let gone = |t: &mut T| {
            let sts = t
                .api
                .handle("c", &HttpRequest::new("GET", &format!("{STS}/web")));
            sts.status() == 404 && t.get(CRS)["items"] == json!([]) && t.pods().is_empty()
        };
        t.run(|_| {}, gone);
    }

    /// `persistentVolumeClaimRetentionPolicy`: a scaled-down pod owns its
    /// claims (`whenScaled: Delete`), so they go with it; with
    /// `whenDeleted: Retain` the rest outlive the set.
    #[test]
    fn claim_retention_policy() {
        let mut t = T::new();
        t.m = Manager::new(vec![
            Box::new(crate::serviceaccount::ServiceAccountController),
            Box::new(crate::rootca::RootCaPublisher),
            Box::new(crate::gc::GarbageCollector::default()),
            Box::new(StatefulSetController::new(t.sim.env.clone())),
            Box::new(crate::volume::VolumeController::new("/vols")),
            Box::new(Binder),
            Box::new(crate::nodeipam::NodeIpamController::new(
                "10.244.0.0/24".parse().unwrap(),
            )),
            Box::new(Kubelet::sim(t.sim.env.clone(), NODE)),
        ]);
        let mut s = sts(2, "Parallel");
        s["spec"]["persistentVolumeClaimRetentionPolicy"] =
            json!({"whenScaled": "Delete", "whenDeleted": "Retain"});
        s["spec"]["volumeClaimTemplates"] = json!([{
            "metadata": {"name": "data"},
            "spec": {"accessModes": ["ReadWriteOnce"], "resources": {"requests": {"storage": "1Gi"}}},
        }]);
        t.create(s);
        t.run(|_| {}, all_ready(2));
        const PVCS: &str = "/api/v1/namespaces/default/persistentvolumeclaims";
        let claims = |t: &mut T| -> Vec<String> {
            t.get(PVCS)["items"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|c| !object::is_deleting(c))
                .map(|c| object::name(c).to_owned())
                .collect()
        };
        assert_eq!(claims(&mut t), ["data-web-0", "data-web-1"]);
        let c0 = t.get(&format!("{PVCS}/data-web-0"));
        assert!(
            c0["metadata"]["ownerReferences"].is_null(),
            "in range: no owner"
        );

        t.edit(|s| s["spec"]["replicas"] = json!(1));
        t.run(
            |_| {},
            |t| t.pods().len() == 1 && claims(t) == ["data-web-0"],
        );

        let r = t
            .api
            .handle("c", &HttpRequest::new("DELETE", &format!("{STS}/web")));
        assert_eq!(r.status(), 200);
        t.run(|_| {}, |t| t.pods().is_empty());
        while t.tick() {}
        assert_eq!(claims(&mut t), ["data-web-0"], "whenDeleted: Retain");
    }

    fn sts(replicas: i64, policy: &str) -> Value {
        json!({
            "apiVersion": "apps/v1", "kind": "StatefulSet",
            "metadata": {"name": "web"},
            "spec": {
                "replicas": replicas,
                "serviceName": "web",
                "podManagementPolicy": policy,
                "selector": {"matchLabels": {"app": "web"}},
                "template": {
                    "metadata": {"labels": {"app": "web"}},
                    "spec": {"containers": [{"name": "c", "image": "nginx:1"}]},
                },
            },
        })
    }

    fn all_ready(n: usize) -> impl Fn(&mut T) -> bool {
        move |t: &mut T| {
            let ps = t.pods();
            ps.len() == n
                && ps.iter().all(running_and_ready)
                && t.sts()["status"]["readyReplicas"] == n
        }
    }

    fn names(ps: &[Value]) -> Vec<String> {
        ps.iter().map(|p| object::name(p).to_owned()).collect()
    }

    #[test]
    fn ordered_ready_creates_in_order_and_scales_down_from_the_top() {
        let mut t = T::new();
        t.create(sts(3, "OrderedReady"));
        t.m.step(&mut t.api, "c");
        assert_eq!(names(&t.pods()), ["web-0"], "one at a time");

        let mut seen = 0;
        t.run(
            |t| {
                let ps = t.pods();
                // web-i exists only once web-(i-1) is Running and Ready.
                for (i, p) in ps.iter().enumerate() {
                    assert_eq!(object::name(p), format!("web-{i}"));
                    if i + 1 < ps.len() {
                        assert!(
                            running_and_ready(p),
                            "{} before {} was ready",
                            object::name(&ps[i + 1]),
                            object::name(p)
                        );
                    }
                }
                seen = seen.max(ps.len());
            },
            all_ready(3),
        );
        assert_eq!(seen, 3);
        assert_eq!(t.m.step(&mut t.api, "c").requests, 0, "settled");
        let p = &t.pods()[1];
        assert_eq!(p["metadata"]["labels"][POD_NAME_LABEL], "web-1");
        assert_eq!(p["metadata"]["labels"][POD_INDEX_LABEL], "1");
        assert_eq!(p["spec"]["hostname"], "web-1");
        assert_eq!(p["spec"]["subdomain"], "web");
        let s = t.sts()["status"].clone();
        assert_eq!(s["replicas"], 3);
        assert_eq!(s["availableReplicas"], 3);
        assert_eq!(s["currentReplicas"], 3);
        assert_eq!(s["updatedReplicas"], 3);
        assert_eq!(s["currentRevision"], s["updateRevision"]);
        assert_eq!(p["metadata"]["labels"][REVISION_LABEL], s["updateRevision"]);
        let crs = t.get(CRS)["items"].as_array().unwrap().clone();
        assert_eq!(crs.len(), 1);
        assert_eq!(object::name(&crs[0]), s["updateRevision"]);
        assert_eq!(crs[0]["revision"], 1);

        t.edit(|s| s["spec"]["replicas"] = json!(1));
        t.run(
            |t| {
                let ps = t.pods();
                // web-1 goes only once web-2 is gone.
                if ps.len() == 3 {
                    assert!(!object::is_deleting(&ps[1]), "web-1 deleted before web-2");
                }
            },
            |t| t.pods().len() == 1 && t.sts()["status"]["replicas"] == 1,
        );
        assert_eq!(names(&t.pods()), ["web-0"]);
    }

    #[test]
    fn rolling_update_goes_from_the_highest_ordinal() {
        let mut t = T::new();
        t.create(sts(3, "OrderedReady"));
        t.run(|_| {}, all_ready(3));
        let old = t.sts()["status"]["currentRevision"].clone();

        t.edit(|s| s["spec"]["template"]["spec"]["containers"][0]["image"] = json!("nginx:2"));
        let mut order: Vec<String> = Vec::new();
        t.run(
            |t| {
                let upd = t.sts()["status"]["updateRevision"].clone();
                for p in t.pods() {
                    let n = object::name(&p).to_owned();
                    if p["metadata"]["labels"][REVISION_LABEL] == upd
                        && upd != old
                        && !order.contains(&n)
                    {
                        order.push(n);
                    }
                }
            },
            |t| {
                let s = t.sts()["status"].clone();
                s["updateRevision"] != old
                    && s["currentRevision"] == s["updateRevision"]
                    && s["updatedReplicas"] == 3
                    && s["readyReplicas"] == 3
            },
        );
        assert_eq!(order, ["web-2", "web-1", "web-0"]);
        let s = t.sts()["status"].clone();
        assert_eq!(s["currentReplicas"], 3);
        for p in t.pods() {
            assert_eq!(p["spec"]["containers"][0]["image"], "nginx:2");
            assert_eq!(p["metadata"]["labels"][REVISION_LABEL], s["updateRevision"]);
        }
        let crs = t.get(CRS)["items"].as_array().unwrap().clone();
        let mut revs: Vec<(i64, String)> = crs
            .iter()
            .map(|c| (c["revision"].as_i64().unwrap(), object::name(c).to_owned()))
            .collect();
        revs.sort();
        assert_eq!(
            revs,
            [
                (1, old.as_str().unwrap().to_owned()),
                (2, s["updateRevision"].as_str().unwrap().to_owned())
            ]
        );
    }

    #[test]
    fn partition_holds_lower_ordinals_back() {
        let mut t = T::new();
        let mut s = sts(3, "OrderedReady");
        s["spec"]["updateStrategy"] =
            json!({"type": "RollingUpdate", "rollingUpdate": {"partition": 2}});
        t.create(s);
        t.run(|_| {}, all_ready(3));
        let old = t.sts()["status"]["currentRevision"].clone();

        t.edit(|s| s["spec"]["template"]["spec"]["containers"][0]["image"] = json!("nginx:2"));
        t.run(
            |_| {},
            |t| {
                let s = t.sts()["status"].clone();
                s["updatedReplicas"] == 1 && s["readyReplicas"] == 3
            },
        );
        // Nothing more happens.
        while t.tick() {}
        let s = t.sts()["status"].clone();
        assert_eq!(s["currentRevision"], old);
        assert_ne!(s["updateRevision"], old);
        assert_eq!(s["currentReplicas"], 2);
        assert_eq!(s["updatedReplicas"], 1);
        let revs: Vec<Value> = t
            .pods()
            .iter()
            .map(|p| p["metadata"]["labels"][REVISION_LABEL].clone())
            .collect();
        assert_eq!(
            revs,
            [old.clone(), old.clone(), s["updateRevision"].clone()]
        );

        t.edit(|s| s["spec"]["updateStrategy"]["rollingUpdate"]["partition"] = json!(0));
        t.run(
            |_| {},
            |t| {
                let s = t.sts()["status"].clone();
                s["currentRevision"] == s["updateRevision"]
                    && s["updatedReplicas"] == 3
                    && s["readyReplicas"] == 3
            },
        );
    }

    #[test]
    fn parallel_with_ordinals_claims_and_history_limit() {
        let mut t = T::new();
        let mut s = sts(3, "Parallel");
        s["spec"]["ordinals"] = json!({"start": 5});
        s["spec"]["revisionHistoryLimit"] = json!(0);
        s["spec"]["volumeClaimTemplates"] = json!([{
            "metadata": {"name": "data"},
            "spec": {"accessModes": ["ReadWriteOnce"], "resources": {"requests": {"storage": "1Gi"}}},
        }]);
        t.create(s);
        t.m.step(&mut t.api, "c");
        assert_eq!(names(&t.pods()), ["web-5", "web-6", "web-7"], "all at once");
        let p = &t.pods()[0];
        assert_eq!(
            p["spec"]["volumes"][0],
            json!({"name": "data", "persistentVolumeClaim": {"claimName": "data-web-5"}})
        );
        t.run(|_| {}, all_ready(3));
        let claims = t.get("/api/v1/namespaces/default/persistentvolumeclaims");
        let bound: Vec<(&str, &str)> = claims["items"]
            .as_array()
            .unwrap()
            .iter()
            .map(|c| (object::name(c), c["status"]["phase"].as_str().unwrap_or("")))
            .collect();
        assert_eq!(
            bound,
            [
                ("data-web-5", "Bound"),
                ("data-web-6", "Bound"),
                ("data-web-7", "Bound")
            ]
        );

        t.edit(|s| s["spec"]["template"]["spec"]["containers"][0]["image"] = json!("nginx:2"));
        t.run(
            |_| {},
            |t| {
                let s = t.sts()["status"].clone();
                s["currentRevision"] == s["updateRevision"]
                    && s["updatedReplicas"] == 3
                    && s["readyReplicas"] == 3
            },
        );
        while t.tick() {}
        let crs = t.get(CRS)["items"].as_array().unwrap().clone();
        assert_eq!(
            names(&crs),
            [t.sts()["status"]["updateRevision"].as_str().unwrap()],
            "old revision truncated"
        );
    }
}
