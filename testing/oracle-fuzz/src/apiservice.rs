//! APIServices (ADR 0030) against the oracle's `validate` op: creates,
//! updates and `/status` updates, with the mistakes people make (names
//! that are not `version.group`, priorities out of range, local
//! APIServices with a CA, Service references missing parts).

use serde_json::{Value, json};

use crate::validation::{mostly, sorted_causes};
use crate::{CaseResult, Gen, Oracle};

const UID: &str = "00000000-0000-4000-8000-000000000000";

fn spec(g: &mut Gen) -> (String, Value) {
    let group = *mostly(g, &["metrics.k8s.io", "", "Bad_Group", "a.b"]);
    let version = *mostly(g, &["v1beta1", "v1", "1v", "V1", ""]);
    let mut s = json!({"group": group, "version": version});
    for (k, choices) in [
        (
            "groupPriorityMinimum",
            [json!(100), json!(0), json!(20001), Value::Null],
        ),
        (
            "versionPriority",
            [json!(100), json!(0), json!(1001), Value::Null],
        ),
    ] {
        let v = mostly(g, &choices).clone();
        if !v.is_null() {
            s[k] = v;
        }
    }
    if g.chance(2, 3) {
        let mut svc = json!({"namespace": *mostly(g, &["kube-system", ""]),
            "name": *mostly(g, &["metrics-server", ""])});
        let port = mostly(g, &[Value::Null, json!(443), json!(0), json!(70000)]).clone();
        if !port.is_null() {
            svc["port"] = port;
        }
        s["service"] = svc;
    }
    if g.chance(1, 3) {
        s["caBundle"] = json!(*g.pick(&["", "Y2E=", "Y2FjYQ=="]));
    }
    if g.chance(1, 4) {
        s["insecureSkipTLSVerify"] = json!(g.chance(1, 2));
    }
    let name = match g.below(6) {
        0 => "v1.wrong".to_owned(),
        1 => "a/b".to_owned(),
        2 => "..".to_owned(),
        _ => format!("{version}.{group}"),
    };
    (name, s)
}

fn api_service(g: &mut Gen) -> Value {
    let (name, s) = spec(g);
    json!({"apiVersion": "apiregistration.k8s.io/v1", "kind": "APIService",
        "metadata": {"name": name}, "spec": s})
}

/// One case: a create, an update or a `/status` update.
pub fn apiservice_case(oracle: &mut Oracle, seed: u64) -> CaseResult {
    let mut g = Gen::new(seed);
    let r =
        kubemu_api_types::resource("apiregistration.k8s.io", "v1", "apiservices").expect("served");
    let obj = api_service(&mut g);
    let update = g.chance(1, 2);
    let status = update && g.chance(1, 2);
    let (sent, old, theirs, causes) = if update {
        let mut old = obj.clone();
        kubemu_validation::default(r.group, r.kind, &mut old);
        old["metadata"]["uid"] = json!(UID);
        old["metadata"]["creationTimestamp"] = json!("1970-01-01T00:00:01Z");
        old["metadata"]["resourceVersion"] = json!("1");
        let mut new = old.clone();
        if status {
            new["status"] = json!({"conditions": [{"type": "Available",
                "status": *mostly(&mut g, &["False", "True", "Unknown", "Maybe", ""]),
                "reason": "ServiceNotFound", "message": "x",
                "lastTransitionTime": "1970-01-01T00:00:02Z"}]});
            if g.chance(1, 3) {
                new["spec"]["versionPriority"] = json!(0);
            }
        } else {
            match g.below(3) {
                0 => new["spec"] = spec(&mut g).1,
                1 => new["metadata"]["labels"] = json!({"app": "x"}),
                _ => new["spec"]["versionPriority"] = json!(*g.pick(&[5, 0, 2000])),
            }
        }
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
    let mut ours: Vec<(String, String, String)> = causes
        .into_iter()
        .map(|c| (c.reason.to_owned(), c.field, c.message))
        .collect();
    ours.sort();
    // Upstream's update validation checks metadata twice, and its Status
    // keeps both causes; kubemu drops repeats for every kind. Compared as
    // sets.
    let mut theirs = theirs;
    theirs.dedup();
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
            "validate APIService{} mismatch\n  object: {sent}{}\n  only kubemu:{}\n  only oracle:{}",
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
