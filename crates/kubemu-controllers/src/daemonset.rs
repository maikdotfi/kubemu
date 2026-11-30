//! The DaemonSet controller (upstream `pkg/controller/daemon`): one pod
//! per eligible Node.
//!
//! - A node is eligible when the template's `nodeName` (if any), its
//!   `nodeSelector` and required node affinity match it, and the pod
//!   tolerates its `NoSchedule`/`NoExecute` taints (with the tolerations
//!   every daemon pod gets). A pod stays on a node whose only untolerated
//!   taints are `NoSchedule`.
//! - Pods are created unbound, with node affinity `matchFields
//!   metadata.name In [node]` for the scheduler to honour, labelled with
//!   the `controller-revision-hash` and `pod-template-generation` of the
//!   current template.
//! - Each template is snapshotted in a ControllerRevision
//!   (`<ds>-<hash>`); old ones beyond `revisionHistoryLimit` that no pod
//!   uses are deleted. A name taken by a different revision bumps
//!   `status.collisionCount`.
//! - **RollingUpdate** replaces old pods within `maxUnavailable` (delete
//!   first) or `maxSurge` (new pod first, the old one deleted once the new
//!   one is available). **OnDelete** only creates pods where none run.
//! - Failed and succeeded daemon pods are deleted so they are recreated;
//!   extra pods on a node and pods on nodes no longer eligible are deleted.
//!
//! Upstream remembers what it asked for ("expectations"), creates in
//! slow-start batches and backs off recreating failed pods. Here every
//! round reads a consistent view taken after the last round's writes, so
//! none of that is needed. One write per object per round.

use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};

use kubemu_api::object;
use kubemu_api::strategy::DAEMONSET_TEMPLATE_GENERATION;
use kubemu_env::{Env, MonoTime};
use serde_json::{Value, json};

use crate::workload::{
    available_at, claim, controlled_by, controller_ref, earliest, is_available, is_ready,
    labels_of, pod_from_template, pods_prefix, template_hash, wall_secs, with_status,
};
use crate::{Action, Controller, View, res};

/// `apps.DefaultDaemonSetUniqueLabelKey`.
pub const HASH_LABEL: &str = "controller-revision-hash";
/// `extensions.DaemonSetTemplateGenerationKey`.
pub const GENERATION_LABEL: &str = "pod-template-generation";

#[derive(Debug)]
pub struct DaemonSetController {
    env: Env,
}

impl DaemonSetController {
    pub fn new(env: Env) -> Self {
        Self { env }
    }
}

/// What one DaemonSet's round writes, at most once per object.
#[derive(Default)]
struct Plan {
    actions: Vec<Action>,
    pods: BTreeSet<String>,
    revisions: BTreeSet<String>,
    /// Nodes a pod is created for this round.
    created_on: BTreeSet<String>,
}

impl Plan {
    fn write_pod(&mut self, pod: &Value, a: Action) {
        if self.pods.insert(object::name(pod).to_owned()) {
            self.actions.push(a);
        }
    }

    fn delete_pod(&mut self, pod: &Value) {
        self.write_pod(
            pod,
            Action::delete(res("", "pods"), pod, "Background", None),
        );
    }

    fn write_revision(&mut self, cr: &Value, a: Action) {
        if self.revisions.insert(object::name(cr).to_owned()) {
            self.actions.push(a);
        }
    }
}

/// One DaemonSet's round: what manage, rollingUpdate and the status share.
struct Ctx<'a> {
    ds: &'a Value,
    nodes: &'a [&'a Value],
    tols: Vec<Value>,
    hash: String,
    generation: Option<i64>,
    wall: u64,
    min_ready: i64,
}

/// The current revision, as `constructHistory` decides it.
enum History {
    Current(String),
    /// Blocked this round (a name collision or duplicates being merged).
    Wait,
}

fn str_or_empty(v: &Value) -> &str {
    v.as_str().unwrap_or("")
}

/// `GetTemplateGeneration`.
fn template_generation(ds: &Value) -> Option<i64> {
    ds["metadata"]["annotations"][DAEMONSET_TEMPLATE_GENERATION]
        .as_str()?
        .parse()
        .ok()
}

/// `intstr.GetScaledValueFromIntOrPercent`, rounding up.
fn scaled_up(v: &Value, total: i64) -> i64 {
    match v {
        Value::String(s) => {
            let p: i64 = s.trim_end_matches('%').parse().unwrap_or(0);
            (p * total + 99).div_euclid(100)
        }
        v => v.as_i64().unwrap_or(0),
    }
}

fn is_rolling(ds: &Value) -> bool {
    ds["spec"]["updateStrategy"]["type"] == "RollingUpdate"
}

/// `SurgeCount`.
fn surge_count(ds: &Value, n: i64) -> i64 {
    match ds["spec"]["updateStrategy"]["rollingUpdate"].get("maxSurge") {
        Some(v) if is_rolling(ds) && !v.is_null() => scaled_up(v, n),
        _ => 0,
    }
}

/// `UnavailableCount`.
fn unavailable_count(ds: &Value, n: i64) -> i64 {
    match ds["spec"]["updateStrategy"]["rollingUpdate"].get("maxUnavailable") {
        Some(v) if is_rolling(ds) => scaled_up(v, n),
        _ => 0,
    }
}

/// `AllowsSurge`.
fn allows_surge(ds: &Value) -> bool {
    surge_count(ds, 1) > 0
}

fn assigned(pod: &Value) -> bool {
    !str_or_empty(&pod["spec"]["nodeName"]).is_empty()
}

/// `podByCreationTimestampAndPhase`: assigned first, then oldest.
fn by_assigned_creation(a: &&Value, b: &&Value) -> Ordering {
    let created = |p: &Value| str_or_empty(&p["metadata"]["creationTimestamp"]).to_owned();
    assigned(b)
        .cmp(&assigned(a))
        .then_with(|| created(a).cmp(&created(b)))
        .then_with(|| object::name(a).cmp(object::name(b)))
}

/// `IsPodUpdated`.
fn is_updated(pod: &Value, hash: &str, generation: Option<i64>) -> bool {
    let l = &pod["metadata"]["labels"];
    let by_gen = generation.is_some_and(|g| l[GENERATION_LABEL].as_str() == Some(&g.to_string()));
    let by_hash = !hash.is_empty() && l[HASH_LABEL].as_str() == Some(hash);
    by_hash || by_gen
}

/// `GetTargetNodeName`: `spec.nodeName`, or the node the pod's
/// `metadata.name` node affinity names.
fn target_node(pod: &Value) -> Option<&str> {
    let n = str_or_empty(&pod["spec"]["nodeName"]);
    if !n.is_empty() {
        return Some(n);
    }
    pod["spec"]["affinity"]["nodeAffinity"]["requiredDuringSchedulingIgnoredDuringExecution"]
        ["nodeSelectorTerms"]
        .as_array()?
        .iter()
        .flat_map(|t| t["matchFields"].as_array().into_iter().flatten())
        .find(|e| e["key"] == "metadata.name" && e["operator"] == "In")
        .and_then(|e| match e["values"].as_array() {
            Some(vs) if vs.len() == 1 => vs[0].as_str(),
            _ => None,
        })
}

/// `ReplaceDaemonSetPodNodeNameNodeAffinity`.
fn set_node_affinity(spec: &mut Value, node: &str) {
    let term =
        json!({"matchFields": [{"key": "metadata.name", "operator": "In", "values": [node]}]});
    let req =
        &mut spec["affinity"]["nodeAffinity"]["requiredDuringSchedulingIgnoredDuringExecution"];
    if req.is_object() {
        req["nodeSelectorTerms"] = json!([term]);
    } else {
        *req = json!({"nodeSelectorTerms": [term]});
    }
}

/// `AddOrUpdateDaemonPodTolerations`: the tolerations of `spec` with
/// those every daemon pod gets.
fn daemon_tolerations(spec: &Value) -> Vec<Value> {
    let mut tols: Vec<Value> = spec["tolerations"].as_array().cloned().unwrap_or_default();
    let mut add = |key: &str, effect: &str| {
        let t = json!({"key": key, "operator": "Exists", "effect": effect});
        // AddOrUpdateTolerationInPodSpec: one with the same key,
        // operator, value and effect is replaced.
        let same = |x: &Value| {
            ["key", "operator", "value", "effect"]
                .iter()
                .all(|k| str_or_empty(&x[*k]) == str_or_empty(&t[*k]))
        };
        match tols.iter_mut().find(|x| same(x)) {
            Some(x) => *x = t,
            None => tols.push(t),
        }
    };
    add("node.kubernetes.io/not-ready", "NoExecute");
    add("node.kubernetes.io/unreachable", "NoExecute");
    add("node.kubernetes.io/disk-pressure", "NoSchedule");
    add("node.kubernetes.io/memory-pressure", "NoSchedule");
    add("node.kubernetes.io/pid-pressure", "NoSchedule");
    add("node.kubernetes.io/unschedulable", "NoSchedule");
    if spec["hostNetwork"] == true {
        add("node.kubernetes.io/network-unavailable", "NoSchedule");
    }
    tols
}

/// `Toleration.ToleratesTaint`.
fn tolerates(tols: &[Value], taint: &Value) -> bool {
    tols.iter().any(|t| {
        let effect = str_or_empty(&t["effect"]);
        if !effect.is_empty() && effect != str_or_empty(&taint["effect"]) {
            return false;
        }
        let key = str_or_empty(&t["key"]);
        let op = t["operator"].as_str().unwrap_or("Equal");
        if key.is_empty() {
            return op == "Exists";
        }
        if key != str_or_empty(&taint["key"]) {
            return false;
        }
        match op {
            "Exists" => true,
            "Equal" | "" => str_or_empty(&t["value"]) == str_or_empty(&taint["value"]),
            _ => false,
        }
    })
}

/// A `NodeSelectorRequirement` against a value (`None`: absent).
fn requirement_matches(req: &Value, value: Option<&str>) -> bool {
    let values: Vec<&str> = req["values"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect();
    let int = |s: &str| s.parse::<i64>().ok();
    match str_or_empty(&req["operator"]) {
        "In" => value.is_some_and(|v| values.contains(&v)),
        "NotIn" => value.is_none_or(|v| !values.contains(&v)),
        "Exists" => value.is_some(),
        "DoesNotExist" => value.is_none(),
        "Gt" | "Lt" if values.len() == 1 => match (value.and_then(int), int(values[0])) {
            (Some(v), Some(want)) if req["operator"] == "Gt" => v > want,
            (Some(v), Some(want)) => v < want,
            _ => false,
        },
        _ => false,
    }
}

/// `nodeaffinity.RequiredNodeAffinity.Match`: the `nodeSelector` and the
/// required node affinity terms (ORed; an empty term matches nothing).
/// The scheduler's NodeAffinity filter uses it too.
pub fn node_matches(spec: &Value, node: &Value) -> bool {
    let labels = labels_of(node);
    let label = |k: &str| labels.and_then(|l| l.get(k)).and_then(Value::as_str);
    let by_selector = spec["nodeSelector"]
        .as_object()
        .into_iter()
        .flatten()
        .all(|(k, v)| label(k) == v.as_str());
    let req = &spec["affinity"]["nodeAffinity"]["requiredDuringSchedulingIgnoredDuringExecution"];
    let by_affinity = !req.is_object()
        || req["nodeSelectorTerms"]
            .as_array()
            .into_iter()
            .flatten()
            .any(|term| {
                let exprs = term["matchExpressions"].as_array().map_or(&[][..], |v| v);
                let fields = term["matchFields"].as_array().map_or(&[][..], |v| v);
                (!exprs.is_empty() || !fields.is_empty())
                    && exprs
                        .iter()
                        .all(|e| requirement_matches(e, label(str_or_empty(&e["key"]))))
                    && fields.iter().all(|e| {
                        e["key"] == "metadata.name"
                            && requirement_matches(e, Some(object::name(node)))
                    })
            });
    by_selector && by_affinity
}

/// `nodeShouldRunDaemonPod`: (should run, should continue running).
fn should_run(ds: &Value, node: &Value, tols: &[Value]) -> (bool, bool) {
    let spec = &ds["spec"]["template"]["spec"];
    let pinned = str_or_empty(&spec["nodeName"]);
    if !pinned.is_empty() && pinned != object::name(node) {
        return (false, false);
    }
    if !node_matches(spec, node) {
        return (false, false);
    }
    let untolerated = |effects: &[&str]| {
        node["spec"]["taints"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|t| effects.contains(&str_or_empty(&t["effect"])))
            .any(|t| !tolerates(tols, t))
    };
    if untolerated(&["NoSchedule", "NoExecute"]) {
        return (false, !untolerated(&["NoExecute"]));
    }
    (true, true)
}

/// `getPatch`: what a ControllerRevision of the DaemonSet stores.
fn revision_data(ds: &Value) -> Value {
    let mut t = ds["spec"]["template"].clone();
    t["$patch"] = json!("replace");
    json!({"spec": {"template": t}})
}

fn revision_of(cr: &Value) -> i64 {
    cr["revision"].as_i64().unwrap_or(0)
}

fn revision_hash(cr: &Value) -> &str {
    cr["metadata"]["labels"][HASH_LABEL]
        .as_str()
        .unwrap_or_else(|| object::name(cr))
}

/// `findUpdatedPodsOnNode`: (new, old), or `None` when a node has more
/// than one of either.
fn updated_on_node<'a>(
    pods: &[&'a Value],
    hash: &str,
    generation: Option<i64>,
) -> Option<(Option<&'a Value>, Option<&'a Value>)> {
    let (mut new, mut old) = (None, None);
    for p in pods.iter().filter(|p| !object::is_deleting(p)) {
        let slot = if is_updated(p, hash, generation) {
            &mut new
        } else {
            &mut old
        };
        if slot.is_some() {
            return None;
        }
        *slot = Some(*p);
    }
    Some((new, old))
}

impl Controller for DaemonSetController {
    fn name(&self) -> &'static str {
        "daemonset"
    }

    fn reconcile(&mut self, view: View<'_>, now: MonoTime) -> Vec<Action> {
        let nodes = view.list(res("", "nodes"), None);
        let mut actions = Vec::new();
        let mut wake = None;
        for ds in view.list(res("apps", "daemonsets"), None) {
            let (a, w) = self.sync(view, ds, &nodes, now);
            actions.extend(a);
            wake = earliest(wake, w);
        }
        actions.extend(wake.map(Action::RequeueAt));
        actions
    }
}

impl DaemonSetController {
    /// `syncDaemonSet` of one DaemonSet.
    fn sync(
        &self,
        view: View<'_>,
        ds: &Value,
        nodes: &[&Value],
        now: MonoTime,
    ) -> (Vec<Action>, Option<MonoTime>) {
        let ds_r = res("apps", "daemonsets");
        let cr_r = res("apps", "controllerrevisions");
        let pods_r = res("", "pods");
        let selector = &ds["spec"]["selector"];
        let selects_all = ["matchLabels", "matchExpressions"].iter().all(|k| {
            selector[*k].is_null()
                || selector[*k].as_object().is_some_and(|m| m.is_empty())
                || selector[*k].as_array().is_some_and(|a| a.is_empty())
        });
        if object::is_deleting(ds) || selects_all {
            return (Vec::new(), None);
        }
        let ns = object::namespace(ds);
        let uid = object::uid(ds).unwrap_or("");
        let mut plan = Plan::default();

        let all_crs = view.list(cr_r, Some(ns));
        let crs = claim(ds, ds_r, selector, all_crs.iter().copied(), cr_r);
        plan.actions.extend(crs.actions);
        plan.revisions.extend(
            crs.owned
                .iter()
                .filter(|c| !controlled_by(c, uid))
                .map(|c| object::name(c).to_owned()),
        );
        let pods = claim(
            ds,
            ds_r,
            selector,
            view.list(pods_r, Some(ns)).into_iter(),
            pods_r,
        );
        plan.actions.extend(pods.actions);
        plan.pods.extend(
            pods.owned
                .iter()
                .filter(|p| !controlled_by(p, uid))
                .map(|p| object::name(p).to_owned()),
        );

        let mut status = ds["status"].clone();
        if !status.is_object() {
            status = json!({});
        }
        let hash = match self.history(
            ds,
            &crs.owned,
            &all_crs,
            &pods.owned,
            &mut plan,
            &mut status,
        ) {
            History::Current(h) => h,
            History::Wait => {
                if let Some(updated) = with_status(ds, status) {
                    plan.actions
                        .push(Action::update(ds_r, &updated, Some("status")));
                }
                return (plan.actions, None);
            }
        };

        let ctx = Ctx {
            ds,
            nodes,
            tols: daemon_tolerations(&ds["spec"]["template"]["spec"]),
            hash,
            generation: template_generation(ds),
            wall: wall_secs(&self.env),
            min_ready: ds["spec"]["minReadySeconds"].as_i64().unwrap_or(0),
        };
        // getNodesToDaemonPods (without deleted terminal pods).
        let mut by_node: BTreeMap<&str, Vec<&Value>> = BTreeMap::new();
        for p in &pods.owned {
            if crate::workload::is_terminal(p) && object::is_deleting(p) {
                continue;
            }
            if let Some(n) = target_node(p) {
                by_node.entry(n).or_default().push(p);
            }
        }
        ctx.manage(&by_node, &mut plan);
        if is_rolling(ds) {
            ctx.rolling_update(&by_node, &mut plan);
        }
        cleanup_history(ds, &crs.owned, &pods.owned, &mut plan);

        // updateDaemonSetStatus.
        let (mut desired, mut current, mut misscheduled) = (0, 0, 0);
        let (mut ready, mut available, mut updated) = (0, 0, 0);
        for node in nodes {
            let (run, _) = should_run(ds, node, &ctx.tols);
            let mut on = by_node.get(object::name(node)).cloned().unwrap_or_default();
            if !run {
                misscheduled += i64::from(!on.is_empty());
                continue;
            }
            desired += 1;
            if on.is_empty() {
                continue;
            }
            current += 1;
            on.sort_by(by_assigned_creation);
            let pod = on[0];
            if is_ready(pod) {
                ready += 1;
                available += i64::from(ctx.available(pod));
            }
            updated += i64::from(is_updated(pod, &ctx.hash, ctx.generation));
        }
        status["desiredNumberScheduled"] = json!(desired);
        status["currentNumberScheduled"] = json!(current);
        status["numberMisscheduled"] = json!(misscheduled);
        status["numberReady"] = json!(ready);
        status["numberAvailable"] = json!(available);
        status["numberUnavailable"] = json!(desired - available);
        status["updatedNumberScheduled"] = json!(updated);
        status["observedGeneration"] = ds["metadata"]["generation"].clone();
        if let Some(u) = with_status(ds, status) {
            plan.actions.push(Action::update(ds_r, &u, Some("status")));
        }
        let mut wake = None;
        for p in &pods.owned {
            if !ctx.available(p) {
                wake = earliest(wake, available_at(p, ctx.min_ready, &self.env, now));
            }
        }
        (plan.actions, wake)
    }

    /// `constructHistory`: the current revision's hash, creating its
    /// ControllerRevision when none matches the template.
    fn history(
        &self,
        ds: &Value,
        owned: &[&Value],
        all: &[&Value],
        pods: &[&Value],
        plan: &mut Plan,
        status: &mut Value,
    ) -> History {
        let cr_r = res("apps", "controllerrevisions");
        let data = revision_data(ds);
        for cr in owned {
            if cr["metadata"]["labels"][HASH_LABEL].is_null() {
                let mut c = (*cr).clone();
                c["metadata"]["labels"][HASH_LABEL] = json!(object::name(cr));
                plan.write_revision(cr, Action::update(cr_r, &c, None));
            }
        }
        let (cur, old): (Vec<&Value>, Vec<&Value>) =
            owned.iter().copied().partition(|c| c["data"] == data);
        let next = old.iter().map(|c| revision_of(c)).max().unwrap_or(0) + 1;
        let keep = match cur.len() {
            0 => {
                let collision = ds["status"]["collisionCount"].as_i64();
                let hash = template_hash(&ds["spec"]["template"], collision);
                let name = format!("{}-{hash}", object::name(ds));
                if let Some(existing) = all.iter().find(|c| object::name(c) == name) {
                    if existing["data"] == data {
                        return History::Current(revision_hash(existing).to_owned());
                    }
                    status["collisionCount"] = json!(collision.unwrap_or(0) + 1);
                    return History::Wait;
                }
                let mut labels = ds["spec"]["template"]["metadata"]["labels"].clone();
                labels[HASH_LABEL] = json!(hash);
                let mut meta = json!({
                    "name": name,
                    "namespace": object::namespace(ds),
                    "labels": labels,
                    "ownerReferences": [controller_ref(ds, res("apps", "daemonsets"))],
                });
                if let Some(a) = ds["metadata"].get("annotations") {
                    meta["annotations"] = a.clone();
                }
                let cr = json!({
                    "apiVersion": "apps/v1",
                    "kind": "ControllerRevision",
                    "metadata": meta,
                    "data": data,
                    "revision": next,
                });
                plan.actions
                    .push(Action::create(cr_r, object::namespace(ds), &cr));
                return History::Current(hash);
            }
            1 => cur[0],
            _ => {
                // dedupCurHistories: keep the highest revision, move pods
                // to its hash, delete the others; carry on next round.
                let keep = cur
                    .iter()
                    .copied()
                    .reduce(|k, c| {
                        if revision_of(c) >= revision_of(k) {
                            c
                        } else {
                            k
                        }
                    })
                    .expect("several");
                let hash = revision_hash(keep);
                for p in pods {
                    if p["metadata"]["labels"][HASH_LABEL].as_str() != Some(hash) {
                        let mut q = (*p).clone();
                        q["metadata"]["labels"][HASH_LABEL] = json!(hash);
                        plan.write_pod(p, Action::update(res("", "pods"), &q, None));
                    }
                }
                for c in cur.iter().filter(|c| object::name(c) != object::name(keep)) {
                    plan.write_revision(c, Action::delete(cr_r, c, "Background", None));
                }
                return History::Wait;
            }
        };
        if revision_of(keep) < next {
            let mut c = keep.clone();
            c["revision"] = json!(next);
            if c["metadata"]["labels"][HASH_LABEL].is_null() {
                c["metadata"]["labels"][HASH_LABEL] = json!(object::name(keep));
            }
            plan.write_revision(keep, Action::update(cr_r, &c, None));
        }
        History::Current(revision_hash(keep).to_owned())
    }
}

impl Ctx<'_> {
    fn available(&self, pod: &Value) -> bool {
        is_available(pod, self.min_ready, self.wall)
    }

    /// `manage`: create missing daemon pods, delete failed, surplus and
    /// misplaced ones.
    fn manage(&self, by_node: &BTreeMap<&str, Vec<&Value>>, plan: &mut Plan) {
        let (ds, nodes, tols, hash) = (self.ds, self.nodes, &self.tols[..], &self.hash[..]);
        let mut need: Vec<&str> = Vec::new();
        let mut delete: Vec<&Value> = Vec::new();
        for node in nodes {
            let name = object::name(node);
            let (run, keep) = should_run(ds, node, tols);
            let on = by_node.get(name);
            match on {
                None if run => need.push(name),
                Some(on) if keep => {
                    // podsShouldBeOnNode. Failed pods are deleted at once
                    // (upstream backs off per node).
                    let mut running: Vec<&Value> = Vec::new();
                    for p in on.iter().filter(|p| !object::is_deleting(p)) {
                        match p["status"]["phase"].as_str() {
                            Some("Failed" | "Succeeded") => delete.push(p),
                            _ => running.push(p),
                        }
                    }
                    running.sort_by(by_assigned_creation);
                    if !allows_surge(ds) {
                        delete.extend(running.iter().skip(1));
                        continue;
                    }
                    if running.len() <= 1 {
                        if running.is_empty() && run {
                            need.push(name);
                        }
                        continue;
                    }
                    let (mut oldest_new, mut oldest_old) = (None, None);
                    for p in running {
                        let slot = if p["metadata"]["labels"][HASH_LABEL].as_str() == Some(hash) {
                            &mut oldest_new
                        } else {
                            &mut oldest_old
                        };
                        if slot.is_none() {
                            *slot = Some(p);
                        } else {
                            delete.push(p);
                        }
                    }
                    if let (Some(n), Some(o)) = (oldest_new, oldest_old)
                        && (!is_ready(o) || self.available(n))
                    {
                        delete.push(o);
                    }
                }
                Some(on) if !keep => {
                    delete.extend(on.iter().filter(|p| !object::is_deleting(p)));
                }
                _ => {}
            }
        }
        // getUnscheduledPodsWithoutNode.
        let names: BTreeSet<&str> = nodes.iter().map(|n| object::name(n)).collect();
        for (n, on) in by_node {
            if !names.contains(n) {
                delete.extend(on.iter().filter(|p| !assigned(p)));
            }
        }
        self.sync_nodes(&delete, &need, plan);
    }

    /// `syncNodes`.
    fn sync_nodes(&self, delete: &[&Value], need: &[&str], plan: &mut Plan) {
        let (ds, hash, generation) = (self.ds, &self.hash[..], self.generation);
        let pods_r = res("", "pods");
        for node in need {
            if !plan.created_on.insert((*node).to_owned()) {
                continue;
            }
            // CreatePodTemplate, then the node affinity.
            let mut t = ds["spec"]["template"].clone();
            t["spec"]["tolerations"] = json!(daemon_tolerations(&t["spec"]));
            if let Some(g) = generation {
                t["metadata"]["labels"][GENERATION_LABEL] = json!(g.to_string());
            }
            if !hash.is_empty() {
                t["metadata"]["labels"][HASH_LABEL] = json!(hash);
            }
            set_node_affinity(&mut t["spec"], node);
            let pod = pod_from_template(
                &t,
                None,
                &pods_prefix(ds),
                controller_ref(ds, res("apps", "daemonsets")),
            );
            plan.actions
                .push(Action::create(pods_r, object::namespace(ds), &pod));
        }
        for p in delete {
            plan.delete_pod(p);
        }
    }

    /// `rollingUpdate`.
    fn rolling_update(&self, by_node: &BTreeMap<&str, Vec<&Value>>, plan: &mut Plan) {
        let (ds, nodes, tols) = (self.ds, self.nodes, &self.tols[..]);
        let (hash, generation) = (&self.hash[..], self.generation);
        let avail = |p: &Value| self.available(p);
        // updatedDesiredNodeCounts.
        let mut by_node = by_node.clone();
        let mut desired = 0;
        for node in nodes {
            if should_run(ds, node, tols).0 {
                desired += 1;
                by_node.entry(object::name(node)).or_default();
            }
        }
        let max_surge = surge_count(ds, desired);
        let mut max_unavailable = unavailable_count(ds, desired);
        if desired > 0 && max_unavailable == 0 && max_surge == 0 {
            max_unavailable = 1;
        }
        let node_runs = |name: &str| {
            nodes
                .iter()
                .find(|n| object::name(n) == name)
                .is_some_and(|n| should_run(ds, n, tols).0)
        };

        if max_surge == 0 {
            let mut unavailable = 0;
            let mut allowed: Vec<&Value> = Vec::new();
            let mut candidates: Vec<&Value> = Vec::new();
            for on in by_node.values() {
                let Some((new, old)) = updated_on_node(on, hash, generation) else {
                    unavailable += 1;
                    continue;
                };
                match (new, old) {
                    (None, None) | (Some(_), Some(_)) => unavailable += 1,
                    (Some(n), None) => unavailable += i64::from(!avail(n)),
                    (None, Some(o)) => {
                        if !avail(o) {
                            allowed.push(o);
                            unavailable += 1;
                        } else if unavailable < max_unavailable {
                            candidates.push(o);
                        }
                    }
                }
            }
            let remaining = (max_unavailable - unavailable).clamp(0, candidates.len() as i64);
            allowed.extend(candidates.into_iter().take(remaining as usize));
            self.sync_nodes(&allowed, &[], plan);
            return;
        }

        let mut delete: Vec<&Value> = Vec::new();
        let mut should_not_run: Vec<&Value> = Vec::new();
        let mut candidates: Vec<&str> = Vec::new();
        let mut allowed: Vec<&str> = Vec::new();
        let (mut surge, mut available) = (0, 0);
        for (name, on) in &by_node {
            let Some((new, old)) = updated_on_node(on, hash, generation) else {
                surge += 1;
                continue;
            };
            if let Some(p) = old.or(new) {
                available += i64::from(avail(p));
            }
            match (new, old) {
                (_, None) => {}
                (None, Some(o)) if !avail(o) => {
                    if node_runs(name) {
                        allowed.push(name);
                    } else {
                        delete.push(o);
                    }
                }
                (None, Some(o)) => {
                    if !node_runs(name) {
                        should_not_run.push(o);
                    } else if surge < max_surge {
                        candidates.push(name);
                    }
                }
                (Some(n), Some(o)) => {
                    if avail(n) {
                        delete.push(o);
                    } else {
                        surge += 1;
                    }
                }
            }
        }
        let deletable = (available - desired).clamp(0, should_not_run.len() as i64);
        delete.extend(should_not_run.into_iter().take(deletable as usize));
        let remaining = (max_surge - surge).clamp(0, candidates.len() as i64);
        allowed.extend(candidates.into_iter().take(remaining as usize));
        self.sync_nodes(&delete, &allowed, plan);
    }
}

/// `cleanupHistory`: old revisions beyond `revisionHistoryLimit`, lowest
/// first, unless a pod still carries their hash.
fn cleanup_history(ds: &Value, owned: &[&Value], pods: &[&Value], plan: &mut Plan) {
    let data = revision_data(ds);
    let mut old: Vec<&Value> = owned
        .iter()
        .copied()
        .filter(|c| c["data"] != data)
        .collect();
    let limit = ds["spec"]["revisionHistoryLimit"].as_i64().unwrap_or(10);
    let mut to_kill = old.len() as i64 - limit;
    if to_kill <= 0 {
        return;
    }
    let live: BTreeSet<&str> = pods
        .iter()
        .filter(|p| target_node(p).is_some())
        .filter_map(|p| p["metadata"]["labels"][HASH_LABEL].as_str())
        .filter(|h| !h.is_empty())
        .collect();
    old.sort_by(|a, b| {
        revision_of(a)
            .cmp(&revision_of(b))
            .then_with(|| object::name(a).cmp(object::name(b)))
    });
    for cr in old {
        if to_kill <= 0 {
            break;
        }
        if live.contains(revision_hash(cr)) {
            continue;
        }
        plan.write_revision(
            cr,
            Action::delete(res("apps", "controllerrevisions"), cr, "Background", None),
        );
        to_kill -= 1;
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

    /// Binds each unbound pod to the node its `metadata.name` node
    /// affinity names, as the real scheduler would (kubemu-scheduler
    /// depends on this crate, so it cannot be used here).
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
                .filter(|p| !assigned(p) && !object::is_deleting(p))
                .filter_map(|p| {
                    let node = target_node(p)?;
                    let (ns, name) = (object::namespace(p), object::name(p));
                    let binding = json!({
                        "apiVersion": "v1",
                        "kind": "Binding",
                        "metadata": {"name": name, "namespace": ns},
                        "target": {"apiVersion": "v1", "kind": "Node", "name": node},
                    });
                    Some(Action::post(pods_r, ns, name, "binding", &binding))
                })
                .collect()
        }
    }

    const DS: &str = "/apis/apps/v1/namespaces/default/daemonsets";
    const PODS: &str = "/api/v1/namespaces/default/pods";
    const CRS: &str = "/apis/apps/v1/namespaces/default/controllerrevisions";

    struct Cluster {
        sim: SimEnv,
        api: Api,
        m: Manager,
    }

    impl Cluster {
        /// Two nodes, `n1` and `n2`.
        fn new() -> Self {
            let sim = SimEnv::new(7);
            let mut api = Api::new(sim.env.clone());
            api.add_cluster("c");
            let cidr = api.network("c").unwrap().pod_cidr;
            let m = Manager::new(vec![
                Box::new(crate::serviceaccount::ServiceAccountController),
                Box::new(crate::rootca::RootCaPublisher),
                Box::new(crate::nodeipam::NodeIpamController::new(cidr)),
                Box::new(Kubelet::sim(sim.env.clone(), "n1")),
                Box::new(Kubelet::sim(sim.env.clone(), "n2")),
                Box::new(Binder),
                Box::new(DaemonSetController::new(sim.env.clone())),
            ]);
            let mut c = Self { sim, api, m };
            c.m.settle(&mut c.api, "c", 5);
            c
        }

        fn send(&mut self, req: HttpRequest) -> (u16, Value) {
            let r = self.api.handle("c", &req).response();
            (r.status, r.value().unwrap_or(Value::Null))
        }

        fn get(&mut self, path: &str) -> Value {
            let (s, v) = self.send(HttpRequest::new("GET", path));
            assert_eq!(s, 200, "GET {path}: {v}");
            v
        }

        fn patch(&mut self, path: &str, body: Value) {
            let req = HttpRequest::new("PATCH", path)
                .json(&body)
                .with_content_type("application/merge-patch+json");
            let (s, v) = self.send(req);
            assert_eq!(s, 200, "PATCH {path}: {v}");
        }

        fn create_ds(&mut self, spec_extra: Value) {
            let mut ds = json!({
                "apiVersion": "apps/v1",
                "kind": "DaemonSet",
                "metadata": {"name": "agent"},
                "spec": {
                    "selector": {"matchLabels": {"app": "agent"}},
                    "template": {
                        "metadata": {"labels": {"app": "agent"}},
                        "spec": {"containers": [{"name": "c", "image": "busybox:1"}]},
                    },
                },
            });
            if let Some(extra) = spec_extra.as_object() {
                for (k, v) in extra {
                    ds["spec"]["template"]["spec"][k] = v.clone();
                }
            }
            let (s, v) = self.send(HttpRequest::new("POST", DS).json(&ds));
            assert_eq!(s, 201, "{v}");
        }

        fn status(&mut self) -> Value {
            self.get(&format!("{DS}/agent"))["status"].clone()
        }

        /// Live (not deleting) pods, by name.
        fn pods(&mut self) -> Vec<Value> {
            let list = self.get(PODS);
            list["items"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|p| !object::is_deleting(p))
                .cloned()
                .collect()
        }

        fn nodes_of(pods: &[Value]) -> Vec<String> {
            let mut n: Vec<String> = pods
                .iter()
                .map(|p| str_or_empty(&p["spec"]["nodeName"]).to_owned())
                .collect();
            n.sort();
            n
        }

        /// Runs rounds, advancing the clock to each wake-up, until `done`
        /// holds; `each` sees the cluster after every settle.
        fn run_until(
            &mut self,
            mut done: impl FnMut(&mut Self) -> bool,
            mut each: impl FnMut(&mut Self),
        ) {
            for _ in 0..200 {
                let r = self.m.step(&mut self.api, "c");
                each(self);
                if r.succeeded == 0 && done(self) {
                    return;
                }
                if r.succeeded == 0 {
                    let now = self.sim.env.clock.now();
                    let by = match self.m.next_wake() {
                        Some(w) if w > now => Duration::from_nanos(w.0 - now.0),
                        _ => Duration::from_secs(1),
                    };
                    self.sim.clock.advance(by);
                }
            }
            panic!("not done: status {}", self.status());
        }

        fn wait_settled(&mut self, desired: i64) {
            self.run_until(
                |c| {
                    let s = c.status();
                    s["desiredNumberScheduled"] == desired
                        && s["numberAvailable"] == desired
                        && s["updatedNumberScheduled"] == desired
                        && s["numberMisscheduled"] == 0
                        && s["observedGeneration"]
                            == c.get(&format!("{DS}/agent"))["metadata"]["generation"]
                },
                |_| {},
            );
        }
    }

    #[test]
    fn one_pod_per_node_and_rolling_update() {
        let mut c = Cluster::new();
        c.create_ds(json!({}));
        c.wait_settled(2);
        let pods = c.pods();
        assert_eq!(Cluster::nodes_of(&pods), ["n1", "n2"]);
        let s = c.status();
        assert_eq!(
            (
                &s["currentNumberScheduled"],
                &s["numberReady"],
                &s["numberUnavailable"]
            ),
            (&json!(2), &json!(2), &json!(0))
        );
        let crs = c.get(CRS)["items"].as_array().unwrap().clone();
        assert_eq!(crs.len(), 1);
        let hash = crs[0]["metadata"]["labels"][HASH_LABEL].clone();
        assert_eq!(crs[0]["revision"], 1);
        for p in &pods {
            assert_eq!(p["metadata"]["labels"][HASH_LABEL], hash);
            assert_eq!(p["metadata"]["labels"][GENERATION_LABEL], "1");
            assert_eq!(p["metadata"]["ownerReferences"][0]["kind"], "DaemonSet");
            let node = str_or_empty(&p["spec"]["nodeName"]);
            assert_eq!(
                target_node(&json!({"spec": {"affinity": p["spec"]["affinity"]}})),
                Some(node)
            );
            let tols = p["spec"]["tolerations"].as_array().unwrap();
            assert!(tols.iter().any(
                |t| t["key"] == "node.kubernetes.io/unreachable" && t["effect"] == "NoExecute"
            ));
        }

        // A template change rolls the pods, one node at a time
        // (maxUnavailable 1).
        c.patch(
            &format!("{DS}/agent"),
            json!({"spec": {"template": {"spec": {"containers": [{"name": "c", "image": "busybox:2"}]}}}}),
        );
        let mut min_old_or_new_running = usize::MAX;
        c.run_until(
            |c| {
                let s = c.status();
                s["updatedNumberScheduled"] == 2
                    && s["numberAvailable"] == 2
                    && s["observedGeneration"] == 2
            },
            |c| {
                let running = c.pods().iter().filter(|p| is_ready(p)).count();
                min_old_or_new_running = min_old_or_new_running.min(running);
            },
        );
        assert!(min_old_or_new_running >= 1, "never both nodes down at once");
        let pods = c.pods();
        assert_eq!(Cluster::nodes_of(&pods), ["n1", "n2"]);
        for p in &pods {
            assert_eq!(p["spec"]["containers"][0]["image"], "busybox:2");
            assert_eq!(p["metadata"]["labels"][GENERATION_LABEL], "2");
        }
        let mut revs: Vec<Value> = c.get(CRS)["items"]
            .as_array()
            .unwrap()
            .iter()
            .map(|cr| cr["revision"].clone())
            .collect();
        revs.sort_by_key(|r| r.as_i64());
        assert_eq!(revs, [json!(1), json!(2)]);

        // revisionHistoryLimit 0: the unused old revision goes.
        c.patch(
            &format!("{DS}/agent"),
            json!({"spec": {"revisionHistoryLimit": 0}}),
        );
        c.wait_settled(2);
        let crs = c.get(CRS)["items"].as_array().unwrap().clone();
        assert_eq!(crs.len(), 1);
        assert_eq!(crs[0]["revision"], 2);
        assert_eq!(c.m.step(&mut c.api, "c").requests, 0, "quiet once settled");
    }

    #[test]
    fn surge_rollout_keeps_every_node_available() {
        let mut c = Cluster::new();
        c.create_ds(json!({}));
        c.wait_settled(2);
        c.patch(
            &format!("{DS}/agent"),
            json!({"spec": {"updateStrategy": {"rollingUpdate": {"maxSurge": 1, "maxUnavailable": 0}}}}),
        );
        c.wait_settled(2);
        c.patch(
            &format!("{DS}/agent"),
            json!({"spec": {"template": {"spec": {"containers": [{"name": "c", "image": "busybox:2"}]}}}}),
        );
        let (mut min_ready, mut max_live) = (usize::MAX, 0);
        c.run_until(
            |c| {
                let s = c.status();
                s["updatedNumberScheduled"] == 2 && s["numberAvailable"] == 2
            },
            |c| {
                let pods = c.pods();
                min_ready = min_ready.min(pods.iter().filter(|p| is_ready(p)).count());
                max_live = max_live.max(pods.len());
            },
        );
        assert_eq!(
            min_ready, 2,
            "an old pod goes only once its successor is ready"
        );
        assert_eq!(max_live, 3, "one surge pod at a time");
        let pods = c.pods();
        assert_eq!(Cluster::nodes_of(&pods), ["n1", "n2"]);
        assert!(
            pods.iter()
                .all(|p| p["spec"]["containers"][0]["image"] == "busybox:2")
        );
    }

    #[test]
    fn node_selector_picks_nodes() {
        let mut c = Cluster::new();
        c.patch(
            "/api/v1/nodes/n1",
            json!({"metadata": {"labels": {"role": "agent"}}}),
        );
        c.create_ds(json!({"nodeSelector": {"role": "agent"}}));
        c.wait_settled(1);
        assert_eq!(Cluster::nodes_of(&c.pods()), ["n1"]);

        c.patch(
            "/api/v1/nodes/n2",
            json!({"metadata": {"labels": {"role": "agent"}}}),
        );
        c.wait_settled(2);
        assert_eq!(Cluster::nodes_of(&c.pods()), ["n1", "n2"]);

        // n1 no longer matches: its pod goes.
        c.patch(
            "/api/v1/nodes/n1",
            json!({"metadata": {"labels": {"role": null}}}),
        );
        c.wait_settled(1);
        assert_eq!(Cluster::nodes_of(&c.pods()), ["n2"]);
    }

    #[test]
    fn untolerated_taint_excludes_a_node() {
        let mut c = Cluster::new();
        c.patch(
            "/api/v1/nodes/n2",
            json!({"spec": {"taints": [{"key": "dedicated", "value": "db", "effect": "NoSchedule"}]}}),
        );
        c.create_ds(json!({}));
        c.wait_settled(1);
        assert_eq!(Cluster::nodes_of(&c.pods()), ["n1"]);
    }

    #[test]
    fn deleted_and_failed_pods_are_recreated() {
        let mut c = Cluster::new();
        c.create_ds(json!({}));
        c.wait_settled(2);
        let on = |pods: &[Value], node: &str| -> Value {
            pods.iter()
                .find(|p| p["spec"]["nodeName"] == node)
                .cloned()
                .unwrap()
        };
        let old = on(&c.pods(), "n1");
        let (s, _) = c.send(HttpRequest::new(
            "DELETE",
            &format!("{PODS}/{}", object::name(&old)),
        ));
        assert_eq!(s, 200);
        c.run_until(
            |c| {
                let pods = c.pods();
                pods.len() == 2
                    && pods.iter().all(is_ready)
                    && on(&pods, "n1")["metadata"]["uid"] != old["metadata"]["uid"]
            },
            |_| {},
        );
        c.wait_settled(2);

        let mut failed = on(&c.pods(), "n2");
        failed["status"]["phase"] = json!("Failed");
        let path = format!("{PODS}/{}/status", object::name(&failed));
        let (s, v) = c.send(HttpRequest::new("PUT", &path).json(&failed));
        assert_eq!(s, 200, "{v}");
        c.run_until(
            |c| {
                let pods = c.pods();
                pods.len() == 2
                    && pods.iter().all(is_ready)
                    && on(&pods, "n2")["metadata"]["uid"] != failed["metadata"]["uid"]
            },
            |_| {},
        );
        c.wait_settled(2);
    }

    #[test]
    fn eligibility() {
        let node = json!({
            "metadata": {"name": "n1", "labels": {"zone": "a", "cores": "8"}},
            "spec": {"taints": [{"key": "node.kubernetes.io/unschedulable", "effect": "NoSchedule"}]},
        });
        let ds = |spec: Value| json!({"spec": {"template": {"spec": spec}}});
        let run = |spec: Value| {
            let d = ds(spec);
            should_run(
                &d,
                &node,
                &daemon_tolerations(&d["spec"]["template"]["spec"]),
            )
        };
        assert_eq!(run(json!({})), (true, true), "unschedulable is tolerated");
        assert_eq!(run(json!({"nodeName": "n2"})), (false, false));
        let affinity = |term: Value| {
            json!({"affinity": {"nodeAffinity": {"requiredDuringSchedulingIgnoredDuringExecution":
                {"nodeSelectorTerms": [term]}}}})
        };
        assert_eq!(
            run(affinity(json!({"matchExpressions": [
                {"key": "zone", "operator": "In", "values": ["a", "b"]},
                {"key": "cores", "operator": "Gt", "values": ["4"]}]}))),
            (true, true)
        );
        assert_eq!(
            run(affinity(json!({"matchFields": [
                {"key": "metadata.name", "operator": "NotIn", "values": ["n1"]}]}))),
            (false, false)
        );
        assert_eq!(run(affinity(json!({}))), (false, false), "empty term");

        let tainted = |effect: &str| json!({"metadata": {"name": "n1"}, "spec": {"taints": [{"key": "k", "effect": effect}]}});
        let d = ds(json!({}));
        let tols = daemon_tolerations(&d["spec"]["template"]["spec"]);
        assert_eq!(should_run(&d, &tainted("NoSchedule"), &tols), (false, true));
        assert_eq!(should_run(&d, &tainted("NoExecute"), &tols), (false, false));
        assert_eq!(
            should_run(&d, &tainted("PreferNoSchedule"), &tols),
            (true, true)
        );

        // A user toleration with the same key/operator/effect is replaced,
        // and hostNetwork adds network-unavailable.
        let tols = daemon_tolerations(&json!({"hostNetwork": true, "tolerations": [
            {"key": "node.kubernetes.io/not-ready", "operator": "Exists", "effect": "NoExecute",
             "tolerationSeconds": 30}]}));
        assert_eq!(tols.len(), 7);
        assert!(tols[0].get("tolerationSeconds").is_none());
    }
}
