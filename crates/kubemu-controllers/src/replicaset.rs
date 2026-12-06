//! The ReplicaSet controller (upstream `pkg/controller/replicaset`): keeps
//! `spec.replicas` active pods for each ReplicaSet, adopting orphans it
//! selects and releasing pods it no longer selects, and reports their
//! counts in its status. Events: `SuccessfulCreate` and `SuccessfulDelete`
//! per pod (upstream `RealPodControl`).
//!
//! Upstream batches creates in slow-start waves and remembers what it
//! asked for ("expectations") until its informer catches up. Here every
//! round reads a consistent view taken after the last round's writes, so
//! neither is needed: missing pods are created at once.

use std::collections::BTreeMap;

use kubemu_api::object;
use kubemu_env::{Env, MonoTime};
use serde_json::{Value, json};

use crate::events::{CREATED_NAME, Event, NORMAL};
use crate::workload::{
    available_at, claim, controller_of, controller_ref, deletion_order, earliest, is_active,
    is_available, is_ready, labels_of, pod_from_template, pods_prefix, replicas, selector_matches,
    wall_secs, with_status,
};
use crate::{Action, Controller, View, res};

const COMPONENT: &str = "replicaset-controller";

#[derive(Debug)]
pub struct ReplicaSetController {
    env: Env,
}

impl ReplicaSetController {
    pub fn new(env: Env) -> Self {
        Self { env }
    }
}

impl Controller for ReplicaSetController {
    fn name(&self) -> &'static str {
        "replicaset"
    }

    fn reconcile(&mut self, view: View<'_>, now: MonoTime) -> Vec<Action> {
        let rs_r = res("apps", "replicasets");
        let pods_r = res("", "pods");
        let wall = wall_secs(&self.env);
        let mut actions = Vec::new();
        let mut wake = None;
        // Pods by namespace with their controller's UID, read once per
        // round rather than once per ReplicaSet: claim needs only a
        // ReplicaSet's own pods and orphans (issue #49).
        let mut pods: BTreeMap<&str, Vec<(Option<&Value>, &Value)>> = BTreeMap::new();
        for p in view.list(pods_r, None) {
            let by = controller_of(p).map(|r| &r["uid"]);
            pods.entry(object::namespace(p)).or_default().push((by, p));
        }
        for rs in view.list(rs_r, None) {
            let ns = object::namespace(rs);
            let selector = &rs["spec"]["selector"];
            let uid = &rs["metadata"]["uid"];
            let candidates = pods
                .get(ns)
                .into_iter()
                .flatten()
                .filter(|(by, _)| by.is_none_or(|u| u == uid))
                .map(|(_, p)| *p);
            let claimed = claim(rs, rs_r, selector, candidates, pods_r);
            actions.extend(claimed.actions);
            let mut active: Vec<&Value> = claimed
                .owned
                .iter()
                .copied()
                .filter(|p| is_active(p))
                .collect();
            let terminating = claimed
                .owned
                .iter()
                .filter(|p| object::is_deleting(p) && !crate::workload::is_terminal(p))
                .count();

            if !object::is_deleting(rs) {
                let want = replicas(rs);
                let have = active.len() as i64;
                if have < want {
                    let prefix = pods_prefix(rs);
                    for _ in have..want {
                        let pod = pod_from_template(
                            &rs["spec"]["template"],
                            None,
                            &prefix,
                            controller_ref(rs, rs_r),
                        );
                        let msg = format!("Created pod: {CREATED_NAME}");
                        let ev = Event::about(COMPONENT, rs, NORMAL, "SuccessfulCreate", msg);
                        actions.push(Action::create(pods_r, ns, &pod).then(ev));
                    }
                } else if have > want {
                    active.sort_by(|a, b| deletion_order(a, b));
                    for p in active.drain(..(have - want) as usize) {
                        let msg = format!("Deleted pod: {}", object::name(p));
                        let ev = Event::about(COMPONENT, rs, NORMAL, "SuccessfulDelete", msg);
                        actions.push(Action::delete(pods_r, p, "Background", None).then(ev));
                    }
                }
            }

            let min_ready = rs["spec"]["minReadySeconds"].as_i64().unwrap_or(0);
            let template_labels =
                &json!({"matchLabels": rs["spec"]["template"]["metadata"]["labels"].clone()});
            let mut status = rs["status"].clone();
            if !status.is_object() {
                status = json!({});
            }
            status["replicas"] = json!(active.len());
            status["fullyLabeledReplicas"] = json!(
                active
                    .iter()
                    .filter(|p| selector_matches(template_labels, labels_of(p)))
                    .count()
            );
            status["readyReplicas"] = json!(active.iter().filter(|p| is_ready(p)).count());
            status["availableReplicas"] = json!(
                active
                    .iter()
                    .filter(|p| is_available(p, min_ready, wall))
                    .count()
            );
            status["terminatingReplicas"] = json!(terminating);
            status["observedGeneration"] = rs["metadata"]["generation"].clone();
            for p in &active {
                if !is_available(p, min_ready, wall) {
                    wake = earliest(wake, available_at(p, min_ready, &self.env, now));
                }
            }
            if let Some(updated) = with_status(rs, status) {
                actions.push(Action::update(rs_r, &updated, Some("status")));
            }
        }
        actions.extend(wake.map(Action::RequeueAt));
        actions
    }
}
