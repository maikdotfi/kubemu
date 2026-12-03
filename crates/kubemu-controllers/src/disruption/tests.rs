//! The disruption controller and the eviction subresource together, after
//! upstream's `disruption_test.go` and `eviction_test.go`.

use std::time::Duration;

use kubemu_api::{Api, HttpRequest};
use kubemu_env_sim::SimEnv;

use super::*;
use crate::Manager;

const PODS: &str = "/api/v1/namespaces/default/pods";
const PDBS: &str = "/apis/policy/v1/namespaces/default/poddisruptionbudgets";

struct Cluster {
    sim: SimEnv,
    api: Api,
    m: Manager,
}

impl Cluster {
    fn new() -> Self {
        let sim = SimEnv::new(7);
        let mut api = Api::new(sim.env.clone());
        api.add_cluster("c");
        let m = Manager::new(vec![Box::new(DisruptionController::new(sim.env.clone()))]);
        Self { sim, api, m }
    }

    fn call(&mut self, method: &str, path: &str, body: Option<Value>) -> (u16, Value) {
        let mut req = HttpRequest::new(method, path);
        if let Some(b) = body {
            req = req.json(&b);
        }
        let r = self.api.handle("c", &req).response();
        (r.status, r.value().unwrap_or(Value::Null))
    }

    fn create(&mut self, path: &str, body: Value) -> Value {
        let (s, v) = self.call("POST", path, Some(body));
        assert_eq!(s, 201, "{path}: {v}");
        v
    }

    /// A pod with `labels`, in `phase`, Ready or not, controlled by `owner`.
    fn pod(&mut self, name: &str, phase: &str, ready: bool, owner: Option<&Value>) {
        let mut p = json!({"metadata": {"name": name, "labels": {"app": "db"}},
            "spec": {"nodeName": "n1", "containers": [{"name": "c", "image": "i"}], "terminationGracePeriodSeconds": 30}});
        if let Some(o) = owner {
            p["metadata"]["ownerReferences"] = json!([{"apiVersion": o["apiVersion"], "kind": o["kind"],
                "name": o["metadata"]["name"], "uid": o["metadata"]["uid"], "controller": true}]);
        }
        let mut p = self.create(PODS, p);
        p["status"]["phase"] = json!(phase);
        p["status"]["conditions"] =
            json!([{"type": "Ready", "status": if ready { "True" } else { "False" }}]);
        let (s, v) = self.call("PUT", &format!("{PODS}/{name}/status"), Some(p));
        assert_eq!(s, 200, "{v}");
    }

    fn pdb(&mut self, name: &str, spec: Value) {
        let mut spec = spec;
        spec["selector"] = json!({"matchLabels": {"app": "db"}});
        self.create(PDBS, json!({"metadata": {"name": name}, "spec": spec}));
    }

    fn status(&mut self, name: &str) -> Value {
        self.call("GET", &format!("{PDBS}/{name}"), None).1["status"].clone()
    }

    fn settle(&mut self) {
        self.m.settle(&mut self.api, "c", 10);
    }

    fn evict(&mut self, pod: &str, extra: Value) -> (u16, Value) {
        let mut ev =
            json!({"apiVersion": "policy/v1", "kind": "Eviction", "metadata": {"name": pod}});
        if let Some(m) = extra.as_object() {
            for (k, v) in m {
                ev[k] = v.clone();
            }
        }
        self.call("POST", &format!("{PODS}/{pod}/eviction"), Some(ev))
    }

    fn deleting(&mut self, pod: &str) -> bool {
        let (s, v) = self.call("GET", &format!("{PODS}/{pod}"), None);
        s == 404 || v["metadata"]["deletionTimestamp"].is_string()
    }
}

fn counts(st: &Value) -> [i64; 4] {
    [
        "expectedPods",
        "desiredHealthy",
        "currentHealthy",
        "disruptionsAllowed",
    ]
    .map(|k| st[k].as_i64().unwrap_or(-1))
}

fn condition(st: &Value) -> (String, String) {
    let c = st["conditions"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["type"] == "DisruptionAllowed")
        .unwrap();
    (
        c["status"].as_str().unwrap().into(),
        c["reason"].as_str().unwrap().into(),
    )
}

#[test]
fn status_counts_follow_upstream() {
    let mut c = Cluster::new();
    // An integer minAvailable counts the selected pods, unmanaged ones too.
    c.pod("a", "Running", true, None);
    c.pod("b", "Running", true, None);
    c.pod("c", "Running", false, None);
    c.pdb("min", json!({"minAvailable": 1}));
    c.settle();
    let st = c.status("min");
    assert_eq!(counts(&st), [3, 1, 2, 1]);
    assert_eq!(condition(&st), ("True".into(), "SufficientPods".into()));
    assert_eq!(st["observedGeneration"], 1);
    assert_eq!(c.m.step(&mut c.api, "c").requests, 0, "settled");

    // maxUnavailable counts the controllers' replicas: a Deployment's
    // ReplicaSet counts as the Deployment.
    let mut c = Cluster::new();
    let d = c.create(
        "/apis/apps/v1/namespaces/default/deployments",
        json!({"metadata": {"name": "web"}, "spec": {"replicas": 5,
            "selector": {"matchLabels": {"app": "db"}},
            "template": {"metadata": {"labels": {"app": "db"}}, "spec": {"containers": [{"name": "c", "image": "i"}]}}}}),
    );
    let rs = c.create(
        "/apis/apps/v1/namespaces/default/replicasets",
        json!({"metadata": {"name": "web-1", "ownerReferences": [{"apiVersion": "apps/v1", "kind": "Deployment",
            "name": "web", "uid": d["metadata"]["uid"], "controller": true}]},
            "spec": {"replicas": 2, "selector": {"matchLabels": {"app": "db"}},
            "template": {"metadata": {"labels": {"app": "db"}}, "spec": {"containers": [{"name": "c", "image": "i"}]}}}}),
    );
    for n in ["a", "b", "c"] {
        c.pod(n, "Running", true, Some(&rs));
    }
    c.pdb("max", json!({"maxUnavailable": "40%"}));
    c.settle();
    // 40% of 5 rounds up to 2 unavailable: 3 desired, 3 healthy.
    let st = c.status("max");
    assert_eq!(counts(&st), [5, 3, 3, 0]);
    assert_eq!(condition(&st), ("False".into(), "InsufficientPods".into()));
}

#[test]
fn uncountable_controllers_fail_safe() {
    let mut c = Cluster::new();
    let job = c.create(
        "/apis/batch/v1/namespaces/default/jobs",
        json!({"metadata": {"name": "j"}, "spec": {"template": {"spec": {"restartPolicy": "Never",
            "containers": [{"name": "c", "image": "i"}]}}}}),
    );
    c.pod("a", "Running", true, Some(&job));
    c.pod("b", "Running", true, Some(&job));
    c.pdb("pct", json!({"minAvailable": "50%"}));
    c.settle();
    let st = c.status("pct");
    assert_eq!(st["disruptionsAllowed"], 0);
    let cond = &st["conditions"][0];
    assert_eq!(
        (cond["status"].as_str(), cond["reason"].as_str()),
        (Some("False"), Some("SyncFailed"))
    );
    assert_eq!(
        cond["message"],
        "jobs.batch does not implement the scale subresource"
    );
    // failSafe leaves observedGeneration behind, so an eviction is told
    // to come back, as upstream.
    let (s, v) = c.evict("a", json!({}));
    assert_eq!(
        (s, v["details"]["retryAfterSeconds"].as_i64()),
        (429, Some(10)),
        "{v}"
    );
    assert_eq!(
        v["details"]["causes"][0]["message"],
        "The disruption budget pct is still being processed by the server."
    );
    assert!(!c.deleting("a"));
}

#[test]
fn evictions_never_exceed_the_budget() {
    let mut c = Cluster::new();
    for n in ["a", "b", "c"] {
        c.pod(n, "Running", true, None);
    }
    c.pdb("db", json!({"minAvailable": 2}));
    c.settle();
    assert_eq!(c.status("db")["disruptionsAllowed"], 1);

    // A dry run changes nothing.
    let (s, _) = c.evict("a", json!({"deleteOptions": {"dryRun": ["All"]}}));
    assert_eq!(s, 201);
    assert!(!c.deleting("a"));
    assert_eq!(c.status("db")["disruptionsAllowed"], 1);

    let (s, v) = c.evict("a", json!({}));
    assert_eq!((s, v["status"].as_str()), (201, Some("Success")));
    assert!(c.deleting("a"), "deleted with its grace period");
    let (_, a) = c.call("GET", &format!("{PODS}/a"), None);
    let dt = a["status"]["conditions"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["type"] == "DisruptionTarget")
        .cloned();
    assert_eq!(
        dt.as_ref().map(|c| &c["reason"]),
        Some(&json!("EvictionByEvictionAPI"))
    );
    let st = c.status("db");
    assert_eq!(st["disruptionsAllowed"], 0);
    assert!(st["disruptedPods"]["a"].is_string());
    assert_eq!(condition(&st), ("False".into(), "InsufficientPods".into()));

    // The next one is refused, before and after the controller catches up.
    let (s, v) = c.evict("b", json!({}));
    assert_eq!((s, v["reason"].as_str()), (429, Some("TooManyRequests")));
    c.settle();
    let st = c.status("db");
    assert_eq!(counts(&st), [3, 2, 2, 0]);
    assert!(
        st["disruptedPods"].is_null(),
        "a is terminating: no longer tracked"
    );
    let (s, v) = c.evict("b", json!({}));
    assert_eq!(s, 429);
    assert_eq!(
        v["details"]["causes"][0],
        json!({"reason": "DisruptionBudget", "message": "The disruption budget db needs 2 healthy pods and has 2 currently"})
    );
    assert!(!c.deleting("b"));

    // Pending and terminal pods are evicted without a budget check, and an
    // unready one when its budget is healthy enough.
    c.pod("p", "Pending", false, None);
    c.pod("s", "Succeeded", false, None);
    c.pod("u", "Running", false, None);
    c.settle();
    for n in ["p", "s"] {
        assert_eq!(c.evict(n, json!({})).0, 201, "{n}");
        assert!(c.deleting(n), "{n}");
    }
    assert_eq!(c.evict("u", json!({})).0, 201);
    assert!(c.deleting("u"));
}

#[test]
fn eviction_edge_cases() {
    let mut c = Cluster::new();
    c.pod("a", "Running", false, None);
    c.pod("b", "Running", true, None);
    c.pdb(
        "one",
        json!({"minAvailable": 2, "unhealthyPodEvictionPolicy": "AlwaysAllow"}),
    );
    c.settle();
    assert_eq!(c.status("one")["disruptionsAllowed"], 0);
    // AlwaysAllow lets an unready pod go even with no disruptions left.
    assert_eq!(c.evict("a", json!({})).0, 201);
    assert!(c.deleting("a"));

    // Two budgets: refused with a Failure status in a 201.
    c.pdb("two", json!({"maxUnavailable": 1}));
    let (s, v) = c.evict("b", json!({}));
    assert_eq!(
        (s, v["status"].as_str(), v["code"].as_i64()),
        (201, Some("Failure"), Some(500))
    );
    assert!(!c.deleting("b"));

    let (s, v) = c.evict("b", json!({"metadata": {"name": "other"}}));
    assert_eq!(
        (s, v["message"].as_str()),
        (
            400,
            Some("name in URL does not match name in Eviction object")
        )
    );
    assert_eq!(c.evict("nope", json!({})).0, 404);
    let (s, _) = c.evict(
        "b",
        json!({"deleteOptions": {"preconditions": {"uid": "wrong"}}}),
    );
    assert_eq!(
        s, 201,
        "two budgets answer before preconditions are checked"
    );
}

#[test]
fn disrupted_pods_expire_and_stale_conditions_reset() {
    let mut c = Cluster::new();
    for n in ["a", "b"] {
        c.pod(n, "Running", true, None);
    }
    c.pdb("db", json!({"minAvailable": 1}));
    c.settle();
    // An eviction whose pod was not deleted (a finalizer-less race upstream
    // guards against): simulate it by recording a disruption by hand.
    let (_, mut pdb) = c.call("GET", &format!("{PDBS}/db"), None);
    pdb["status"]["disruptedPods"] = json!({"a": kubemu_api::meta::now_rfc3339(&c.sim.env)});
    assert_eq!(
        c.call("PUT", &format!("{PDBS}/db/status"), Some(pdb)).0,
        200
    );
    let (_, mut a) = c.call("GET", &format!("{PODS}/a"), None);
    a["status"]["conditions"].as_array_mut().unwrap().push(json!({"type": "DisruptionTarget", "status": "True",
        "reason": "EvictionByEvictionAPI", "lastTransitionTime": kubemu_api::meta::now_rfc3339(&c.sim.env)}));
    assert_eq!(c.call("PUT", &format!("{PODS}/a/status"), Some(a)).0, 200);
    c.settle();
    assert_eq!(
        counts(&c.status("db")),
        [2, 1, 1, 0],
        "a counts as disrupted"
    );
    let wake = c.m.next_wake().expect("a recheck when the entry expires");

    c.sim.clock.advance(Duration::from_secs(121));
    assert!(c.sim.env.clock.now() >= wake);
    c.settle();
    let st = c.status("db");
    assert_eq!(counts(&st), [2, 1, 2, 1], "expired after two minutes");
    assert!(st["disruptedPods"].is_null());
    let (_, a) = c.call("GET", &format!("{PODS}/a"), None);
    let dt = a["status"]["conditions"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["type"] == "DisruptionTarget")
        .cloned()
        .unwrap();
    assert_eq!(dt["status"], "False", "the stale condition is reset");
}
