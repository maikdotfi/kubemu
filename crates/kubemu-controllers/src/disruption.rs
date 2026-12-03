//! The disruption controller (upstream `pkg/controller/disruption`,
//! v1.37.3): each PodDisruptionBudget's status from the pods it selects
//! and their controllers' scale, and the reset of stale `DisruptionTarget`
//! pod conditions an eviction left on a pod that was not deleted.
//!
//! - `expectedPods`: with an integer `minAvailable`, the selected pods;
//!   otherwise the sum of their controllers' replicas (ReplicationController,
//!   Deployment through its ReplicaSet, ReplicaSet, StatefulSet, else any
//!   kind with `/scale`, custom resources through their CRD's
//!   `specReplicasPath`). A pod without a controller or whose controller
//!   is gone fails the sync, which sets `disruptionsAllowed` to 0 with a
//!   `SyncFailed` condition (upstream's `failSafe`).
//! - `currentHealthy`: Ready pods, not terminating, not in
//!   `disruptedPods`. Entries of `disruptedPods` (written by evictions)
//!   expire after two minutes.
//! - Not ported: the events (`NoPods`, `UnmanagedPods`, `NotDeleted`,
//!   `CalculateExpectedPodCountFailed`).

use std::collections::BTreeMap;

use kubemu_api::eviction::{set_disruption_allowed, update_disruption_allowed};
use kubemu_api::{meta, object};
use kubemu_env::{Env, MonoTime};
use serde_json::{Map, Value, json};

use crate::workload::{
    controller_of, is_ready, is_terminal, labels_of, selector_matches, wall_secs,
};
use crate::{Action, Controller, View, res};

/// `DeletionTimeout`: how long an evicted pod may stay before it counts
/// as healthy again.
const DELETION_TIMEOUT: u64 = 120;
/// `stalePodDisruptionTimeout`.
const STALE_DISRUPTION_TIMEOUT: u64 = 120;

#[derive(Debug)]
pub struct DisruptionController {
    env: Env,
}

impl DisruptionController {
    pub fn new(env: Env) -> Self {
        Self { env }
    }
}

/// `intstr.GetScaledValueFromIntOrPercent`, rounding up; an error for a
/// malformed percentage.
fn scaled(v: &Value, total: i64) -> Result<i64, String> {
    match v {
        Value::String(s) => {
            let p: i64 = s
                .strip_suffix('%')
                .and_then(|p| p.parse().ok())
                .ok_or_else(|| {
                    "invalid value for IntOrString: invalid type: string is not a percentage"
                        .to_owned()
                })?;
            Ok((p * total + 99).div_euclid(100))
        }
        v => Ok(v.as_i64().unwrap_or(0)),
    }
}

fn generation(obj: &Value) -> i64 {
    obj["metadata"]["generation"].as_i64().unwrap_or(0)
}

fn group_of(api_version: &str) -> &str {
    api_version.rsplit_once('/').map_or("", |(g, _)| g)
}

/// A controller's UID and replicas, as one of upstream's finders finds it.
type Scale = (String, i64);

fn replicas(obj: &Value) -> i64 {
    obj["spec"]["replicas"].as_i64().unwrap_or(1)
}

fn found(obj: Option<&Value>, r: &Value) -> Option<Value> {
    obj.filter(|o| object::uid(o) == r["uid"].as_str()).cloned()
}

/// Upstream's finders in order, for one pod's controller reference.
fn find_scale(view: View<'_>, r: &Value, ns: &str) -> Result<Option<Scale>, String> {
    let kind = r["kind"].as_str().unwrap_or("");
    let group = group_of(r["apiVersion"].as_str().unwrap_or(""));
    let name = r["name"].as_str().unwrap_or("");
    let apps = matches!(group, "apps" | "extensions");
    let uid = |o: &Value| object::uid(o).unwrap_or("").to_owned();
    if kind == "ReplicationController"
        && group.is_empty()
        && let Some(rc) = found(view.get(res("", "replicationcontrollers"), ns, name), r)
    {
        return Ok(Some((uid(&rc), replicas(&rc))));
    }
    if kind == "ReplicaSet"
        && apps
        && let Some(rs) = found(view.get(res("apps", "replicasets"), ns, name), r)
    {
        // A Deployment's ReplicaSet counts as the Deployment.
        match controller_of(&rs) {
            Some(d) if d["kind"] == "Deployment" => {
                if group_of(d["apiVersion"].as_str().unwrap_or("")) == "apps"
                    && let Some(dep) = found(
                        view.get(
                            res("apps", "deployments"),
                            ns,
                            d["name"].as_str().unwrap_or(""),
                        ),
                        d,
                    )
                {
                    return Ok(Some((uid(&dep), replicas(&dep))));
                }
            }
            _ => return Ok(Some((uid(&rs), replicas(&rs)))),
        }
    }
    if kind == "StatefulSet"
        && group == "apps"
        && let Some(ss) = found(view.get(res("apps", "statefulsets"), ns, name), r)
    {
        return Ok(Some((uid(&ss), replicas(&ss))));
    }
    scale_controller(view, r, ns)
}

/// `getScaleController`: any kind with a `/scale` subresource.
fn scale_controller(view: View<'_>, r: &Value, ns: &str) -> Result<Option<Scale>, String> {
    let api_version = r["apiVersion"].as_str().unwrap_or("");
    let (group, version) = api_version.rsplit_once('/').unwrap_or(("", api_version));
    let kind = r["kind"].as_str().unwrap_or("");
    let name = r["name"].as_str().unwrap_or("");
    let no_match = || format!("no matches for kind {kind:?} in version {api_version:?}");
    if let Some(b) = kubemu_api::served()
        .iter()
        .find(|b| b.group == group && b.version == version && b.kind == kind)
    {
        if b.subresource("scale").is_none() {
            let gr = if group.is_empty() {
                b.plural.to_owned()
            } else {
                format!("{}.{group}", b.plural)
            };
            return Err(format!("{gr} does not implement the scale subresource"));
        }
        return Ok(found(view.get(b, ns, name), r)
            .map(|o| (object::uid(&o).unwrap_or("").to_owned(), replicas(&o))));
    }
    // A custom resource: its CRD says where the replicas are.
    let crd = view
        .list(
            res("apiextensions.k8s.io", "customresourcedefinitions"),
            None,
        )
        .into_iter()
        .find(|c| c["spec"]["group"] == group && c["spec"]["names"]["kind"] == kind)
        .ok_or_else(no_match)?;
    let v = crd["spec"]["versions"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|v| v["name"] == version && v["served"] == true)
        .ok_or_else(no_match)?;
    let plural = crd["spec"]["names"]["plural"].as_str().unwrap_or("");
    let Some(path) = v["subresources"]["scale"]["specReplicasPath"].as_str() else {
        return Err(format!(
            "{plural}.{group} does not implement the scale subresource"
        ));
    };
    let Some(obj) = found(view.get_custom(group, plural, ns, name), r) else {
        return Ok(None);
    };
    let mut at = &obj;
    for seg in path.trim_start_matches('.').split('.') {
        at = &at[seg];
    }
    Ok(Some((
        object::uid(&obj).unwrap_or("").to_owned(),
        at.as_i64().unwrap_or(0),
    )))
}

/// `getExpectedPodCount`: (expectedPods, desiredHealthy).
fn expected(view: View<'_>, pdb: &Value, pods: &[&Value]) -> Result<(i64, i64), String> {
    let spec = &pdb["spec"];
    let scale = || -> Result<i64, String> {
        let mut by_uid: BTreeMap<String, i64> = BTreeMap::new();
        let mut seen: Vec<&str> = Vec::new();
        for p in pods {
            let Some(r) = controller_of(p) else {
                continue; // unmanaged: upstream only records an event
            };
            let ruid = r["uid"].as_str().unwrap_or("");
            if seen.contains(&ruid) {
                continue;
            }
            seen.push(ruid);
            match find_scale(view, r, object::namespace(p))? {
                Some((uid, n)) => {
                    by_uid.insert(uid, n);
                }
                None => {
                    return Err(format!(
                        "found no controllers for pod {:?}",
                        object::name(p)
                    ));
                }
            }
        }
        Ok(by_uid.values().sum())
    };
    if !spec["maxUnavailable"].is_null() {
        let expected = scale()?;
        let max = scaled(&spec["maxUnavailable"], expected)?;
        Ok((expected, (expected - max).max(0)))
    } else if let Some(n) = spec["minAvailable"].as_i64() {
        Ok((pods.len() as i64, n))
    } else if spec["minAvailable"].is_string() {
        let expected = scale()?;
        Ok((expected, scaled(&spec["minAvailable"], expected)?))
    } else {
        Ok((0, 0))
    }
}

/// `pdbhelper.ConditionsAreUpToDate`.
fn conditions_up_to_date(pdb: &Value) -> bool {
    let st = &pdb["status"];
    let Some(c) = st["conditions"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|c| c["type"] == "DisruptionAllowed")
    else {
        return false;
    };
    if st["observedGeneration"].as_i64().unwrap_or(0) != generation(pdb) {
        return false;
    }
    if st["disruptionsAllowed"].as_i64().unwrap_or(0) > 0 {
        c["status"] == "True" && c["reason"] == "SufficientPods"
    } else {
        c["status"] == "False" && c["reason"] == "InsufficientPods"
    }
}

impl DisruptionController {
    fn sync(
        &self,
        view: View<'_>,
        pdb: &Value,
        now: MonoTime,
        actions: &mut Vec<Action>,
    ) -> Option<MonoTime> {
        let pdbr = res("policy", "poddisruptionbudgets");
        let ns = object::namespace(pdb);
        let wall = wall_secs(&self.env);
        let ts = meta::rfc3339(wall);
        let pods: Vec<&Value> = view
            .list(res("", "pods"), Some(ns))
            .into_iter()
            .filter(|p| selector_matches(&pdb["spec"]["selector"], labels_of(p)))
            .collect();
        let (expected, desired) = match expected(view, pdb, &pods) {
            Ok(v) => v,
            Err(e) => {
                // failSafe: no disruptions while the status cannot be computed.
                let mut obj = pdb.clone();
                obj["status"]["disruptionsAllowed"] = json!(0);
                set_disruption_allowed(&mut obj["status"], false, "SyncFailed", &e, &ts);
                if obj["status"] != pdb["status"] {
                    actions.push(Action::update(pdbr, &obj, Some("status")));
                }
                return None;
            }
        };
        // buildDisruptedPodMap: entries of live pods not yet expired.
        let recorded = &pdb["status"]["disruptedPods"];
        let mut disrupted = Map::new();
        let mut recheck: Option<u64> = None;
        for p in &pods {
            if object::is_deleting(p) {
                continue;
            }
            let Some(t) = recorded[object::name(p)].as_str() else {
                continue;
            };
            let Some(at) = meta::parse_rfc3339(t) else {
                continue;
            };
            let expires = at + DELETION_TIMEOUT;
            if expires >= wall {
                recheck = Some(recheck.map_or(expires, |r| r.min(expires)));
                disrupted.insert(object::name(p).to_owned(), json!(t));
            }
        }
        let healthy = pods
            .iter()
            .filter(|p| {
                !object::is_deleting(p) && !disrupted.contains_key(object::name(p)) && is_ready(p)
            })
            .count() as i64;
        let allowed = if expected <= 0 {
            0
        } else {
            (healthy - desired).max(0)
        };
        let st = &pdb["status"];
        let observed = generation(pdb);
        let same_map = st["disruptedPods"]
            .as_object()
            .map_or(disrupted.is_empty(), |m| *m == disrupted);
        let unchanged = st["currentHealthy"].as_i64() == Some(healthy)
            && st["desiredHealthy"].as_i64() == Some(desired)
            && st["expectedPods"].as_i64() == Some(expected)
            && st["disruptionsAllowed"].as_i64() == Some(allowed)
            && same_map
            && st["observedGeneration"].as_i64().unwrap_or(0) == observed
            && conditions_up_to_date(pdb);
        if !unchanged {
            let mut status = json!({
                "disruptionsAllowed": allowed,
                "currentHealthy": healthy,
                "desiredHealthy": desired,
                "expectedPods": expected,
            });
            if observed > 0 {
                status["observedGeneration"] = json!(observed);
            }
            if !disrupted.is_empty() {
                status["disruptedPods"] = Value::Object(disrupted);
            }
            if let Some(c) = st["conditions"].as_array() {
                status["conditions"] = json!(c);
            }
            update_disruption_allowed(&mut status, &ts);
            let mut obj = pdb.clone();
            obj["status"] = status;
            actions.push(Action::update(pdbr, &obj, Some("status")));
        }
        recheck.map(|r| after_secs(now, r + 1 - wall))
    }

    /// `syncStalePodDisruption`: a `DisruptionTarget` condition on a pod
    /// still running two minutes later goes False.
    fn stale(&self, view: View<'_>, now: MonoTime, actions: &mut Vec<Action>) -> Option<MonoTime> {
        let wall = wall_secs(&self.env);
        let mut wake: Option<MonoTime> = None;
        for p in view.list(res("", "pods"), None) {
            if object::is_deleting(p) || is_terminal(p) {
                continue;
            }
            let conds = p["status"]["conditions"].as_array();
            let Some(i) =
                conds.and_then(|c| c.iter().position(|c| c["type"] == "DisruptionTarget"))
            else {
                continue;
            };
            let c = &p["status"]["conditions"][i];
            if c["status"] != "True" || c["reason"] == "TerminationByKubelet" {
                continue;
            }
            let since = c["lastTransitionTime"]
                .as_str()
                .and_then(meta::parse_rfc3339)
                .unwrap_or(0);
            let due = since + STALE_DISRUPTION_TIMEOUT;
            if due > wall {
                let t = after_secs(now, due - wall);
                wake = Some(wake.map_or(t, |w| w.min(t)));
                continue;
            }
            let mut obj = p.clone();
            obj["status"]["conditions"][i] = json!({
                "type": "DisruptionTarget", "status": "False",
                "lastProbeTime": null, "lastTransitionTime": meta::rfc3339(wall),
            });
            actions.push(Action::update(res("", "pods"), &obj, Some("status")));
        }
        wake
    }
}

fn after_secs(now: MonoTime, secs: u64) -> MonoTime {
    MonoTime(now.0 + secs * 1_000_000_000)
}

impl Controller for DisruptionController {
    fn name(&self) -> &'static str {
        "disruption"
    }

    fn reconcile(&mut self, view: View<'_>, now: MonoTime) -> Vec<Action> {
        let mut actions = Vec::new();
        let mut wake = self.stale(view, now, &mut actions);
        for pdb in view.list(res("policy", "poddisruptionbudgets"), None) {
            if let Some(t) = self.sync(view, pdb, now, &mut actions) {
                wake = Some(wake.map_or(t, |w| w.min(t)));
            }
        }
        actions.extend(wake.map(Action::RequeueAt));
        actions
    }
}

#[cfg(test)]
mod tests;
