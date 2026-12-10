//! The scheduler (PLAN.md §2.2): trivial placement with no capacity
//! accounting (PLAN.md §0: requests and limits are not enforced).
//!
//! A pod for `default-scheduler` without a node goes to a node that is
//! Ready, schedulable, matches its `nodeSelector` and required node
//! affinity (as the DaemonSet controller matches them) and whose
//! `NoSchedule` taints it tolerates; the least loaded wins, ties broken by the Env's
//! RNG. It is bound through `pods/binding`, as upstream does. A pod no
//! node fits gets `PodScheduled=False` with reason `Unschedulable`.
//!
//! A pod whose PersistentVolumeClaims are missing, deleting or unbound
//! waits, as upstream's VolumeBinding plugin makes it.
//!
//! Events (ADR 0023) as upstream's `tools/events` recorder writes them:
//! `Scheduled` on a successful binding, `FailedScheduling` whenever the
//! `PodScheduled` condition's message changes (upstream also repeats it on
//! each retry, which only counts up the event's series).
//!
//! Not yet: preferred node affinity, pod (anti-)affinity, topology spread,
//! preemption.

use std::collections::BTreeMap;

use kubemu_api::object;
use kubemu_controllers::events::{self, Event, NORMAL, Source, WARNING};
use kubemu_controllers::{Action, Controller, View, res};
use kubemu_env::{Env, MonoTime};
use serde_json::{Value, json};

pub const NAME: &str = "default-scheduler";

/// An event about `pod` (upstream's reporting instance is
/// `default-scheduler-<hostname>`).
fn event(
    pod: &Value,
    type_: &'static str,
    reason: &str,
    action: &'static str,
    msg: String,
) -> Event {
    let source = Source::Series {
        controller: NAME,
        instance: format!("{NAME}-kubemu"),
        action,
    };
    Event::new(source, events::reference(pod), type_, reason, msg)
}

#[derive(Debug)]
pub struct Scheduler {
    env: Env,
}

impl Scheduler {
    pub fn new(env: Env) -> Self {
        Self { env }
    }
}

fn ready(node: &Value) -> bool {
    node["status"]["conditions"]
        .as_array()
        .into_iter()
        .flatten()
        .any(|c| c["type"] == "Ready" && c["status"] == "True")
}

fn tolerates(pod: &Value, taint: &Value) -> bool {
    pod["spec"]["tolerations"]
        .as_array()
        .into_iter()
        .flatten()
        .any(|t| {
            let key_ok = t["key"].as_str().unwrap_or("").is_empty() && t["operator"] == "Exists"
                || t["key"] == taint["key"];
            let op_ok = match t["operator"].as_str().unwrap_or("Equal") {
                "Exists" => true,
                _ => t["value"].as_str().unwrap_or("") == taint["value"].as_str().unwrap_or(""),
            };
            let effect_ok = t["effect"]
                .as_str()
                .is_none_or(|e| e.is_empty() || taint["effect"] == e);
            key_ok && op_ok && effect_ok
        })
}

/// Why `node` cannot take `pod`, if it cannot.
fn misfit(pod: &Value, node: &Value) -> Option<&'static str> {
    if !ready(node) {
        return Some("node(s) were not ready");
    }
    if node["spec"]["unschedulable"] == true {
        return Some("node(s) were unschedulable");
    }
    if !kubemu_controllers::daemonset::node_matches(&pod["spec"], node) {
        return Some("node(s) didn't match Pod's node affinity/selector");
    }
    let untolerated = node["spec"]["taints"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|t| matches!(t["effect"].as_str(), Some("NoSchedule" | "NoExecute")))
        .any(|t| !tolerates(pod, t));
    if untolerated {
        return Some("node(s) had untolerated taint(s)");
    }
    None
}

fn unschedulable_message(n: usize, reasons: &BTreeMap<&str, usize>) -> String {
    let parts: Vec<String> = reasons.iter().map(|(r, c)| format!("{c} {r}")).collect();
    format!("0/{n} nodes are available: {}.", parts.join(", "))
}

impl Controller for Scheduler {
    fn name(&self) -> &'static str {
        "scheduler"
    }

    fn user_agent(&self) -> &'static str {
        kubemu_controllers::SCHEDULER_UA
    }

    fn reconcile(&mut self, view: View<'_>, _now: MonoTime) -> Vec<Action> {
        let pods = res("", "pods");
        let nodes = view.list(res("", "nodes"), None);
        let all_pods = view.list(pods, None);
        let mut load: BTreeMap<&str, usize> = BTreeMap::new();
        for p in &all_pods {
            if let Some(n) = p["spec"]["nodeName"].as_str().filter(|n| !n.is_empty()) {
                *load.entry(n).or_default() += 1;
            }
        }
        let mut actions = Vec::new();
        for pod in all_pods {
            let unbound = pod["spec"]["nodeName"].as_str().unwrap_or("").is_empty();
            let mine = pod["spec"]["schedulerName"].as_str().unwrap_or(NAME) == NAME;
            if !unbound || !mine || object::is_deleting(pod) {
                continue;
            }
            let mut reasons: BTreeMap<&str, usize> = BTreeMap::new();
            let mut fits: Vec<&str> = Vec::new();
            // VolumeBinding's PreFilter rejects the pod on every node.
            let claims = kubemu_controllers::volume::unschedulable_claims(view, pod);
            if claims.is_none() {
                for n in &nodes {
                    match misfit(pod, n) {
                        Some(r) => *reasons.entry(r).or_default() += 1,
                        None => fits.push(object::name(n)),
                    }
                }
            }
            let ns = object::namespace(pod);
            let name = object::name(pod);
            if fits.is_empty() {
                let msg = match &claims {
                    Some(c) => format!("0/{} nodes are available: {c}.", nodes.len()),
                    None => unschedulable_message(nodes.len(), &reasons),
                };
                let cur = pod["status"]["conditions"]
                    .as_array()
                    .and_then(|cs| cs.iter().find(|c| c["type"] == "PodScheduled"));
                if cur.is_none_or(|c| c["message"] != msg.as_str()) {
                    let mut p = pod.clone();
                    let mut conds: Vec<Value> = p["status"]["conditions"]
                        .as_array()
                        .cloned()
                        .unwrap_or_default()
                        .into_iter()
                        .filter(|c| c["type"] != "PodScheduled")
                        .collect();
                    conds.push(json!({
                        "type": "PodScheduled",
                        "status": "False",
                        "reason": "Unschedulable",
                        "message": msg,
                        "lastProbeTime": null,
                        "lastTransitionTime": object::rfc3339_now(&self.env),
                    }));
                    p["status"]["conditions"] = json!(conds);
                    actions.push(Action::update(pods, &p, Some("status")));
                    let ev = event(pod, WARNING, "FailedScheduling", "Scheduling", msg);
                    actions.push(Action::Event(ev));
                }
                continue;
            }
            let least = fits
                .iter()
                .map(|n| load.get(n).copied().unwrap_or(0))
                .min()
                .unwrap_or(0);
            let best: Vec<&str> = fits
                .into_iter()
                .filter(|n| load.get(n).copied().unwrap_or(0) == least)
                .collect();
            let node = best[self.env.rng.below(best.len() as u64) as usize];
            *load.entry(node).or_default() += 1;
            let binding = json!({
                "apiVersion": "v1",
                "kind": "Binding",
                "metadata": {"name": name, "namespace": ns},
                "target": {"apiVersion": "v1", "kind": "Node", "name": node},
            });
            let msg = format!("Successfully assigned {ns}/{name} to {node}");
            let ev = event(pod, NORMAL, "Scheduled", "Binding", msg);
            actions.push(Action::post(pods, ns, name, "binding", &binding).then(ev));
        }
        actions
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use kubemu_api::{Api, HttpRequest};
    use kubemu_controllers::Manager;
    use kubemu_controllers::kubelet::Kubelet;
    use kubemu_env_sim::SimEnv;

    #[test]
    fn binds_to_fitting_nodes() {
        let sim = SimEnv::new(2);
        let mut api = Api::new(sim.env.clone());
        api.add_cluster("c");
        let mut m = Manager::new(vec![
            Box::new(kubemu_controllers::nodeipam::NodeIpamController::new(
                api.network("c").unwrap().pod_cidr,
            )),
            Box::new(Kubelet::sim(sim.env.clone(), "n1")),
            Box::new(Kubelet::sim(sim.env.clone(), "n2")),
            Box::new(Scheduler::new(sim.env.clone())),
        ]);
        m.settle(&mut api, "c", 3);
        let pods = "/api/v1/namespaces/default/pods";
        let post = |api: &mut Api, b: Value| {
            api.handle("c", &HttpRequest::new("POST", pods).json(&b))
                .status()
        };
        post(
            &mut api,
            json!({"metadata": {"name": "ok"}, "spec": {"containers": [{"name": "c", "image": "i"}]}}),
        );
        post(
            &mut api,
            json!({"metadata": {"name": "picky"}, "spec": {"nodeSelector": {"disk": "ssd"}, "containers": [{"name": "c", "image": "i"}]}}),
        );
        post(
            &mut api,
            json!({"metadata": {"name": "other"}, "spec": {"schedulerName": "custom", "containers": [{"name": "c", "image": "i"}]}}),
        );
        // Required node affinity: by field (as DaemonSet pods are pinned)
        // and by label; the least loaded node would take some otherwise.
        let affinity = |term: Value| json!({"nodeAffinity": {"requiredDuringSchedulingIgnoredDuringExecution": {"nodeSelectorTerms": [term]}}});
        for i in 0..4 {
            let term = if i % 2 == 0 {
                json!({"matchFields": [{"key": "metadata.name", "operator": "In", "values": ["n2"]}]})
            } else {
                json!({"matchExpressions": [{"key": "kubernetes.io/hostname", "operator": "In", "values": ["n2"]}]})
            };
            post(
                &mut api,
                json!({"metadata": {"name": format!("pinned-{i}")}, "spec": {"affinity": affinity(term), "containers": [{"name": "c", "image": "i"}]}}),
            );
        }
        post(
            &mut api,
            json!({"metadata": {"name": "nowhere"}, "spec": {"affinity": affinity(json!({"matchFields": [{"key": "metadata.name", "operator": "In", "values": ["n3"]}]})), "containers": [{"name": "c", "image": "i"}]}}),
        );
        m.settle(&mut api, "c", 3);
        let get = |api: &mut Api, n: &str| {
            api.handle("c", &HttpRequest::new("GET", &format!("{pods}/{n}")))
                .response()
                .value()
                .unwrap()
        };
        assert!(get(&mut api, "ok")["spec"]["nodeName"].is_string());
        for i in 0..4 {
            let p = get(&mut api, &format!("pinned-{i}"));
            assert_eq!(p["spec"]["nodeName"], "n2", "pinned-{i}");
        }
        assert!(get(&mut api, "nowhere")["spec"]["nodeName"].is_null());
        let picky = get(&mut api, "picky");
        assert!(picky["spec"]["nodeName"].is_null());
        assert_eq!(picky["status"]["conditions"][0]["reason"], "Unschedulable");
        assert_eq!(
            picky["status"]["conditions"][0]["message"],
            "0/2 nodes are available: 2 node(s) didn't match Pod's node affinity/selector."
        );
        assert!(get(&mut api, "other")["spec"]["nodeName"].is_null());
        assert_eq!(m.step(&mut api, "c").requests, 0, "quiet once settled");

        // Events (ADR 0023), with the scheduler's events.k8s.io shape.
        let r = HttpRequest::new("GET", "/api/v1/namespaces/default/events");
        let v = api.handle("c", &r).response().value().unwrap();
        let ev = |pod: &str| -> Vec<Value> {
            v["items"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|e| e["involvedObject"]["name"] == pod)
                .cloned()
                .collect()
        };
        let ok = ev("ok");
        let node = get(&mut api, "ok")["spec"]["nodeName"].clone();
        assert_eq!(ok.len(), 1, "{ok:?}");
        assert_eq!(ok[0]["reason"], "Scheduled");
        assert_eq!(ok[0]["action"], "Binding");
        assert_eq!(ok[0]["reportingComponent"], NAME);
        assert_eq!(
            ok[0]["message"],
            format!(
                "Successfully assigned default/ok to {}",
                node.as_str().unwrap()
            )
        );
        assert!(ok[0]["eventTime"].as_str().unwrap().ends_with('Z'));
        let picky = ev("picky");
        assert_eq!(picky.len(), 1, "{picky:?}");
        assert_eq!(picky[0]["type"], "Warning");
        assert_eq!(picky[0]["reason"], "FailedScheduling");
        assert_eq!(
            picky[0]["message"],
            "0/2 nodes are available: 2 node(s) didn't match Pod's node affinity/selector."
        );
        assert!(ev("other").is_empty());
    }

    #[test]
    fn taints() {
        let t = json!({"key": "k", "value": "v", "effect": "NoSchedule"});
        let pod = |tol: Value| json!({"spec": {"tolerations": tol}});
        assert!(!tolerates(&pod(json!([])), &t));
        assert!(tolerates(
            &pod(json!([{"key": "k", "operator": "Equal", "value": "v"}])),
            &t
        ));
        assert!(tolerates(&pod(json!([{"operator": "Exists"}])), &t));
        assert!(!tolerates(&pod(json!([{"key": "k", "value": "w"}])), &t));
    }
}
