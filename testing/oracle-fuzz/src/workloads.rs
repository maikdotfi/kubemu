//! Validation of the `apps/v1` and `batch/v1` kinds against the oracle's
//! `validate` op (`rest.BeforeCreate`/`BeforeUpdate` with the registry
//! strategies): generated workloads, valid unless the dice say otherwise,
//! with mistakes only in rules kubemu ports.

use serde_json::{Value, json};

use crate::validation::{mostly, pod, sorted_causes};
use crate::{CaseResult, Gen, Oracle};

const KINDS: &[(&str, &str, &str)] = &[
    ("apps", "Deployment", "deployments"),
    ("apps", "ReplicaSet", "replicasets"),
    ("apps", "StatefulSet", "statefulsets"),
    ("apps", "DaemonSet", "daemonsets"),
    ("batch", "Job", "jobs"),
    ("batch", "CronJob", "cronjobs"),
];

/// CronJob schedules, valid and not: robfig/cron's standard parser.
const SCHEDULES: &[&str] = &[
    "0 9 * * MON-FRI",
    "*/15 0-6,22-23 1,15 jan-Jun ?",
    "@hourly",
    "@daily",
    "@every 1h30m",
    "@every 1x",
    "@every",
    "@weekdays",
    "60 * * * *",
    "* * 0 * *",
    "5-1 * * * *",
    "*/0 * * * *",
    "1-2-3 * * * *",
    "1/2/3 * * * *",
    "x * * * *",
    "* * * * FOO",
    "99999999999999999999 * * * *",
    "-5 * * * *",
    "* * * *",
    "* * * * * *",
    "TZ=UTC 0 * * * *",
    "CRON_TZ=UTC",
    "TZ=a..b * * * * *",
    "59 23 31 2 *",
    ",, * * * *",
];

const UID: &str = "00000000-0000-4000-8000-000000000000";

fn selector(g: &mut Gen) -> Option<Value> {
    Some(match g.below(16) {
        0 => return None,
        1 => json!({}),
        2 => json!({"matchLabels": {"app": "db"}}),
        3 => json!({"matchLabels": {"app": "web"}, "matchExpressions": [
            {"key": "tier", "operator": *g.pick(&["In", "NotIn"]), "values": ["front", "back"]}]}),
        4 => json!({"matchExpressions": [{"key": "app", "operator": "In", "values": []}]}),
        5 => json!({"matchExpressions": [{"key": "app", "operator": "Exists", "values": ["web"]}]}),
        6 => json!({"matchExpressions": [{"key": "app", "operator": "Equals", "values": ["web"]}]}),
        7 => {
            json!({"matchExpressions": [{"key": *g.pick(&["bad key!", "app"]), "operator": "In", "values": [*g.pick(&["web", "-x"])]}]})
        }
        8 => json!({"matchLabels": {"bad key!": "web"}}),
        9 => {
            json!({"matchExpressions": [{"key": "app", "operator": *g.pick(&["Exists", "DoesNotExist"])}]})
        }
        _ => json!({"matchLabels": {"app": "web"}}),
    })
}

fn int_or_percent(g: &mut Gen) -> Value {
    json!(*g.pick(&[
        json!(0),
        json!(1),
        json!(-1),
        json!("25%"),
        json!("0%"),
        json!("150%"),
        json!("abc"),
        json!("3")
    ]))
}

/// A pod template: labels, maybe bad annotations, and a pod spec from the
/// pod generator with a restart policy that usually suits `kind`.
fn template(g: &mut Gen, kind: &str) -> Value {
    let mut labels = json!({"app": "web"});
    match g.below(10) {
        0 => labels = json!({"app": "api"}),
        1 => labels["tier"] = json!(*g.pick(&["front", "back"])),
        2 => labels["bad key!"] = json!("x"),
        _ => {}
    }
    let mut meta = json!({"labels": labels});
    if g.chance(1, 12) {
        meta = json!({});
    }
    if g.chance(1, 12) {
        meta["annotations"] = json!({*g.pick(&["ok", "bad key!"]): "v"});
    }
    let mut spec = pod(g)["spec"].clone();
    let batch = matches!(kind, "Job" | "CronJob");
    if g.chance(5, 6) {
        spec["restartPolicy"] = json!(if batch {
            *g.pick(&["OnFailure", "Never"])
        } else {
            "Always"
        });
    } else if g.chance(1, 2) {
        spec["restartPolicy"] = json!(*g.pick(&["Always", "OnFailure", "Never", "Bogus"]));
    }
    if g.chance(1, 15) {
        spec["activeDeadlineSeconds"] = json!(30);
    }
    if g.chance(1, 20) {
        spec["ephemeralContainers"] = json!([{"name": "debug", "image": "busybox"}]);
    }
    json!({"metadata": meta, "spec": spec})
}

fn job_spec(g: &mut Gen, kind: &str) -> Value {
    let mut spec = json!({"template": template(g, kind)});
    for k in [
        "parallelism",
        "completions",
        "backoffLimit",
        "activeDeadlineSeconds",
    ] {
        if g.chance(1, 5) {
            spec[k] = json!(*g.pick(&[1, 3, -1]));
        }
    }
    match g.below(10) {
        0 => spec["completionMode"] = json!("Indexed"),
        1 => spec["completionMode"] = json!("Bogus"),
        2 => {
            spec["backoffLimitPerIndex"] = json!(1);
            if g.chance(1, 2) {
                spec["completionMode"] = json!("Indexed");
                spec["completions"] = json!(3);
            }
        }
        3 => spec["maxFailedIndexes"] = json!(1),
        _ => {}
    }
    if g.chance(1, 10) {
        spec["podReplacementPolicy"] = json!(*g.pick(&["Failed", "TerminatingOrFailed", "Bogus"]));
    }
    if g.chance(1, 10) {
        spec["podFailurePolicy"] = json!({"rules": [{"action": "FailJob", "onExitCodes": {"operator": "In", "values": [42]}}]});
    }
    spec
}

fn workload(g: &mut Gen, kind: &str) -> Value {
    let mut spec = json!({"template": template(g, kind)});
    if let Some(s) = selector(g) {
        spec["selector"] = s;
    }
    for k in ["replicas", "minReadySeconds", "revisionHistoryLimit"] {
        if g.chance(1, 6) {
            spec[k] = json!(*g.pick(&[0, 3, -1]));
        }
    }
    match kind {
        "Deployment" => {
            if g.chance(1, 6) {
                spec["progressDeadlineSeconds"] = json!(*g.pick(&[0, 5, 600, -1]));
            }
            match g.below(8) {
                0 => spec["strategy"] = json!({"type": "Recreate"}),
                1 => spec["strategy"] = json!({"type": "Recreate", "rollingUpdate": {}}),
                2 => {
                    spec["strategy"] = json!({"type": "RollingUpdate", "rollingUpdate": {
                        "maxUnavailable": int_or_percent(g), "maxSurge": int_or_percent(g)}})
                }
                3 => spec["strategy"] = json!({"type": "BlueGreen"}),
                _ => {}
            }
        }
        "DaemonSet" => match g.below(6) {
            0 => spec["updateStrategy"] = json!({"type": "OnDelete"}),
            1 => {
                spec["updateStrategy"] = json!({"type": "RollingUpdate", "rollingUpdate": {
                    "maxUnavailable": int_or_percent(g), "maxSurge": int_or_percent(g)}})
            }
            2 => spec["updateStrategy"] = json!({"type": "Sometimes"}),
            _ => {}
        },
        "StatefulSet" => {
            spec["serviceName"] = json!(*mostly(g, &["web", "", "Web_1"]));
            if g.chance(1, 5) {
                spec["podManagementPolicy"] = json!(*g.pick(&["Parallel", "Bogus"]));
            }
            match g.below(8) {
                0 => spec["updateStrategy"] = json!({"type": "OnDelete"}),
                1 => {
                    spec["updateStrategy"] =
                        json!({"type": "OnDelete", "rollingUpdate": {"partition": 1}})
                }
                2 => {
                    spec["updateStrategy"] = json!({"type": "RollingUpdate", "rollingUpdate": {
                        "partition": *g.pick(&[0, 2, -1]), "maxUnavailable": int_or_percent(g)}})
                }
                3 => spec["updateStrategy"] = json!({"type": "Canary"}),
                _ => {}
            }
            if g.chance(1, 8) {
                spec["persistentVolumeClaimRetentionPolicy"] =
                    json!({"whenDeleted": *g.pick(&["Delete", "Keep"])});
            }
            if g.chance(1, 3) {
                spec["volumeClaimTemplates"] = json!([{"metadata": {"name": "data"}, "spec": {
                    "accessModes": *mostly(g, &[json!(["ReadWriteOnce"]), json!([]), json!(["Bogus"])]),
                    "resources": {"requests": {"storage": *mostly(g, &["1Gi", "0"])}}}}]);
                if g.chance(1, 10) {
                    spec["volumeClaimTemplates"][0]["spec"]["resources"] = json!({});
                }
                if let Some(c) = spec["template"]["spec"]["containers"]
                    .as_array_mut()
                    .and_then(|c| c.first_mut())
                {
                    c["volumeMounts"] = json!([{"name": "data", "mountPath": "/var/lib/data"}]);
                }
            }
            if g.chance(1, 8) {
                spec["ordinals"] = json!({"start": *g.pick(&[1, -1])});
            }
        }
        _ => {}
    }
    spec
}

fn object(g: &mut Gen, group: &str, kind: &str) -> Value {
    let long = "c".repeat(53);
    let name = match kind {
        "CronJob" => *mostly(g, &["nightly", "Nightly", long.as_str()]),
        _ => *mostly(g, &["web", "a.b", "Web"]),
    };
    let spec = match kind {
        "Job" => {
            let mut s = job_spec(g, kind);
            match g.below(8) {
                // Manual selector, matching or not.
                0 => {
                    s["manualSelector"] = json!(true);
                    s["selector"] = json!({"matchLabels": {"app": *g.pick(&["web", "db"])}});
                }
                // A selector without manualSelector: not auto-generated.
                1 => s["selector"] = json!({"matchLabels": {"app": "web"}}),
                // Template labels that clash with the generated ones.
                2 => s["template"]["metadata"]["labels"]["job-name"] = json!("other"),
                _ => {}
            }
            s
        }
        "CronJob" => {
            let mut jt = job_spec(g, kind);
            if g.chance(1, 10) {
                jt["selector"] = json!({"matchLabels": {"app": "web"}});
            }
            if g.chance(1, 10) {
                jt["manualSelector"] = json!(true);
            }
            let schedule = if g.chance(1, 3) {
                *g.pick(SCHEDULES)
            } else {
                *mostly(g, &["*/5 * * * *", ""])
            };
            let mut s = json!({
                "schedule": schedule,
                "jobTemplate": {"spec": jt},
            });
            if g.chance(1, 8) {
                // Only names whose loading does not depend on a zone
                // database: kubemu has none.
                s["timeZone"] = json!(*g.pick(&[
                    "UTC",
                    "",
                    "Local",
                    "a..b",
                    "-x",
                    "Bad Zone",
                    "x//y",
                    "/UTC",
                    "TooLongAZoneName"
                ]));
            }
            if g.chance(1, 8) {
                s["concurrencyPolicy"] = json!(*g.pick(&["Forbid", "Replace", "Sometimes"]));
            }
            for k in [
                "startingDeadlineSeconds",
                "successfulJobsHistoryLimit",
                "failedJobsHistoryLimit",
            ] {
                if g.chance(1, 8) {
                    s[k] = json!(*g.pick(&[0, 10, -1]));
                }
            }
            s
        }
        _ => workload(g, kind),
    };
    json!({
        "apiVersion": format!("{group}/v1"), "kind": kind,
        "metadata": {"name": name, "namespace": "default"},
        "spec": spec,
    })
}

/// What kubemu's write path does to a body before validation: default
/// it, give it a UID and creation time, and `PrepareForCreate`.
fn created(r: &kubemu_api_types::ResourceInfo, obj: &Value) -> Value {
    let mut o = obj.clone();
    kubemu_validation::default(r.group, r.kind, &mut o);
    o["metadata"]["uid"] = json!(UID);
    o["metadata"]["creationTimestamp"] = json!("1970-01-01T00:00:01Z");
    kubemu_api::strategy::prepare_for_create(r, &mut o);
    o
}

/// One case: a create, or an update of a stored object with its
/// selector (and a StatefulSet's immutable fields) changed.
pub fn workload_case(oracle: &mut Oracle, seed: u64) -> CaseResult {
    let mut g = Gen::new(seed);
    let (group, kind, plural) = *g.pick(KINDS);
    let r = kubemu_api_types::resource(group, "v1", plural).expect("served");
    let mut obj = object(&mut g, group, kind);
    let update = kind != "CronJob" && g.chance(1, 4);
    let (theirs, ours) = if update {
        // The stored object as kubemu stored it, then a client's update.
        let mut old = created(r, &obj);
        old["metadata"]["resourceVersion"] = json!("1");
        let mut new = old.clone();
        if g.chance(2, 3) {
            new["spec"]["selector"] = selector(&mut g).unwrap_or(Value::Null);
            if kind == "Job" {
                new["spec"]["manualSelector"] = json!(g.chance(1, 2));
            }
        }
        if kind == "StatefulSet" && g.chance(1, 2) {
            new["spec"]["serviceName"] = json!(*g.pick(&["db", "web"]));
            new["spec"]["podManagementPolicy"] = json!(*g.pick(&["Parallel", "OrderedReady"]));
        }
        let theirs = match oracle.call("validate", json!({"object": new, "old": old}))? {
            Ok(v) => sorted_causes(&v),
            Err(e) => {
                return Ok(Err(format!(
                    "validate update: oracle error {e}\n  object: {new}\n  old: {old}"
                )));
            }
        };
        let mut ours = new.clone();
        kubemu_validation::default(group, kind, &mut ours);
        kubemu_api::strategy::prepare_for_update(r, &mut ours, &old, None);
        obj = new;
        (theirs, kubemu_validation::validate_update(r, &ours, &old))
    } else {
        let theirs = match oracle.call("validate", json!({"object": obj}))? {
            Ok(v) => sorted_causes(&v),
            Err(e) => return Ok(Err(format!("validate: oracle error {e}\n  object: {obj}"))),
        };
        (theirs, kubemu_validation::validate(r, &created(r, &obj)))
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
        // Equal as sets: a cause reported a different number of times.
        let counts = if only(&ours, &theirs).is_empty() && only(&theirs, &ours).is_empty() {
            format!("\n  kubemu: {ours:?}\n  oracle: {theirs:?}")
        } else {
            String::new()
        };
        Err(format!(
            "validate {kind}{} mismatch\n  object: {obj}\n  only kubemu:{}\n  only oracle:{}{counts}",
            if update { " update" } else { "" },
            only(&ours, &theirs),
            only(&theirs, &ours)
        ))
    })
}
