//! Defaulting and validation of `autoscaling/v2` HorizontalPodAutoscalers
//! (ADR 0039) against the oracle's `default` and `validate` ops: creates,
//! updates and `/status` updates, valid unless the dice say otherwise,
//! with the mistakes people make writing them (bounds, target references,
//! metric sources and targets, behavior rules).

use serde_json::{Value, json};

use crate::validation::{mostly, sorted_causes};
use crate::{CaseResult, Gen, Oracle};

const UID: &str = "00000000-0000-4000-8000-000000000000";

fn quantity(g: &mut Gen) -> Value {
    json!(*mostly(g, &["500m", "0", "-1", "1Gi", "100", "1500m"]))
}

fn target(g: &mut Gen, ty: &str) -> Value {
    let mut t =
        json!({"type": *mostly(g, &[ty, "", "Utilization", "Value", "AverageValue", "Bogus"])});
    match ty {
        "Utilization" => t["averageUtilization"] = json!(*mostly(g, &[70, 0, -5, 150])),
        "Value" => t["value"] = quantity(g),
        _ => t["averageValue"] = quantity(g),
    }
    if g.chance(1, 8) {
        t["averageValue"] = quantity(g);
    }
    if g.chance(1, 8) {
        t["value"] = quantity(g);
    }
    if g.chance(1, 10) {
        t = json!({});
    }
    t
}

fn metric_id(g: &mut Gen) -> Value {
    let mut m = json!({"name": *mostly(g, &["requests_per_second", "", "a/b", "..", "50%"])});
    if g.chance(1, 4) {
        m["selector"] = json!({"matchLabels": {"queue": "work"}});
    }
    m
}

fn described_object(g: &mut Gen) -> Value {
    json!({
        "apiVersion": *mostly(g, &["networking.k8s.io/v1", "v1", "", "a/b/c", "/"]),
        "kind": *mostly(g, &["Ingress", "", "a/b"]),
        "name": *mostly(g, &["main", "", "."]),
    })
}

fn metric(g: &mut Gen) -> Value {
    let ty = *g.pick(&[
        "Resource",
        "Resource",
        "ContainerResource",
        "Pods",
        "Object",
        "External",
    ]);
    let source = match ty {
        "Resource" => {
            let t = *g.pick(&["Utilization", "AverageValue"]);
            json!({"name": *mostly(g, &["cpu", "memory", "", "pods", "Bad_Name"]), "target": target(g, t)})
        }
        "ContainerResource" => {
            let t = *g.pick(&["Utilization", "AverageValue"]);
            json!({
                "name": *mostly(g, &["cpu", "memory", "", "pods", "nvidia.com/gpu", "kubernetes.io/x", "foo", "hugepages-2Mi", "a/b/c", "requests.cpu"]),
                "container": *mostly(g, &["app", "", "App", "a.b"]),
                "target": target(g, t),
            })
        }
        "Pods" => json!({"metric": metric_id(g), "target": target(g, "AverageValue")}),
        "Object" => {
            let t = *g.pick(&["Value", "AverageValue"]);
            json!({"describedObject": described_object(g), "metric": metric_id(g), "target": target(g, t)})
        }
        _ => {
            let t = *g.pick(&["Value", "AverageValue"]);
            json!({"metric": metric_id(g), "target": target(g, t)})
        }
    };
    let key = match ty {
        "Resource" => "resource",
        "ContainerResource" => "containerResource",
        "Pods" => "pods",
        "Object" => "object",
        _ => "external",
    };
    let mut m = json!({"type": *mostly(g, &[ty, "", "Bogus", "Resource", "External"])});
    if !g.chance(1, 12) {
        m[key] = source.clone();
    }
    if g.chance(1, 10) {
        let other = *g.pick(&[
            "resource",
            "pods",
            "external",
            "object",
            "containerResource",
        ]);
        m[other] = source;
    }
    m
}

fn rules(g: &mut Gen) -> Value {
    let mut r = json!({});
    if g.chance(1, 2) {
        r["stabilizationWindowSeconds"] = json!(*mostly(g, &[60, 0, -1, 3601, 3600]));
    }
    if g.chance(1, 2) {
        r["selectPolicy"] = json!(*mostly(g, &["Max", "Min", "Disabled", "max", ""]));
    }
    if g.chance(2, 3) {
        let n = g.below(3);
        let list: Vec<Value> = (0..n)
            .map(|_| {
                json!({
                    "type": *mostly(g, &["Pods", "Percent", "pods", ""]),
                    "value": *mostly(g, &[4, 0, -1, 100]),
                    "periodSeconds": *mostly(g, &[15, 0, -1, 1801, 1800]),
                })
            })
            .collect();
        r["policies"] = json!(list);
    }
    if g.chance(1, 4) {
        r["tolerance"] = json!(*mostly(g, &["50m", "0", "-100m", "1"]));
    }
    r
}

fn hpa(g: &mut Gen) -> Value {
    let mut spec = json!({
        "scaleTargetRef": {
            "apiVersion": *mostly(g, &["apps/v1", "v1", "", "a/b/c", "example.com/v1"]),
            "kind": *mostly(g, &["Deployment", "ReplicationController", "", "a/b", ".."]),
            "name": *mostly(g, &["web", "", "a%b", "."]),
        },
        "maxReplicas": *mostly(g, &[5, 0, -1, 1, 2]),
    });
    if g.chance(2, 3) {
        spec["minReplicas"] = json!(*mostly(g, &[2, 0, -1, 1, 6]));
    }
    if g.chance(2, 3) {
        let n = g.below(3);
        let list: Vec<Value> = (0..n).map(|_| metric(g)).collect();
        spec["metrics"] = json!(list);
    }
    if g.chance(1, 3) {
        let mut b = json!({});
        if g.chance(2, 3) {
            b["scaleUp"] = rules(g);
        }
        if g.chance(2, 3) {
            b["scaleDown"] = rules(g);
        }
        spec["behavior"] = b;
    }
    let meta = json!({"name": *mostly(g, &["web", "Web", "a_b", "a.b"]), "namespace": "default"});
    json!({"apiVersion": "autoscaling/v2", "kind": "HorizontalPodAutoscaler", "metadata": meta, "spec": spec})
}

fn stored(r: &kubemu_api_types::ResourceInfo, obj: &Value) -> Value {
    let mut o = obj.clone();
    kubemu_validation::default(r.group, r.kind, &mut o);
    o["metadata"]["uid"] = json!(UID);
    o["metadata"]["creationTimestamp"] = json!("1970-01-01T00:00:01Z");
    o["metadata"]["resourceVersion"] = json!("1");
    kubemu_api::strategy::prepare_for_create(r, &mut o);
    o
}

fn mutate(g: &mut Gen, old: &Value, status: bool) -> Value {
    let mut new = old.clone();
    if status {
        new["status"] = json!({
            "currentReplicas": *mostly(g, &[2, 0, -1]),
            "desiredReplicas": *mostly(g, &[3, 0, -2]),
            "currentMetrics": [{"type": ""}],
            "conditions": [{"type": "AbleToScale", "status": "True", "reason": "SucceededGetScale",
                "lastTransitionTime": "1970-01-01T00:00:02Z",
                "observedGeneration": *mostly(g, &[1, 0, -1])}],
        });
        if g.chance(1, 4) {
            new["spec"]["maxReplicas"] = json!(-3);
        }
        return new;
    }
    let fresh = hpa(g);
    for _ in 0..1 + g.below(2) {
        match g.below(5) {
            0 => new["spec"]["scaleTargetRef"] = fresh["spec"]["scaleTargetRef"].clone(),
            1 => new["spec"]["metrics"] = json!([metric(g)]),
            2 => new["spec"]["minReplicas"] = json!(*g.pick(&[0, 3, -1])),
            3 => new["spec"]["maxReplicas"] = json!(*g.pick(&[10, 0, 1])),
            _ => new["spec"]["behavior"] = json!({"scaleDown": rules(g)}),
        }
    }
    new
}

/// One case: a default comparison, or a create, update or `/status`
/// update validated by both.
pub fn autoscaling_case(oracle: &mut Oracle, seed: u64) -> CaseResult {
    let mut g = Gen::new(seed);
    let r = kubemu_api_types::resource("autoscaling", "v2", "horizontalpodautoscalers")
        .expect("served");
    let obj = hpa(&mut g);
    // Go keeps an empty `policies` list as set, and its typed round trip
    // (the baseline) drops it, so such a case says nothing about defaults.
    let empty_policies = ["scaleUp", "scaleDown"]
        .iter()
        .any(|k| obj["spec"]["behavior"][k]["policies"] == json!([]));
    if g.chance(1, 4) && !empty_policies {
        let v = match oracle.call("default", json!({"object": obj}))? {
            Ok(v) => v,
            Err(e) => return Ok(Err(format!("default: oracle error {e}\n  object: {obj}"))),
        };
        let mut ours = v["baseline"].clone();
        kubemu_validation::default(r.group, r.kind, &mut ours);
        return Ok(if ours == v["defaulted"] {
            Ok(true)
        } else {
            Err(format!(
                "default mismatch\n  object: {obj}\n  kubemu: {ours}\n  oracle: {}",
                v["defaulted"]
            ))
        });
    }
    let update = g.chance(1, 2);
    let status = update && g.chance(1, 3);
    let (sent, old, theirs, ours) = if update {
        let old = stored(r, &obj);
        let new = mutate(&mut g, &old, status);
        let mut payload = json!({"object": new, "old": old});
        if status {
            payload["subresource"] = json!("status");
        }
        let theirs = match oracle.call("validate", payload)? {
            Ok(v) => sorted_causes(&v),
            Err(e) => {
                return Ok(Err(format!(
                    "validate update: oracle error {e}\n  object: {new}\n  old: {old}"
                )));
            }
        };
        let mut ours = new.clone();
        kubemu_validation::default(r.group, r.kind, &mut ours);
        let sub = status.then_some("status");
        kubemu_api::strategy::prepare_for_update(r, &mut ours, &old, sub);
        let causes = if status {
            kubemu_validation::validate_status_update(r, &ours, &old)
        } else {
            kubemu_validation::validate_update(r, &ours, &old)
        };
        (new, Some(old), theirs, causes)
    } else {
        let theirs = match oracle.call("validate", json!({"object": obj}))? {
            Ok(v) => sorted_causes(&v),
            Err(e) => return Ok(Err(format!("validate: oracle error {e}\n  object: {obj}"))),
        };
        let mut o = obj.clone();
        kubemu_validation::default(r.group, r.kind, &mut o);
        o["metadata"]["uid"] = json!(UID);
        kubemu_api::strategy::prepare_for_create(r, &mut o);
        let causes = kubemu_validation::validate(r, &o);
        (obj, None, theirs, causes)
    };
    let mut ours: Vec<(String, String, String)> = ours
        .into_iter()
        .map(|c| (c.reason.to_owned(), c.field, c.message))
        .collect();
    ours.sort();
    Ok(if ours == theirs {
        Ok(!ours.is_empty())
    } else {
        let only = |a: &[(String, String, String)], b: &[(String, String, String)]| {
            a.iter()
                .filter(|x| !b.contains(x))
                .map(|x| format!("\n      {x:?}"))
                .collect::<String>()
        };
        Err(format!(
            "validate HorizontalPodAutoscaler{} mismatch\n  object: {sent}{}\n  only kubemu:{}\n  only oracle:{}",
            if status {
                " status"
            } else if update {
                " update"
            } else {
                ""
            },
            old.map(|o| format!("\n  old: {o}")).unwrap_or_default(),
            only(&ours, &theirs),
            only(&theirs, &ours)
        ))
    })
}
