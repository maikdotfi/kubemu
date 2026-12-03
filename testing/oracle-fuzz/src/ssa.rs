//! Server-side apply and managed fields against the oracle's `ssa` op
//! (`managedfields.NewDefaultFieldManager` with the registry strategies'
//! reset fields): random sequences of applies and updates by a few
//! managers over overlapping configurations, so ownership moves, shared
//! ownership and conflicts all happen. Every step's object (managedFields
//! times blanked) or error text must agree.

use kubemu_api::{FieldManagerStep, field_manager_steps};
use serde_json::{Value, json};

use crate::{CaseResult, Gen, Oracle, same_json};

const MANAGERS: &[&str] = &["alice", "bob", "kubectl", "kube-controller-manager"];

const KINDS: &[(&str, &str, Option<&str>)] = &[
    ("v1", "ConfigMap", None),
    ("apps/v1", "Deployment", None),
    ("apps/v1", "Deployment", Some("status")),
    ("apps/v1", "StatefulSet", None),
    ("v1", "Service", None),
    ("v1", "Pod", None),
    ("v1", "Pod", Some("status")),
];

fn openapi_dir() -> String {
    concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../crates/kubemu-api-types/openapi/v3"
    )
    .to_owned()
}

fn some<T: Clone>(g: &mut Gen, xs: &[T]) -> Vec<T> {
    xs.iter().filter(|_| g.below(2) == 0).cloned().collect()
}

fn labels(g: &mut Gen) -> Value {
    let mut m = serde_json::Map::new();
    for k in some(g, &["app", "tier", "team"]) {
        m.insert(k.into(), json!(*g.pick(&["web", "db", "x"])));
    }
    Value::Object(m)
}

fn containers(g: &mut Gen) -> Value {
    let names = some(g, &["app", "sidecar", "init"]);
    Value::Array(
        names
            .into_iter()
            .map(|n| {
                let mut c = json!({"name": n});
                if g.below(3) > 0 {
                    c["image"] = json!(*g.pick(&["nginx:1", "nginx:2", "busybox"]));
                }
                if g.below(3) == 0 {
                    let ports: Vec<Value> = some(g, &[80, 443, 8080])
                        .into_iter()
                        .map(|p| {
                            let mut port = json!({"containerPort": p});
                            if g.below(3) == 0 {
                                port["protocol"] = json!(*g.pick(&["TCP", "UDP"]));
                            }
                            port
                        })
                        .collect();
                    c["ports"] = json!(ports);
                }
                if g.below(3) == 0 {
                    c["args"] = json!(some(g, &["-v", "--x", "run"]));
                }
                if g.below(4) == 0 {
                    c["env"] = json!(
                        some(g, &["A", "B"])
                            .into_iter()
                            .map(|n| json!({"name": n, "value": *g.pick(&["1", "2"])}))
                            .collect::<Vec<_>>()
                    );
                }
                c
            })
            .collect(),
    )
}

fn pod_spec(g: &mut Gen) -> Value {
    let mut s = json!({"containers": containers(g)});
    if g.below(3) == 0 {
        s["nodeSelector"] = labels(g);
    }
    if g.below(4) == 0 {
        s["restartPolicy"] = json!(*g.pick(&["Always", "Never"]));
    }
    s
}

/// One manager's configuration: a random subset of fields, from a small
/// pool of values so managers agree and disagree.
fn config(g: &mut Gen, api_version: &str, kind: &str, sub: Option<&str>) -> Value {
    let mut meta = json!({"name": "obj", "namespace": "default"});
    if g.below(2) == 0 {
        meta["labels"] = labels(g);
    }
    if g.below(3) == 0 {
        meta["annotations"] = json!({*g.pick(&["a", "b"]): *g.pick(&["1", "2"])});
    }
    let mut o = json!({"apiVersion": api_version, "kind": kind, "metadata": meta});
    match (kind, sub) {
        ("ConfigMap", _) => {
            let mut d = serde_json::Map::new();
            for k in some(g, &["k1", "k2", "k3"]) {
                d.insert(k.into(), json!(*g.pick(&["v1", "v2"])));
            }
            o["data"] = Value::Object(d);
            if g.below(5) == 0 {
                o["immutable"] = json!(false);
            }
        }
        ("Deployment" | "StatefulSet", None) => {
            let mut spec = json!({});
            if g.below(2) == 0 {
                spec["replicas"] = json!(g.below(4));
            }
            if g.below(2) == 0 {
                spec["selector"] = json!({"matchLabels": {"app": "web"}});
            }
            if g.below(3) > 0 {
                spec["template"] = json!({"metadata": {"labels": labels(g)}, "spec": pod_spec(g)});
            }
            if kind == "StatefulSet" && g.below(3) == 0 {
                spec["serviceName"] = json!(*g.pick(&["svc", "other"]));
            }
            o["spec"] = spec;
            if g.below(5) == 0 {
                o["status"] = json!({"replicas": g.below(3)});
            }
        }
        ("Deployment", Some(_)) => {
            o["status"] = json!({"replicas": g.below(3), "conditions": some(g, &["Available", "Progressing"])
                .into_iter()
                .map(|t| json!({"type": t, "status": *g.pick(&["True", "False"])}))
                .collect::<Vec<_>>()});
            if g.below(4) == 0 {
                o["spec"] = json!({"replicas": g.below(3)});
            }
        }
        ("Service", _) => {
            let ports: Vec<Value> = some(g, &[80, 443])
                .into_iter()
                .map(|p| {
                    let mut port = json!({"port": p});
                    if g.below(2) == 0 {
                        port["protocol"] = json!(*g.pick(&["TCP", "UDP"]));
                    }
                    if g.below(2) == 0 {
                        port["targetPort"] = json!(*g.pick(&[json!(8080), json!("http")]));
                    }
                    port
                })
                .collect();
            o["spec"] = json!({"ports": ports});
            if g.below(2) == 0 {
                o["spec"]["selector"] = labels(g);
            }
            if g.below(3) == 0 {
                o["spec"]["type"] = json!(*g.pick(&["ClusterIP", "NodePort"]));
            }
        }
        ("Pod", None) => {
            o["spec"] = pod_spec(g);
        }
        ("Pod", Some(_)) => {
            o["status"] = json!({"phase": *g.pick(&["Pending", "Running"])});
            if g.below(2) == 0 {
                o["status"]["conditions"] = json!(
                    some(g, &["Ready", "PodScheduled"])
                        .into_iter()
                        .map(|t| json!({"type": t, "status": *g.pick(&["True", "False"])}))
                        .collect::<Vec<_>>()
                );
            }
        }
        _ => unreachable!("kind {kind}"),
    }
    o
}

/// One `ssa` case.
pub fn ssa_case(oracle: &mut Oracle, seed: u64) -> CaseResult {
    let mut g = Gen::new(seed);
    let &(api_version, kind, sub) = g.pick(KINDS);
    // Subresource writes start from an object a create made.
    let live = if sub.is_some() {
        let base = config(&mut g, api_version, kind, None);
        field_manager_steps(
            api_version,
            kind,
            None,
            json!({"apiVersion": api_version, "kind": kind, "metadata": {}}),
            &[FieldManagerStep {
                apply: true,
                manager: "creator".into(),
                force: false,
                object: base,
            }],
        )
        .ok()
        .and_then(|mut r| r.pop())
        .and_then(Result::ok)
        .unwrap_or_else(|| json!({"apiVersion": api_version, "kind": kind, "metadata": {}}))
    } else {
        json!({"apiVersion": api_version, "kind": kind, "metadata": {}})
    };
    // A few configurations, reused, so re-applies and moves happen.
    let configs: Vec<Value> = (0..3)
        .map(|_| config(&mut g, api_version, kind, sub))
        .collect();
    let steps: Vec<FieldManagerStep> = (0..1 + g.below(6))
        .map(|_| {
            let apply = g.below(4) > 0;
            let mut object = g.pick(&configs).clone();
            if !apply {
                // An update sends the whole object: start from what a
                // client would have read, then change it.
                object["metadata"]["managedFields"] = Value::Null;
            }
            FieldManagerStep {
                apply,
                manager: (*g.pick(MANAGERS)).to_owned(),
                force: g.below(3) == 0,
                object,
            }
        })
        .collect();
    let ours = field_manager_steps(api_version, kind, sub, live.clone(), &steps)
        .map_err(|e| std::io::Error::other(format!("kubemu: {e}")))?;
    let payload = json!({
        "openapi": openapi_dir(),
        "apiVersion": api_version,
        "kind": kind,
        "subresource": sub.unwrap_or(""),
        "live": live,
        "steps": steps.iter().map(|s| json!({
            "op": if s.apply { "apply" } else { "update" },
            "manager": s.manager,
            "force": s.force,
            "object": s.object,
        })).collect::<Vec<_>>(),
    });
    let theirs = match oracle.call("ssa", payload.clone())? {
        Ok(v) => v,
        Err(e) => return Ok(Err(format!("ssa oracle error: {e}\n  payload: {payload}"))),
    };
    let theirs = theirs.as_array().cloned().unwrap_or_default();
    let mut applied = false;
    for (i, (o, t)) in ours.iter().zip(&theirs).enumerate() {
        let ok = match (o, t.get("object"), t.get("error").and_then(Value::as_str)) {
            (Ok(a), Some(b), _) => same_json(&blank_times(a), &blank_times(b)),
            (Err(a), None, Some(b)) => a == b,
            _ => false,
        };
        if !ok {
            return Ok(Err(format!(
                "ssa mismatch at step {i}\n  payload: {payload}\n  kubemu: {}\n  oracle: {t}",
                match o {
                    Ok(v) => blank_times(v).to_string(),
                    Err(e) => format!("error {e:?}"),
                }
            )));
        }
        applied |= o.is_ok();
    }
    if ours.len() != theirs.len() {
        return Ok(Err(format!(
            "ssa step count {} vs {}\n  payload: {payload}",
            ours.len(),
            theirs.len()
        )));
    }
    Ok(Ok(applied))
}

/// The oracle's view: managedFields without times, and sorted without
/// them (upstream orders entries by time first, and Go reads the real
/// clock).
fn blank_times(v: &Value) -> Value {
    let mut v = v.clone();
    if let Some(Value::Array(mf)) = v.pointer_mut("/metadata/managedFields") {
        for e in mf.iter_mut() {
            if let Some(m) = e.as_object_mut() {
                m.remove("time");
            }
        }
        mf.sort_by_key(|e| e.to_string());
    }
    v
}
