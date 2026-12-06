//! The Deployment controller (upstream `pkg/controller/deployment`): a
//! ReplicaSet per pod template, rolled out by strategy.
//!
//! - The *new* ReplicaSet is the oldest one whose template equals the
//!   Deployment's (ignoring `pod-template-hash`); it is created when
//!   none does, named `<deployment>-<hash>`, with the next revision.
//! - **RollingUpdate** scales the new one up within `maxSurge` and old
//!   ones down (unhealthy pods first) while `maxUnavailable` allows.
//!   **Recreate** scales old ones to zero, waits for their pods to go,
//!   then scales the new one up.
//! - A change of `spec.replicas` alone is scaled proportionally across
//!   the active ReplicaSets, as upstream does mid-rollout.
//! - Status: replica counts, `Available` and `Progressing` conditions
//!   (with the progress deadline), the revision annotation; old
//!   ReplicaSets beyond `revisionHistoryLimit` are deleted once scaled
//!   to zero. `kubectl rollout status|history|undo|pause|resume` read and
//!   write exactly these.
//!
//! One write per object per round: what a round's writes change is seen
//! by the next round, which carries on from there.

use kubemu_api::object;
use kubemu_env::{Env, MonoTime};
use serde_json::{Map, Value, json};

use crate::events::{Event, NORMAL};
use crate::workload::{
    by_creation, claim, controlled_by, controller_ref, earliest, is_terminal, replicas, status_i64,
    template_hash, wall_secs,
};
use crate::{Action, Controller, View, res};

pub const REVISION: &str = "deployment.kubernetes.io/revision";
const REVISION_HISTORY: &str = "deployment.kubernetes.io/revision-history";
const DESIRED_REPLICAS: &str = "deployment.kubernetes.io/desired-replicas";
const MAX_REPLICAS: &str = "deployment.kubernetes.io/max-replicas";
pub const HASH_LABEL: &str = "pod-template-hash";
/// Deployment annotations not copied to its ReplicaSets.
const NOT_COPIED: [&str; 6] = [
    "kubectl.kubernetes.io/last-applied-configuration",
    REVISION,
    REVISION_HISTORY,
    DESIRED_REPLICAS,
    MAX_REPLICAS,
    "deprecated.deployment.rollback.to",
];
const MAX_REV_HISTORY_CHARS: usize = 2000;

#[derive(Debug)]
pub struct DeploymentController {
    env: Env,
}

impl DeploymentController {
    pub fn new(env: Env) -> Self {
        Self { env }
    }
}

/// `intstr.GetScaledValueFromIntOrPercent`.
fn scaled(v: &Value, total: i64, round_up: bool) -> i64 {
    match v {
        Value::String(s) => {
            let p: i64 = s.trim_end_matches('%').parse().unwrap_or(0);
            let x = p * total;
            if round_up {
                (x + 99).div_euclid(100)
            } else {
                x.div_euclid(100)
            }
        }
        v => v.as_i64().unwrap_or(0),
    }
}

fn is_rolling(d: &Value) -> bool {
    d["spec"]["strategy"]["type"] == "RollingUpdate"
}

/// `ResolveFenceposts`: (max surge, max unavailable).
fn fenceposts(d: &Value) -> (i64, i64) {
    let ru = &d["spec"]["strategy"]["rollingUpdate"];
    let n = replicas(d);
    let surge = scaled(ru.get("maxSurge").unwrap_or(&json!(0)), n, true);
    let mut unavailable = scaled(ru.get("maxUnavailable").unwrap_or(&json!(0)), n, false);
    if surge == 0 && unavailable == 0 {
        unavailable = 1;
    }
    (surge, unavailable)
}

fn max_surge(d: &Value) -> i64 {
    if is_rolling(d) { fenceposts(d).0 } else { 0 }
}

fn max_unavailable(d: &Value) -> i64 {
    if !is_rolling(d) || replicas(d) == 0 {
        return 0;
    }
    fenceposts(d).1.min(replicas(d))
}

fn annotation<'a>(obj: &'a Value, k: &str) -> Option<&'a str> {
    obj["metadata"]["annotations"][k].as_str()
}

fn revision(rs: &Value) -> i64 {
    annotation(rs, REVISION)
        .and_then(|s| s.parse().ok())
        .unwrap_or(0)
}

/// `EqualIgnoreHash`. Only the templates' metadata is copied to strip the
/// hash label; the rest (the pod spec) is compared in place (issue #49).
fn same_template(a: &Value, b: &Value) -> bool {
    fn rest(t: &Value) -> impl Iterator<Item = (&String, &Value)> {
        t.as_object()
            .into_iter()
            .flatten()
            .filter(|(k, _)| *k != "metadata")
    }
    if rest(a).count() != rest(b).count() || !rest(a).all(|(k, v)| b.get(k) == Some(v)) {
        return false;
    }
    let strip = |t: &Value| {
        let mut t = match t.get("metadata") {
            Some(m) => json!({ "metadata": m }),
            None => json!({}),
        };
        if let Some(l) = t["metadata"]["labels"].as_object_mut() {
            l.remove(HASH_LABEL);
            if l.is_empty() {
                t["metadata"].as_object_mut().map(|m| m.remove("labels"));
            }
        }
        if let Some(m) = t["metadata"].as_object_mut()
            && m.is_empty()
        {
            t.as_object_mut().map(|t| t.remove("metadata"));
        }
        t
    };
    strip(a) == strip(b)
}

fn spec_replicas<'a>(rss: impl IntoIterator<Item = &'a Value>) -> i64 {
    rss.into_iter().map(replicas).sum()
}

fn status_sum<'a>(rss: impl IntoIterator<Item = &'a Value>, field: &str) -> i64 {
    rss.into_iter().map(|r| status_i64(r, field)).sum()
}

fn ann_mut(obj: &mut Value) -> &mut Map<String, Value> {
    let m = object::meta_mut(obj);
    let a = m.entry("annotations").or_insert_with(|| json!({}));
    if !a.is_object() {
        *a = json!({});
    }
    a.as_object_mut().expect("set above")
}

/// `SetReplicasAnnotations`; whether it changed anything.
fn set_replicas_annotations(rs: &mut Value, desired: i64, max: i64) -> bool {
    let a = ann_mut(rs);
    let mut changed = false;
    for (k, v) in [(DESIRED_REPLICAS, desired), (MAX_REPLICAS, max)] {
        let v = json!(v.to_string());
        if a.get(k) != Some(&v) {
            a.insert(k.into(), v);
            changed = true;
        }
    }
    changed
}

/// `SetNewReplicaSetAnnotations`: the Deployment's annotations, the new
/// revision (the old one moving to the revision history) and, for a new
/// ReplicaSet, the replica annotations. Whether it changed anything.
fn set_new_rs_annotations(d: &Value, rs: &mut Value, new_revision: i64, exists: bool) -> bool {
    let mut changed = false;
    if let Some(da) = d["metadata"]["annotations"].as_object() {
        let a = ann_mut(rs);
        for (k, v) in da {
            if NOT_COPIED.contains(&k.as_str()) || a.get(k) == Some(v) {
                continue;
            }
            a.insert(k.clone(), v.clone());
            changed = true;
        }
    }
    let old = annotation(rs, REVISION).map(str::to_owned);
    let old_n: i64 = match old.as_deref() {
        None | Some("") => 0,
        Some(s) => match s.parse() {
            Ok(n) => n,
            Err(_) => return changed,
        },
    };
    if old_n < new_revision {
        ann_mut(rs).insert(REVISION.into(), json!(new_revision.to_string()));
        changed = true;
        if let Some(old) = old {
            let history = annotation(rs, REVISION_HISTORY).unwrap_or("").to_owned();
            let mut revs: Vec<&str> = history.split(',').filter(|s| !s.is_empty()).collect();
            revs.push(&old);
            while revs.join(",").len() > MAX_REV_HISTORY_CHARS && !revs.is_empty() {
                revs.remove(0);
            }
            let joined = revs.join(",");
            ann_mut(rs).insert(REVISION_HISTORY.into(), json!(joined));
        }
    }
    if !exists && set_replicas_annotations(rs, replicas(d), replicas(d) + max_surge(d)) {
        changed = true;
    }
    changed
}

/// What one Deployment's round decided.
#[derive(Default)]
struct Plan {
    actions: Vec<Action>,
    /// ReplicaSets written this round (by name), with the index of their
    /// action: one write each.
    touched: Vec<(String, usize)>,
    /// Every ReplicaSet name in the namespace, whoever owns it.
    taken: Vec<String>,
}

fn is_update(a: &Action) -> bool {
    matches!(a, Action::Request(r) | Action::RequestThen(r, _) if r.method == "PUT")
}

const COMPONENT: &str = "deployment-controller";

/// `ScalingReplicaSet` about `d`.
fn scaling(d: &Value, msg: String) -> Event {
    Event::about(COMPONENT, d, NORMAL, "ScalingReplicaSet", msg)
}

impl Plan {
    /// Plans a write of `rs`. A second update replaces the first (it is
    /// made from the first's copy, as when the new ReplicaSet's
    /// annotations are synced and it is then scaled in the same round);
    /// any other second write is refused.
    fn write(&mut self, rs: &Value, a: Action) -> bool {
        let n = object::name(rs);
        match self.touched.iter().find(|(t, _)| t == n) {
            None => {
                self.touched.push((n.to_owned(), self.actions.len()));
                self.actions.push(a);
                true
            }
            Some(&(_, i)) if is_update(&self.actions[i]) && is_update(&a) => {
                // An earlier write's event stays with the write replacing it.
                let a = match (&self.actions[i], a) {
                    (Action::RequestThen(_, ev), Action::Request(r)) => {
                        Action::RequestThen(r, ev.clone())
                    }
                    (_, a) => a,
                };
                self.actions[i] = a;
                true
            }
            Some(_) => false,
        }
    }

    /// `scaleReplicaSet`: a new size (and the replica annotations).
    /// Whether the size changed.
    fn scale(&mut self, rs: &Value, to: i64, d: &Value, force: bool) -> bool {
        if !force && replicas(rs) == to {
            return false;
        }
        let mut copy = rs.clone();
        let size_changed = replicas(rs) != to;
        copy["spec"]["replicas"] = json!(to);
        let ann_changed =
            set_replicas_annotations(&mut copy, replicas(d), replicas(d) + max_surge(d));
        if size_changed || ann_changed {
            let mut a = Action::update(res("apps", "replicasets"), &copy, None);
            if size_changed {
                let (from, dir) = (replicas(rs), if replicas(rs) < to { "up" } else { "down" });
                let msg = format!(
                    "Scaled {dir} replica set {} from {from} to {to}",
                    object::name(rs)
                );
                a = a.then(scaling(d, msg));
            }
            let ok = self.write(rs, a);
            return ok && size_changed;
        }
        false
    }
}

impl Controller for DeploymentController {
    fn name(&self) -> &'static str {
        "deployment"
    }

    fn reconcile(&mut self, view: View<'_>, now: MonoTime) -> Vec<Action> {
        let d_r = res("apps", "deployments");
        let rs_r = res("apps", "replicasets");
        let pods_r = res("", "pods");
        let mut actions = Vec::new();
        let mut wake = None;
        for d in view.list(d_r, None) {
            let ns = object::namespace(d);
            let rss = view.list(rs_r, Some(ns));
            let taken: Vec<String> = rss.iter().map(|r| object::name(r).to_owned()).collect();
            let claimed = claim(d, d_r, &d["spec"]["selector"], rss.into_iter(), rs_r);
            actions.extend(claimed.actions);
            let owned: Vec<Value> = claimed.owned.into_iter().cloned().collect();
            // Only Recreate reads pods; listing them for every Deployment
            // made each round O(Deployments × pods) (issue #49).
            let pods = match d["spec"]["strategy"]["type"] == "Recreate" {
                true => view.list(pods_r, Some(ns)),
                false => Vec::new(),
            };
            let (a, w) = self.sync(d, owned, &pods, &taken, now);
            actions.extend(a);
            wake = earliest(wake, w);
        }
        actions.extend(wake.map(Action::RequeueAt));
        actions
    }
}

impl DeploymentController {
    /// One Deployment: its ReplicaSet writes, then its status.
    fn sync(
        &self,
        orig: &Value,
        mut all: Vec<Value>,
        pods: &[&Value],
        taken: &[String],
        now: MonoTime,
    ) -> (Vec<Action>, Option<MonoTime>) {
        let rs_r = res("apps", "replicasets");
        let now_s = object::rfc3339_now(&self.env);
        all.sort_by(|a, b| by_creation(&a, &b));
        let new_idx = all
            .iter()
            .position(|rs| same_template(&rs["spec"]["template"], &orig["spec"]["template"]));
        let mut new_rs = new_idx.map(|i| all[i].clone());
        let old: Vec<Value> = all
            .iter()
            .enumerate()
            .filter(|(i, _)| Some(*i) != new_idx)
            .map(|(_, r)| r.clone())
            .collect();
        let mut plan = Plan {
            taken: taken.to_vec(),
            ..Plan::default()
        };
        let mut d = orig.clone();
        let deleting = object::is_deleting(&d);
        let paused = d["spec"]["paused"] == true;
        let new_revision = old.iter().map(revision).max().unwrap_or(0) + 1;

        if !deleting {
            // getNewReplicaSet: sync an existing one's annotations, or
            // create it when the rollout needs it.
            if let Some(rs) = &new_rs {
                let mut copy = rs.clone();
                let ann = set_new_rs_annotations(&d, &mut copy, new_revision, true);
                let mrs = d["spec"]["minReadySeconds"].clone();
                let mrs_changed = copy["spec"]["minReadySeconds"] != mrs
                    && !(mrs.is_null() && copy["spec"]["minReadySeconds"] == 0);
                if ann || mrs_changed {
                    if !mrs.is_null() {
                        copy["spec"]["minReadySeconds"] = mrs;
                    }
                    plan.write(rs, Action::update(rs_r, &copy, None));
                    new_rs = Some(copy);
                }
                if let Some(r) = new_rs.as_ref().and_then(|r| annotation(r, REVISION)) {
                    ann_mut(&mut d).insert(REVISION.into(), json!(r));
                }
            }
            let scaling = is_scaling_event(&d, new_rs.as_ref(), &old);
            if paused || scaling {
                self.scale(&d, new_rs.as_ref(), &old, &mut plan);
            } else if d["spec"]["strategy"]["type"] == "Recreate" {
                self.recreate(&mut d, &mut new_rs, &old, pods, new_revision, &mut plan);
            } else {
                self.rolling(&mut d, &mut new_rs, &old, new_revision, &mut plan);
            }
            let status = calculate_status(old.iter().chain(&new_rs), new_rs.as_ref(), &d, &now_s);
            if !paused && deployment_complete(&d, &status) {
                cleanup(&d, &old, &mut plan);
            }
        }

        let mut status = calculate_status(old.iter().chain(&new_rs), new_rs.as_ref(), &d, &now_s);
        let wake = self.rollout_status(orig, new_rs.as_ref(), &mut status, paused, now);
        let mut updated = d;
        updated["status"] = status;
        let mut actions = plan.actions;
        if updated["status"] != orig["status"]
            || updated["metadata"]["annotations"] != orig["metadata"]["annotations"]
        {
            actions.push(Action::update(
                res("apps", "deployments"),
                &updated,
                Some("status"),
            ));
        }
        (actions, wake)
    }

    /// `rolloutRolling`.
    fn rolling(
        &self,
        d: &mut Value,
        new_rs: &mut Option<Value>,
        old: &[Value],
        new_revision: i64,
        plan: &mut Plan,
    ) {
        let Some(new) = new_rs.as_ref() else {
            let rs = self.create_new_rs(d, old, new_revision, plan);
            *new_rs = Some(rs);
            return;
        };
        let all = || old.iter().chain([new]);
        // reconcileNewReplicaSet.
        let want = replicas(d);
        if replicas(new) > want {
            if plan.scale(new, want, d, false) {
                return;
            }
        } else if replicas(new) < want {
            let to = new_rs_replicas(d, all(), new);
            if plan.scale(new, to, d, false) {
                return;
            }
        }
        // reconcileOldReplicaSets.
        let mut active_old: Vec<Value> = old.iter().filter(|r| replicas(r) > 0).cloned().collect();
        let old_count = spec_replicas(&active_old);
        if old_count == 0 {
            return;
        }
        let all_count = spec_replicas(all());
        let min_available = want - max_unavailable(d);
        let new_unavailable = replicas(new) - status_i64(new, "availableReplicas");
        let max_scaled_down = all_count - min_available - new_unavailable;
        if max_scaled_down <= 0 {
            return;
        }
        // cleanupUnhealthyReplicas, oldest first.
        active_old.sort_by(|a, b| by_creation(&a, &b));
        let mut cleaned = 0;
        for rs in active_old.iter_mut() {
            if cleaned >= max_scaled_down {
                break;
            }
            let (r, avail) = (replicas(rs), status_i64(rs, "availableReplicas"));
            if r == 0 || r == avail {
                continue;
            }
            let n = (max_scaled_down - cleaned).min(r - avail);
            if plan.scale(rs, r - n, d, false) {
                cleaned += n;
                rs["spec"]["replicas"] = json!(r - n);
            }
        }
        if cleaned > 0 {
            return;
        }
        // scaleDownOldReplicaSetsForRollingUpdate.
        let available = status_sum(all(), "availableReplicas");
        if available <= min_available {
            return;
        }
        let mut total = available - min_available;
        for rs in &active_old {
            if total <= 0 {
                break;
            }
            let r = replicas(rs);
            if r == 0 {
                continue;
            }
            let n = r.min(total);
            if plan.scale(rs, r - n, d, false) {
                total -= n;
            }
        }
    }

    /// `rolloutRecreate`.
    fn recreate(
        &self,
        d: &mut Value,
        new_rs: &mut Option<Value>,
        old: &[Value],
        pods: &[&Value],
        new_revision: i64,
        plan: &mut Plan,
    ) {
        let mut scaled_down = false;
        for rs in old.iter().filter(|r| replicas(r) > 0) {
            scaled_down |= plan.scale(rs, 0, d, false);
        }
        if scaled_down {
            return;
        }
        // oldPodsRunning: old ReplicaSets' pods that have not finished.
        let new_uid = new_rs.as_ref().and_then(|r| object::uid(r)).unwrap_or("");
        let old_running = status_sum(old, "replicas") > 0
            || pods.iter().any(|p| {
                !is_terminal(p)
                    && old
                        .iter()
                        .any(|rs| controlled_by(p, object::uid(rs).unwrap_or("-")))
                    && !controlled_by(p, new_uid)
            });
        if old_running {
            return;
        }
        match new_rs {
            None => {
                let rs = self.create_new_rs(d, old, new_revision, plan);
                *new_rs = Some(rs);
            }
            Some(rs) => {
                let rs = rs.clone();
                plan.scale(&rs, replicas(d), d, false);
            }
        }
    }

    /// `scale` (sync): a replica change outside a template change.
    fn scale(&self, d: &Value, new_rs: Option<&Value>, old: &[Value], plan: &mut Plan) {
        let mut all: Vec<Value> = old.to_vec();
        all.sort_by(|a, b| by_creation(&b, &a));
        let mut with_new = all.clone();
        if let Some(n) = new_rs {
            with_new.push(n.clone());
        }
        let active: Vec<Value> = with_new
            .iter()
            .filter(|r| replicas(r) > 0)
            .cloned()
            .collect();
        // FindActiveOrLatest.
        let target = match active.len() {
            0 => new_rs.cloned().or_else(|| all.first().cloned()),
            1 => Some(active[0].clone()),
            _ => None,
        };
        if let Some(rs) = target {
            if replicas(&rs) != replicas(d) {
                plan.scale(&rs, replicas(d), d, false);
            }
            return;
        }
        if new_rs.is_some_and(|n| is_saturated(d, n)) {
            for rs in old.iter().filter(|r| replicas(r) > 0) {
                plan.scale(rs, 0, d, false);
            }
            return;
        }
        if !is_rolling(d) {
            return;
        }
        let total = spec_replicas(&active);
        let allowed = if replicas(d) > 0 {
            replicas(d) + max_surge(d)
        } else {
            0
        };
        let to_add = allowed - total;
        let mut order = active.clone();
        if to_add > 0 {
            // ReplicaSetsBySizeNewer.
            order.sort_by(|a, b| replicas(b).cmp(&replicas(a)).then(by_creation(&b, &a)));
        } else if to_add < 0 {
            // ReplicaSetsBySizeOlder.
            order.sort_by(|a, b| replicas(b).cmp(&replicas(a)).then(by_creation(&a, &b)));
        }
        let mut added = 0;
        let mut sizes: Vec<i64> = Vec::new();
        for rs in &order {
            if to_add != 0 {
                let p = proportion(rs, d, to_add, added);
                sizes.push(replicas(rs) + p);
                added += p;
            } else {
                sizes.push(replicas(rs));
            }
        }
        for (i, rs) in order.iter().enumerate() {
            let mut size = sizes[i];
            if i == 0 && to_add != 0 {
                size = (size + to_add - added).max(0);
            }
            plan.scale(rs, size, d, true);
        }
    }

    /// The new ReplicaSet, for a create, with its replica count.
    fn create_new_rs(
        &self,
        d: &mut Value,
        old: &[Value],
        new_revision: i64,
        plan: &mut Plan,
    ) -> Value {
        let rs_r = res("apps", "replicasets");
        let collision = d["status"]["collisionCount"].as_i64();
        let hash = template_hash(&d["spec"]["template"], collision);
        let mut template = d["spec"]["template"].clone();
        template["metadata"]["labels"][HASH_LABEL] = json!(hash);
        let mut selector = d["spec"]["selector"].clone();
        selector["matchLabels"][HASH_LABEL] = json!(hash);
        let name = object::name(d);
        let max = 253 - 1 - hash.len();
        let base = if name.len() > max { &name[..max] } else { name };
        let mut rs = json!({
            "apiVersion": "apps/v1",
            "kind": "ReplicaSet",
            "metadata": {
                "name": format!("{base}-{hash}"),
                "namespace": object::namespace(d),
                "ownerReferences": [controller_ref(d, res("apps", "deployments"))],
                "labels": template["metadata"]["labels"].clone(),
            },
            "spec": {
                "replicas": 0,
                "selector": selector,
                "template": template,
            },
        });
        if let Some(m) = d["spec"].get("minReadySeconds") {
            rs["spec"]["minReadySeconds"] = m.clone();
        }
        if plan.taken.iter().any(|n| n == object::name(&rs)) {
            // Another object holds the name: hash again with one more
            // collision (the name is not ours, or `old` would have it as
            // the new ReplicaSet).
            d["status"]["collisionCount"] = json!(collision.unwrap_or(0) + 1);
            rs["status"] = json!({});
            rs["spec"]["replicas"] = json!(0);
            return rs;
        }
        let mut all = old.to_vec();
        all.push(rs.clone());
        let n = if d["spec"]["strategy"]["type"] == "Recreate" {
            replicas(d)
        } else {
            new_rs_replicas(d, &all, &rs)
        };
        rs["spec"]["replicas"] = json!(n);
        set_new_rs_annotations(d, &mut rs, new_revision, false);
        let mut a = Action::create(rs_r, object::namespace(d), &rs);
        if n > 0 {
            let msg = format!("Scaled up replica set {} from 0 to {n}", object::name(&rs));
            a = a.then(scaling(d, msg));
        }
        plan.write(&rs, a);
        ann_mut(d).insert(REVISION.into(), json!(new_revision.to_string()));
        if has_progress_deadline(d) {
            let now = object::rfc3339_now(&self.env);
            let mut conds = conditions(d);
            set_condition(
                &mut conds,
                condition(
                    "Progressing",
                    "True",
                    "NewReplicaSetCreated",
                    &format!("Created new replica set {:?}", object::name(&rs)),
                    &now,
                ),
            );
            d["status"]["conditions"] = json!(conds);
        }
        // Not stored yet: the status counts nothing for it.
        rs["status"] = json!({});
        rs
    }

    /// `syncRolloutStatus`: the Progressing condition, and when to look
    /// again for the progress deadline.
    fn rollout_status(
        &self,
        d: &Value,
        new_rs: Option<&Value>,
        status: &mut Value,
        paused: bool,
        now: MonoTime,
    ) -> Option<MonoTime> {
        let now_s = object::rfc3339_now(&self.env);
        let mut conds = status["conditions"].as_array().cloned().unwrap_or_default();
        let mut wake = None;
        if paused {
            let cur = conds.iter().find(|c| c["type"] == "Progressing");
            if cur.is_none_or(|c| c["reason"] != "DeploymentPaused") {
                set_condition(
                    &mut conds,
                    condition(
                        "Progressing",
                        "Unknown",
                        "DeploymentPaused",
                        "Deployment is paused",
                        &now_s,
                    ),
                );
            }
        } else if !has_progress_deadline(d) {
            conds.retain(|c| c["type"] != "Progressing");
        } else {
            let cur = conds.iter().find(|c| c["type"] == "Progressing").cloned();
            let complete = status["replicas"] == status["updatedReplicas"]
                && cur
                    .as_ref()
                    .is_some_and(|c| c["reason"] == "NewReplicaSetAvailable");
            let rs_name = new_rs.map(|r| object::name(r).to_owned());
            if !complete {
                let what = |verb: &str| match &rs_name {
                    Some(n) => format!("ReplicaSet {n:?} {verb}"),
                    None => format!("Deployment {:?} {verb}", object::name(d)),
                };
                if deployment_complete(d, status) {
                    set_condition(
                        &mut conds,
                        condition(
                            "Progressing",
                            "True",
                            "NewReplicaSetAvailable",
                            &what("has successfully progressed."),
                            &now_s,
                        ),
                    );
                } else if deployment_progressing(d, status) {
                    let mut c = condition(
                        "Progressing",
                        "True",
                        "ReplicaSetUpdated",
                        &what("is progressing."),
                        &now_s,
                    );
                    if let Some(cur) = &cur
                        && cur["status"] == "True"
                    {
                        c["lastTransitionTime"] = cur["lastTransitionTime"].clone();
                    }
                    conds.retain(|c| c["type"] != "Progressing");
                    conds.push(c);
                } else if let Some(cur) = &cur {
                    // DeploymentTimedOut.
                    let deadline = d["spec"]["progressDeadlineSeconds"].as_i64().unwrap_or(600);
                    let since = cur["lastUpdateTime"]
                        .as_str()
                        .and_then(object::parse_rfc3339);
                    let wall = wall_secs(&self.env);
                    if cur["reason"] != "ProgressDeadlineExceeded"
                        && let Some(t) = since
                    {
                        let at = t + deadline.unsigned_abs();
                        if at < wall {
                            set_condition(
                                &mut conds,
                                condition(
                                    "Progressing",
                                    "False",
                                    "ProgressDeadlineExceeded",
                                    &what("has timed out progressing."),
                                    &now_s,
                                ),
                            );
                        } else {
                            wake = Some(MonoTime(now.0 + (at - wall + 1) * 1_000_000_000));
                        }
                    }
                }
            }
        }
        status["conditions"] = json!(conds);
        if conds.is_empty() {
            status.as_object_mut().map(|s| s.remove("conditions"));
        }
        wake
    }
}

fn conditions(d: &Value) -> Vec<Value> {
    d["status"]["conditions"]
        .as_array()
        .cloned()
        .unwrap_or_default()
}

fn condition(ty: &str, status: &str, reason: &str, message: &str, now: &str) -> Value {
    json!({
        "type": ty,
        "status": status,
        "lastUpdateTime": now,
        "lastTransitionTime": now,
        "reason": reason,
        "message": message,
    })
}

/// `SetDeploymentCondition`: unchanged when status and reason are; the
/// transition time kept when the status is; moved to the end otherwise.
fn set_condition(conds: &mut Vec<Value>, mut c: Value) {
    if let Some(cur) = conds.iter().find(|x| x["type"] == c["type"]) {
        if cur["status"] == c["status"] && cur["reason"] == c["reason"] {
            return;
        }
        if cur["status"] == c["status"] {
            c["lastTransitionTime"] = cur["lastTransitionTime"].clone();
        }
    }
    conds.retain(|x| x["type"] != c["type"]);
    conds.push(c);
}

fn has_progress_deadline(d: &Value) -> bool {
    d["spec"]["progressDeadlineSeconds"].as_i64() != Some(i64::from(i32::MAX))
}

/// `NewRSNewReplicas` for RollingUpdate.
fn new_rs_replicas<'a>(d: &Value, all: impl IntoIterator<Item = &'a Value>, new: &Value) -> i64 {
    let surge = scaled(
        d["spec"]["strategy"]["rollingUpdate"]
            .get("maxSurge")
            .unwrap_or(&json!(0)),
        replicas(d),
        true,
    );
    let current = spec_replicas(all);
    let max_total = replicas(d) + surge;
    if current >= max_total {
        return replicas(new);
    }
    let up = (max_total - current).min(replicas(d) - replicas(new));
    replicas(new) + up
}

/// `isScalingEvent`: an active ReplicaSet's desired-replicas annotation
/// differs from `spec.replicas`.
fn is_scaling_event(d: &Value, new_rs: Option<&Value>, old: &[Value]) -> bool {
    old.iter()
        .chain(new_rs)
        .filter(|r| replicas(r) > 0)
        .any(|r| {
            annotation(r, DESIRED_REPLICAS)
                .and_then(|s| s.parse::<i64>().ok())
                .is_some_and(|n| n != replicas(d))
        })
}

fn is_saturated(d: &Value, rs: &Value) -> bool {
    let desired = annotation(rs, DESIRED_REPLICAS).and_then(|s| s.parse::<i64>().ok());
    replicas(rs) == replicas(d)
        && desired == Some(replicas(d))
        && status_i64(rs, "availableReplicas") == replicas(d)
}

/// `GetReplicaSetProportion`.
fn proportion(rs: &Value, d: &Value, to_add: i64, added: i64) -> i64 {
    if replicas(rs) == 0 || to_add == 0 || to_add == added {
        return 0;
    }
    let fraction = if replicas(d) == 0 {
        -replicas(rs)
    } else {
        let max = replicas(d) + max_surge(d);
        let before = annotation(rs, MAX_REPLICAS)
            .and_then(|s| s.parse::<i64>().ok())
            .filter(|n| *n != 0)
            .unwrap_or_else(|| status_i64(d, "replicas"));
        if before == 0 {
            0
        } else {
            ((replicas(rs) * max) as f64 / before as f64).round() as i64 - replicas(rs)
        }
    };
    let allowed = to_add - added;
    if to_add > 0 {
        fraction.min(allowed)
    } else {
        fraction.max(allowed)
    }
}

/// `calculateStatus`.
fn calculate_status<'a>(
    all: impl IntoIterator<Item = &'a Value> + Clone,
    new_rs: Option<&Value>,
    d: &Value,
    now: &str,
) -> Value {
    let available = status_sum(all.clone(), "availableReplicas");
    let total = spec_replicas(all.clone());
    let mut s = d["status"].clone();
    if !s.is_object() {
        s = json!({});
    }
    s["observedGeneration"] = d["metadata"]["generation"].clone();
    s["replicas"] = json!(status_sum(all.clone(), "replicas"));
    s["updatedReplicas"] = json!(new_rs.map_or(0, |r| status_i64(r, "replicas")));
    s["readyReplicas"] = json!(status_sum(all.clone(), "readyReplicas"));
    s["availableReplicas"] = json!(available);
    s["unavailableReplicas"] = json!((total - available).max(0));
    s["terminatingReplicas"] = json!(status_sum(all, "terminatingReplicas"));
    let mut conds = conditions(d);
    let (st, reason, msg) = if available >= replicas(d) - max_unavailable(d) {
        (
            "True",
            "MinimumReplicasAvailable",
            "Deployment has minimum availability.",
        )
    } else {
        (
            "False",
            "MinimumReplicasUnavailable",
            "Deployment does not have minimum availability.",
        )
    };
    set_condition(&mut conds, condition("Available", st, reason, msg, now));
    s["conditions"] = json!(conds);
    s
}

/// `DeploymentComplete`.
fn deployment_complete(d: &Value, s: &Value) -> bool {
    let n = replicas(d);
    s["updatedReplicas"] == n
        && s["replicas"] == n
        && s["availableReplicas"] == n
        && s["observedGeneration"].as_i64() >= d["metadata"]["generation"].as_i64()
}

/// `DeploymentProgressing`.
fn deployment_progressing(d: &Value, s: &Value) -> bool {
    let o = &d["status"];
    let g = |v: &Value, k: &str| v[k].as_i64().unwrap_or(0);
    g(s, "updatedReplicas") > g(o, "updatedReplicas")
        || g(s, "replicas") - g(s, "updatedReplicas") < g(o, "replicas") - g(o, "updatedReplicas")
        || g(s, "readyReplicas") > g(o, "readyReplicas")
        || g(s, "availableReplicas") > g(o, "availableReplicas")
}

/// `cleanupDeployment`: old ReplicaSets beyond the history limit, oldest
/// revision first, once fully scaled down.
fn cleanup(d: &Value, old: &[Value], plan: &mut Plan) {
    let Some(limit) = d["spec"]["revisionHistoryLimit"].as_i64() else {
        return;
    };
    let mut alive: Vec<&Value> = old.iter().filter(|r| !object::is_deleting(r)).collect();
    let diff = alive.len() as i64 - limit;
    if diff <= 0 {
        return;
    }
    alive.sort_by(|a, b| revision(a).cmp(&revision(b)).then(by_creation(a, b)));
    for rs in alive.into_iter().take(diff as usize) {
        let observed = rs["status"]["observedGeneration"].as_i64().unwrap_or(0);
        if status_i64(rs, "replicas") != 0
            || replicas(rs) != 0
            || rs["metadata"]["generation"].as_i64().unwrap_or(0) > observed
        {
            continue;
        }
        plan.write(
            rs,
            Action::delete(res("apps", "replicasets"), rs, "Background", None),
        );
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use kubemu_api::{Api, HttpRequest};
    use kubemu_env_sim::SimEnv;

    use super::*;
    use crate::replicaset::ReplicaSetController;
    use crate::{Manager, gc, kubelet};

    /// Binds every unbound pod to `n1` (the scheduler lives in another
    /// crate).
    #[derive(Debug)]
    struct Binder;

    impl Controller for Binder {
        fn name(&self) -> &'static str {
            "binder"
        }

        fn reconcile(&mut self, view: View<'_>, _now: MonoTime) -> Vec<Action> {
            let pods = res("", "pods");
            view.list(pods, None)
                .into_iter()
                .filter(|p| p["spec"]["nodeName"].as_str().unwrap_or("").is_empty())
                .filter(|p| !object::is_deleting(p))
                .map(|p| {
                    let b = json!({"apiVersion": "v1", "kind": "Binding",
                        "metadata": {"name": object::name(p)}, "target": {"kind": "Node", "name": "n1"}});
                    Action::post(pods, object::namespace(p), object::name(p), "binding", &b)
                })
                .collect()
        }
    }

    struct Cluster {
        sim: SimEnv,
        api: Api,
        m: Manager,
    }

    const DEPLOYS: &str = "/apis/apps/v1/namespaces/default/deployments";

    impl Cluster {
        fn new(seed: u64) -> Self {
            let sim = SimEnv::new(seed);
            let mut api = Api::new(sim.env.clone());
            api.add_cluster("c");
            let cidr = "10.244.0.0/24".parse().unwrap();
            let m = Manager::new(vec![
                Box::new(crate::serviceaccount::ServiceAccountController),
                Box::new(crate::rootca::RootCaPublisher),
                Box::new(gc::GarbageCollector::default()),
                Box::new(crate::nodeipam::NodeIpamController::new(cidr)),
                Box::new(kubelet::Kubelet::sim(sim.env.clone(), "n1")),
                Box::new(Binder),
                Box::new(DeploymentController::new(sim.env.clone())),
                Box::new(ReplicaSetController::new(sim.env.clone())),
            ]);
            Self { sim, api, m }
        }

        /// Runs controllers and advances the clock to each wake until
        /// nothing changes and no wake is due within `limit`.
        fn run(&mut self, limit: Duration) {
            let deadline = self.sim.env.clock.now().0 + limit.as_nanos() as u64;
            for _ in 0..500 {
                let busy = self.m.settle(&mut self.api, "c", 50) > 0;
                let now = self.sim.env.clock.now().0;
                match self.m.next_wake() {
                    Some(w) if w.0 <= deadline => {
                        self.sim
                            .clock
                            .advance(Duration::from_nanos(w.0.saturating_sub(now).max(1)));
                    }
                    _ if busy => {}
                    _ => return,
                }
            }
            panic!("did not settle");
        }

        fn req(&mut self, method: &str, p: &str, body: Option<&Value>) -> (u16, Value) {
            let mut r = HttpRequest::new(method, p);
            if let Some(b) = body {
                r = r.json(b);
            }
            let resp = self.api.handle("c", &r).response();
            (resp.status, resp.value().unwrap_or(Value::Null))
        }

        fn get(&mut self, p: &str) -> Value {
            let (s, v) = self.req("GET", p, None);
            assert_eq!(s, 200, "GET {p}: {v}");
            v
        }

        fn deploy(&mut self, name: &str) -> Value {
            self.get(&format!("{DEPLOYS}/{name}"))
        }

        fn update_deploy(&mut self, name: &str, f: impl FnOnce(&mut Value)) {
            let mut d = self.deploy(name);
            f(&mut d);
            let (s, v) = self.req("PUT", &format!("{DEPLOYS}/{name}"), Some(&d));
            assert_eq!(s, 200, "{v}");
        }

        fn items(&mut self, p: &str) -> Vec<Value> {
            self.get(p)["items"].as_array().cloned().unwrap_or_default()
        }

        fn replicasets(&mut self) -> Vec<Value> {
            self.items("/apis/apps/v1/namespaces/default/replicasets")
        }

        fn pods(&mut self) -> Vec<Value> {
            self.items("/api/v1/namespaces/default/pods")
        }
    }

    fn deployment(name: &str, replicas: i64, image: &str) -> Value {
        json!({"metadata": {"name": name}, "spec": {
            "replicas": replicas,
            "selector": {"matchLabels": {"app": name}},
            "template": {"metadata": {"labels": {"app": name}},
                "spec": {"containers": [{"name": "c", "image": image}]}},
        }})
    }

    fn create(c: &mut Cluster, d: &Value) {
        let (s, v) = c.req("POST", DEPLOYS, Some(d));
        assert_eq!(s, 201, "{v}");
    }

    fn image_of(pod: &Value) -> &str {
        pod["spec"]["containers"][0]["image"].as_str().unwrap()
    }

    fn cond<'a>(d: &'a Value, ty: &str) -> &'a Value {
        d["status"]["conditions"]
            .as_array()
            .and_then(|cs| cs.iter().find(|c| c["type"] == ty))
            .unwrap_or(&Value::Null)
    }

    /// `kubectl rollout status`'s test: the rollout is complete.
    fn assert_rolled_out(d: &Value, replicas: i64) {
        let s = &d["status"];
        assert_eq!(s["observedGeneration"], d["metadata"]["generation"], "{s}");
        assert_eq!(s["replicas"], replicas, "{s}");
        assert_eq!(s["updatedReplicas"], replicas, "{s}");
        assert_eq!(s["readyReplicas"], replicas, "{s}");
        assert_eq!(s["availableReplicas"], replicas, "{s}");
        assert_eq!(cond(d, "Available")["status"], "True", "{s}");
        assert_eq!(
            cond(d, "Progressing")["reason"],
            "NewReplicaSetAvailable",
            "{s}"
        );
    }

    #[test]
    fn reaches_ready_replicas() {
        let mut c = Cluster::new(1);
        create(&mut c, &deployment("web", 3, "nginx:1"));
        c.run(Duration::from_secs(60));
        let d = c.deploy("web");
        assert_rolled_out(&d, 3);

        let rss = c.replicasets();
        assert_eq!(rss.len(), 1);
        let rs = &rss[0];
        let hash = rs["metadata"]["labels"]["pod-template-hash"]
            .as_str()
            .unwrap();
        assert_eq!(rs["metadata"]["name"], format!("web-{hash}"));
        assert_eq!(
            rs["metadata"]["annotations"]["deployment.kubernetes.io/revision"],
            "1"
        );
        assert_eq!(
            d["metadata"]["annotations"]["deployment.kubernetes.io/revision"],
            "1"
        );
        assert_eq!(rs["metadata"]["ownerReferences"][0]["name"], "web");
        assert_eq!(rs["metadata"]["ownerReferences"][0]["controller"], true);

        let pods = c.pods();
        assert_eq!(pods.len(), 3);
        for p in &pods {
            assert_eq!(p["status"]["phase"], "Running");
            assert_eq!(p["metadata"]["labels"]["pod-template-hash"], hash);
            assert_eq!(
                p["metadata"]["ownerReferences"][0]["uid"],
                rs["metadata"]["uid"]
            );
            assert!(object::name(p).starts_with(&format!("web-{hash}-")));
        }
    }

    #[test]
    fn rolling_update_replaces_pods() {
        let mut c = Cluster::new(2);
        create(&mut c, &deployment("web", 4, "nginx:1"));
        c.run(Duration::from_secs(60));
        c.update_deploy("web", |d| {
            d["spec"]["template"]["spec"]["containers"][0]["image"] = json!("nginx:2");
        });

        // Default RollingUpdate is 25% / 25%: with 4 replicas at most 5
        // pods and at least 3 available at any time.
        let mut peak = 0;
        for _ in 0..200 {
            let r = c.m.step(&mut c.api, "c");
            let pods = c.pods();
            let live = pods.iter().filter(|p| !object::is_deleting(p)).count();
            assert!(live <= 5, "surge exceeded: {live}");
            let ready = pods
                .iter()
                .filter(|p| !object::is_deleting(p) && crate::workload::is_ready(p))
                .count();
            assert!(ready >= 3, "too few available: {ready}");
            peak = peak.max(live);
            let now = c.sim.env.clock.now().0;
            match r.next_wake {
                Some(w) if r.succeeded == 0 => c
                    .sim
                    .clock
                    .advance(Duration::from_nanos(w.0.saturating_sub(now).max(1))),
                None if r.succeeded == 0 => break,
                _ => {}
            }
        }
        assert_eq!(peak, 5, "the rollout surges");
        c.run(Duration::from_secs(60));

        let d = c.deploy("web");
        assert_rolled_out(&d, 4);
        assert_eq!(
            d["metadata"]["annotations"]["deployment.kubernetes.io/revision"],
            "2"
        );
        let rss = c.replicasets();
        assert_eq!(rss.len(), 2);
        let (new, old): (Vec<_>, Vec<_>) = rss
            .iter()
            .partition(|r| image_of(&r["spec"]["template"]) == "nginx:2");
        assert_eq!(new[0]["spec"]["replicas"], 4);
        assert_eq!(
            new[0]["metadata"]["annotations"]["deployment.kubernetes.io/revision"],
            "2"
        );
        assert_eq!(old[0]["spec"]["replicas"], 0);
        assert_eq!(
            old[0]["metadata"]["annotations"]["deployment.kubernetes.io/revision"],
            "1"
        );
        let pods = c.pods();
        assert_eq!(pods.len(), 4);
        assert!(pods.iter().all(|p| image_of(p) == "nginx:2"));
    }

    #[test]
    fn scales_up_and_down() {
        let mut c = Cluster::new(3);
        create(&mut c, &deployment("web", 2, "nginx:1"));
        c.run(Duration::from_secs(60));
        c.update_deploy("web", |d| d["spec"]["replicas"] = json!(5));
        c.run(Duration::from_secs(60));
        assert_rolled_out(&c.deploy("web"), 5);
        assert_eq!(c.pods().len(), 5);

        let (s, v) = c.req(
            "PUT",
            &format!("{DEPLOYS}/web/scale"),
            Some(&json!({"apiVersion": "autoscaling/v1", "kind": "Scale",
                "metadata": {"name": "web", "namespace": "default"}, "spec": {"replicas": 1}})),
        );
        assert_eq!(s, 200, "{v}");
        c.run(Duration::from_secs(60));
        assert_rolled_out(&c.deploy("web"), 1);
        assert_eq!(c.pods().len(), 1);
        assert_eq!(c.replicasets().len(), 1, "scaling makes no new revision");

        // Events, as `kubectl describe` lists them (ADR 0023).
        let (s, v) = c.req("GET", "/api/v1/namespaces/default/events", None);
        assert_eq!(s, 200);
        let items = v["items"].as_array().unwrap();
        let of = |kind: &str, reason: &str| -> Vec<String> {
            let mut m: Vec<String> = items
                .iter()
                .filter(|e| e["involvedObject"]["kind"] == kind && e["reason"] == reason)
                .map(|e| e["message"].as_str().unwrap().to_owned())
                .collect();
            m.sort();
            m
        };
        let rs = object::name(&c.replicasets()[0]).to_owned();
        assert_eq!(
            of("Deployment", "ScalingReplicaSet"),
            [
                format!("Scaled down replica set {rs} from 5 to 1"),
                format!("Scaled up replica set {rs} from 0 to 2"),
                format!("Scaled up replica set {rs} from 2 to 5"),
            ]
        );
        let created = of("ReplicaSet", "SuccessfulCreate");
        assert_eq!(created.len(), 5, "{created:?}");
        assert!(
            created
                .iter()
                .all(|m| m.starts_with(&format!("Created pod: {rs}-")))
        );
        assert_eq!(of("ReplicaSet", "SuccessfulDelete").len(), 4);
        let pod = object::name(&c.pods()[0]).to_owned();
        assert!(
            created.contains(&format!("Created pod: {pod}")),
            "{created:?}"
        );
    }

    #[test]
    fn recreate_kills_old_pods_first() {
        let mut c = Cluster::new(4);
        let mut d = deployment("web", 3, "nginx:1");
        d["spec"]["strategy"] = json!({"type": "Recreate"});
        create(&mut c, &d);
        c.run(Duration::from_secs(60));
        c.update_deploy("web", |d| {
            d["spec"]["template"]["spec"]["containers"][0]["image"] = json!("nginx:2");
        });
        for _ in 0..200 {
            let r = c.m.step(&mut c.api, "c");
            let pods = c.pods();
            let images: BTreeSetOf = pods.iter().map(|p| image_of(p).to_owned()).collect();
            assert!(images.len() <= 1, "old and new pods together: {images:?}");
            let now = c.sim.env.clock.now().0;
            match r.next_wake {
                Some(w) if r.succeeded == 0 => c
                    .sim
                    .clock
                    .advance(Duration::from_nanos(w.0.saturating_sub(now).max(1))),
                None if r.succeeded == 0 => break,
                _ => {}
            }
        }
        c.run(Duration::from_secs(60));
        assert_rolled_out(&c.deploy("web"), 3);
        assert!(c.pods().iter().all(|p| image_of(p) == "nginx:2"));
    }

    type BTreeSetOf = std::collections::BTreeSet<String>;

    #[test]
    fn history_limit_and_rollback_reuse_revisions() {
        let mut c = Cluster::new(5);
        let mut d = deployment("web", 2, "nginx:1");
        d["spec"]["revisionHistoryLimit"] = json!(1);
        create(&mut c, &d);
        c.run(Duration::from_secs(60));
        for img in ["nginx:2", "nginx:3"] {
            c.update_deploy("web", |d| {
                d["spec"]["template"]["spec"]["containers"][0]["image"] = json!(img);
            });
            c.run(Duration::from_secs(120));
        }
        let rss = c.replicasets();
        let mut images: Vec<_> = rss
            .iter()
            .map(|r| image_of(&r["spec"]["template"]).to_owned())
            .collect();
        images.sort();
        assert_eq!(images, ["nginx:2", "nginx:3"], "revision 1 pruned");

        // `kubectl rollout undo` puts the old template back: the existing
        // ReplicaSet is reused and takes the next revision.
        c.update_deploy("web", |d| {
            d["spec"]["template"]["spec"]["containers"][0]["image"] = json!("nginx:2");
        });
        c.run(Duration::from_secs(120));
        let d = c.deploy("web");
        assert_rolled_out(&d, 2);
        assert_eq!(
            d["metadata"]["annotations"]["deployment.kubernetes.io/revision"],
            "4"
        );
        let rss = c.replicasets();
        assert_eq!(rss.len(), 2);
        let back = rss
            .iter()
            .find(|r| image_of(&r["spec"]["template"]) == "nginx:2")
            .unwrap();
        assert_eq!(
            back["metadata"]["annotations"]["deployment.kubernetes.io/revision"],
            "4"
        );
        assert_eq!(
            back["metadata"]["annotations"]["deployment.kubernetes.io/revision-history"],
            "2"
        );
    }

    /// Found by `testing/sim/tests/workloads.rs`: a rollback to an
    /// earlier ReplicaSet updates its revision annotations, and the scale
    /// in the same round was dropped as a second write, so the Deployment
    /// reported the new generation observed with the ReplicaSet still
    /// over `replicas + maxSurge`.
    #[test]
    fn rollback_scales_in_the_round_it_syncs_annotations() {
        let mut c = Cluster::new(8);
        let mut d = deployment("web", 3, "nginx:1");
        d["spec"]["strategy"] = json!({"type": "RollingUpdate",
            "rollingUpdate": {"maxSurge": 0, "maxUnavailable": 1}});
        create(&mut c, &d);
        c.run(Duration::from_secs(60));
        c.update_deploy("web", |d| {
            d["spec"]["template"]["spec"]["containers"][0]["image"] = json!("nginx:2");
        });
        c.m.step(&mut c.api, "c");
        c.update_deploy("web", |d| {
            d["spec"]["replicas"] = json!(0);
            d["spec"]["template"]["spec"]["containers"][0]["image"] = json!("nginx:1");
        });
        c.m.step(&mut c.api, "c");
        let d = c.deploy("web");
        assert_eq!(
            d["status"]["observedGeneration"],
            d["metadata"]["generation"]
        );
        for rs in c.replicasets() {
            assert_eq!(rs["spec"]["replicas"], 0, "{}", object::name(&rs));
        }
    }

    #[test]
    fn replicaset_adopts_and_releases_pods() {
        let mut c = Cluster::new(7);
        let pods = "/api/v1/namespaces/default/pods";
        let orphan = json!({"metadata": {"name": "stray", "labels": {"app": "rs"}},
            "spec": {"containers": [{"name": "c", "image": "x"}]}});
        assert_eq!(c.req("POST", pods, Some(&orphan)).0, 201);
        let rs = json!({"metadata": {"name": "rs"}, "spec": {"replicas": 2,
            "selector": {"matchLabels": {"app": "rs"}},
            "template": {"metadata": {"labels": {"app": "rs"}},
                "spec": {"containers": [{"name": "c", "image": "y"}]}}}});
        let rss = "/apis/apps/v1/namespaces/default/replicasets";
        assert_eq!(c.req("POST", rss, Some(&rs)).0, 201);
        c.run(Duration::from_secs(60));
        let stray = c.get(&format!("{pods}/stray"));
        assert_eq!(
            stray["metadata"]["ownerReferences"][0]["name"], "rs",
            "adopted"
        );
        assert_eq!(c.pods().len(), 2, "the orphan counts toward replicas");
        let st = c.get(&format!("{rss}/rs"))["status"].clone();
        assert_eq!(st["readyReplicas"], 2, "{st}");

        // Relabelled out of the selector: released, and replaced.
        let mut p = c.get(&format!("{pods}/stray"));
        p["metadata"]["labels"]["app"] = json!("other");
        assert_eq!(c.req("PUT", &format!("{pods}/stray"), Some(&p)).0, 200);
        c.run(Duration::from_secs(60));
        let stray = c.get(&format!("{pods}/stray"));
        assert!(
            stray["metadata"]["ownerReferences"]
                .as_array()
                .is_none_or(|o| o.is_empty()),
            "released: {stray}"
        );
        assert_eq!(c.pods().len(), 3);
        assert_eq!(c.get(&format!("{rss}/rs"))["status"]["replicas"], 2);
    }

    #[test]
    fn deleting_a_deployment_removes_its_pods() {
        let mut c = Cluster::new(6);
        create(&mut c, &deployment("web", 3, "nginx:1"));
        c.run(Duration::from_secs(60));
        let (s, _) = c.req("DELETE", &format!("{DEPLOYS}/web"), None);
        assert_eq!(s, 200);
        c.run(Duration::from_secs(120));
        assert!(c.replicasets().is_empty());
        assert!(c.pods().is_empty());
    }
}
