//! Frontend tests through HTTP-shaped requests, on a simulated Env.

use std::time::Duration;

use kubemu_env_sim::SimEnv;
use serde_json::{Value, json};

use crate::{Api, HttpRequest, Reply, WatchCursor};

struct T {
    sim: SimEnv,
    api: Api,
}

impl T {
    fn new() -> Self {
        let sim = SimEnv::new(7);
        let mut api = Api::with_log_capacity(sim.env.clone(), 50);
        api.add_cluster("c");
        Self { sim, api }
    }

    fn req(&mut self, r: HttpRequest) -> (u16, Value) {
        let resp = self.api.handle("c", &r).response();
        (resp.status, resp.value().unwrap_or(Value::Null))
    }

    fn raw(&mut self, r: HttpRequest) -> crate::HttpResponse {
        self.api.handle("c", &r).response()
    }

    fn get(&mut self, path: &str) -> (u16, Value) {
        self.req(HttpRequest::new("GET", path))
    }

    fn post(&mut self, path: &str, body: Value) -> (u16, Value) {
        self.req(HttpRequest::new("POST", path).json(&body))
    }

    fn put(&mut self, path: &str, body: Value) -> (u16, Value) {
        self.req(HttpRequest::new("PUT", path).json(&body))
    }

    fn patch(&mut self, path: &str, ct: &str, body: Value) -> (u16, Value) {
        self.req(
            HttpRequest::new("PATCH", path)
                .json(&body)
                .with_content_type(ct),
        )
    }

    fn delete(&mut self, path: &str) -> (u16, Value) {
        self.req(HttpRequest::new("DELETE", path))
    }

    fn watch(&mut self, path: &str) -> WatchCursor {
        match self.api.handle("c", &HttpRequest::new("GET", path)) {
            Reply::Watch(c) => c,
            Reply::Response(r) => panic!("expected a watch, got {} {:?}", r.status, r.value()),
            other => panic!("expected a watch, got {other:?}"),
        }
    }

    fn poll(&mut self, c: &mut WatchCursor) -> Vec<(String, String)> {
        self.api
            .watch_poll(c)
            .events
            .iter()
            .map(|e| {
                (
                    e["type"].as_str().unwrap().to_owned(),
                    e["object"]["metadata"]["name"]
                        .as_str()
                        .unwrap_or("")
                        .to_owned(),
                )
            })
            .collect()
    }
}

fn cm(name: &str) -> Value {
    json!({"apiVersion": "v1", "kind": "ConfigMap", "metadata": {"name": name, "labels": {"app": "x"}}, "data": {"k": "v"}})
}

const CMS: &str = "/api/v1/namespaces/default/configmaps";

#[test]
fn system_namespaces_exist() {
    let mut t = T::new();
    let (s, l) = t.get("/api/v1/namespaces");
    assert_eq!(s, 200);
    let names: Vec<&str> = l["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|n| n["metadata"]["name"].as_str().unwrap())
        .collect();
    assert_eq!(
        names,
        ["default", "kube-node-lease", "kube-public", "kube-system"]
    );
    assert_eq!(l["items"][0]["status"]["phase"], "Active");
    assert!(
        l["items"][0].get("kind").is_none(),
        "list items have no kind"
    );
}

#[test]
fn create_get_update_delete() {
    let mut t = T::new();
    let (s, c) = t.post(CMS, cm("a"));
    assert_eq!(s, 201);
    assert_eq!(c["metadata"]["namespace"], "default");
    assert_eq!(c["metadata"]["uid"].as_str().unwrap().len(), 36);
    assert_eq!(c["metadata"]["creationTimestamp"], "2025-01-01T00:00:00Z");
    let rv = c["metadata"]["resourceVersion"]
        .as_str()
        .unwrap()
        .to_owned();
    assert_eq!(t.post(CMS, cm("a")).0, 409);

    let (s, g) = t.get(&format!("{CMS}/a"));
    assert_eq!((s, &g), (200, &c));

    let mut u = g.clone();
    u["data"]["k"] = json!("w");
    let (s, u2) = t.put(&format!("{CMS}/a"), u.clone());
    assert_eq!(s, 200);
    assert_ne!(u2["metadata"]["resourceVersion"].as_str().unwrap(), rv);
    assert_eq!(u2["metadata"]["uid"], c["metadata"]["uid"]);
    // Stale resourceVersion: conflict.
    let (s, e) = t.put(&format!("{CMS}/a"), u);
    assert_eq!((s, e["reason"].as_str()), (409, Some("Conflict")));
    // No-op update keeps the resourceVersion.
    let (_, u3) = t.put(&format!("{CMS}/a"), u2.clone());
    assert_eq!(
        u3["metadata"]["resourceVersion"],
        u2["metadata"]["resourceVersion"]
    );

    let (s, d) = t.delete(&format!("{CMS}/a"));
    assert_eq!((s, d["status"].as_str()), (200, Some("Success")));
    let (s, e) = t.get(&format!("{CMS}/a"));
    assert_eq!((s, e["reason"].as_str()), (404, Some("NotFound")));
    assert_eq!(e["message"], "configmaps \"a\" not found");
}

#[test]
fn create_rules() {
    let mut t = T::new();
    let (s, c) = t.post(CMS, json!({"metadata": {"generateName": "gen-"}}));
    assert_eq!(s, 201);
    assert!(c["metadata"]["name"].as_str().unwrap().starts_with("gen-"));
    assert_eq!(c["kind"], "ConfigMap");
    assert_eq!(t.post(CMS, json!({"metadata": {}})).0, 422);
    let (s, e) = t.post(CMS, cm("Bad_Name"));
    assert_eq!((s, e["reason"].as_str()), (422, Some("Invalid")));
    assert!(
        e["message"]
            .as_str()
            .unwrap()
            .contains("RFC 1123 subdomain")
    );
    assert_eq!(
        t.post(CMS, json!({"kind": "Secret", "metadata": {"name": "x"}}))
            .0,
        400
    );
    assert_eq!(
        t.post(
            CMS,
            json!({"metadata": {"name": "x", "namespace": "other"}})
        )
        .0,
        400
    );
    assert_eq!(t.post("/api/v1/namespaces/nope/configmaps", cm("x")).0, 404);
    assert_eq!(
        t.post("/api/v1/services", cm("x")).0,
        405,
        "no create across namespaces"
    );
    assert_eq!(
        t.post(
            CMS,
            json!({"metadata": {"name": "rv", "resourceVersion": "5"}})
        )
        .0,
        400
    );
    let (s, _) = t.req(
        HttpRequest::new("POST", CMS)
            .json(&cm("y"))
            .with_content_type("application/cbor"),
    );
    assert_eq!(s, 415);
    let (s, _) =
        t.req(HttpRequest::new("GET", CMS).with_accept("application/vnd.kubernetes.protobuf"));
    assert_eq!(s, 406);
}

#[test]
fn unknown_fields_and_dry_run() {
    let mut t = T::new();
    let mut body = cm("u");
    body["bogus"] = json!(1);
    let r = t
        .api
        .handle("c", &HttpRequest::new("POST", CMS).json(&body))
        .response();
    assert_eq!(r.status, 201);
    assert_eq!(r.warnings, ["unknown field \"bogus\""]);
    assert!(r.value().unwrap().get("bogus").is_none());
    assert_eq!(
        t.post(&format!("{CMS}?fieldValidation=Strict"), body.clone())
            .0,
        400
    );
    assert_eq!(t.post(&format!("{CMS}?dryRun=All"), cm("dry")).0, 201);
    assert_eq!(t.get(&format!("{CMS}/dry")).0, 404);

    // Every other write answers as if it happened and stores nothing.
    t.post(CMS, cm("kept"));
    let rv = |t: &mut T| t.get(CMS).1["metadata"]["resourceVersion"].clone();
    let before = rv(&mut t);
    let mut changed = cm("kept");
    changed["data"] = json!({"k": "dry"});
    let kept = format!("{CMS}/kept?dryRun=All");
    assert_eq!(t.put(&kept, changed).0, 200);
    let mp = "application/merge-patch+json";
    assert_eq!(t.patch(&kept, mp, json!({"data": {"k": "dry"}})).0, 200);
    assert_eq!(t.delete(&kept).0, 200);
    assert_eq!(t.delete(&format!("{CMS}?dryRun=All")).0, 200);
    assert_eq!(rv(&mut t), before);
    let deps = "/apis/apps/v1/namespaces/default/deployments";
    let dep = json!({"metadata": {"name": "d"}, "spec": {"selector": {"matchLabels": {"a": "b"}},
        "template": {"metadata": {"labels": {"a": "b"}}, "spec": {"containers": [{"name": "c", "image": "i"}]}}}});
    assert_eq!(t.post(deps, dep).0, 201);
    let before_scale = rv(&mut t);
    let (s, v) = t.patch(
        &format!("{deps}/d/scale?dryRun=All"),
        mp,
        json!({"spec": {"replicas": 5}}),
    );
    assert_eq!((s, &v["spec"]["replicas"]), (200, &json!(5)));
    assert_eq!(t.get(&format!("{deps}/d")).1["spec"]["replicas"], 1);
    assert_eq!(rv(&mut t), before_scale);
    assert_eq!(t.get(&format!("{CMS}/kept")).1["data"], json!({"k": "v"}));
}

#[test]
fn patches() {
    let mut t = T::new();
    t.post(CMS, cm("p"));
    let p = format!("{CMS}/p");
    let (s, v) = t.patch(
        &p,
        "application/merge-patch+json",
        json!({"data": {"k": null, "n": "1"}}),
    );
    assert_eq!((s, &v["data"]), (200, &json!({"n": "1"})));
    let (s, v) = t.patch(
        &p,
        "application/json-patch+json",
        json!([{"op": "add", "path": "/data/m", "value": "2"}]),
    );
    assert_eq!((s, &v["data"]["m"]), (200, &json!("2")));
    let (s, v) = t.patch(
        &p,
        "application/strategic-merge-patch+json",
        json!({"metadata": {"labels": {"b": "c"}}}),
    );
    assert_eq!(
        (s, &v["metadata"]["labels"]),
        (200, &json!({"app": "x", "b": "c"}))
    );
    assert_eq!(
        t.patch(
            &p,
            "application/json-patch+json",
            json!([{"op": "test", "path": "/data/m", "value": "x"}])
        )
        .0,
        422
    );
    // Apply needs a field manager; CBOR apply bodies are not served.
    assert_eq!(
        t.patch(&p, "application/apply-patch+yaml", json!({})).0,
        422
    );
    assert_eq!(
        t.patch(&p, "application/apply-patch+cbor", json!({})).0,
        415
    );
    // A patch setting a stale resourceVersion conflicts.
    assert_eq!(
        t.patch(
            &p,
            "application/merge-patch+json",
            json!({"metadata": {"resourceVersion": "1"}})
        )
        .0,
        409
    );
    assert_eq!(
        t.patch(
            &format!("{CMS}/nope"),
            "application/merge-patch+json",
            json!({})
        )
        .0,
        404
    );
}

#[test]
fn status_subresource() {
    let mut t = T::new();
    let pods = "/api/v1/namespaces/default/pods";
    let pod = json!({"metadata": {"name": "p"}, "spec": {"containers": [{"name": "c", "image": "i"}]}, "status": {"phase": "Running"}});
    let (s, p) = t.post(pods, pod);
    assert_eq!(s, 201);
    assert_eq!(p["status"], json!({"phase": "Pending"}));
    assert_eq!(p["spec"]["serviceAccountName"], "default");
    assert_eq!(p["metadata"]["generation"], 1);
    // The main resource ignores status...
    let mut u = p.clone();
    u["status"]["phase"] = json!("Running");
    u["metadata"]["labels"] = json!({"a": "b"});
    let (_, u) = t.put(&format!("{pods}/p"), u);
    assert_eq!(u["status"]["phase"], "Pending");
    assert_eq!(u["metadata"]["labels"]["a"], "b");
    assert_eq!(
        u["metadata"]["generation"], 1,
        "metadata changes keep the generation"
    );
    // ...and /status changes nothing else.
    let mut s = u.clone();
    s["status"]["phase"] = json!("Running");
    s["metadata"]["labels"] = json!({});
    let (_, s) = t.put(&format!("{pods}/p/status"), s);
    assert_eq!(s["status"]["phase"], "Running");
    assert_eq!(s["metadata"]["labels"]["a"], "b");
    let (_, g) = t.patch(
        &format!("{pods}/p"),
        "application/merge-patch+json",
        json!({"spec": {"activeDeadlineSeconds": 5}}),
    );
    assert_eq!(g["metadata"]["generation"], 2);
    assert_eq!(
        t.put(&format!("{CMS}/x/status"), cm("x")).0,
        404,
        "configmaps have no status"
    );
}

#[test]
fn selectors_and_pagination() {
    let mut t = T::new();
    for i in 0..5 {
        let mut c = cm(&format!("c{i}"));
        c["metadata"]["labels"]["n"] = json!(i.to_string());
        t.post(CMS, c);
    }
    let names = |l: &Value| -> Vec<String> {
        l["items"]
            .as_array()
            .unwrap()
            .iter()
            .map(|i| i["metadata"]["name"].as_str().unwrap().to_owned())
            .collect()
    };
    let (_, l) = t.get(&format!("{CMS}?labelSelector=n%20in%20(1,3)"));
    assert_eq!(names(&l), ["c1", "c3"]);
    let (_, l) = t.get(&format!("{CMS}?fieldSelector=metadata.name!=c0"));
    assert_eq!(names(&l).len(), 4);
    assert_eq!(
        t.get(&format!("{CMS}?fieldSelector=spec.nodeName=x")).0,
        400
    );

    let (_, p1) = t.get(&format!("{CMS}?limit=2"));
    assert_eq!(names(&p1), ["c0", "c1"]);
    assert_eq!(p1["metadata"]["remainingItemCount"], 3);
    // Changes after the first page are not seen by its continuation.
    t.post(CMS, cm("c10"));
    t.delete(&format!("{CMS}/c3"));
    let c = p1["metadata"]["continue"].as_str().unwrap().to_owned();
    let (_, p2) = t.get(&format!("{CMS}?limit=10&continue={c}"));
    assert_eq!(names(&p2), ["c2", "c3", "c4"]);
    assert_eq!(
        p2["metadata"]["resourceVersion"],
        p1["metadata"]["resourceVersion"]
    );
    assert!(p2["metadata"].get("continue").is_none());
}

#[test]
fn resource_version_semantics() {
    let mut t = T::new();
    let (_, a) = t.post(CMS, cm("a"));
    let rv_a: u64 = a["metadata"]["resourceVersion"]
        .as_str()
        .unwrap()
        .parse()
        .unwrap();
    t.post(CMS, cm("b"));
    t.delete(&format!("{CMS}/a"));
    let (s, l) = t.get(&format!(
        "{CMS}?resourceVersion={rv_a}&resourceVersionMatch=Exact"
    ));
    assert_eq!(s, 200);
    assert_eq!(l["items"].as_array().unwrap().len(), 1);
    assert_eq!(l["items"][0]["metadata"]["name"], "a");
    assert_eq!(l["metadata"]["resourceVersion"], rv_a.to_string());
    let (s, e) = t.get(&format!("{CMS}?resourceVersion=999999"));
    assert_eq!(
        (s, e["details"]["causes"][0]["reason"].as_str()),
        (504, Some("ResourceVersionTooLarge"))
    );
    assert_eq!(t.get(&format!("{CMS}?resourceVersionMatch=Exact")).0, 400);
    // Past the log (capacity 50): 410.
    for i in 0..60 {
        t.post(CMS, cm(&format!("x{i}")));
    }
    let (s, e) = t.get(&format!(
        "{CMS}?resourceVersion={rv_a}&resourceVersionMatch=Exact"
    ));
    assert_eq!((s, e["reason"].as_str()), (410, Some("Expired")));
}

#[test]
fn watches() {
    let mut t = T::new();
    t.post(CMS, cm("a"));
    let mut w = t.watch(&format!("{CMS}?watch=true&labelSelector=app=x"));
    assert_eq!(t.poll(&mut w), [("ADDED".into(), "a".into())]);
    t.post(CMS, cm("b"));
    let (_, mut b) = t.get(&format!("{CMS}/b"));
    b["metadata"]["labels"] = json!({"app": "y"});
    t.put(&format!("{CMS}/b"), b);
    t.delete(&format!("{CMS}/a"));
    assert_eq!(
        t.poll(&mut w),
        [
            ("ADDED".into(), "b".into()),
            ("DELETED".into(), "b".into()),
            ("DELETED".into(), "a".into())
        ]
    );
    assert!(t.poll(&mut w).is_empty());

    // From a resourceVersion: no initial events.
    let rv = w.resource_version();
    t.post(CMS, cm("c"));
    let mut w2 = t.watch(&format!("{CMS}?watch=1&resourceVersion={rv}"));
    assert_eq!(t.poll(&mut w2), [("ADDED".into(), "c".into())]);

    // Legacy single-object watch.
    let mut w3 = t.watch(&format!(
        "/api/v1/watch/namespaces/default/configmaps/c?resourceVersion={rv}"
    ));
    t.post(CMS, cm("d"));
    assert_eq!(t.poll(&mut w3), [("ADDED".into(), "c".into())]);

    // Compacted: an ERROR event with a 410 Status, then the end.
    for i in 0..60 {
        t.post(CMS, cm(&format!("x{i}")));
    }
    let mut old = t.watch(&format!("{CMS}?watch=1&resourceVersion={rv}"));
    let b = t.api.watch_poll(&mut old);
    assert!(b.closed);
    assert_eq!(b.events[0]["type"], "ERROR");
    assert_eq!(b.events[0]["object"]["code"], 410);
}

#[test]
fn watch_list_and_bookmarks() {
    let mut t = T::new();
    t.post(CMS, cm("a"));
    let mut w = t.watch(&format!(
        "{CMS}?watch=1&sendInitialEvents=true&resourceVersionMatch=NotOlderThan&allowWatchBookmarks=true&timeoutSeconds=120"
    ));
    let b = t.api.watch_poll(&mut w);
    assert_eq!(b.events[0]["type"], "ADDED");
    assert_eq!(b.events[1]["type"], "BOOKMARK");
    assert_eq!(
        b.events[1]["object"]["metadata"]["annotations"]["k8s.io/initial-events-end"],
        "true"
    );
    t.sim.clock.advance(Duration::from_secs(61));
    let b = t.api.watch_poll(&mut w);
    assert_eq!(b.events.len(), 1);
    assert_eq!(b.events[0]["type"], "BOOKMARK");
    assert!(!b.closed);
    t.sim.clock.advance(Duration::from_secs(60));
    assert!(
        t.api.watch_poll(&mut w).closed,
        "timeoutSeconds ends the watch"
    );
    assert_eq!(
        t.get(&format!("{CMS}?watch=1&sendInitialEvents=true")).0,
        400
    );
}

#[test]
fn finalizers_and_propagation() {
    let mut t = T::new();
    let mut c = cm("f");
    c["metadata"]["finalizers"] = json!(["example.com/hold"]);
    t.post(CMS, c);
    let (s, d) = t.delete(&format!("{CMS}/f"));
    assert_eq!(s, 200);
    assert!(d["metadata"]["deletionTimestamp"].is_string());
    let (_, mut g) = t.get(&format!("{CMS}/f"));
    // No new finalizers once deleting.
    g["metadata"]["finalizers"] = json!(["example.com/hold", "x.io/new"]);
    assert_eq!(t.put(&format!("{CMS}/f"), g.clone()).0, 422);
    g["metadata"]["finalizers"] = json!([]);
    assert_eq!(t.put(&format!("{CMS}/f"), g).0, 200);
    assert_eq!(
        t.get(&format!("{CMS}/f")).0,
        404,
        "last finalizer removed: gone"
    );

    t.post(CMS, cm("o"));
    let (_, d) = t.req(
        HttpRequest::new("DELETE", &format!("{CMS}/o"))
            .json(&json!({"propagationPolicy": "Orphan"})),
    );
    assert_eq!(d["metadata"]["finalizers"], json!(["orphan"]));
    assert_eq!(
        t.req(HttpRequest::new(
            "DELETE",
            &format!("{CMS}/o?propagationPolicy=Bogus")
        ))
        .0,
        422
    );
}

#[test]
fn namespace_lifecycle() {
    let mut t = T::new();
    assert_eq!(t.delete("/api/v1/namespaces/default").0, 403);
    assert_eq!(
        t.post("/api/v1/namespaces", json!({"metadata": {"name": "team"}}))
            .0,
        201
    );
    assert_eq!(t.post("/api/v1/namespaces/team/configmaps", cm("a")).0, 201);
    let (s, ns) = t.delete("/api/v1/namespaces/team");
    assert_eq!(s, 200);
    assert_eq!(ns["status"]["phase"], "Terminating");
    let (s, e) = t.post("/api/v1/namespaces/team/configmaps", cm("b"));
    assert_eq!((s, e["reason"].as_str()), (403, Some("Forbidden")));
    assert_eq!(
        t.get("/api/v1/namespaces/team").0,
        200,
        "the namespace controller finishes it"
    );
    // An update while `spec.finalizers` holds `kubernetes` keeps it, as
    // upstream's ShouldDeleteNamespaceDuringUpdate.
    let (s, _) = t.patch(
        "/api/v1/namespaces/team",
        "application/merge-patch+json",
        json!({"metadata": {"labels": {"tier": "a"}}}),
    );
    assert_eq!(s, 200);
    assert_eq!(t.get("/api/v1/namespaces/team").0, 200);
    // What the namespace controller does once the content is gone.
    t.delete("/api/v1/namespaces/team/configmaps/a");
    let (_, mut ns) = t.get("/api/v1/namespaces/team");
    ns["spec"]["finalizers"] = json!([]);
    ns["metadata"]["labels"] = json!({"ignored": "by /finalize"});
    assert_eq!(t.put("/api/v1/namespaces/team/finalize", ns).0, 200);
    assert_eq!(t.get("/api/v1/namespaces/team").0, 404);
}

#[test]
fn binding_assigns_a_node_once() {
    let mut t = T::new();
    let pods = "/api/v1/namespaces/default/pods";
    t.post(
        pods,
        json!({"metadata": {"name": "p"}, "spec": {"containers": [{"name": "c", "image": "i"}]}}),
    );
    let b = json!({"apiVersion": "v1", "kind": "Binding", "metadata": {"name": "p"}, "target": {"kind": "Node", "name": "n1"}});
    assert_eq!(t.post(&format!("{pods}/p/binding"), b.clone()).0, 201);
    let (_, p) = t.get(&format!("{pods}/p"));
    assert_eq!(p["spec"]["nodeName"], "n1");
    assert_eq!(p["status"]["conditions"][0]["type"], "PodScheduled");
    assert_eq!(t.post(&format!("{pods}/p/binding"), b).0, 409);
    assert_eq!(t.post(&format!("{CMS}/x/binding"), json!({})).0, 404);
}

#[test]
fn pod_graceful_deletion() {
    let mut t = T::new();
    let pods = "/api/v1/namespaces/default/pods";
    let pod = |n: &str, node: Option<&str>| {
        let mut p =
            json!({"metadata": {"name": n}, "spec": {"containers": [{"name": "c", "image": "i"}]}});
        if let Some(node) = node {
            p["spec"]["nodeName"] = json!(node);
        }
        p
    };
    t.post(pods, pod("unscheduled", None));
    let (s, d) = t.delete(&format!("{pods}/unscheduled"));
    assert_eq!(
        (s, d["kind"].as_str()),
        (200, Some("Pod")),
        "pods return the deleted object"
    );
    assert_eq!(t.get(&format!("{pods}/unscheduled")).0, 404);

    t.post(pods, pod("running", Some("n1")));
    let (_, d) = t.delete(&format!("{pods}/running"));
    assert_eq!(d["metadata"]["deletionGracePeriodSeconds"], 30);
    assert_eq!(
        t.get(&format!("{pods}/running")).0,
        200,
        "waits for the kubelet"
    );
    t.delete(&format!("{pods}/running?gracePeriodSeconds=0"));
    assert_eq!(t.get(&format!("{pods}/running")).0, 404);
}

#[test]
fn discovery_and_routing() {
    let mut t = T::new();
    let r = t
        .api
        .handle(
            "c",
            &HttpRequest::new("GET", "/apis")
                .with_accept("application/json;g=apidiscovery.k8s.io;v=v2;as=APIGroupDiscoveryList,application/json"),
        )
        .response();
    assert!(r.content_type.contains("apidiscovery.k8s.io"));
    assert_eq!(t.get("/api/v1").1["groupVersion"], "v1");
    assert_eq!(t.get("/version").1["minor"], "37");
    assert_eq!(
        t.get("/apis/autoscaling/v1/namespaces/default/horizontalpodautoscalers")
            .0,
        404
    );
    assert_eq!(
        t.get("/api/v1/namespaces/default/nodes").0,
        404,
        "nodes are cluster-scoped"
    );
    assert_eq!(t.get("/api/v1/namespaces/default/pods/x/exec").0, 404);
    assert_eq!(
        t.req(HttpRequest::new(
            "POST",
            "/api/v1/namespaces/default/configmaps/x"
        ))
        .0,
        405
    );
    assert_eq!(t.get("/healthz").0, 200);
    let trace = t.api.take_trace();
    assert!(trace.iter().any(|l| l.contains("GET /api/v1 -> 200")));
}

#[test]
fn forks_are_isolated() {
    let mut t = T::new();
    t.post(CMS, cm("a"));
    t.api.fork_cluster("c", "f").unwrap();
    t.delete(&format!("{CMS}/a"));
    let r = t
        .api
        .handle("f", &HttpRequest::new("GET", &format!("{CMS}/a")))
        .response();
    assert_eq!(r.status, 200);
}

#[test]
fn self_subject_reviews_allow_everything() {
    let mut t = T::new();
    let (s, r) = t.post(
        "/apis/authorization.k8s.io/v1/selfsubjectaccessreviews",
        json!({"spec": {"resourceAttributes": {"verb": "create", "resource": "pods"}}}),
    );
    assert_eq!((s, r["status"]["allowed"].as_bool()), (201, Some(true)));
    let (s, r) = t.post(
        "/apis/authorization.k8s.io/v1/selfsubjectrulesreviews",
        json!({"spec": {"namespace": "default"}}),
    );
    assert_eq!(
        (s, r["status"]["resourceRules"][0]["verbs"][0].as_str()),
        (201, Some("*"))
    );
    assert_eq!(
        t.get("/apis/authorization.k8s.io/v1/selfsubjectaccessreviews")
            .0,
        405
    );
}

/// ServiceAccount tokens are signed and checked (ADR 0027): a valid one
/// authenticates as its ServiceAccount; forged, expired, unbound and
/// foreign ones get 401; no credentials stays the admin.
#[test]
fn service_account_tokens_authenticate() {
    let mut t = T::new();
    let sas = "/api/v1/namespaces/default/serviceaccounts";
    assert_eq!(t.post(sas, json!({"metadata": {"name": "sa"}})).0, 201);
    let mint = |t: &mut T, exp: u64| {
        let (s, v) = t.post(
            &format!("{sas}/sa/token"),
            json!({"spec": {"expirationSeconds": exp}}),
        );
        assert_eq!(s, 201, "{v}");
        v["status"]["token"].as_str().unwrap().to_owned()
    };
    let tok = mint(&mut t, 3600);
    let header: Value =
        serde_json::from_slice(&crate::base64::decode_url(tok.split('.').next().unwrap()).unwrap())
            .unwrap();
    assert_eq!(header["alg"], "ES256");
    let whoami = "/apis/authentication.k8s.io/v1/selfsubjectreviews";
    let as_ = |t: &mut T, auth: &str| {
        t.req(
            HttpRequest::new("POST", whoami)
                .json(&json!({}))
                .with_authorization(auth),
        )
    };
    // Issuer discovery: a ServiceAccount (system:service-account-issuer-
    // discovery) reads the issuer and a JWKS whose key verifies the token.
    let disco = |t: &mut T, path: &str| {
        t.raw(HttpRequest::new("GET", path).with_authorization(&format!("Bearer {tok}")))
    };
    let r = disco(&mut t, "/.well-known/openid-configuration");
    let v = r.value().unwrap();
    assert_eq!(
        (r.status, &v["issuer"]),
        (200, &json!(crate::token::API_AUDIENCE))
    );
    assert_eq!(
        v["jwks_uri"],
        format!("{}/openid/v1/jwks", crate::token::API_AUDIENCE)
    );
    let r = disco(&mut t, "/openid/v1/jwks/");
    assert_eq!(
        (r.status, r.content_type.as_str()),
        (200, "application/jwk-set+json")
    );
    let jwk = r.value().unwrap()["keys"][0].clone();
    assert_eq!(jwk["kid"], header["kid"]);
    let coord = |c: &str| crate::base64::decode_url(jwk[c].as_str().unwrap()).unwrap();
    let point = [&[4u8][..], &coord("x"), &coord("y")].concat();
    let key = p256::ecdsa::VerifyingKey::from_sec1_bytes(&point).unwrap();
    let (input, sig) = tok.rsplit_once('.').unwrap();
    let sig = p256::ecdsa::Signature::from_slice(&crate::base64::decode_url(sig).unwrap()).unwrap();
    p256::ecdsa::signature::Verifier::verify(&key, input.as_bytes(), &sig).unwrap();

    let (s, v) = as_(&mut t, &format!("Bearer {tok}"));
    assert_eq!(s, 201, "{v}");
    let u = &v["status"]["userInfo"];
    assert_eq!(u["username"], "system:serviceaccount:default:sa");
    assert_eq!(
        u["groups"],
        json!([
            "system:serviceaccounts",
            "system:serviceaccounts:default",
            "system:authenticated"
        ])
    );
    // No credentials: the admin, as before.
    let (_, v) = t.post(whoami, json!({}));
    assert_eq!(v["status"]["userInfo"]["username"], "kubernetes-admin");

    // A changed signature byte, a token another cluster signed, an
    // unknown scheme and a non-JWT: 401.
    let mut forged = tok.clone().into_bytes();
    let last = forged.len() - 2;
    forged[last] = if forged[last] == b'A' { b'B' } else { b'A' };
    let forged = String::from_utf8(forged).unwrap();
    t.api.add_cluster("other");
    let foreign = {
        let sa = t
            .api
            .handle(
                "other",
                &HttpRequest::new("POST", sas).json(&json!({"metadata": {"name": "sa"}})),
            )
            .response();
        assert_eq!(sa.status, 201);
        let r = t
            .api
            .handle(
                "other",
                &HttpRequest::new("POST", &format!("{sas}/sa/token")).json(&json!({})),
            )
            .response();
        r.value().unwrap()["status"]["token"]
            .as_str()
            .unwrap()
            .to_owned()
    };
    for bad in [
        format!("Bearer {forged}"),
        format!("Bearer {foreign}"),
        format!("Basic {tok}"),
        "Bearer not-a-jwt".to_owned(),
    ] {
        let (s, v) = as_(&mut t, &bad);
        assert_eq!((s, &v["reason"]), (401, &json!("Unauthorized")), "{bad}");
    }

    // TokenReview says why.
    let review = |t: &mut T, tok: &str, auds: Value| {
        let (s, v) = t.post(
            "/apis/authentication.k8s.io/v1/tokenreviews",
            json!({"spec": {"token": tok, "audiences": auds}}),
        );
        assert_eq!(s, 201, "{v}");
        v["status"].clone()
    };
    let ok = review(&mut t, &tok, json!([]));
    assert_eq!(ok["authenticated"], true);
    assert_eq!(ok["user"]["username"], "system:serviceaccount:default:sa");
    assert_eq!(ok["audiences"], json!([crate::token::API_AUDIENCE]));
    let wrong_aud = review(&mut t, &tok, json!(["vault"]));
    assert!(wrong_aud["authenticated"].is_null());
    assert!(
        wrong_aud["error"]
            .as_str()
            .unwrap()
            .contains("is invalid for the target audiences")
    );
    assert!(review(&mut t, "opaque", json!([]))["error"].is_null());

    // Expired past the 60 s leeway.
    let short = mint(&mut t, 600);
    t.sim
        .clock
        .advance(std::time::Duration::from_secs(600 + 59));
    assert_eq!(as_(&mut t, &format!("Bearer {short}")).0, 201);
    t.sim.clock.advance(std::time::Duration::from_secs(2));
    assert_eq!(as_(&mut t, &format!("Bearer {short}")).0, 401);
    assert_eq!(
        review(&mut t, &short, json!([]))["error"],
        "service account token has expired"
    );

    // A deleted and recreated ServiceAccount no longer backs the token.
    assert_eq!(
        t.req(HttpRequest::new("DELETE", &format!("{sas}/sa"))).0,
        200
    );
    assert_eq!(as_(&mut t, &format!("Bearer {tok}")).0, 401);
    assert_eq!(t.post(sas, json!({"metadata": {"name": "sa"}})).0, 201);
    assert_eq!(as_(&mut t, &format!("Bearer {tok}")).0, 401);
    assert!(
        review(&mut t, &tok, json!([]))["error"]
            .as_str()
            .unwrap()
            .starts_with("service account UID")
    );
}

/// Access reviews validate as upstream (ADR 0027) and answer RBAC's
/// decision (ADR 0036).
#[test]
fn access_reviews_validate() {
    let mut t = T::new();
    let sar = "/apis/authorization.k8s.io/v1/subjectaccessreviews";
    let attrs = json!({"verb": "get", "resource": "pods", "namespace": "a"});
    let (s, v) = t.post(
        sar,
        json!({"spec": {"user": "u", "resourceAttributes": attrs}}),
    );
    assert_eq!(v["status"], json!({"allowed": false}), "{v}");
    assert_eq!(s, 201);
    let (s, v) = t.post(sar, json!({"spec": {"resourceAttributes": attrs}}));
    assert_eq!(s, 422, "{v}");
    assert!(
        v["message"]
            .as_str()
            .unwrap()
            .contains("at least one of user or group must be specified")
    );
    let (s, v) = t.post(sar, json!({"spec": {"groups": ["g"]}}));
    assert_eq!(s, 422, "{v}");
    let local = "/apis/authorization.k8s.io/v1/namespaces/b/localsubjectaccessreviews";
    let (s, v) = t.post(
        local,
        json!({"spec": {"user": "u", "resourceAttributes": attrs}}),
    );
    assert_eq!(s, 422, "{v}");
    assert!(
        v["message"]
            .as_str()
            .unwrap()
            .contains("must match metadata.namespace")
    );
    let attrs_b = json!({"verb": "get", "resource": "pods", "namespace": "b"});
    let (s, _) = t.post(
        local,
        json!({"spec": {"user": "u", "resourceAttributes": attrs_b}}),
    );
    assert_eq!(s, 201);
}

/// RBAC is enforced (ADR 0036): a ServiceAccount gets upstream's 403
/// until a binding grants the request; `resourceNames` cover a list
/// narrowed by `metadata.name`; access and rules reviews say the same;
/// `--authorization allow-all` turns it off.
#[test]
fn rbac_is_enforced() {
    let mut t = T::new();
    let ns = "/api/v1/namespaces/default";
    assert_eq!(
        t.post(
            &format!("{ns}/serviceaccounts"),
            json!({"metadata": {"name": "sa"}})
        )
        .0,
        201
    );
    let (_, v) = t.post(
        &format!("{ns}/serviceaccounts/sa/token"),
        json!({"spec": {}}),
    );
    let auth = format!("Bearer {}", v["status"]["token"].as_str().unwrap());
    let as_sa = |t: &mut T, method: &str, path: &str| {
        let mut r = HttpRequest::new(method, path).with_authorization(&auth);
        if method == "POST" {
            r = r.json(&json!({"metadata": {"name": "cm"}}));
        }
        t.req(r)
    };
    let sa = "system:serviceaccount:default:sa";

    let (s, v) = as_sa(&mut t, "GET", &format!("{ns}/configmaps"));
    assert_eq!(s, 403, "{v}");
    assert_eq!(
        v["message"],
        format!(
            "configmaps is forbidden: User \"{sa}\" cannot list resource \"configmaps\" in API group \"\" in the namespace \"default\""
        )
    );
    assert_eq!(v["details"], json!({"kind": "configmaps"}));
    let (s, v) = as_sa(&mut t, "GET", "/apis/apps/v1/deployments");
    assert_eq!(s, 403);
    assert_eq!(
        v["message"],
        format!(
            "deployments.apps is forbidden: User \"{sa}\" cannot list resource \"deployments\" in API group \"apps\" at the cluster scope"
        )
    );
    let (s, v) = as_sa(&mut t, "GET", &format!("{ns}/pods/p/log"));
    assert_eq!(s, 403);
    assert_eq!(
        v["message"],
        format!(
            "pods \"p\" is forbidden: User \"{sa}\" cannot get resource \"pods/log\" in API group \"\" in the namespace \"default\""
        )
    );
    // Discovery and /version through the bootstrap roles; other paths not.
    assert_eq!(as_sa(&mut t, "GET", "/apis").0, 200);
    assert_eq!(as_sa(&mut t, "GET", "/version").0, 200);
    let (s, v) = as_sa(&mut t, "GET", "/metrics");
    assert_eq!(s, 403);
    assert_eq!(
        v["message"],
        format!("forbidden: User \"{sa}\" cannot get path \"/metrics\"")
    );

    // A Role naming one ConfigMap, bound to the ServiceAccount by a
    // RoleBinding that leaves the subject's namespace out.
    let rbac = "/apis/rbac.authorization.k8s.io/v1/namespaces/default";
    let (s, v) = t.post(
        &format!("{rbac}/roles"),
        json!({"metadata": {"name": "r"}, "rules": [
            {"apiGroups": [""], "resources": ["configmaps"], "verbs": ["get", "list", "watch"], "resourceNames": ["cm"]},
            {"apiGroups": [""], "resources": ["configmaps"], "verbs": ["create"]}]}),
    );
    assert_eq!(s, 201, "{v}");
    let (s, v) = t.post(
        &format!("{rbac}/rolebindings"),
        json!({"metadata": {"name": "b"}, "roleRef": {"apiGroup": "rbac.authorization.k8s.io", "kind": "Role", "name": "r"},
               "subjects": [{"kind": "ServiceAccount", "name": "sa"}]}),
    );
    assert_eq!(s, 201, "{v}");
    assert_eq!(as_sa(&mut t, "POST", &format!("{ns}/configmaps")).0, 201);
    assert_eq!(as_sa(&mut t, "GET", &format!("{ns}/configmaps/cm")).0, 200);
    assert_eq!(
        as_sa(&mut t, "GET", &format!("{ns}/configmaps/other")).0,
        403
    );
    assert_eq!(as_sa(&mut t, "GET", &format!("{ns}/configmaps")).0, 403);
    assert_eq!(
        as_sa(
            &mut t,
            "GET",
            &format!("{ns}/configmaps?fieldSelector=metadata.name%3Dcm")
        )
        .0,
        200
    );
    assert_eq!(
        as_sa(&mut t, "DELETE", &format!("{ns}/configmaps/cm")).0,
        403
    );
    assert_eq!(
        as_sa(&mut t, "GET", "/api/v1/namespaces/other/configmaps/cm").0,
        403
    );

    // Reviews: the admin asks about the ServiceAccount; it asks about itself.
    let attrs = |verb: &str, name: &str| json!({"verb": verb, "resource": "configmaps", "namespace": "default", "name": name});
    let sar = "/apis/authorization.k8s.io/v1/subjectaccessreviews";
    let (_, v) = t.post(
        sar,
        json!({"spec": {"user": sa, "resourceAttributes": attrs("get", "cm")}}),
    );
    assert_eq!(
        v["status"],
        json!({"allowed": true, "reason": "RBAC: allowed by RoleBinding \"b/default\" of Role \"r\" to ServiceAccount \"sa/default\""})
    );
    let (_, v) = t.post(
        sar,
        json!({"spec": {"user": sa, "resourceAttributes": attrs("get", "x")}}),
    );
    assert_eq!(v["status"], json!({"allowed": false}));
    let ssar = "/apis/authorization.k8s.io/v1/selfsubjectaccessreviews";
    let (s, v) = t.req(
        HttpRequest::new("POST", ssar)
            .json(&json!({"spec": {"resourceAttributes": attrs("delete", "cm")}}))
            .with_authorization(&auth),
    );
    assert_eq!((s, &v["status"]["allowed"]), (201, &json!(false)), "{v}");
    let (s, v) = t.req(
        HttpRequest::new(
            "POST",
            "/apis/authorization.k8s.io/v1/selfsubjectrulesreviews",
        )
        .json(&json!({"spec": {"namespace": "default"}}))
        .with_authorization(&auth),
    );
    assert_eq!(s, 201, "{v}");
    let rules = v["status"]["resourceRules"].as_array().unwrap();
    assert!(rules.contains(&json!({"verbs": ["get", "list", "watch"], "apiGroups": [""], "resources": ["configmaps"], "resourceNames": ["cm"]})), "{v}");
    assert!(!rules.iter().any(|r| r["resources"] == json!(["*"])), "{v}");

    // A binding to a missing role is skipped and named in the reason.
    let (s, _) = t.post(
        &format!("{rbac}/rolebindings"),
        json!({"metadata": {"name": "missing"}, "roleRef": {"apiGroup": "rbac.authorization.k8s.io", "kind": "ClusterRole", "name": "nope"},
               "subjects": [{"kind": "ServiceAccount", "name": "sa", "namespace": "default"}]}),
    );
    assert_eq!(s, 201);
    let (s, v) = as_sa(&mut t, "DELETE", &format!("{ns}/configmaps/cm"));
    assert_eq!(s, 403);
    assert!(
        v["message"]
            .as_str()
            .unwrap()
            .ends_with(": rbac: RBAC: clusterrole.rbac.authorization.k8s.io \"nope\" not found"),
        "{v}"
    );

    // Connecting to exec by GET also needs `create` (upstream's
    // AuthorizePodWebsocketUpgradeCreatePermission).
    let (s, _) = t.post(
        &format!("{rbac}/roles"),
        json!({"metadata": {"name": "exec"}, "rules": [{"apiGroups": [""], "resources": ["pods/exec"], "verbs": ["get"]}]}),
    );
    assert_eq!(s, 201);
    let (s, _) = t.post(
        &format!("{rbac}/rolebindings"),
        json!({"metadata": {"name": "exec"}, "roleRef": {"apiGroup": "rbac.authorization.k8s.io", "kind": "Role", "name": "exec"},
               "subjects": [{"kind": "ServiceAccount", "name": "sa"}]}),
    );
    assert_eq!(s, 201);
    let (s, v) = as_sa(&mut t, "GET", &format!("{ns}/pods/p/exec?command=true"));
    assert_eq!(s, 403, "{v}");
    // `get` passed; the `create` check's error is the bare reason (here
    // the dangling binding's).
    assert_eq!(
        v["message"],
        "pods \"p\" is forbidden: rbac: RBAC: clusterrole.rbac.authorization.k8s.io \"nope\" not found"
    );

    t.api.set_authorization(crate::authz::Mode::AllowAll);
    assert_eq!(
        as_sa(&mut t, "DELETE", &format!("{ns}/configmaps/cm")).0,
        200
    );
}

/// Impersonation (ADR 0036), as kube-apiserver's constrained
/// impersonation: the request is authorized as the impersonated user, a
/// requestor needs `impersonate` (legacy) or both `impersonate:<mode>` and
/// `impersonate-on:<mode>:<verb>`, and a denial is the first mode's.
#[test]
fn impersonation() {
    let mut t = T::new();
    let ns = "/api/v1/namespaces/default";
    let cm = format!("{ns}/configmaps");
    let ssr = "/apis/authentication.k8s.io/v1/selfsubjectreviews";
    t.post(
        &format!("{ns}/serviceaccounts"),
        json!({"metadata": {"name": "sa"}}),
    );
    let (_, v) = t.post(
        &format!("{ns}/serviceaccounts/sa/token"),
        json!({"spec": {}}),
    );
    let auth = format!("Bearer {}", v["status"]["token"].as_str().unwrap());
    let sa = "system:serviceaccount:default:sa";
    let req = |method: &str, path: &str, auth: Option<&str>, headers: &[(&str, &str)]| {
        let mut r = HttpRequest::new(method, path);
        if method == "POST" {
            r = r.json(
                &json!({"apiVersion": "authentication.k8s.io/v1", "kind": "SelfSubjectReview"}),
            );
        }
        if let Some(a) = auth {
            r = r.with_authorization(a);
        }
        r.impersonate = headers
            .iter()
            .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
            .collect();
        r
    };

    // The admin as the ServiceAccount is denied what it is denied.
    let (s, v) = t.req(req("GET", &cm, None, &[("impersonate-user", sa)]));
    assert_eq!(s, 403, "{v}");
    assert_eq!(
        v["message"],
        format!(
            "configmaps is forbidden: User \"{sa}\" cannot list resource \"configmaps\" in API group \"\" in the namespace \"default\""
        )
    );
    // Who it is: groups as given, plus system:authenticated.
    let (s, v) = t.req(req(
        "POST",
        ssr,
        None,
        &[
            ("impersonate-user", "alice"),
            ("impersonate-group", "devs"),
            ("impersonate-extra-acme.io%2fteam", "x"),
        ],
    ));
    assert_eq!(s, 201, "{v}");
    assert_eq!(
        v["status"]["userInfo"],
        json!({"username": "alice", "groups": ["devs", "system:authenticated"], "extra": {"acme.io/team": ["x"]}})
    );
    let (_, v) = t.req(req("POST", ssr, None, &[("impersonate-user", sa)]));
    assert_eq!(
        v["status"]["userInfo"]["groups"],
        json!([
            "system:serviceaccounts",
            "system:serviceaccounts:default",
            "system:authenticated"
        ])
    );
    let (s, v) = t.req(req("GET", &cm, None, &[("impersonate-group", "devs")]));
    assert_eq!(s, 400);
    assert_eq!(
        v["message"],
        "requested &user.DefaultInfo{Name:\"\", UID:\"\", Groups:[]string{\"devs\"}, Extra:map[string][]string(nil)} without impersonating a user name"
    );

    // Without permission: the user-info mode's error, the first mode
    // that applies to alice.
    let (s, v) = t.req(req(
        "GET",
        &cm,
        Some(&auth),
        &[("impersonate-user", "alice")],
    ));
    assert_eq!(s, 403);
    assert_eq!(
        v["message"],
        format!(
            "configmaps is forbidden: User \"{sa}\" cannot impersonate-on:user-info:list resource \"configmaps\" in API group \"\" in the namespace \"default\""
        )
    );

    // Legacy: `impersonate` on users/alice in the core group.
    let rbac = "/apis/rbac.authorization.k8s.io/v1";
    let grant = |t: &mut T, name: &str, rules: Value| {
        let (s, v) = t.post(
            &format!("{rbac}/clusterroles"),
            json!({"metadata": {"name": name}, "rules": rules}),
        );
        assert_eq!(s, 201, "{v}");
        let (s, v) = t.post(
            &format!("{rbac}/clusterrolebindings"),
            json!({"metadata": {"name": name}, "roleRef": {"apiGroup": "rbac.authorization.k8s.io", "kind": "ClusterRole", "name": name},
                   "subjects": [{"kind": "ServiceAccount", "name": "sa", "namespace": "default"}]}),
        );
        assert_eq!(s, 201, "{v}");
    };
    grant(
        &mut t,
        "legacy",
        json!([{"apiGroups": [""], "resources": ["users"], "verbs": ["impersonate"], "resourceNames": ["alice"]}]),
    );
    let (s, v) = t.req(req(
        "POST",
        ssr,
        Some(&auth),
        &[("impersonate-user", "alice")],
    ));
    assert_eq!(s, 201, "{v}");
    assert_eq!(v["status"]["userInfo"]["username"], "alice");
    let (s, v) = t.req(req(
        "GET",
        &cm,
        Some(&auth),
        &[("impersonate-user", "alice")],
    ));
    assert_eq!(s, 403);
    assert!(
        v["message"]
            .as_str()
            .unwrap()
            .contains("User \"alice\" cannot list"),
        "{v}"
    );
    // A group needs its own permission.
    let (s, v) = t.req(req(
        "POST",
        ssr,
        Some(&auth),
        &[("impersonate-user", "alice"), ("impersonate-group", "devs")],
    ));
    assert_eq!(s, 403);
    assert_eq!(
        v["message"],
        format!(
            "selfsubjectreviews.authentication.k8s.io is forbidden: User \"{sa}\" cannot impersonate-on:user-info:create resource \"selfsubjectreviews\" in API group \"authentication.k8s.io\" at the cluster scope"
        )
    );

    // Constrained: bob only while listing ConfigMaps.
    grant(
        &mut t,
        "constrained",
        json!([{"apiGroups": ["authentication.k8s.io"], "resources": ["users"], "verbs": ["impersonate:user-info"], "resourceNames": ["bob"]},
               {"apiGroups": [""], "resources": ["configmaps"], "verbs": ["impersonate-on:user-info:list"]}]),
    );
    let (s, v) = t.req(req("GET", &cm, Some(&auth), &[("impersonate-user", "bob")]));
    assert_eq!(s, 403);
    assert!(
        v["message"]
            .as_str()
            .unwrap()
            .contains("User \"bob\" cannot list"),
        "{v}"
    );
    let (s, v) = t.req(req(
        "GET",
        &format!("{cm}/x"),
        Some(&auth),
        &[("impersonate-user", "bob")],
    ));
    assert_eq!(s, 403);
    assert!(
        v["message"].as_str().unwrap().contains(&format!(
            "User \"{sa}\" cannot impersonate-on:user-info:get"
        )),
        "{v}"
    );
    // Constrained modes never hand out system:masters.
    let (s, v) = t.req(req(
        "GET",
        &cm,
        Some(&auth),
        &[
            ("impersonate-user", "bob"),
            ("impersonate-group", "system:masters"),
        ],
    ));
    assert_eq!(s, 403);
    assert_eq!(
        v["message"],
        format!(
            "groups.authentication.k8s.io \"system:masters\" is forbidden: User \"{sa}\" cannot impersonate:user-info resource \"groups\" in API group \"authentication.k8s.io\" at the cluster scope: impersonating the system:masters group is not allowed"
        )
    );
}

/// A PUT or an apply that creates needs `create` as well as `update` or
/// `patch` (ADR 0036, upstream's `withAuthorization`): checked after
/// validation, by the object's group, resource and URL name.
#[test]
fn rbac_create_on_update_needs_create() {
    let mut t = T::new();
    let ns = "/api/v1/namespaces/default";
    assert_eq!(
        t.post(
            &format!("{ns}/serviceaccounts"),
            json!({"metadata": {"name": "sa"}})
        )
        .0,
        201
    );
    let (_, v) = t.post(
        &format!("{ns}/serviceaccounts/sa/token"),
        json!({"spec": {}}),
    );
    let auth = format!("Bearer {}", v["status"]["token"].as_str().unwrap());
    let rbac = "/apis/rbac.authorization.k8s.io/v1/namespaces/default";
    let grant = |t: &mut T, verbs: Value| {
        let role = json!({"metadata": {"name": "r"}, "rules": [
            {"apiGroups": ["coordination.k8s.io"], "resources": ["leases"], "verbs": verbs.clone()},
            {"apiGroups": [""], "resources": ["configmaps"], "verbs": verbs}]});
        let (s, v) = t.put(&format!("{rbac}/roles/r"), role);
        assert!(s == 200 || s == 201, "{v}");
    };
    grant(&mut t, json!(["get", "update", "patch"]));
    let (s, v) = t.post(
        &format!("{rbac}/rolebindings"),
        json!({"metadata": {"name": "b"}, "roleRef": {"apiGroup": "rbac.authorization.k8s.io", "kind": "Role", "name": "r"},
               "subjects": [{"kind": "ServiceAccount", "name": "sa"}]}),
    );
    assert_eq!(s, 201, "{v}");
    let leases = "/apis/coordination.k8s.io/v1/namespaces/default/leases";
    let lease =
        json!({"apiVersion": "coordination.k8s.io/v1", "kind": "Lease", "metadata": {"name": "l"}});
    let put = |t: &mut T, body: &Value| {
        t.req(
            HttpRequest::new("PUT", &format!("{leases}/l"))
                .json(body)
                .with_authorization(&auth),
        )
    };
    let apply = |t: &mut T| {
        t.req(
            HttpRequest::new("PATCH", &format!("{ns}/configmaps/cm?fieldManager=m"))
                .json(&json!({"apiVersion": "v1", "kind": "ConfigMap", "metadata": {"name": "cm"}}))
                .with_content_type("application/apply-patch+yaml")
                .with_authorization(&auth),
        )
    };

    // Validation answers first, as upstream checks after BeforeCreate.
    let mut bad = lease.clone();
    bad["spec"] = json!({"leaseDurationSeconds": -1});
    assert_eq!(put(&mut t, &bad).0, 422);
    let (s, v) = put(&mut t, &lease);
    assert_eq!(s, 403, "{v}");
    assert_eq!(
        v["message"],
        "leases.coordination.k8s.io \"l\" is forbidden: "
    );
    assert_eq!(
        v["details"],
        json!({"name": "l", "group": "coordination.k8s.io", "kind": "leases"})
    );
    let (s, v) = apply(&mut t);
    assert_eq!(s, 403, "{v}");
    assert_eq!(v["message"], "configmaps \"cm\" is forbidden: ");
    assert_eq!(t.get(&format!("{leases}/l")).0, 404);
    assert_eq!(t.get(&format!("{ns}/configmaps/cm")).0, 404);

    // With `create` both create; updating what exists needs no `create`.
    grant(&mut t, json!(["get", "update", "patch", "create"]));
    assert_eq!(put(&mut t, &lease).0, 201);
    assert_eq!(apply(&mut t).0, 201);
    grant(&mut t, json!(["get", "update", "patch"]));
    let (_, mut l) = t.get(&format!("{leases}/l"));
    l["spec"] = json!({"holderIdentity": "me"});
    assert_eq!(put(&mut t, &l).0, 200);
    assert_eq!(apply(&mut t).0, 200);
}

/// RBAC's escalation checks (ADR 0036): a ServiceAccount allowed to write
/// Roles and bindings may grant only what it holds, unless it may
/// `escalate` or `bind`.
#[test]
fn rbac_escalation_checks() {
    let mut t = T::new();
    let ns = "/api/v1/namespaces/default";
    assert_eq!(
        t.post(
            &format!("{ns}/serviceaccounts"),
            json!({"metadata": {"name": "sa"}})
        )
        .0,
        201
    );
    let (_, v) = t.post(
        &format!("{ns}/serviceaccounts/sa/token"),
        json!({"spec": {}}),
    );
    let auth = format!("Bearer {}", v["status"]["token"].as_str().unwrap());
    let rbac = "/apis/rbac.authorization.k8s.io/v1/namespaces/default";
    let role = |name: &str, rules: Value| json!({"metadata": {"name": name}, "rules": rules});
    let binding = |name: &str, kind: &str, role: &str| {
        json!({"metadata": {"name": name},
               "roleRef": {"apiGroup": "rbac.authorization.k8s.io", "kind": kind, "name": role},
               "subjects": [{"kind": "ServiceAccount", "name": "sa", "namespace": "default"}]})
    };
    let writer = role(
        "writer",
        json!([
        {"apiGroups": ["rbac.authorization.k8s.io"], "resources": ["roles", "rolebindings"], "verbs": ["create", "update"]},
        {"apiGroups": [""], "resources": ["configmaps"], "verbs": ["get"]}]),
    );
    assert_eq!(t.post(&format!("{rbac}/roles"), writer).0, 201);
    assert_eq!(
        t.post(
            &format!("{rbac}/rolebindings"),
            binding("w", "Role", "writer")
        )
        .0,
        201
    );
    let as_sa = |t: &mut T, method: &str, path: &str, body: Value| {
        t.req(
            HttpRequest::new(method, path)
                .json(&body)
                .with_authorization(&auth),
        )
    };

    // Held: created. Not held: upstream's message, compacted per resource.
    let (s, v) = as_sa(
        &mut t,
        "POST",
        &format!("{rbac}/roles"),
        role(
            "ok",
            json!([{"apiGroups": [""], "resources": ["configmaps"], "verbs": ["get"]}]),
        ),
    );
    assert_eq!(s, 201, "{v}");
    let (s, v) = as_sa(
        &mut t,
        "POST",
        &format!("{rbac}/roles"),
        role(
            "esc",
            json!([{"apiGroups": [""], "resources": ["configmaps", "secrets"], "verbs": ["get", "list"]}]),
        ),
    );
    assert_eq!(s, 403, "{v}");
    assert_eq!(
        v["message"],
        "roles.rbac.authorization.k8s.io \"esc\" is forbidden: user \"system:serviceaccount:default:sa\" (groups=[\"system:serviceaccounts\" \"system:serviceaccounts:default\" \"system:authenticated\"]) is attempting to grant RBAC permissions not currently held:\n{APIGroups:[\"\"], Resources:[\"configmaps\"], Verbs:[\"list\"]}\n{APIGroups:[\"\"], Resources:[\"secrets\"], Verbs:[\"get\" \"list\"]}"
    );
    // Updating a held role to more than is held is checked too.
    let (s, _) = as_sa(
        &mut t,
        "PUT",
        &format!("{rbac}/roles/ok"),
        role(
            "ok",
            json!([{"apiGroups": ["*"], "resources": ["*"], "verbs": ["*"]}]),
        ),
    );
    assert_eq!(s, 403);

    // Bindings: to a role whose rules are held, yes; to `big`, no; to a
    // missing role, 404; to `big` once `bind` on it is granted, yes.
    let big = json!({"metadata": {"name": "big"}, "rules": [{"apiGroups": [""], "resources": ["secrets"], "verbs": ["get", "list"]}]});
    assert_eq!(
        t.post("/apis/rbac.authorization.k8s.io/v1/clusterroles", big)
            .0,
        201
    );
    assert_eq!(
        as_sa(
            &mut t,
            "POST",
            &format!("{rbac}/rolebindings"),
            binding("b1", "Role", "ok")
        )
        .0,
        201
    );
    let (s, v) = as_sa(
        &mut t,
        "POST",
        &format!("{rbac}/rolebindings"),
        binding("b2", "ClusterRole", "big"),
    );
    assert_eq!(s, 403, "{v}");
    assert!(
        v["message"]
            .as_str()
            .unwrap()
            .starts_with("rolebindings.rbac.authorization.k8s.io \"b2\" is forbidden: user")
    );
    let (s, v) = as_sa(
        &mut t,
        "POST",
        &format!("{rbac}/rolebindings"),
        binding("b3", "Role", "nope"),
    );
    assert_eq!(
        (s, v["message"].as_str().unwrap()),
        (404, "role.rbac.authorization.k8s.io \"nope\" not found")
    );
    let binder = role(
        "binder",
        json!([{"apiGroups": ["rbac.authorization.k8s.io"], "resources": ["clusterroles"], "verbs": ["bind"], "resourceNames": ["big"]}]),
    );
    assert_eq!(t.post(&format!("{rbac}/roles"), binder).0, 201);
    assert_eq!(
        t.post(
            &format!("{rbac}/rolebindings"),
            binding("bb", "Role", "binder")
        )
        .0,
        201
    );
    assert_eq!(
        as_sa(
            &mut t,
            "POST",
            &format!("{rbac}/rolebindings"),
            binding("b2", "ClusterRole", "big")
        )
        .0,
        201
    );
    // Now holding `big` in the namespace, the earlier role is no escalation.
    let (s, v) = as_sa(
        &mut t,
        "POST",
        &format!("{rbac}/roles"),
        role(
            "esc",
            json!([{"apiGroups": [""], "resources": ["secrets"], "verbs": ["get", "list"]}]),
        ),
    );
    assert_eq!(s, 201, "{v}");
}

#[test]
fn defaulting_on_writes() {
    let mut t = T::new();
    let (code, pod) = t.post(
        "/api/v1/namespaces/default/pods",
        json!({"apiVersion": "v1", "kind": "Pod", "metadata": {"name": "p"},
               "spec": {"containers": [{"name": "c", "image": "nginx",
                   "ports": [{"containerPort": 80}],
                   "resources": {"limits": {"cpu": "1000m", "memory": "1n"}}}]}}),
    );
    assert_eq!(code, 201, "{pod}");
    let spec = &pod["spec"];
    assert_eq!(spec["restartPolicy"], "Always");
    assert_eq!(spec["dnsPolicy"], "ClusterFirst");
    assert_eq!(spec["terminationGracePeriodSeconds"], 30);
    assert_eq!(spec["schedulerName"], "default-scheduler");
    let c = &spec["containers"][0];
    assert_eq!(c["imagePullPolicy"], "Always");
    assert_eq!(c["ports"][0]["protocol"], "TCP");
    assert_eq!(c["terminationMessagePath"], "/dev/termination-log");
    // Canonical, rounded up to milli units, and requests from limits.
    assert_eq!(
        c["resources"],
        json!({"limits": {"cpu": "1", "memory": "1m"}, "requests": {"cpu": "1", "memory": "1m"}})
    );

    let (code, svc) = t.post(
        "/api/v1/namespaces/default/services",
        json!({"apiVersion": "v1", "kind": "Service", "metadata": {"name": "s"},
               "spec": {"ports": [{"port": 80}]}}),
    );
    assert_eq!(code, 201, "{svc}");
    assert_eq!(svc["spec"]["type"], "ClusterIP");
    assert_eq!(svc["spec"]["sessionAffinity"], "None");
    assert_eq!(svc["spec"]["internalTrafficPolicy"], "Cluster");
    assert_eq!(
        svc["spec"]["ports"][0],
        json!({"port": 80, "protocol": "TCP", "targetPort": 80})
    );

    // Defaulting runs on patches too.
    let (code, svc) = t.patch(
        "/api/v1/namespaces/default/services/s",
        "application/merge-patch+json",
        json!({"spec": {"ports": [{"port": 81}]}}),
    );
    assert_eq!(code, 200, "{svc}");
    assert_eq!(svc["spec"]["ports"][0]["targetPort"], 81);
}

#[test]
fn namespace_name_label() {
    let mut t = T::new();
    let (_, ns) = t.get("/api/v1/namespaces/default");
    assert_eq!(
        ns["metadata"]["labels"]["kubernetes.io/metadata.name"],
        "default"
    );
    let (code, ns) = t.post(
        "/api/v1/namespaces",
        json!({"apiVersion": "v1", "kind": "Namespace", "metadata": {"generateName": "gen-"}}),
    );
    assert_eq!(code, 201, "{ns}");
    let name = ns["metadata"]["name"].as_str().unwrap();
    assert_eq!(
        ns["metadata"]["labels"]["kubernetes.io/metadata.name"],
        name
    );
}

#[test]
fn strategies_match_upstream() {
    let mut t = T::new();
    // Services allow create-on-update; endpoint slices do not.
    let svc = json!({"apiVersion": "v1", "kind": "Service", "metadata": {"name": "s"},
                     "spec": {"ports": [{"port": 80}]}});
    assert_eq!(t.put("/api/v1/namespaces/default/services/s", svc).0, 201);
    let eps = json!({"apiVersion": "discovery.k8s.io/v1", "kind": "EndpointSlice",
                     "metadata": {"name": "e"}, "addressType": "IPv4", "endpoints": []});
    let path = "/apis/discovery.k8s.io/v1/namespaces/default/endpointslices";
    assert_eq!(t.put(&format!("{path}/e"), eps.clone()).0, 404);
    // Endpoint slices track generation: labels and content bump it.
    let (_, e) = t.post(path, eps.clone());
    assert_eq!(e["metadata"]["generation"], 1);
    let (_, e) = t.patch(
        &format!("{path}/e"),
        "application/merge-patch+json",
        json!({"metadata": {"annotations": {"a": "b"}}}),
    );
    assert_eq!(e["metadata"]["generation"], 1);
    let (_, e) = t.patch(
        &format!("{path}/e"),
        "application/merge-patch+json",
        json!({"metadata": {"labels": {"a": "b"}}}),
    );
    assert_eq!(e["metadata"]["generation"], 2);
    let (_, e) = t.patch(
        &format!("{path}/e"),
        "application/merge-patch+json",
        json!({"endpoints": [{"addresses": ["10.0.0.1"]}]}),
    );
    assert_eq!(e["metadata"]["generation"], 3);
}

#[test]
fn per_kind_validation() {
    let mut t = T::new();
    let (code, st) = t.post(
        "/api/v1/namespaces/default/pods",
        json!({"apiVersion": "v1", "kind": "Pod", "metadata": {"name": "p"},
               "spec": {"containers": [{"name": "c", "ports": [{"containerPort": 70000}],
                   "resources": {"limits": {"cpu": "1"}, "requests": {"cpu": "2"}}}]}}),
    );
    assert_eq!(code, 422, "{st}");
    let fields: Vec<&str> = st["details"]["causes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["field"].as_str().unwrap())
        .collect();
    assert_eq!(
        fields,
        [
            "spec.containers[0].image",
            "spec.containers[0].ports[0].containerPort",
            "spec.containers[0].resources.requests"
        ]
    );
    assert!(
        st["message"]
            .as_str()
            .unwrap()
            .starts_with("Pod \"p\" is invalid: [")
    );

    // Service names are DNS-1123 labels (RelaxedServiceNameValidation).
    let svc = |name: &str, ports: Value| json!({"apiVersion": "v1", "kind": "Service", "metadata": {"name": name}, "spec": {"ports": ports}});
    let p = "/api/v1/namespaces/default/services";
    assert_eq!(t.post(p, svc("1svc", json!([{"port": 80}]))).0, 201);
    let (code, st) = t.post(p, svc("two", json!([{"port": 80}, {"port": 81}])));
    assert_eq!(code, 422, "{st}");
    assert_eq!(st["details"]["causes"][0]["field"], "spec.ports[0].name");
}

/// A length-delimited protobuf field.
fn pb(num: u8, body: &[u8]) -> Vec<u8> {
    let mut v = vec![num << 3 | 2, u8::try_from(body.len()).expect("short")];
    v.extend_from_slice(body);
    v
}

/// A typed client's body: the `k8s\0` magic and a runtime.Unknown.
fn pb_body(api_version: &str, kind: &str, raw: &[u8]) -> Vec<u8> {
    let tm = [pb(1, api_version.as_bytes()), pb(2, kind.as_bytes())].concat();
    [b"k8s\0".to_vec(), pb(1, &tm), pb(2, raw)].concat()
}

#[test]
fn protobuf_request_bodies() {
    let mut t = T::new();
    // ConfigMap{metadata: {name: pb}, data: {a: b}}, as kubectl create
    // configmap sends it (ADR 0014).
    let cm = [
        pb(1, &pb(1, b"pb")),
        pb(2, &[pb(1, b"a"), pb(2, b"b")].concat()),
    ]
    .concat();
    let req = |body: Vec<u8>| HttpRequest {
        body,
        ..HttpRequest::new("POST", CMS).with_content_type("application/vnd.kubernetes.protobuf")
    };
    let (s, v) = t.req(req(pb_body("v1", "ConfigMap", &cm)));
    assert_eq!(s, 201, "{v}");
    assert_eq!(v["metadata"]["name"], "pb");
    assert_eq!(v["data"], json!({"a": "b"}));
    assert_eq!(t.get(&format!("{CMS}/pb")).1["data"]["a"], "b");
    // The envelope's kind is checked against the URL like a JSON body's.
    assert_eq!(t.req(req(pb_body("v1", "Secret", &cm))).0, 400);
    // Malformed: 400. A kind with no protobuf encoding: 415.
    assert_eq!(t.req(req(b"k8s\0\x12\x05ab".to_vec())).0, 400);
    assert_eq!(t.req(req(pb_body("example.com/v1", "Widget", &[]))).0, 415);
    // Responses stay JSON.
    let (s, _) =
        t.req(HttpRequest::new("GET", CMS).with_accept("application/vnd.kubernetes.protobuf"));
    assert_eq!(s, 406);
}

#[test]
fn openapi_v2_as_protobuf() {
    let mut t = T::new();
    let r = t.raw(
        HttpRequest::new("GET", "/openapi/v2")
            .with_accept("application/com.github.proto-openapi.spec.v2@v1.0+protobuf"),
    );
    assert_eq!(r.status, 200);
    assert_eq!(
        r.content_type,
        "application/com.github.proto-openapi.spec.v2.v1.0+protobuf"
    );
    assert_eq!(r.body.to_bytes(), kubemu_api_types::OPENAPI_V2_PB);
    let r = t.raw(HttpRequest::new("GET", "/openapi/v2").with_accept("application/json"));
    assert_eq!(r.content_type, "application/json");
}

#[test]
fn service_cluster_ips() {
    let mut t = T::new();
    let svcs = "/api/v1/namespaces/default/services";
    let svc = |name: &str, spec: Value| {
        let mut spec = spec;
        if spec.get("ports").is_none() && spec["type"] != "ExternalName" {
            spec["ports"] = json!([{"port": 80}]);
        }
        json!({"metadata": {"name": name}, "spec": spec})
    };
    let ip_fields = |v: &Value| {
        let s = &v["spec"];
        (
            s["clusterIP"].clone(),
            s["clusterIPs"].clone(),
            s["ipFamilies"].clone(),
            s["ipFamilyPolicy"].clone(),
        )
    };
    let message = |v: &Value| v["message"].as_str().unwrap_or("").to_owned();

    // The first cluster of a process gets 10.128.0.0/16 for Services; the
    // `kubernetes` Service holds its first address.
    let (s, k) = t.get(&format!("{svcs}/kubernetes"));
    assert_eq!(s, 200);
    assert_eq!(
        ip_fields(&k),
        (
            json!("10.128.0.1"),
            json!(["10.128.0.1"]),
            json!(["IPv4"]),
            json!("SingleStack")
        )
    );

    // Allocated: in the CIDR, mirrored into clusterIPs, families defaulted.
    let (s, a) = t.post(svcs, svc("a", json!({"selector": {"app": "a"}})));
    assert_eq!(s, 201, "{a}");
    let ip = a["spec"]["clusterIP"].as_str().unwrap().to_owned();
    let addr: std::net::Ipv4Addr = ip.parse().unwrap();
    assert!(
        addr.octets()[..2] == [10, 128] && ip != "10.128.0.1",
        "{ip}"
    );
    assert_eq!(a["spec"]["clusterIPs"], json!([ip]));
    assert_eq!(a["spec"]["ipFamilies"], json!(["IPv4"]));
    assert_eq!(a["spec"]["ipFamilyPolicy"], "SingleStack");

    // A requested IP is honoured once; the 1.37 allocator's messages.
    let req = |ip: &str| svc("b", json!({"clusterIP": ip}));
    assert_eq!(t.post(svcs, req("10.128.7.7")).0, 201);
    let (s, e) = t.post(svcs, svc("c", json!({"clusterIP": "10.128.7.7"})));
    assert_eq!(s, 422);
    assert_eq!(
        message(&e),
        r#"Service "c" is invalid: spec.clusterIPs: Invalid value: ["10.128.7.7"]: failed to allocate IP 10.128.7.7: provided IP is already allocated"#
    );
    let (_, e) = t.post(svcs, svc("c", json!({"clusterIP": "10.0.0.1"})));
    assert!(
        message(&e).ends_with(
            "failed to allocate IP 10.0.0.1: the provided network does not match the current range"
        ),
        "{e}"
    );
    let (_, e) = t.post(svcs, svc("c", json!({"clusterIP": "10.128.255.255"})));
    assert!(message(&e).ends_with("the provided IP (10.128.255.255) is not in the valid range. The range of valid IPs is 10.128.0.0/16"), "{e}");
    // Deleting a Service frees its IP.
    assert_eq!(t.delete(&format!("{svcs}/b")).0, 200);
    assert_eq!(
        t.post(svcs, svc("c", json!({"clusterIP": "10.128.7.7"}))).0,
        201
    );

    // Headless: no IP. Without a selector upstream defaults to dual-stack
    // families even on a single-stack cluster.
    let (_, h) = t.post(
        svcs,
        svc("h", json!({"clusterIP": "None", "selector": {"app": "a"}})),
    );
    assert_eq!(
        ip_fields(&h),
        (
            json!("None"),
            json!(["None"]),
            json!(["IPv4"]),
            json!("SingleStack")
        )
    );
    let (_, h) = t.post(svcs, svc("h2", json!({"clusterIP": "None"})));
    assert_eq!(
        ip_fields(&h),
        (
            json!("None"),
            json!(["None"]),
            json!(["IPv4", "IPv6"]),
            json!("RequireDualStack")
        )
    );
    // Families the cluster lacks.
    let (s, e) = t.post(
        svcs,
        svc("d", json!({"ipFamilyPolicy": "RequireDualStack"})),
    );
    assert_eq!(s, 422);
    assert!(message(&e).ends_with(r#"spec.ipFamilyPolicy: Invalid value: "RequireDualStack": this cluster is not configured for dual-stack services"#), "{e}");
    let (_, e) = t.post(svcs, svc("d", json!({"ipFamilies": ["IPv6"]})));
    assert!(
        message(&e).ends_with(
            r#"spec.ipFamilies[0]: Invalid value: "IPv6": not configured on this cluster"#
        ),
        "{e}"
    );
    let (_, p) = t.post(svcs, svc("d", json!({"ipFamilyPolicy": "PreferDualStack"})));
    assert_eq!(p["spec"]["ipFamilies"], json!(["IPv4"]));

    // Updates keep the IP when it is left out, and may not change it.
    let mut a2 = a.clone();
    let spec = a2["spec"].as_object_mut().unwrap();
    for k in ["clusterIP", "clusterIPs", "ipFamilies", "ipFamilyPolicy"] {
        spec.remove(k);
    }
    let (s, u) = t.put(&format!("{svcs}/a"), a2);
    assert_eq!(s, 200, "{u}");
    assert_eq!(ip_fields(&u), ip_fields(&a));
    let mut moved = u.clone();
    moved["spec"]["clusterIP"] = json!("10.128.9.9");
    moved["spec"]["clusterIPs"] = json!(["10.128.9.9"]);
    let (s, e) = t.put(&format!("{svcs}/a"), moved);
    assert_eq!(s, 422);
    assert!(
        message(&e).ends_with(
            r#"spec.clusterIPs[0]: Invalid value: ["10.128.9.9"]: may not change once set"#
        ),
        "{e}"
    );

    // ExternalName gets no IP; turning into ClusterIP allocates one,
    // turning back drops it.
    let (_, x) = t.post(
        svcs,
        svc(
            "x",
            json!({"type": "ExternalName", "externalName": "db.example.com"}),
        ),
    );
    assert_eq!(
        ip_fields(&x),
        (Value::Null, Value::Null, Value::Null, Value::Null)
    );
    let mut x2 = x.clone();
    x2["spec"] = json!({"type": "ClusterIP", "ports": [{"port": 80}]});
    let (s, x2) = t.put(&format!("{svcs}/x"), x2);
    assert_eq!(s, 200, "{x2}");
    assert!(
        x2["spec"]["clusterIP"]
            .as_str()
            .unwrap()
            .starts_with("10.128.")
    );
    let mut x3 = x2.clone();
    x3["spec"]["type"] = json!("ExternalName");
    x3["spec"]["externalName"] = json!("db.example.com");
    let (s, x3) = t.put(&format!("{svcs}/x"), x3);
    assert_eq!(s, 200, "{x3}");
    assert_eq!(
        ip_fields(&x3),
        (Value::Null, Value::Null, Value::Null, Value::Null)
    );

    // A fork has its parent's CIDRs and IPs.
    t.api.fork_cluster("c", "f").unwrap();
    let r = t
        .api
        .handle(
            "f",
            &HttpRequest::new("POST", svcs).json(&svc("e", json!({"clusterIP": "10.128.7.7"}))),
        )
        .response();
    assert_eq!(r.status, 422);
    assert_eq!(t.api.network("f"), t.api.network("c"));
}

/// Fuzz `service` seed 415721858 (issue #3): an update allocating a
/// secondary IP may not pick the Service's own primary, which upstream
/// frees only once the update commits. A /30 has room for one Service.
#[test]
fn service_update_keeps_own_ips_allocated() {
    let mut t = T::new();
    let net = kubemu_net::ClusterNetwork::new(
        "10.64.0.0/16".parse().unwrap(),
        "10.96.0.0/30".parse().unwrap(),
    )
    .unwrap();
    t.api.add_cluster_with("small", net);
    let svcs = "/api/v1/namespaces/default/services";
    let mut call = |method: &str, path: &str, body: Value| {
        let r = t
            .api
            .handle("small", &HttpRequest::new(method, path).json(&body))
            .response();
        (r.status, r.value().unwrap_or(Value::Null))
    };
    let (s, v) = call(
        "POST",
        svcs,
        json!({"metadata": {"name": "s"}, "spec": {"ipFamilyPolicy": "PreferDualStack", "ports": [{"port": 80}]}}),
    );
    assert_eq!(
        (s, &v["spec"]["clusterIP"]),
        (201, &json!("10.96.0.2")),
        "{v}"
    );
    // Headless and selectorless under PreferDualStack: the families
    // default to IPv6 then IPv4, and upstream allocates the IPv4 one.
    let mut u = v.clone();
    u["spec"]["clusterIP"] = json!("None");
    u["spec"]["ipFamilies"] = json!(["IPv6"]);
    u["spec"].as_object_mut().unwrap().remove("clusterIPs");
    let (s, e) = call("PUT", &format!("{svcs}/s"), u);
    assert_eq!(s, 500, "{e}");
    assert_eq!(
        e["message"],
        r#"Internal error occurred: failed to allocate a serviceIP for Service "s": range is full"#
    );
}

#[test]
fn service_node_ports() {
    let mut t = T::new();
    let svcs = "/api/v1/namespaces/default/services";
    let np = |ports: Value| json!({"metadata": {"name": "n"}, "spec": {"type": "NodePort", "ports": ports}});
    let message = |v: &Value| v["message"].as_str().unwrap_or("").to_owned();

    // Allocated in range; two ports with one port number share one.
    let (s, a) = t.post(
        svcs,
        json!({"metadata": {"name": "a"}, "spec": {"type": "NodePort", "ports": [
            {"name": "tcp", "port": 53}, {"name": "udp", "port": 53, "protocol": "UDP"}]}}),
    );
    assert_eq!(s, 201, "{a}");
    let got = a["spec"]["ports"][0]["nodePort"].as_i64().unwrap();
    assert!((30000..=32767).contains(&got), "{got}");
    assert_eq!(a["spec"]["ports"][1]["nodePort"], got);

    // Requested: taken, out of range, free.
    let (s, e) = t.post(svcs, np(json!([{"port": 80, "nodePort": got}])));
    assert_eq!(s, 422);
    assert_eq!(
        message(&e),
        format!(
            r#"Service "n" is invalid: spec.ports[0].nodePort: Invalid value: {got}: provided port is already allocated"#
        )
    );
    let (_, e) = t.post(svcs, np(json!([{"port": 80, "nodePort": 29999}])));
    assert!(message(&e).ends_with("Invalid value: 29999: provided port is not in the valid range. The range of valid ports is 30000-32767"), "{e}");
    let free = if got == 30000 { 30001 } else { 30000 };
    let (s, n) = t.post(svcs, np(json!([{"port": 80, "nodePort": free}])));
    assert_eq!(s, 201, "{n}");

    // An update that leaves it out keeps it; turning ClusterIP frees it.
    let mut u = n.clone();
    u["spec"]["ports"][0]
        .as_object_mut()
        .unwrap()
        .remove("nodePort");
    let (s, u) = t.put(&format!("{svcs}/n"), u);
    assert_eq!((s, &u["spec"]["ports"][0]["nodePort"]), (200, &json!(free)));
    let mut c = u.clone();
    c["spec"]["type"] = json!("ClusterIP");
    c["spec"]
        .as_object_mut()
        .unwrap()
        .remove("externalTrafficPolicy");
    let (s, c) = t.put(&format!("{svcs}/n"), c);
    assert_eq!(s, 200, "{c}");
    assert_eq!(c["spec"]["ports"][0].get("nodePort"), None);
    let take = |t: &mut T, name: &str, port: i64| {
        let body = json!({"metadata": {"name": name}, "spec": {"type": "NodePort",
            "ports": [{"port": 80, "nodePort": port}]}});
        t.post(svcs, body).0
    };
    assert_eq!(take(&mut t, "m", free), 201);
    // Deleting a Service frees its node ports.
    assert_eq!(t.delete(&format!("{svcs}/a")).0, 200);
    assert_eq!(take(&mut t, "o", got), 201);
}

fn deployment(name: &str, image: &str) -> Value {
    json!({
        "apiVersion": "apps/v1", "kind": "Deployment",
        "metadata": {"name": name},
        "spec": {
            "selector": {"matchLabels": {"app": name}},
            "template": {
                "metadata": {"labels": {"app": name}},
                "spec": {"containers": [{"name": "app", "image": image}]},
            },
        },
    })
}

#[test]
fn workloads_generation_and_status() {
    let mut t = T::new();
    let base = "/apis/apps/v1/namespaces/default/deployments";
    let (s, d) = t.post(base, deployment("web", "nginx:1"));
    assert_eq!(s, 201, "{d}");
    assert_eq!(d["metadata"]["generation"], 1);
    assert_eq!(d["status"], json!({}));
    assert_eq!(d["spec"]["strategy"]["rollingUpdate"]["maxSurge"], "25%");
    assert_eq!(d["spec"]["template"]["spec"]["dnsPolicy"], "ClusterFirst");

    // A template that the selector does not select is refused.
    let mut bad = deployment("api", "nginx");
    bad["spec"]["template"]["metadata"]["labels"]["app"] = json!("other");
    let (s, e) = t.post(base, bad);
    assert_eq!(s, 422);
    assert_eq!(
        e["details"]["causes"][0]["message"],
        "Invalid value: {\"app\":\"other\"}: `selector` does not match template `labels`"
    );

    // Status writes leave the generation; spec writes bump it.
    let mut st = d.clone();
    st["status"] = json!({"replicas": 2, "observedGeneration": 1});
    let (s, d) = t.put(&format!("{base}/web/status"), st);
    assert_eq!((s, &d["metadata"]["generation"]), (200, &json!(1)));
    let (s, d) = t.patch(
        &format!("{base}/web"),
        "application/strategic-merge-patch+json",
        json!({"spec": {"template": {"spec": {"containers": [{"name": "app", "image": "nginx:2"}]}}}}),
    );
    assert_eq!((s, &d["metadata"]["generation"]), (200, &json!(2)));
    assert_eq!(d["status"]["replicas"], 2);

    // The selector may not change.
    let (s, _) = t.patch(
        &format!("{base}/web"),
        "application/merge-patch+json",
        json!({"spec": {"selector": {"matchLabels": {"app": "web", "x": "y"}}}}),
    );
    assert_eq!(s, 422);
}

#[test]
fn scale_subresource() {
    let mut t = T::new();
    let base = "/apis/apps/v1/namespaces/default/deployments";
    t.post(base, deployment("web", "nginx"));
    let (s, sc) = t.get(&format!("{base}/web/scale"));
    assert_eq!(s, 200);
    assert_eq!(sc["apiVersion"], "autoscaling/v1");
    assert_eq!(sc["spec"]["replicas"], 1);
    assert_eq!(sc["status"]["selector"], "app=web");
    // kubectl scale sends a merge patch.
    let (s, sc) = t.patch(
        &format!("{base}/web/scale"),
        "application/merge-patch+json",
        json!({"spec": {"replicas": 3}}),
    );
    assert_eq!((s, &sc["spec"]["replicas"]), (200, &json!(3)));
    let (_, d) = t.get(&format!("{base}/web"));
    assert_eq!(d["spec"]["replicas"], 3);
    assert_eq!(d["metadata"]["generation"], 2);
    // A stale resourceVersion conflicts; a negative count is invalid.
    let mut stale = sc.clone();
    stale["metadata"]["resourceVersion"] = json!("1");
    assert_eq!(t.put(&format!("{base}/web/scale"), stale).0, 409);
    let mut neg = sc.clone();
    neg["spec"]["replicas"] = json!(-1);
    let (s, e) = t.put(&format!("{base}/web/scale"), neg);
    assert_eq!((s, &e["details"]["kind"]), (422, &json!("Scale")));
    // Kinds without the subresource do not serve it.
    assert_eq!(
        t.get("/apis/apps/v1/namespaces/default/daemonsets/x/scale")
            .0,
        404
    );
}

#[test]
fn job_selector_and_orphaning_delete() {
    let mut t = T::new();
    let base = "/apis/batch/v1/namespaces/default/jobs";
    let (s, j) = t.post(
        base,
        json!({"apiVersion": "batch/v1", "kind": "Job", "metadata": {"name": "pi"},
               "spec": {"template": {"spec": {"restartPolicy": "Never",
                   "containers": [{"name": "pi", "image": "perl"}]}}}}),
    );
    assert_eq!(s, 201, "{j}");
    let uid = j["metadata"]["uid"].as_str().unwrap();
    assert_eq!(
        j["spec"]["selector"],
        json!({"matchLabels": {"batch.kubernetes.io/controller-uid": uid}})
    );
    let labels = &j["spec"]["template"]["metadata"]["labels"];
    assert_eq!(labels["job-name"], "pi");
    assert_eq!(labels["controller-uid"], uid);
    // batch/v1 orphans a Job's pods unless the client says otherwise.
    let (s, j) = t.delete(&format!("{base}/pi"));
    assert_eq!(s, 200);
    assert_eq!(j["metadata"]["finalizers"], json!(["orphan"]));
}

#[test]
fn daemonset_template_generation() {
    let mut t = T::new();
    let base = "/apis/apps/v1/namespaces/default/daemonsets";
    let mut ds = deployment("agent", "busybox");
    ds["kind"] = json!("DaemonSet");
    let (s, d) = t.post(base, ds);
    assert_eq!(s, 201, "{d}");
    let tg = |d: &Value| {
        d["metadata"]["annotations"]["deprecated.daemonset.template.generation"].clone()
    };
    assert_eq!(tg(&d), "1");
    let (_, d) = t.patch(
        &format!("{base}/agent"),
        "application/merge-patch+json",
        json!({"spec": {"minReadySeconds": 5}}),
    );
    assert_eq!(
        (tg(&d), &d["metadata"]["generation"]),
        (json!("1"), &json!(2))
    );
    let (_, d) = t.patch(
        &format!("{base}/agent"),
        "application/merge-patch+json",
        json!({"spec": {"template": {"metadata": {"labels": {"app": "agent", "v": "2"}}}}}),
    );
    assert_eq!(
        (tg(&d), &d["metadata"]["generation"]),
        (json!("2"), &json!(3))
    );
}

#[test]
fn ingresses() {
    let mut t = T::new();
    let base = "/apis/networking.k8s.io/v1/namespaces/default/ingresses";
    let ing = |path: Value| {
        json!({"apiVersion": "networking.k8s.io/v1", "kind": "Ingress", "metadata": {"name": "web"},
               "spec": {"rules": [{"host": "web.example.com", "http": {"paths": [path]}}]}})
    };
    let backend = json!({"service": {"name": "web", "port": {"number": 80}}});

    // Upstream's message for the most common mistake.
    let (s, e) = t.post(base, ing(json!({"path": "/", "backend": backend})));
    assert_eq!(s, 422, "{e}");
    assert_eq!(
        e["details"]["causes"],
        json!([{"reason": "FieldValueRequired", "field": "spec.rules[0].http.paths[0].pathType",
                "message": "Required value: pathType must be specified"}])
    );

    // DefaultIngressClass gives it the cluster's class; status is reset.
    let mut body = ing(json!({"path": "/", "pathType": "Prefix", "backend": backend}));
    body["status"] = json!({"loadBalancer": {"ingress": [{"ip": "10.0.0.9"}]}});
    let (s, i) = t.post(base, body);
    assert_eq!(s, 201, "{i}");
    assert_eq!(
        i["spec"]["ingressClassName"],
        crate::networking::DEFAULT_CLASS
    );
    assert_eq!(i["status"], json!({"loadBalancer": {}}));
    assert_eq!(i["metadata"]["generation"], 1);

    // /status changes status only.
    let mut st = i.clone();
    st["spec"]["rules"][0]["host"] = json!("other.example.com");
    st["status"] = json!({"loadBalancer": {"ingress": [{"ip": "10.0.0.9"}]}});
    let (s, i) = t.put(&format!("{base}/web/status"), st);
    assert_eq!(s, 200, "{i}");
    assert_eq!(i["spec"]["rules"][0]["host"], "web.example.com");
    assert_eq!(i["status"]["loadBalancer"]["ingress"][0]["ip"], "10.0.0.9");
    assert_eq!(i["metadata"]["generation"], 1);
}

#[test]
fn ingress_classes() {
    let mut t = T::new();
    let base = "/apis/networking.k8s.io/v1/ingressclasses";
    let (s, c) = t.get(&format!("{base}/kubemu"));
    assert_eq!(s, 200);
    assert_eq!(c["spec"]["controller"], crate::networking::CONTROLLER);
    let (s, e) = t.patch(
        &format!("{base}/kubemu"),
        "application/merge-patch+json",
        json!({"spec": {"controller": "example.com/other"}}),
    );
    assert_eq!(s, 422, "{e}");
    assert_eq!(
        e["details"]["causes"][0]["message"],
        "Invalid value: \"example.com/other\": field is immutable"
    );
}

#[test]
fn network_policies() {
    let mut t = T::new();
    let base = "/apis/networking.k8s.io/v1/namespaces/default/networkpolicies";
    // An egress rule implies Egress; ports default to TCP.
    let np = json!({"apiVersion": "networking.k8s.io/v1", "kind": "NetworkPolicy",
        "metadata": {"name": "dns"},
        "spec": {"podSelector": {}, "egress": [{"ports": [{"port": 53}]}]}});
    let (s, n) = t.post(base, np);
    assert_eq!(s, 201, "{n}");
    assert_eq!(n["spec"]["policyTypes"], json!(["Ingress", "Egress"]));
    assert_eq!(n["spec"]["egress"][0]["ports"][0]["protocol"], "TCP");
    assert_eq!(n["metadata"]["generation"], 1);

    let bad = json!({"apiVersion": "networking.k8s.io/v1", "kind": "NetworkPolicy",
        "metadata": {"name": "bad"},
        "spec": {"podSelector": {}, "ingress": [{"from": [{"ipBlock": {"cidr": "10.0.0.0/8", "except": ["11.0.0.0/16"]}}]}]}});
    let (s, e) = t.post(base, bad);
    assert_eq!(s, 422, "{e}");
    assert_eq!(
        e["details"]["causes"][0]["field"],
        "spec.ingress[0].from[0].ipBlock.except[0]"
    );
}

#[test]
fn pod_streams() {
    use crate::{StreamOp, StreamRequest};
    let mut t = T::new();
    let pods = "/api/v1/namespaces/default/pods";
    let pod = |name: &str, containers: &[&str]| {
        let cs: Vec<Value> = containers
            .iter()
            .map(|c| json!({"name": c, "image": "busybox"}))
            .collect();
        json!({"apiVersion": "v1", "kind": "Pod", "metadata": {"name": name}, "spec": {"containers": cs}})
    };
    assert_eq!(t.post(pods, pod("one", &["main"])).0, 201);
    assert_eq!(t.post(pods, pod("two", &["a", "b"])).0, 201);
    let stream = |t: &mut T, r: HttpRequest| match t.api.handle("c", &r) {
        Reply::Stream(s) => Ok(s),
        Reply::Response(r) => Err((
            r.status,
            r.value().unwrap_or(Value::Null)["message"].clone(),
        )),
        other => panic!("expected a stream, got {other:?}"),
    };
    let get = |path: &str| HttpRequest::new("GET", path);
    let ws = |path: &str| HttpRequest::new("GET", path).with_upgrade("websocket");

    // Not scheduled: logs are empty, streams refused.
    let r = t.raw(get(&format!("{pods}/one/log")));
    assert_eq!((r.status, r.body.to_bytes().len()), (200, 0));
    assert_eq!(
        stream(&mut t, ws(&format!("{pods}/one/exec?command=ls&stdout=1"))).unwrap_err(),
        (400, json!("pod one does not have a host assigned"))
    );
    // Container choice, as upstream's validateContainer.
    assert_eq!(
        stream(&mut t, get(&format!("{pods}/two/log"))).unwrap_err(),
        (
            400,
            json!("a container name must be specified for pod two, choose one of: [a b]")
        )
    );
    assert_eq!(
        stream(&mut t, get(&format!("{pods}/two/log?container=c"))).unwrap_err(),
        (400, json!("container c is not valid for pod two"))
    );

    // A pod's spec is immutable but for a few fields (ValidatePodUpdate):
    // the node comes through a binding.
    let mut p = t.get(&format!("{pods}/one")).1;
    p["spec"]["nodeName"] = json!("node");
    let (s, e) = t.put(&format!("{pods}/one"), p.clone());
    assert_eq!(s, 422);
    let msg = e["details"]["causes"][0]["message"].as_str().unwrap();
    assert!(
        msg.starts_with(
            "Forbidden: pod updates may not change fields other than `spec.containers[*].image`"
        ) && msg.contains("- spec.nodeName: null\n+ spec.nodeName: \"node\""),
        "{msg}"
    );
    p["spec"]["containers"][0]["image"] = json!("busybox:2");
    p["spec"].as_object_mut().unwrap().remove("nodeName");
    assert_eq!(t.put(&format!("{pods}/one"), p).0, 200, "images may change");
    let b = json!({"apiVersion": "v1", "kind": "Binding", "metadata": {"name": "one"}, "target": {"kind": "Node", "name": "node"}});
    assert_eq!(t.post(&format!("{pods}/one/binding"), b).0, 201);
    // Scheduled, `main` crashed once and runs again.
    let mut p = t.get(&format!("{pods}/one")).1;
    p["status"] = json!({
        "podIP": "10.244.0.5",
        "containerStatuses": [{
            "name": "main", "restartCount": 1, "containerID": "kubemu://id-2",
            "state": {"running": {"startedAt": "2026-11-29T10:00:00Z"}},
            "lastState": {"terminated": {"exitCode": 1, "containerID": "kubemu://id-1"}},
        }],
    });
    assert_eq!(t.put(&format!("{pods}/one/status"), p).0, 200);
    let log = |s: StreamRequest| match s.op {
        StreamOp::Log(l) => l,
        other => panic!("not a log: {other:?}"),
    };
    let cur = log(stream(
        &mut t,
        get(&format!("{pods}/one/log?follow=true&tailLines=3")),
    )
    .unwrap());
    assert_eq!(cur.container_id, "id-2");
    assert!(cur.options.follow);
    assert_eq!(cur.options.tail_lines, Some(3));
    let prev = log(stream(&mut t, get(&format!("{pods}/one/log?previous=true"))).unwrap());
    assert_eq!(prev.container_id, "id-1");
    assert_eq!(prev.state["terminated"]["exitCode"], 1);
    // sinceSeconds becomes an absolute time on the Env's wall clock.
    let wall = t.sim.env.clock.wall().0;
    let since = log(stream(&mut t, get(&format!("{pods}/one/log?sinceSeconds=2"))).unwrap());
    assert_eq!(since.options.since_ns, wall - 2_000_000_000);
    let (code, msg) = stream(
        &mut t,
        get(&format!(
            "{pods}/one/log?sinceSeconds=1&sinceTime=2026-11-29T10:00:00Z"
        )),
    )
    .unwrap_err();
    assert_eq!(code, 422, "{msg}");
    assert_eq!(
        stream(&mut t, get(&format!("{pods}/one/log?tailLines=-1")))
            .unwrap_err()
            .0,
        422
    );

    // Exec needs an upgrade, a stream and no TTY; it names the running instance.
    assert_eq!(
        stream(&mut t, get(&format!("{pods}/one/exec?command=ls&stdout=1"))).unwrap_err(),
        (400, json!("Upgrade request required"))
    );
    assert_eq!(
        stream(&mut t, ws(&format!("{pods}/one/exec?command=ls")))
            .unwrap_err()
            .0,
        400
    );
    assert_eq!(
        stream(
            &mut t,
            ws(&format!("{pods}/one/exec?command=sh&stdin=1&tty=1"))
        )
        .unwrap_err()
        .0,
        400
    );
    let exec = stream(
        &mut t,
        ws(&format!(
            "{pods}/one/exec?command=echo&command=a%20b&stdout=true"
        )),
    )
    .unwrap();
    assert_eq!(exec.pod.ip.as_deref(), Some("10.244.0.5"));
    match exec.op {
        StreamOp::Exec {
            container_id,
            command,
            streams,
            ..
        } => {
            assert_eq!(container_id, "id-2");
            assert_eq!(command, ["echo", "a b"]);
            assert!(streams.stdout && !streams.stdin && !streams.stderr);
        }
        other => panic!("not an exec: {other:?}"),
    }
    let pf = stream(
        &mut t,
        HttpRequest::new("POST", &format!("{pods}/one/portforward")).with_upgrade("SPDY/3.1"),
    )
    .unwrap();
    assert_eq!(pf.op, StreamOp::PortForward { ports: vec![] });
    assert!(t.api.container_running("c", &pf.pod, "id-2"));
    assert!(!t.api.container_running("c", &pf.pod, "id-1"));
    // Logs of a pod that is gone (or replaced) stop following.
    assert_eq!(t.delete(&format!("{pods}/one?gracePeriodSeconds=0")).0, 200);
    assert!(!t.api.container_running("c", &pf.pod, "id-2"));
}

/// What kubectl sends for `get`.
const TABLE_ACCEPT: &str = "application/json;as=Table;v=v1;g=meta.k8s.io,application/json;as=Table;v=v1beta1;g=meta.k8s.io,application/json";

#[test]
fn table_output() {
    let mut t = T::new();
    for i in 0..3 {
        t.post(CMS, cm(&format!("c{i}")));
    }
    t.sim.clock.advance(Duration::from_secs(125));
    let table = |t: &mut T, path: &str| {
        let r = t.raw(HttpRequest::new("GET", path).with_accept(TABLE_ACCEPT));
        (r.status, r.content_type.clone(), r.value().unwrap())
    };

    // A page, as `kubectl get --chunk-size=2`.
    let (s, ct, l) = table(&mut t, &format!("{CMS}?limit=2"));
    assert_eq!(s, 200);
    assert_eq!(ct, "application/json;as=Table;v=v1;g=meta.k8s.io");
    assert_eq!(
        (&l["kind"], &l["apiVersion"]),
        (&json!("Table"), &json!("meta.k8s.io/v1"))
    );
    let cols: Vec<&str> = l["columnDefinitions"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["name"].as_str().unwrap())
        .collect();
    assert_eq!(cols, ["Name", "Data", "Age"]);
    assert_eq!(l["rows"][0]["cells"], json!(["c0", 1, "2m5s"]));
    // `--show-labels` reads the row's object, metadata only by default.
    assert_eq!(l["rows"][1]["object"]["kind"], "PartialObjectMetadata");
    assert_eq!(l["rows"][1]["object"]["metadata"]["labels"]["app"], "x");
    assert!(l["rows"][1]["object"].get("data").is_none());
    assert_eq!(l["metadata"]["remainingItemCount"], 1);
    let c = l["metadata"]["continue"].as_str().unwrap().to_owned();
    let (_, _, l2) = table(&mut t, &format!("{CMS}?limit=2&continue={c}"));
    assert_eq!(l2["rows"][0]["cells"][0], "c2");

    let (_, _, full) = table(&mut t, &format!("{CMS}/c1?includeObject=Object"));
    assert_eq!(full["rows"][0]["object"]["data"]["k"], "v");
    assert_eq!(full["rows"].as_array().unwrap().len(), 1);
    let (_, _, none) = table(&mut t, &format!("{CMS}?includeObject=None"));
    assert!(none["rows"][0]["object"].is_null());
    assert_eq!(table(&mut t, &format!("{CMS}?includeObject=All")).0, 400);

    // JSON first in Accept, or JSON only: no Table.
    let r = t.raw(
        HttpRequest::new("GET", CMS)
            .with_accept("application/json, application/json;as=Table;v=v1;g=meta.k8s.io"),
    );
    assert_eq!(r.value().unwrap()["kind"], "ConfigMapList");
    // Table only, for a verb without one: 406 as before.
    let r = t.raw(
        HttpRequest::new("POST", CMS)
            .json(&cm("x"))
            .with_accept("application/json;as=Table;v=v1;g=meta.k8s.io"),
    );
    assert_eq!(r.status, 406);

    // `kubectl get -w`: headers with the first event only.
    let mut w = match t.api.handle(
        "c",
        &HttpRequest::new("GET", &format!("{CMS}?watch=true")).with_accept(TABLE_ACCEPT),
    ) {
        Reply::Watch(c) => c,
        _ => panic!("expected a watch"),
    };
    let first = t.api.watch_poll(&mut w).events;
    assert_eq!(first.len(), 3);
    assert_eq!(first[0]["object"]["kind"], "Table");
    assert!(first[0]["object"]["columnDefinitions"].is_array());
    assert!(first[1]["object"]["columnDefinitions"].is_null());
    t.post(CMS, cm("c9"));
    let next = t.api.watch_poll(&mut w).events;
    assert_eq!(next[0]["type"], "ADDED");
    assert_eq!(
        next[0]["object"]["rows"][0]["cells"],
        json!(["c9", 1, "0s"])
    );
    assert!(next[0]["object"]["columnDefinitions"].is_null());
}

#[test]
fn partial_object_metadata_output() {
    // client-go's metadata client, which controller-runtime's metadata
    // informers use (cert-manager's for Secrets): it lists plain JSON
    // last, but cannot decode full objects from a watch.
    let accept = |kind: &str| {
        format!(
            "application/vnd.kubernetes.protobuf;as={kind};g=meta.k8s.io;v=v1,application/json;as={kind};g=meta.k8s.io;v=v1,application/json"
        )
    };
    let mut t = T::new();
    t.post(CMS, cm("a"));
    t.post(CMS, cm("b"));
    let r = t.raw(
        HttpRequest::new("GET", &format!("{CMS}/a")).with_accept(&accept("PartialObjectMetadata")),
    );
    assert_eq!(
        r.content_type,
        "application/json;as=PartialObjectMetadata;v=v1;g=meta.k8s.io"
    );
    let v = r.value().unwrap();
    assert_eq!(
        (&v["kind"], &v["apiVersion"]),
        (&json!("PartialObjectMetadata"), &json!("meta.k8s.io/v1"))
    );
    assert_eq!(v["metadata"]["labels"]["app"], "x");
    assert!(v.get("data").is_none());
    let r = t.raw(
        HttpRequest::new("GET", &format!("{CMS}?limit=1"))
            .with_accept(&accept("PartialObjectMetadataList")),
    );
    let l = r.value().unwrap();
    assert_eq!(l["kind"], "PartialObjectMetadataList");
    assert_eq!(l["items"][0]["kind"], "PartialObjectMetadata");
    assert_eq!(l["items"][0]["metadata"]["name"], "a");
    assert!(l["metadata"]["continue"].is_string());
    // One object asked for as a list, or a list as one object: 406, as
    // upstream; only plain JSON listed is a plain list.
    let only = |kind: &str| format!("application/json;as={kind};g=meta.k8s.io;v=v1");
    assert_eq!(
        t.raw(HttpRequest::new("GET", CMS).with_accept(&only("PartialObjectMetadata")))
            .status,
        406
    );
    assert_eq!(
        t.raw(
            HttpRequest::new("GET", &format!("{CMS}/a"))
                .with_accept(&only("PartialObjectMetadataList"))
        )
        .status,
        406
    );
    let mut w = match t.api.handle(
        "c",
        &HttpRequest::new("GET", &format!("{CMS}?watch=true"))
            .with_accept(&accept("PartialObjectMetadata")),
    ) {
        Reply::Watch(c) => c,
        _ => panic!("expected a watch"),
    };
    let first = t.api.watch_poll(&mut w).events;
    assert_eq!(first.len(), 2);
    assert_eq!(first[1]["object"]["kind"], "PartialObjectMetadata");
    t.delete(&format!("{CMS}/b"));
    let next = t.api.watch_poll(&mut w).events;
    assert_eq!(next[0]["type"], "DELETED");
    assert_eq!(next[0]["object"]["kind"], "PartialObjectMetadata");
    assert_eq!(next[0]["object"]["metadata"]["name"], "b");
    assert!(next[0]["object"].get("data").is_none());
}

#[test]
fn pods_get_their_service_accounts_pull_secrets() {
    let mut t = T::new();
    let sa = json!({"metadata": {"name": "puller"},
        "imagePullSecrets": [{"name": "a"}, {"name": "b"}]});
    assert_eq!(
        t.post("/api/v1/namespaces/default/serviceaccounts", sa).0,
        201
    );
    let pods = "/api/v1/namespaces/default/pods";
    let pod = |name: &str, extra: Value| {
        let mut p = json!({"metadata": {"name": name}, "spec": {"serviceAccountName": "puller",
            "containers": [{"name": "c", "image": "i"}]}});
        if !extra.is_null() {
            p["spec"]["imagePullSecrets"] = extra;
        }
        p
    };
    let (s, p) = t.post(pods, pod("p", Value::Null));
    assert_eq!(s, 201);
    assert_eq!(
        p["spec"]["imagePullSecrets"],
        json!([{"name": "a"}, {"name": "b"}])
    );
    // The pod's own win, without merging.
    let (_, q) = t.post(pods, pod("q", json!([{"name": "own"}])));
    assert_eq!(q["spec"]["imagePullSecrets"], json!([{"name": "own"}]));
}

fn apply(t: &mut T, path: &str, query: &str, body: Value) -> (u16, Value) {
    t.req(
        HttpRequest::new("PATCH", &format!("{path}?{query}"))
            .json(&body)
            .with_content_type("application/apply-patch+yaml"),
    )
}

/// `manager` → (operation, subresource, fieldsV1) of an object's entries.
fn managers(obj: &Value) -> Vec<(String, String, String, Value)> {
    obj["metadata"]["managedFields"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|e| {
            let s = |k: &str| e[k].as_str().unwrap_or("").to_owned();
            (
                s("manager"),
                s("operation"),
                s("subresource"),
                e["fieldsV1"].clone(),
            )
        })
        .collect()
}

#[test]
fn server_side_apply() {
    let mut t = T::new();
    let p = format!("{CMS}/a");
    let cfg = |data: Value| json!({"apiVersion": "v1", "kind": "ConfigMap", "metadata": {"name": "a", "labels": {"app": "x"}}, "data": data});
    // Apply creates the object, owned by the applier.
    let (s, v) = apply(&mut t, &p, "fieldManager=kubectl", cfg(json!({"k": "v"})));
    assert_eq!(s, 201, "{v}");
    assert_eq!(
        managers(&v),
        vec![(
            "kubectl".into(),
            "Apply".into(),
            String::new(),
            json!({"f:data": {"f:k": {}}, "f:metadata": {"f:labels": {"f:app": {}}}})
        )]
    );
    let rv = v["metadata"]["resourceVersion"].clone();
    // The same apply again changes nothing.
    let (s, v) = apply(&mut t, &p, "fieldManager=kubectl", cfg(json!({"k": "v"})));
    assert_eq!((s, &v["metadata"]["resourceVersion"]), (200, &rv));
    // An empty map is omitted, as Go's omitempty omits it, so emptying
    // `data` and applying the same again changes nothing the second time.
    let empty = format!("{CMS}/empty");
    let ecfg =
        json!({"apiVersion": "v1", "kind": "ConfigMap", "metadata": {"name": "empty"}, "data": {}});
    let (s, v) = apply(&mut t, &empty, "fieldManager=m", ecfg.clone());
    assert_eq!((s, v.get("data")), (201, None), "{v}");
    let erv = v["metadata"]["resourceVersion"].clone();
    let (s, v) = apply(&mut t, &empty, "fieldManager=m", ecfg);
    assert_eq!((s, &v["metadata"]["resourceVersion"]), (200, &erv));

    // Another manager changing an owned field conflicts...
    let (s, e) = apply(&mut t, &p, "fieldManager=other", cfg(json!({"k": "w"})));
    assert_eq!(s, 409, "{e}");
    assert_eq!(e["reason"], "Conflict");
    assert_eq!(
        e["message"],
        "Apply failed with 1 conflict: conflict with \"kubectl\": .data.k"
    );
    assert_eq!(
        e["details"]["causes"],
        json!([{"reason": "FieldManagerConflict", "message": "conflict with \"kubectl\"", "field": ".data.k"}])
    );
    // ...setting the same value shares it...
    let (s, v) = apply(
        &mut t,
        &p,
        "fieldManager=shared",
        json!({"apiVersion": "v1", "kind": "ConfigMap", "metadata": {"name": "a"}, "data": {"k": "v"}}),
    );
    assert_eq!(s, 200, "{v}");
    assert_eq!(managers(&v).len(), 2);
    // ...and force takes it over.
    let (s, v) = apply(
        &mut t,
        &p,
        "fieldManager=other&force=true",
        json!({"apiVersion": "v1", "kind": "ConfigMap", "metadata": {"name": "a"}, "data": {"k": "w"}}),
    );
    assert_eq!((s, &v["data"]["k"]), (200, &json!("w")), "{v}");
    let m = managers(&v);
    let fields_of = |who: &str| m.iter().find(|e| e.0 == who).map(|e| e.3.clone());
    assert_eq!(
        fields_of("kubectl"),
        Some(json!({"f:metadata": {"f:labels": {"f:app": {}}}}))
    );
    assert_eq!(fields_of("other"), Some(json!({"f:data": {"f:k": {}}})));
    assert_eq!(fields_of("shared"), None);

    // A field its last applier drops is removed, unless someone else owns it.
    let (s, v) = apply(
        &mut t,
        &p,
        "fieldManager=kubectl",
        json!({"apiVersion": "v1", "kind": "ConfigMap", "metadata": {"name": "a"}}),
    );
    assert_eq!(s, 200);
    assert_eq!(v["metadata"]["labels"], Value::Null, "{v}");
    assert_eq!(v["data"]["k"], "w");

    // Updates are owned by `fieldManager`, else the user agent's prefix.
    let mut cur = v.clone();
    cur["data"]["z"] = json!("1");
    let (s, v) = t.req(
        HttpRequest::new("PUT", &p)
            .json(&cur)
            .with_user_agent("curl/8.5"),
    );
    assert_eq!(s, 200);
    let m = managers(&v);
    let curl = m.iter().find(|e| e.0 == "curl").expect("curl owns data.z");
    assert_eq!(
        (curl.1.as_str(), &curl.3),
        ("Update", &json!({"f:data": {"f:z": {}}}))
    );
    assert!(
        v["metadata"]["managedFields"]
            .as_array()
            .unwrap()
            .iter()
            .all(|e| e["time"].is_string())
    );

    // dryRun applies nothing.
    let (s, v) = apply(
        &mut t,
        &p,
        "fieldManager=other&dryRun=All",
        json!({"apiVersion": "v1", "kind": "ConfigMap", "metadata": {"name": "a"}, "data": {"k": "dry"}}),
    );
    assert_eq!((s, &v["data"]["k"]), (200, &json!("dry")));
    assert_eq!(t.get(&p).1["data"]["k"], "w");
    let (s, _) = apply(
        &mut t,
        &format!("{CMS}/dry"),
        "fieldManager=x&dryRun=All",
        json!({"apiVersion": "v1", "kind": "ConfigMap", "metadata": {"name": "dry"}}),
    );
    assert_eq!(s, 201);
    assert_eq!(t.get(&format!("{CMS}/dry")).0, 404);

    // Options as upstream validates them.
    let (s, e) = apply(&mut t, &p, "", cfg(json!({})));
    assert_eq!(s, 422);
    assert_eq!(
        e["message"],
        "PatchOptions.meta.k8s.io \"\" is invalid: fieldManager: Required value: is required for apply patch"
    );
    let (s, _) = t.req(
        HttpRequest::new("PATCH", &format!("{p}?force=true"))
            .json(&json!({}))
            .with_content_type("application/merge-patch+json"),
    );
    assert_eq!(s, 422);
    // The wrong kind, a sent managedFields.
    let (s, _) = apply(
        &mut t,
        &p,
        "fieldManager=x",
        json!({"apiVersion": "v1", "kind": "Secret", "metadata": {"name": "a"}}),
    );
    assert_eq!(s, 400);
    let (s, _) = apply(
        &mut t,
        &p,
        "fieldManager=x",
        json!({"apiVersion": "v1", "kind": "ConfigMap", "metadata": {"name": "a", "managedFields": [{"manager": "m"}]}}),
    );
    assert_eq!(s, 400);

    // YAML bodies.
    let (s, v) = t.req(
        HttpRequest::new("PATCH", &format!("{CMS}/y?fieldManager=curl"))
            .with_content_type("application/apply-patch+yaml")
            .with_body(
                b"apiVersion: v1\nkind: ConfigMap\nmetadata:\n  name: y\ndata:\n  a: \"1\"\n"
                    .to_vec(),
            ),
    );
    assert_eq!((s, &v["data"]["a"]), (201, &json!("1")), "{v}");
}

#[test]
fn managed_fields_on_create_status_and_scale() {
    let mut t = T::new();
    // Create records an Update by the user agent's prefix.
    let (_, v) = t.req(
        HttpRequest::new("POST", CMS)
            .json(&cm("c"))
            .with_user_agent("kubectl-create/v1.37.3 (linux/amd64)"),
    );
    assert_eq!(
        managers(&v),
        vec![(
            "kubectl-create".into(),
            "Update".into(),
            String::new(),
            json!({"f:data": {".": {}, "f:k": {}}, "f:metadata": {"f:labels": {".": {}, "f:app": {}}}})
        )]
    );

    let base = "/apis/apps/v1/namespaces/default/deployments";
    let mut d = deployment("web", "nginx");
    d["spec"]["replicas"] = json!(2);
    let (s, v) = apply(&mut t, &format!("{base}/web"), "fieldManager=helm", d);
    assert_eq!(s, 201, "{v}");
    let helm = managers(&v)[0].3.clone();
    assert_eq!(helm["f:spec"]["f:replicas"], json!({}));
    assert!(helm.get("f:status").is_none());

    // A status write is owned under the subresource; status is reset on
    // the main resource.
    let mut st = v.clone();
    st["status"] = json!({"replicas": 2});
    let (s, v) = t.req(
        HttpRequest::new("PUT", &format!("{base}/web/status"))
            .json(&st)
            .with_user_agent("kube-controller-manager/v1.37.3"),
    );
    assert_eq!(s, 200);
    let m = managers(&v);
    let kcm = m
        .iter()
        .find(|e| e.0 == "kube-controller-manager")
        .unwrap_or_else(|| panic!("{v}"));
    assert_eq!(
        (kcm.2.as_str(), &kcm.3),
        ("status", &json!({"f:status": {"f:replicas": {}}}))
    );

    // Scaling moves spec.replicas from helm to the scaler.
    let (s, _) = t.req(
        HttpRequest::new("PATCH", &format!("{base}/web/scale?fieldManager=kubectl"))
            .json(&json!({"spec": {"replicas": 3}}))
            .with_content_type("application/merge-patch+json"),
    );
    assert_eq!(s, 200);
    let (_, v) = t.get(&format!("{base}/web"));
    assert_eq!(v["spec"]["replicas"], 3);
    let m = managers(&v);
    let sc = m
        .iter()
        .find(|e| e.0 == "kubectl")
        .expect("the scaler owns replicas");
    assert_eq!(
        (sc.1.as_str(), sc.2.as_str(), &sc.3),
        ("Update", "scale", &json!({"f:spec": {"f:replicas": {}}}))
    );
    let helm = &m.iter().find(|e| e.0 == "helm").unwrap().3;
    assert!(helm["f:spec"].get("f:replicas").is_none(), "{helm}");
    // helm re-applying its replicas conflicts with the scaler.
    let mut d = deployment("web", "nginx");
    d["spec"]["replicas"] = json!(2);
    let (s, e) = apply(&mut t, &format!("{base}/web"), "fieldManager=helm", d);
    assert_eq!(s, 409);
    assert_eq!(
        e["message"],
        "Apply failed with 1 conflict: conflict with \"kubectl\" with subresource \"scale\" using apps/v1: .spec.replicas"
    );
}

#[test]
fn crd_lifecycle_serves_validates_and_removes_objects() {
    let mut t = T::new();
    let defs = "/apis/apiextensions.k8s.io/v1/customresourcedefinitions";
    let versions = json!([{"name":"v1","storage":true,"served":true,"subresources":{"status":{}},"schema":{"openAPIV3Schema":{"type":"object","properties":{
        "metadata":{"type":"object"},"spec":{"type":"object","properties":{"count":{"type":"integer","default":2,"x-kubernetes-validations":[{"rule":"self > 0","message":"must be positive"}]}}},
        "status":{"type":"object","x-kubernetes-preserve-unknown-fields":true}}}}}]);
    let definition = json!({"metadata":{"name":"widgets.example.org"},"spec":{"group":"example.org","names":{"kind":"Widget","plural":"widgets"},"scope":"Namespaced","versions":versions}});
    let (s, created) = t.post(defs, definition.clone());
    assert_eq!(s, 201, "{created}");
    assert_eq!(created["status"]["acceptedNames"]["listKind"], "WidgetList");
    let path = "/apis/example.org/v1/namespaces/default/widgets";
    let (s, obj) = t.post(
        path,
        json!({"metadata":{"name":"one"},"spec":{"extra":1},"status":{"ready":true}}),
    );
    assert_eq!(s, 201, "{obj}");
    assert_eq!(obj["spec"], json!({"count":2}));
    assert!(obj.get("status").is_none());
    let one = format!("{path}/one");
    assert_eq!(
        t.patch(
            &one,
            "application/merge-patch+json",
            json!({"spec":{"count":0}})
        )
        .0,
        422
    );
    assert_eq!(
        t.patch(&one, "application/strategic-merge-patch+json", json!({}))
            .0,
        415
    );
    // Custom resources and CRDs refuse unconditional updates (upstream's
    // AllowUnconditionalUpdate is false for both).
    let (s, refused) = t.put(&one, json!({"metadata":{"name":"one"},"spec":{"count":3}}));
    assert_eq!(s, 422, "{refused}");
    assert_eq!(
        refused["details"]["causes"][0],
        json!({"reason":"FieldValueInvalid","field":"metadata.resourceVersion","message":"Invalid value: 0: must be specified for an update"})
    );
    let (_, current) = t.get(&one);
    let mut update = current.clone();
    update["spec"]["count"] = json!(3);
    assert_eq!(t.put(&one, update).0, 200);
    let def_path = format!("{defs}/widgets.example.org");
    let (_, mut def) = t.get(&def_path);
    def["metadata"]
        .as_object_mut()
        .unwrap()
        .remove("resourceVersion");
    assert_eq!(t.put(&def_path, def).0, 422);
    assert_eq!(t.delete(&format!("{defs}/widgets.example.org")).0, 200);
    assert_eq!(t.get(path).0, 404);
    assert_eq!(t.post(defs, definition).0, 201);
    assert_eq!(t.get(&one).0, 404);
}

#[test]
fn server_side_apply_on_custom_resources() {
    let mut t = T::new();
    let defs = "/apis/apiextensions.k8s.io/v1/customresourcedefinitions";
    let schema = json!({"type":"object","properties":{
        "spec":{"type":"object","properties":{
            "size":{"type":"integer"},
            "labels":{"type":"object","additionalProperties":{"type":"string"}},
            "ports":{"type":"array","x-kubernetes-list-type":"map","x-kubernetes-list-map-keys":["name","protocol"],
                "items":{"type":"object","required":["name"],"properties":{
                    "name":{"type":"string"},"protocol":{"type":"string","default":"TCP"},"port":{"type":"integer"}}}}}},
        "status":{"type":"object","properties":{"ready":{"type":"boolean"}}}}});
    let definition = json!({"metadata":{"name":"gadgets.example.org"},"spec":{"group":"example.org",
        "names":{"kind":"Gadget","plural":"gadgets"},"scope":"Namespaced","versions":[{"name":"v1","served":true,"storage":true,
        "subresources":{"status":{},"scale":{"specReplicasPath":".spec.size","statusReplicasPath":".status.size"}},
        "schema":{"openAPIV3Schema":schema}}]}});
    assert_eq!(t.post(defs, definition).0, 201);
    let p = "/apis/example.org/v1/namespaces/default/gadgets/g";
    let gadget = |spec: Value| json!({"apiVersion":"example.org/v1","kind":"Gadget","metadata":{"name":"g"},"spec":spec});
    // Apply creates the object; the omitted list key takes its default,
    // and an empty map stays (custom resources have no omitempty).
    let (s, v) = apply(
        &mut t,
        p,
        "fieldManager=alice",
        gadget(json!({"size": 1, "labels": {}, "ports": [{"name": "http", "port": 80}]})),
    );
    assert_eq!(s, 201, "{v}");
    assert_eq!(v["spec"]["labels"], json!({}));
    assert_eq!(
        managers(&v),
        vec![(
            "alice".into(),
            "Apply".into(),
            String::new(),
            json!({"f:spec": {"f:labels": {}, "f:ports": {"k:{\"name\":\"http\",\"protocol\":\"TCP\"}": {".": {}, "f:name": {}, "f:port": {}}}, "f:size": {}}})
        )]
    );
    let rv = v["metadata"]["resourceVersion"].clone();
    let (s, v) = apply(
        &mut t,
        p,
        "fieldManager=alice",
        gadget(json!({"size": 1, "labels": {}, "ports": [{"name": "http", "port": 80}]})),
    );
    assert_eq!((s, &v["metadata"]["resourceVersion"]), (200, &rv));
    // Another manager changing alice's port conflicts; adding its own
    // list entry does not.
    let (s, e) = apply(
        &mut t,
        p,
        "fieldManager=bob",
        gadget(json!({"ports": [{"name": "http", "port": 81}]})),
    );
    assert_eq!(s, 409, "{e}");
    assert_eq!(
        e["message"],
        "Apply failed with 1 conflict: conflict with \"alice\": .spec.ports[name=\"http\",protocol=\"TCP\"].port"
    );
    let (s, v) = apply(
        &mut t,
        p,
        "fieldManager=bob",
        gadget(json!({"ports": [{"name": "dns", "protocol": "UDP", "port": 53}]})),
    );
    assert_eq!(s, 200, "{v}");
    assert_eq!(v["spec"]["ports"].as_array().unwrap().len(), 2);
    // The main resource resets status; /status resets spec and metadata.
    let (s, v) = apply(
        &mut t,
        p,
        "fieldManager=alice",
        json!({"apiVersion":"example.org/v1","kind":"Gadget","metadata":{"name":"g"},"spec":{"size":1,"labels":{},"ports":[{"name":"http","port":80}]},"status":{"ready":true}}),
    );
    assert_eq!((s, v.get("status")), (200, None), "{v}");
    let (s, v) = apply(
        &mut t,
        &format!("{p}/status"),
        "fieldManager=ctrl",
        json!({"apiVersion":"example.org/v1","kind":"Gadget","metadata":{"name":"g","labels":{"x":"y"}},"spec":{"size":9},"status":{"ready":true}}),
    );
    assert_eq!(s, 200, "{v}");
    assert_eq!(
        (
            &v["status"]["ready"],
            &v["spec"]["size"],
            v["metadata"].get("labels")
        ),
        (&json!(true), &json!(1), None)
    );
    let ctrl = managers(&v).into_iter().find(|e| e.0 == "ctrl").unwrap();
    assert_eq!(
        (ctrl.2.as_str(), &ctrl.3),
        ("status", &json!({"f:status": {"f:ready": {}}}))
    );
    // /scale writes `.spec.size`, and its manager owns that field.
    let (s, v) = t.patch(
        &format!("{p}/scale?fieldManager=hpa"),
        "application/merge-patch+json",
        json!({"spec": {"replicas": 3}}),
    );
    assert_eq!(s, 200, "{v}");
    let (_, v) = t.get(p);
    assert_eq!(v["spec"]["size"], 3);
    let hpa = managers(&v).into_iter().find(|e| e.0 == "hpa").unwrap();
    assert_eq!(
        (hpa.2.as_str(), &hpa.3),
        ("scale", &json!({"f:spec": {"f:size": {}}}))
    );
    let alice = managers(&v).into_iter().find(|e| e.0 == "alice").unwrap();
    assert!(alice.3["f:spec"].get("f:size").is_none(), "{}", alice.3);
}

#[test]
fn crds_install_with_server_side_apply() {
    // Helm 4 applies CRDs server-side; their schemas' `enum` items,
    // `default`s and `additionalProperties: true` are apiextensions' `JSON`
    // unions, any JSON value (cert-manager's CRDs, M3 step 4).
    let mut t = T::new();
    let crd = json!({"apiVersion": "apiextensions.k8s.io/v1", "kind": "CustomResourceDefinition",
        "metadata": {"name": "widgets.example.com"},
        "spec": {"group": "example.com", "scope": "Namespaced",
            "names": {"plural": "widgets", "singular": "widget", "kind": "Widget", "listKind": "WidgetList"},
            "versions": [{"name": "v1", "served": true, "storage": true, "subresources": {"status": {}},
                "schema": {"openAPIV3Schema": {
                "type": "object", "properties": {"spec": {"type": "object", "properties": {
                    "algorithm": {"type": "string", "enum": ["RSA", "ECDSA"], "default": "RSA"},
                    "size": {"type": "integer", "enum": [256, 384]},
                    "extra": {"type": "object", "additionalProperties": true}}}}}}}]}});
    let p = "/apis/apiextensions.k8s.io/v1/customresourcedefinitions/widgets.example.com?fieldManager=helm";
    let (s, v) = t.patch(p, "application/apply-patch+yaml", crd.clone());
    assert_eq!(s, 201, "{v}");
    let props =
        &v["spec"]["versions"][0]["schema"]["openAPIV3Schema"]["properties"]["spec"]["properties"];
    assert_eq!(props["algorithm"]["enum"], json!(["RSA", "ECDSA"]));
    // An empty struct is not an empty map: Go keeps `status: {}`, and
    // cert-manager writes its Certificates' readiness through /status.
    assert_eq!(
        v["spec"]["versions"][0]["subresources"],
        json!({"status": {}})
    );
    let w = "/apis/example.com/v1/namespaces/default/widgets";
    assert_eq!(t.post(w, json!({"metadata": {"name": "a"}})).0, 201);
    let (_, mut a) = t.get(&format!("{w}/a"));
    a["status"] = json!({"ready": true});
    assert_eq!(t.put(&format!("{w}/a/status"), a).0, 200);
    // Owned as scalars inside an atomic list, so a re-apply is a no-op.
    let (s, again) = t.patch(p, "application/apply-patch+yaml", crd);
    assert_eq!(s, 200, "{again}");
    assert_eq!(
        again["metadata"]["resourceVersion"],
        v["metadata"]["resourceVersion"]
    );
}

/// ADR 0034: API faults answer instead of the request, by verb, resource
/// and user agent; snapshots carry the schedule and its counters.
#[test]
fn api_faults() {
    let mut t = T::new();
    t.post(
        "/api/v1/namespaces/default/configmaps",
        json!({"metadata": {"name": "a"}}),
    );
    let schedule = json!({"apiVersion": "kubemu.dev/v1alpha1", "kind": "FaultSchedule", "generators": [
        {"fault": "api-error", "status": 429, "retryAfter": 3,
         "target": {"verbs": ["update"], "resources": ["configmaps"], "userAgent": "op*"}},
        {"fault": "api-error", "status": 409, "target": {"verbs": ["patch"], "names": ["a"]}},
        {"fault": "api-timeout", "delay": "2s", "target": {"verbs": ["delete"]}},
    ]});
    let s = t.api.parse_faults(&schedule).unwrap();
    t.api.faults("c").unwrap().apply(s);
    let path = "/api/v1/namespaces/default/configmaps/a";
    let (_, cm) = t.get(path);
    let put = |ua: &str| HttpRequest::new("PUT", path).json(&cm).with_user_agent(ua);
    let r = t.raw(put("operator/1.0"));
    assert_eq!(r.status, 429);
    assert_eq!(r.retry_after, Some(3));
    assert_eq!(r.value().unwrap()["reason"], "TooManyRequests");
    assert_eq!(
        t.raw(put("kubectl/v1.37")).status,
        200,
        "another user agent"
    );
    let (s, body) = t.patch(
        path,
        "application/merge-patch+json",
        json!({"data": {"x": "1"}}),
    );
    assert_eq!(s, 409);
    assert_eq!(body["details"]["name"], "a");
    let r = t.raw(HttpRequest::new("DELETE", path));
    assert_eq!((r.status, r.delay), (504, Some(Duration::from_secs(2))));
    assert_eq!(t.get(path).0, 200, "a timed-out delete did not run");

    // A fork starts with the schedule and its counters, and an empty log.
    assert_eq!(t.api.faults("c").unwrap().log().len(), 3);
    t.api.fork_cluster("c", "f").unwrap();
    let f = t.api.faults("f").unwrap();
    assert_eq!(f.log().len(), 0);
    let status = |api: &Api, c: &str| {
        api.faults(c).unwrap().describe().unwrap()["status"]["decisions"].clone()
    };
    assert_eq!(status(&t.api, "f"), status(&t.api, "c"));
    let r = t
        .api
        .handle("f", &HttpRequest::new("DELETE", path))
        .response();
    assert_eq!(r.status, 504);

    // Bad label selectors are refused when applied.
    let bad = json!({"scripted": [{"at": "1s", "fault": "pod-kill", "target": {"labelSelector": "a in (x"}}]});
    let e = t.api.parse_faults(&bad).unwrap_err();
    assert!(
        e.message.contains("scripted[0].target.labelSelector"),
        "{}",
        e.message
    );
}

#[test]
fn watch_faults() {
    let mut t = T::new();
    let cms = "/api/v1/namespaces/default/configmaps";
    let gone =
        json!({"generators": [{"fault": "watch-gone", "target": {"resources": ["configmaps"]}}]});
    t.api
        .faults("c")
        .unwrap()
        .apply(t.api.parse_faults(&gone).unwrap());
    let mut w = t.watch(&format!("{cms}?watch=1&resourceVersion=0"));
    assert!(
        t.api.watch_poll(&mut w).events.is_empty(),
        "nothing pending, no decision"
    );
    t.post(cms, json!({"metadata": {"name": "a"}}));
    let b = t.api.watch_poll(&mut w);
    assert!(b.closed);
    assert_eq!(b.events.len(), 1);
    assert_eq!(b.events[0]["type"], "ERROR");
    assert_eq!(b.events[0]["object"]["code"], 410);

    let drop =
        json!({"generators": [{"fault": "watch-drop", "target": {"resources": ["configmaps"]}}]});
    t.api
        .faults("c")
        .unwrap()
        .apply(t.api.parse_faults(&drop).unwrap());
    let mut w = t.watch(&format!("{cms}?watch=1&resourceVersion=0"));
    let b = t.api.watch_poll(&mut w);
    assert!(
        b.closed && b.events.is_empty(),
        "the one pending event: deliver < 1"
    );
    assert!(t.api.watch_poll(&mut w).closed, "and the stream stays over");

    let delay = json!({"generators": [{"fault": "watch-delay", "delay": "1s", "target": {"resources": ["pods"]}}]});
    t.api
        .faults("c")
        .unwrap()
        .apply(t.api.parse_faults(&delay).unwrap());
    let mut w = t.watch(&format!("{cms}?watch=1&resourceVersion=0"));
    let b = t.api.watch_poll(&mut w);
    assert_eq!(
        (b.events.len(), b.delay),
        (1, None),
        "configmaps are not targeted"
    );
    let log = t.api.faults("c").unwrap().log();
    let shown: Vec<String> = log.iter().map(|i| i.logged().to_string()).collect();
    assert_eq!(
        shown,
        [
            "watch watch configmaps default/ () #0: watch-gone",
            "watch watch configmaps default/ () #0: watch-drop deliver=0",
        ]
    );
}
