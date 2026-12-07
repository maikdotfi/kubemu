//! The HorizontalPodAutoscaler controller (ADR 0039): v1.37.3's
//! `pkg/controller/podautoscaler` `reconcileAutoscaler` as kind runs it,
//! with no metrics-server. A target outside `[minReplicas, maxReplicas]`
//! is moved to the bound through its scale subresource; a target with no
//! replicas is left alone; a target within its bounds is never scaled, and
//! its HPA reports why (each metric's API is missing), with upstream's
//! conditions, events and status. Each HPA syncs every 15 s (upstream's
//! resync period) and when its spec or its target's scale changes.
//!
//! Not ported: the replica calculator, `behavior` and stabilization (only
//! used with metrics), the ambiguous-selector check between HPAs.

use std::collections::{BTreeMap, BTreeSet};

use kubemu_api::{HttpRequest, meta, object};
use kubemu_env::{Env, MonoTime};
use serde_json::{Value, json};

use crate::events::{Event, NORMAL, WARNING};
use crate::workload::wall_secs;
use crate::{Action, Controller, View, res};

const COMPONENT: &str = "horizontal-pod-autoscaler";
/// `--horizontal-pod-autoscaler-sync-period`.
const SYNC_NS: u64 = 15_000_000_000;

#[derive(Debug)]
pub struct HorizontalPodAutoscalerController {
    env: Env,
    /// Per HPA uid: when it last synced, and what it saw.
    synced: BTreeMap<String, (MonoTime, Value)>,
}

impl HorizontalPodAutoscalerController {
    pub fn new(env: Env) -> Self {
        Self {
            env,
            synced: BTreeMap::new(),
        }
    }
}

/// A target's scale, as the scale subresource shows it.
struct Target {
    path: String,
    replicas: i64,
    selector: String,
}

/// `RESTMappings` of the target's group and kind (any version), then a
/// GET of its scale.
fn target(view: View<'_>, ns: &str, r: &Value) -> Result<Target, String> {
    let api_version = r["apiVersion"].as_str().unwrap_or("");
    let group = match api_version.matches('/').count() {
        0 => "",
        1 => api_version.split_once('/').map_or("", |(g, _)| g),
        _ => return Err(format!("unexpected GroupVersion string: {api_version}")),
    };
    let kind = r["kind"].as_str().unwrap_or("");
    let name = r["name"].as_str().unwrap_or("");
    let gr = |plural: &str| {
        if group.is_empty() {
            plural.to_owned()
        } else {
            format!("{plural}.{group}")
        }
    };
    if let Some(b) = kubemu_api::served()
        .iter()
        .find(|b| b.group == group && b.kind == kind)
    {
        if b.subresource("scale").is_none() {
            return Err("the server could not find the requested resource".into());
        }
        let obj = view
            .get(b, ns, name)
            .ok_or_else(|| format!("{} {name:?} not found", gr(b.plural)))?;
        return Ok(Target {
            path: object::path(b, ns, Some(name), Some("scale")),
            replicas: obj["spec"]["replicas"].as_i64().unwrap_or(0),
            selector: kubemu_api::scale::selector_string(&obj["spec"]["selector"]),
        });
    }
    let crd = view
        .list(
            res("apiextensions.k8s.io", "customresourcedefinitions"),
            None,
        )
        .into_iter()
        .find(|c| c["spec"]["group"] == group && c["spec"]["names"]["kind"] == kind)
        .ok_or_else(|| format!("no matches for kind {kind:?} in group {group:?}"))?;
    let versions: Vec<&Value> = crd["spec"]["versions"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|v| v["served"] == true)
        .collect();
    let v = versions
        .iter()
        .find(|v| v["storage"] == true)
        .or(versions.first())
        .ok_or_else(|| format!("no matches for kind {kind:?} in group {group:?}"))?;
    let scale = &v["subresources"]["scale"];
    if !scale.is_object() {
        return Err("the server could not find the requested resource".into());
    }
    let plural = crd["spec"]["names"]["plural"].as_str().unwrap_or("");
    let obj = view
        .get_custom(group, plural, ns, name)
        .ok_or_else(|| format!("{} {name:?} not found", gr(plural)))?;
    let at = |path: &Value| {
        path.as_str()
            .unwrap_or("")
            .trim_start_matches('.')
            .split('.')
            .try_fold(obj, |o, k| o.get(k))
    };
    Ok(Target {
        path: format!(
            "/apis/{group}/{}/namespaces/{ns}/{plural}/{name}/scale",
            v["name"].as_str().unwrap_or("")
        ),
        replicas: at(&scale["specReplicasPath"])
            .and_then(Value::as_i64)
            .unwrap_or(0),
        selector: at(&scale["labelSelectorPath"])
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_owned(),
    })
}

/// Why each metric cannot be read without the metrics APIs:
/// `(event reason, the calculator's error, the error computeReplicasForMetric returns)`.
fn metric_error(m: &Value, ns: &str) -> (&'static str, String, String) {
    const RESOURCE_API: &str = "unable to fetch metrics from resource metrics API: the server could not find the requested resource (get pods.metrics.k8s.io)";
    const CUSTOM_API: &str = "unable to fetch metrics from custom metrics API: no custom metrics API (custom.metrics.k8s.io) registered";
    let s = |v: &Value| v.as_str().unwrap_or("").to_owned();
    let resource = |src: &Value| {
        let name = s(&src["name"]);
        let what = if src["target"]["averageValue"].is_null() {
            "utilization"
        } else {
            "usage"
        };
        format!(
            "failed to get {name} {what}: unable to get metrics for resource {name}: {RESOURCE_API}"
        )
    };
    match m["type"].as_str().unwrap_or("") {
        "Resource" => {
            let inner = resource(&m["resource"]);
            let outer = format!(
                "failed to get {} resource metric value: {inner}",
                s(&m["resource"]["name"])
            );
            ("FailedGetResourceMetric", inner, outer)
        }
        "ContainerResource" => {
            let src = &m["containerResource"];
            let inner = resource(src);
            let outer = format!(
                "failed to get {} container metric value: {inner}",
                s(&src["container"])
            );
            ("FailedGetContainerResourceMetric", inner, outer)
        }
        "Pods" => {
            let inner = format!(
                "unable to get metric {}: {CUSTOM_API}",
                s(&m["pods"]["metric"]["name"])
            );
            let outer = format!("failed to get pods metric value: {inner}");
            ("FailedGetPodsMetric", inner, outer)
        }
        "Object" => {
            let src = &m["object"];
            let name = s(&src["metric"]["name"]);
            let d = &src["describedObject"];
            let inner = format!(
                "unable to get metric {name} on {} {ns}/{}: {CUSTOM_API}",
                s(&d["kind"]),
                s(&d["name"])
            );
            let mid = if src["target"]["type"] == "Value" && !src["target"]["value"].is_null() {
                inner.clone()
            } else {
                format!("failed to get {name} object metric: {inner}")
            };
            let outer = format!("failed to get object metric value: {mid}");
            ("FailedGetObjectMetric", inner, outer)
        }
        _ => {
            let src = &m["external"];
            let name = s(&src["metric"]["name"]);
            // Go prints the selector with `%+v`; a set one is shown as
            // its label selector string.
            let sel = match &src["metric"]["selector"] {
                Value::Null => "nil".to_owned(),
                v => format!(
                    "&LabelSelector{{{}}}",
                    kubemu_api::scale::selector_string(v)
                ),
            };
            let inner = format!(
                "unable to get external metric {ns}/{name}/{sel}: unable to fetch metrics from external metrics API: the server could not find the requested resource (get {}.external.metrics.k8s.io)",
                name.to_lowercase()
            );
            let mid = if src["target"]["averageValue"].is_null() {
                format!("failed to get external metric {name}: {inner}")
            } else {
                format!("failed to get {name} external metric: {inner}")
            };
            let outer = format!("failed to get {name} external metric value: {mid}");
            ("FailedGetExternalMetric", inner, outer)
        }
    }
}

/// One sync's result: the new status, events, and a scale write.
struct Sync<'a> {
    hpa: &'a Value,
    status: Value,
    actions: Vec<Action>,
    now: String,
}

impl Sync<'_> {
    fn event(&mut self, type_: &'static str, reason: &str, message: impl Into<String>) {
        self.actions.push(Action::Event(Event::about(
            COMPONENT, self.hpa, type_, reason, message,
        )));
    }

    fn condition(&self, type_: &str) -> Option<&Value> {
        self.status["conditions"]
            .as_array()?
            .iter()
            .find(|c| c["type"] == type_)
    }

    /// `setCondition`: the transition time moves only with the status.
    fn set_condition(&mut self, type_: &str, status: &str, reason: &str, message: String) {
        let now = self.now.clone();
        if !self.status["conditions"].is_array() {
            self.status["conditions"] = json!([]);
        }
        let list = self.status["conditions"].as_array_mut().expect("set above");
        let i = match list.iter().position(|c| c["type"] == type_) {
            Some(i) => i,
            None => {
                list.push(json!({"type": type_}));
                list.len() - 1
            }
        };
        let c = &mut list[i];
        if c["status"] != status {
            c["lastTransitionTime"] = json!(now);
        }
        c["status"] = json!(status);
        c["reason"] = json!(reason);
        c["message"] = json!(message);
    }

    /// `setStatus`: replicas and metrics, the HPA's generation observed,
    /// and the scale time when it rescaled.
    fn set_status(&mut self, current: i64, desired: i64, metrics: Option<Value>, rescale: bool) {
        let st = &mut self.status;
        match current {
            0 => st.as_object_mut().map(|m| m.remove("currentReplicas")),
            n => st
                .as_object_mut()
                .map(|m| m.insert("currentReplicas".into(), json!(n))),
        };
        st["desiredReplicas"] = json!(desired);
        match metrics {
            Some(m) => st["currentMetrics"] = m,
            None => {
                st.as_object_mut().map(|m| m.remove("currentMetrics"));
            }
        }
        st["observedGeneration"] = self.hpa["metadata"]["generation"].clone();
        if rescale {
            st["lastScaleTime"] = json!(self.now);
        }
    }

    fn reconcile(&mut self, target: Result<Target, String>) {
        let t = match target {
            Ok(t) => t,
            Err(e) => {
                self.event(WARNING, "FailedGetScale", e.clone());
                self.set_condition(
                    "AbleToScale",
                    "False",
                    "FailedGetScale",
                    format!("the HPA controller was unable to get the target's current scale: {e}"),
                );
                return;
            }
        };
        self.set_condition(
            "AbleToScale",
            "True",
            "SucceededGetScale",
            "the HPA controller was able to get the target's current scale".into(),
        );
        let spec = &self.hpa["spec"];
        let current = t.replicas;
        let min = spec["minReplicas"].as_i64().unwrap_or(1);
        let max = spec["maxReplicas"].as_i64().unwrap_or(0);
        let metrics: Vec<Value> = spec["metrics"].as_array().cloned().unwrap_or_default();
        let object_or_external = metrics
            .iter()
            .any(|m| matches!(m["type"].as_str(), Some("Object" | "External")));
        let scaled_to_zero = self
            .condition("ScaledToZero")
            .is_some_and(|c| c["status"] == "True");

        let (desired, reason) = if current == 0 {
            if !((min != 0 && scaled_to_zero) || (scaled_to_zero && object_or_external)) {
                self.set_condition(
                    "ScalingActive",
                    "False",
                    "ScalingDisabled",
                    "scaling is disabled since the replica count of the target is zero".into(),
                );
                self.set_status(0, 0, None, false);
                return;
            }
            return self.metrics_missing(current, &t, &metrics);
        } else if current > max {
            (max, "Current number of replicas above Spec.MaxReplicas")
        } else if current < min {
            (min, "Current number of replicas below Spec.MinReplicas")
        } else {
            return self.metrics_missing(current, &t, &metrics);
        };
        let ns = object::namespace(self.hpa);
        let scale = json!({"apiVersion": "autoscaling/v1", "kind": "Scale",
            "metadata": {"name": self.hpa["spec"]["scaleTargetRef"]["name"], "namespace": ns},
            "spec": {"replicas": desired}});
        // No resourceVersion: upstream retries conflicts; this cannot meet one.
        let req = HttpRequest::new("PUT", &t.path).json(&scale);
        self.actions.push(Action::RequestThen(
            req,
            Event::about(
                COMPONENT,
                self.hpa,
                NORMAL,
                "SuccessfulRescale",
                format!("New size: {desired}; reason: {reason}"),
            ),
        ));
        self.set_condition(
            "AbleToScale",
            "True",
            "SucceededRescale",
            format!("the HPA controller was able to update the target scale to {desired}"),
        );
        // HPAScaleToZero is on in 1.37; bounds never scale to zero.
        self.set_condition(
            "ScaledToZero",
            "False",
            "NotScaledToZero",
            "the HPA controller did not scale the workload to zero".into(),
        );
        self.set_status(current, desired, None, true);
    }

    /// `computeReplicasForMetrics` with no metrics APIs: every metric
    /// fails, so the target keeps its replicas and the status says why.
    fn metrics_missing(&mut self, current: i64, t: &Target, metrics: &[Value]) {
        let desired = self.status["desiredReplicas"].as_i64().unwrap_or(0);
        if t.selector.is_empty() {
            self.event(WARNING, "SelectorRequired", "selector is required");
            self.set_condition(
                "ScalingActive",
                "False",
                "InvalidSelector",
                "the HPA target's scale is missing a selector".into(),
            );
            self.set_status(current, desired, None, false);
            self.event(
                WARNING,
                "FailedComputeMetricsReplicas",
                "selector is required",
            );
            return;
        }
        let ns = object::namespace(self.hpa).to_owned();
        let errors: Vec<_> = metrics.iter().map(|m| metric_error(m, &ns)).collect();
        for (reason, inner, _) in &errors {
            self.event(WARNING, reason, inner.clone());
        }
        let statuses = json!(vec![json!({"type": ""}); metrics.len()]);
        let Some((reason, inner, outer)) = errors.first() else {
            // Defaulting always leaves a metric.
            self.set_status(current, desired, Some(statuses), false);
            return;
        };
        self.set_condition(
            "ScalingActive",
            "False",
            reason,
            format!("the HPA was unable to compute the replica count: {inner}"),
        );
        let n = errors.len();
        let err = format!("invalid metrics ({n} invalid out of {n}), first error is: {outer}");
        self.set_status(current, desired, Some(statuses), false);
        self.event(WARNING, "FailedComputeMetricsReplicas", err);
    }
}

impl Controller for HorizontalPodAutoscalerController {
    fn name(&self) -> &'static str {
        "horizontal-pod-autoscaler"
    }

    fn reconcile(&mut self, view: View<'_>, now: MonoTime) -> Vec<Action> {
        let r = res("autoscaling", "horizontalpodautoscalers");
        let wall = meta::rfc3339(wall_secs(&self.env));
        let mut actions = Vec::new();
        let mut wake: Option<u64> = None;
        let mut live = BTreeSet::new();
        for hpa in view.list(r, None) {
            let uid = object::uid(hpa).unwrap_or("").to_owned();
            let t = target(view, object::namespace(hpa), &hpa["spec"]["scaleTargetRef"]);
            let seen = match &t {
                Ok(t) => json!([hpa["metadata"]["generation"], t.replicas, t.selector]),
                Err(e) => json!([hpa["metadata"]["generation"], e]),
            };
            let due = self
                .synced
                .get(&uid)
                .is_none_or(|(at, s)| *s != seen || now.0 >= at.0 + SYNC_NS);
            if due {
                let mut s = Sync {
                    hpa,
                    status: if hpa["status"].is_object() {
                        hpa["status"].clone()
                    } else {
                        json!({})
                    },
                    actions: Vec::new(),
                    now: wall.clone(),
                };
                s.reconcile(t);
                if s.status != hpa["status"] {
                    let mut obj = hpa.clone();
                    obj["status"] = s.status;
                    s.actions.push(Action::update(r, &obj, Some("status")));
                }
                actions.extend(s.actions);
                self.synced.insert(uid.clone(), (now, seen));
            }
            let next = self.synced[&uid].0.0 + SYNC_NS;
            wake = Some(wake.map_or(next, |w| w.min(next)));
            live.insert(uid);
        }
        self.synced.retain(|k, _| live.contains(k));
        actions.extend(wake.map(|w| Action::RequeueAt(MonoTime(w))));
        actions
    }
}

#[cfg(test)]
mod tests {
    use kubemu_api::{Api, HttpRequest};
    use kubemu_env_sim::SimEnv;
    use serde_json::{Value, json};

    use super::HorizontalPodAutoscalerController;
    use crate::Manager;

    const HPAS: &str = "/apis/autoscaling/v2/namespaces/default/horizontalpodautoscalers";
    const DEPLOYS: &str = "/apis/apps/v1/namespaces/default/deployments";

    struct T {
        api: Api,
        m: Manager,
    }

    impl T {
        fn new() -> Self {
            let sim = SimEnv::new(7);
            let mut api = Api::new(sim.env.clone());
            api.add_cluster("c");
            let m = Manager::new(vec![Box::new(HorizontalPodAutoscalerController::new(
                sim.env.clone(),
            ))]);
            Self { api, m }
        }

        fn send(&mut self, req: HttpRequest) -> (u16, Value) {
            let r = self.api.handle("c", &req).response();
            (r.status, r.value().unwrap_or(Value::Null))
        }

        fn post(&mut self, path: &str, body: Value) {
            let (s, v) = self.send(HttpRequest::new("POST", path).json(&body));
            assert_eq!(s, 201, "{v}");
        }

        fn get(&mut self, path: &str) -> Value {
            self.send(HttpRequest::new("GET", path)).1
        }

        fn scale(&mut self, name: &str, n: i64) {
            let req = HttpRequest::new("PATCH", &format!("{DEPLOYS}/{name}"))
                .json(&json!({"spec": {"replicas": n}}))
                .with_content_type("application/merge-patch+json");
            assert_eq!(self.send(req).0, 200);
        }

        fn settle(&mut self) {
            self.m.settle(&mut self.api, "c", 20);
        }

        fn replicas(&mut self, name: &str) -> i64 {
            self.get(&format!("{DEPLOYS}/{name}"))["spec"]["replicas"]
                .as_i64()
                .unwrap()
        }

        fn condition(&mut self, hpa: &str, ty: &str) -> (String, String) {
            let h = self.get(&format!("{HPAS}/{hpa}"));
            let c = h["status"]["conditions"]
                .as_array()
                .into_iter()
                .flatten()
                .find(|c| c["type"] == ty)
                .cloned()
                .unwrap_or(Value::Null);
            (
                c["status"].as_str().unwrap_or("").into(),
                c["reason"].as_str().unwrap_or("").into(),
            )
        }

        fn event_messages(&mut self, reason: &str) -> Vec<String> {
            self.get("/api/v1/namespaces/default/events")["items"]
                .as_array()
                .into_iter()
                .flatten()
                .filter(|e| e["reason"] == reason)
                .map(|e| e["message"].as_str().unwrap_or("").to_owned())
                .collect()
        }
    }

    fn deployment(name: &str, replicas: i64) -> Value {
        json!({"metadata": {"name": name}, "spec": {"replicas": replicas,
            "selector": {"matchLabels": {"app": name}},
            "template": {"metadata": {"labels": {"app": name}},
                "spec": {"containers": [{"name": "c", "image": "web"}]}}}})
    }

    fn hpa(name: &str, target: &str, min: i64, max: i64) -> Value {
        json!({"metadata": {"name": name}, "spec": {"minReplicas": min, "maxReplicas": max,
            "scaleTargetRef": {"apiVersion": "apps/v1", "kind": "Deployment", "name": target}}})
    }

    #[test]
    fn keeps_the_target_within_its_bounds_and_never_scales_on_metrics() {
        let mut t = T::new();
        t.post(DEPLOYS, deployment("web", 1));
        t.post(HPAS, hpa("web", "web", 3, 5));
        t.settle();
        assert_eq!(t.replicas("web"), 3);
        let h = t.get(&format!("{HPAS}/web"));
        // Resynced once the target changed: now within its bounds.
        assert_eq!(h["status"]["desiredReplicas"], 3);
        assert_eq!(h["status"]["currentReplicas"], 3);
        assert!(h["status"]["lastScaleTime"].is_string());
        assert_eq!(
            t.event_messages("SuccessfulRescale"),
            ["New size: 3; reason: Current number of replicas below Spec.MinReplicas"]
        );

        // Within the bounds the replicas stay: no metrics API.
        t.scale("web", 4);
        t.settle();
        assert_eq!(t.replicas("web"), 4);
        assert_eq!(
            t.condition("web", "ScalingActive"),
            ("False".into(), "FailedGetResourceMetric".into())
        );
        let h = t.get(&format!("{HPAS}/web"));
        assert_eq!(h["status"]["currentReplicas"], 4);
        assert_eq!(h["status"]["desiredReplicas"], 3);
        assert_eq!(h["status"]["currentMetrics"], json!([{"type": ""}]));
        let mut failed = t.event_messages("FailedComputeMetricsReplicas");
        failed.dedup();
        assert_eq!(
            failed,
            [
                "invalid metrics (1 invalid out of 1), first error is: failed to get cpu resource metric value: failed to get cpu utilization: unable to get metrics for resource cpu: unable to fetch metrics from resource metrics API: the server could not find the requested resource (get pods.metrics.k8s.io)"
            ]
        );

        // Above the maximum: back down to it.
        t.scale("web", 9);
        t.settle();
        assert_eq!(t.replicas("web"), 5);
        assert!(t.event_messages("SuccessfulRescale").contains(
            &"New size: 5; reason: Current number of replicas above Spec.MaxReplicas".into()
        ));

        // Scaled to zero by hand: left there.
        t.scale("web", 0);
        t.settle();
        assert_eq!(t.replicas("web"), 0);
        assert_eq!(
            t.condition("web", "ScalingActive"),
            ("False".into(), "ScalingDisabled".into())
        );
    }

    #[test]
    fn a_missing_target_is_reported() {
        let mut t = T::new();
        t.post(HPAS, hpa("web", "nope", 2, 5));
        t.settle();
        assert_eq!(
            t.condition("web", "AbleToScale"),
            ("False".into(), "FailedGetScale".into())
        );
        assert_eq!(
            t.event_messages("FailedGetScale"),
            ["deployments.apps \"nope\" not found"]
        );
        // Created later, it is scaled up to the minimum.
        t.post(DEPLOYS, deployment("nope", 1));
        t.settle();
        assert_eq!(t.replicas("nope"), 2);
    }
}
