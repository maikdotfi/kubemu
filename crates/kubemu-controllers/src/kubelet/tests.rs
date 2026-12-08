use super::*;
use crate::Manager;
use kubemu_api::{Api, HttpRequest};
use kubemu_env_sim::SimEnv;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

const PODS: &str = "/api/v1/namespaces/default/pods";

struct Node {
    sim: SimEnv,
    api: Api,
    m: Manager,
}

impl Node {
    fn new(seed: u64, cidr: &str) -> Self {
        Self::of(SimEnv::new(seed), cidr)
    }

    fn of(sim: SimEnv, cidr: &str) -> Self {
        let mut api = Api::new(sim.env.clone());
        api.add_cluster("c");
        let k = Kubelet::sim(sim.env.clone(), "n1");
        let m = Manager::new(vec![
            Box::new(crate::serviceaccount::ServiceAccountController),
            Box::new(crate::rootca::RootCaPublisher),
            Box::new(crate::nodeipam::NodeIpamController::new(
                cidr.parse().unwrap(),
            )),
            Box::new(k),
        ]);
        Self { sim, api, m }
    }

    fn create(&mut self, name: &str, spec: Value, annotations: Value) {
        let mut spec = spec;
        spec["nodeName"] = json!("n1");
        let pod = json!({"metadata": {"name": name, "annotations": annotations}, "spec": spec});
        let s = self
            .api
            .handle("c", &HttpRequest::new("POST", PODS).json(&pod))
            .status();
        assert_eq!(s, 201, "create {name}");
    }

    fn get(&mut self, name: &str) -> Option<Value> {
        let r = self
            .api
            .handle("c", &HttpRequest::new("GET", &format!("{PODS}/{name}")))
            .response();
        (r.status == 200).then(|| r.value().unwrap())
    }

    fn pod(&mut self, name: &str) -> Value {
        self.get(name).unwrap_or_else(|| panic!("{name} is gone"))
    }

    fn delete(&mut self, name: &str) {
        let s = self
            .api
            .handle("c", &HttpRequest::new("DELETE", &format!("{PODS}/{name}")))
            .status();
        assert_eq!(s, 200);
    }

    fn secs(&self) -> f64 {
        self.sim.env.clock.now().0 as f64 / 1e9
    }

    /// Runs the kubelet for `d` of virtual time, jumping to its wakes,
    /// calling `each` after every round.
    fn run_with(&mut self, d: Duration, mut each: impl FnMut(&mut Self)) {
        let end = after(self.sim.env.clock.now(), d);
        loop {
            self.m.settle(&mut self.api, "c", 20);
            each(self);
            let now = self.sim.env.clock.now();
            let next = self
                .m
                .next_wake()
                .filter(|w| *w > now)
                .map_or(end, |w| w.min(end));
            if now >= end {
                return;
            }
            self.sim.clock.advance(next.saturating_since(now));
        }
    }

    fn run(&mut self, d: Duration) {
        self.run_with(d, |_| {});
    }
}

fn cond<'a>(p: &'a Value, t: &str) -> &'a Value {
    condition(&p["status"], t).unwrap_or(&Value::Null)
}

fn cs<'a>(p: &'a Value, key: &str, name: &str) -> &'a Value {
    p["status"][key]
        .as_array()
        .and_then(|a| a.iter().find(|c| c["name"] == name))
        .unwrap_or(&Value::Null)
}

const S: Duration = Duration::from_secs(1);

#[test]
fn registers_runs_and_finishes_pods() {
    let mut n = Node::new(3, "10.244.0.0/30");
    n.run(S);
    let node = n
        .api
        .handle("c", &HttpRequest::new("GET", "/api/v1/nodes/n1"))
        .response();
    assert_eq!(node.status, 200);

    let spec = json!({"containers": [{"name": "c", "image": "i",
        "resources": {"limits": {"cpu": "1", "memory": "1Gi"}}}]});
    n.create("p", spec.clone(), json!({}));
    n.run(2 * S);
    let p = n.pod("p");
    assert_eq!(p["status"]["phase"], "Running");
    // A /30 has one address left after the gateway.
    assert_eq!(p["status"]["podIP"], "10.244.0.2");
    assert_eq!(p["status"]["qosClass"], "Guaranteed");
    assert_eq!(cond(&p, "Ready")["status"], "True");
    let c = cs(&p, "containerStatuses", "c");
    assert_eq!(c["ready"], true);
    assert_eq!(c["started"], true);
    assert!(c["state"]["running"]["startedAt"].is_string());

    // The CIDR is full: a second pod waits for p's IP.
    n.create("q", spec, json!({}));
    n.run(3 * S);
    let q = n.pod("q");
    assert_eq!(q["status"]["phase"], "Pending");
    assert_eq!(q["status"]["podIP"], Value::Null);

    n.delete("p");
    assert!(n.get("p").is_some(), "graceful");
    n.run(S);
    assert!(n.get("p").is_none(), "removed once its containers stopped");
    n.run(3 * S);
    let q = n.pod("q");
    assert_eq!(q["status"]["phase"], "Running");
    assert_eq!(q["status"]["podIP"], "10.244.0.2", "p's IP is free again");
}

/// A clock whose wall reads take `slow` nanoseconds, as real ones seem to
/// in a long kubelet round.
#[derive(Debug)]
struct SlowWall {
    inner: Arc<kubemu_env_sim::SimClock>,
    slow: AtomicU64,
}

impl kubemu_env::Clock for SlowWall {
    fn now(&self) -> MonoTime {
        self.inner.now()
    }
    fn wall(&self) -> kubemu_env::WallTime {
        let slow = self.slow.load(Ordering::SeqCst);
        self.inner.advance(Duration::from_nanos(slow));
        self.inner.wall()
    }
}

#[test]
fn started_at_holds_while_the_clock_moves_during_a_round() {
    let mut sim = SimEnv::new(9);
    let clock = Arc::new(SlowWall {
        inner: Arc::clone(&sim.clock),
        slow: 0.into(),
    });
    sim.env.clock = clock.clone();
    let mut n = Node::of(sim, "10.244.0.0/24");
    n.create(
        "p",
        json!({"containers": [{"name": "c", "image": "i"}]}),
        json!({}),
    );
    n.run(3 * S);
    let started = |n: &mut Node| {
        cs(&n.pod("p"), "containerStatuses", "c")["state"]["running"]["startedAt"].clone()
    };
    let before = started(&mut n);
    assert!(before.is_string());
    // Rounds whose clock reads move time on: the container's start stays
    // where it was, so its status is not rewritten every round (#54).
    clock.slow.store(S.as_nanos() as u64, Ordering::SeqCst);
    for _ in 0..3 {
        n.m.step(&mut n.api, "c");
    }
    assert_eq!(started(&mut n), before);
}

#[test]
fn run_to_completion_pods_exit() {
    let mut n = Node::new(5, "10.244.0.0/24");
    for (name, policy, code) in [
        ("always", "Always", Some("1")),
        ("ok", "Never", None),
        ("bad", "Never", Some("3")),
        ("crash", "OnFailure", Some("1")),
    ] {
        let spec = json!({"restartPolicy": policy, "containers": [{"name": "c", "image": "i"}]});
        let ann = code.map_or(json!({}), |c| json!({SIM_EXIT_CODE: c}));
        n.create(name, spec, ann);
    }
    // Up to 1s to start, 1-5s to run.
    n.run(7 * S);
    let always = n.pod("always");
    assert_eq!(
        always["status"]["phase"], "Running",
        "Always pods never exit"
    );
    assert_eq!(cs(&always, "containerStatuses", "c")["restartCount"], 0);

    let ok = n.pod("ok");
    assert_eq!(ok["status"]["phase"], "Succeeded");
    let term = &cs(&ok, "containerStatuses", "c")["state"]["terminated"];
    assert_eq!(term["exitCode"], 0);
    assert_eq!(term["reason"], "Completed");
    assert_eq!(cond(&ok, "Ready")["status"], "False");
    assert_eq!(cond(&ok, "Ready")["reason"], "PodCompleted");

    let bad = n.pod("bad");
    assert_eq!(bad["status"]["phase"], "Failed");
    let term = &cs(&bad, "containerStatuses", "c")["state"]["terminated"];
    assert_eq!(term["exitCode"], 3);
    assert_eq!(term["reason"], "Error");

    let crash = n.pod("crash");
    assert_eq!(crash["status"]["phase"], "Running", "OnFailure restarts");
    let c = cs(&crash, "containerStatuses", "c");
    assert!(c["restartCount"].as_i64().unwrap() >= 1, "{c}");
    assert_eq!(c["lastState"]["terminated"]["exitCode"], 1);
}

/// Init containers run one at a time, a sidecar only has to start before
/// the next one, and app containers wait for all of them.
#[test]
fn init_containers_run_in_order() {
    let mut n = Node::new(11, "10.244.0.0/24");
    let spec = json!({
        "initContainers": [
            {"name": "a", "image": "i"},
            {"name": "side", "image": "i", "restartPolicy": "Always",
                "startupProbe": {"exec": {"command": ["true"]}, "initialDelaySeconds": 2, "periodSeconds": 1}},
            {"name": "b", "image": "i"},
        ],
        "containers": [{"name": "c", "image": "i"}],
    });
    n.create("p", spec, json!({}));
    let mut seen = Vec::new();
    n.run_with(10 * S, |n| {
        let p = n.pod("p");
        let state = |key, name| {
            let s = &cs(&p, key, name)["state"];
            ["waiting", "running", "terminated"]
                .into_iter()
                .find(|k| s[*k].is_object())
                .unwrap_or("none")
        };
        let now = (
            state("initContainerStatuses", "a"),
            state("initContainerStatuses", "side"),
            state("initContainerStatuses", "b"),
            state("containerStatuses", "c"),
        );
        if seen.last() != Some(&now) {
            seen.push(now);
        }
    });
    // Running states only ever appear in this order.
    for (a, side, b, c) in &seen {
        if *side != "waiting" {
            assert_eq!(*a, "terminated", "{seen:?}");
        }
        if *b != "waiting" {
            assert_eq!(*side, "running", "{seen:?}");
        }
        if *c != "waiting" {
            assert_eq!(*b, "terminated", "{seen:?}");
        }
    }
    assert_eq!(
        seen.last(),
        Some(&("terminated", "running", "terminated", "running"))
    );
    let p = n.pod("p");
    assert_eq!(p["status"]["phase"], "Running");
    assert_eq!(cond(&p, "Initialized")["status"], "True");
    assert_eq!(cond(&p, "Ready")["status"], "True");
    let side = cs(&p, "initContainerStatuses", "side");
    assert_eq!(side["started"], true);
    assert_eq!(side["ready"], true);
    // The sidecar's startup probe delayed `b` by its initial delay.
    let side_start = side["state"]["running"]["startedAt"].as_str().unwrap();
    let b_start = cs(&p, "initContainerStatuses", "b")["state"]["terminated"]["startedAt"]
        .as_str()
        .unwrap();
    let t = |s: &str| object::parse_rfc3339(s).unwrap();
    assert!(t(b_start) >= t(side_start) + 2, "{side_start} {b_start}");
}

#[test]
fn failed_init_container_fails_or_restarts() {
    let mut n = Node::new(12, "10.244.0.0/24");
    for policy in ["Never", "Always"] {
        let spec = json!({"restartPolicy": policy,
            "initContainers": [{"name": "init", "image": "i"}],
            "containers": [{"name": "c", "image": "i"}]});
        n.create(
            &policy.to_lowercase(),
            spec,
            json!({"kubemu.dev/sim-exit.init": "2"}),
        );
    }
    n.run(30 * S);
    let never = n.pod("never");
    assert_eq!(never["status"]["phase"], "Failed");
    assert_eq!(
        cs(&never, "initContainerStatuses", "init")["state"]["terminated"]["exitCode"],
        2
    );
    let always = n.pod("always");
    assert_eq!(always["status"]["phase"], "Pending");
    assert_eq!(cond(&always, "Initialized")["status"], "False");
    assert_eq!(
        cond(&always, "Initialized")["message"],
        "containers with incomplete status: [init]"
    );
    let init = cs(&always, "initContainerStatuses", "init");
    assert!(init["restartCount"].as_i64().unwrap() >= 2, "{init}");
    assert_eq!(
        cs(&always, "containerStatuses", "c")["state"]["waiting"]["reason"],
        "PodInitializing"
    );
}

/// CrashLoopBackOff as the kubelet's `flowcontrol.Backoff` gives it: the
/// first restart at once, then 10 s doubling, capped at 5 min.
#[test]
fn crash_loop_backs_off() {
    let mut n = Node::new(13, "10.244.0.0/24");
    let spec = json!({"containers": [{"name": "c", "image": "i"}]});
    n.create("p", spec, json!({"kubemu.dev/sim-exit.c": "1"}));
    let mut delays: Vec<u64> = Vec::new();
    let mut last_count = 0;
    let mut saw_backoff = None;
    n.run_with(Duration::from_secs(900), |n| {
        let p = n.pod("p");
        let c = cs(&p, "containerStatuses", "c").clone();
        if c["state"]["waiting"]["reason"] == "CrashLoopBackOff" && saw_backoff.is_none() {
            saw_backoff = Some(c["state"]["waiting"]["message"].clone());
        }
        let count = c["restartCount"].as_i64().unwrap_or(0);
        if count > last_count && c["state"]["running"].is_object() {
            last_count = count;
            let t = |v: &Value| object::parse_rfc3339(v.as_str().unwrap()).unwrap();
            let finished = t(&c["lastState"]["terminated"]["finishedAt"]);
            delays.push(t(&c["state"]["running"]["startedAt"]) - finished);
        }
        if c["restartCount"] != 0 {
            assert_eq!(
                p["status"]["phase"], "Running",
                "a crash-looping pod stays Running"
            );
        }
    });
    // Times are whole seconds, so each delay may read one second short.
    let want = [0, 10, 20, 40, 80, 160, 300];
    assert!(delays.len() >= want.len(), "{delays:?}");
    for (got, want) in delays.iter().zip(want) {
        assert!(*got == want || *got + 1 == want, "{delays:?}");
    }
    let msg = saw_backoff.expect("CrashLoopBackOff shown");
    assert!(
        msg.as_str()
            .unwrap()
            .starts_with("back-off 10s restarting failed container=c pod=p_default("),
        "{msg}"
    );
}

#[test]
fn probes_gate_readiness_and_restart_containers() {
    let mut n = Node::new(14, "10.244.0.0/24");
    let probe =
        json!({"httpGet": {"path": "/", "port": 80}, "periodSeconds": 2, "failureThreshold": 2});
    let spec = |p: &str| {
        let mut probe = probe.clone();
        if p == "readinessProbe" {
            probe["initialDelaySeconds"] = json!(5);
        }
        json!({"containers": [{"name": "c", "image": "i", p: probe}]})
    };
    n.create("late", spec("readinessProbe"), json!({}));
    n.create(
        "unready",
        spec("readinessProbe"),
        json!({SIM_FAIL_HANDLERS: "c:readiness"}),
    );
    n.create(
        "dead",
        spec("livenessProbe"),
        json!({SIM_FAIL_HANDLERS: "c:liveness"}),
    );
    n.create(
        "stuck",
        spec("startupProbe"),
        json!({SIM_FAIL_HANDLERS: "c:startup"}),
    );
    n.run(3 * S);
    let late = n.pod("late");
    assert_eq!(late["status"]["phase"], "Running");
    assert_eq!(
        cond(&late, "Ready")["status"],
        "False",
        "before its initial delay"
    );
    assert_eq!(cs(&late, "containerStatuses", "c")["started"], true);
    n.run(5 * S);
    assert_eq!(cond(&n.pod("late"), "Ready")["status"], "True");
    let unready = n.pod("unready");
    assert_eq!(cond(&unready, "Ready")["status"], "False");
    assert_eq!(
        cond(&unready, "ContainersReady")["message"],
        "containers with unready status: [c]"
    );
    assert_eq!(cs(&unready, "containerStatuses", "c")["restartCount"], 0);
    let stuck = n.pod("stuck");
    assert_eq!(cs(&stuck, "containerStatuses", "c")["started"], false);

    // Two failures 2 s apart, then SIGTERM.
    n.run(5 * S);
    for name in ["dead", "stuck"] {
        let c = cs(&n.pod(name), "containerStatuses", "c").clone();
        assert!(c["restartCount"].as_i64().unwrap() >= 1, "{name}: {c}");
        assert_eq!(c["lastState"]["terminated"]["exitCode"], 143, "{name}");
    }
}

#[test]
fn deletion_runs_pre_stop_within_the_grace_period() {
    let mut n = Node::new(15, "10.244.0.0/24");
    let spec = json!({"terminationGracePeriodSeconds": 10, "containers": [{"name": "c", "image": "i",
        "lifecycle": {"preStop": {"sleep": {"seconds": 3}}}}]});
    n.create("polite", spec.clone(), json!({}));
    n.create("stubborn", spec, json!({SIM_IGNORE_SIGTERM: "true"}));
    n.run(2 * S);
    n.delete("polite");
    n.delete("stubborn");
    let t0 = n.secs();
    let mut gone = BTreeMap::new();
    n.run_with(15 * S, |n| {
        for name in ["polite", "stubborn"] {
            if !gone.contains_key(name) && n.get(name).is_none() {
                gone.insert(name, n.secs() - t0);
            }
        }
    });
    // preStop sleeps 3 s; then SIGTERM ends `polite`, while `stubborn`
    // is killed when its 10 s run out.
    let polite = gone["polite"];
    let stubborn = gone["stubborn"];
    assert!((3.0..3.1).contains(&polite), "{gone:?}");
    assert!((10.0..10.1).contains(&stubborn), "{gone:?}");
}

#[test]
fn active_deadline_fails_the_pod() {
    let mut n = Node::new(16, "10.244.0.0/24");
    let spec = json!({"activeDeadlineSeconds": 5, "containers": [{"name": "c", "image": "i"}]});
    n.create("p", spec, json!({}));
    n.run(4 * S);
    assert_eq!(n.pod("p")["status"]["phase"], "Running");
    n.run(3 * S);
    let p = n.pod("p");
    assert_eq!(p["status"]["phase"], "Failed");
    assert_eq!(p["status"]["reason"], "DeadlineExceeded");
    assert_eq!(cond(&p, "Ready")["reason"], "PodCompleted");
}

/// A kubelet that never ran a pod (a fork's) restarts its containers as
/// after a node reboot: the restart count carries on, the phase holds.
#[test]
fn a_new_kubelet_restarts_running_pods() {
    let mut n = Node::new(17, "10.244.0.0/24");
    let spec = json!({"initContainers": [{"name": "init", "image": "i"}],
        "containers": [{"name": "c", "image": "i"}]});
    n.create("p", spec, json!({}));
    n.run(3 * S);
    let before = n.pod("p");
    assert_eq!(before["status"]["phase"], "Running");
    n.m = Manager::new(vec![
        Box::new(crate::serviceaccount::ServiceAccountController),
        Box::new(crate::rootca::RootCaPublisher),
        Box::new(crate::nodeipam::NodeIpamController::new(
            "10.244.0.0/24".parse().unwrap(),
        )),
        Box::new(Kubelet::sim(n.sim.env.clone(), "n1")),
    ]);
    n.run_with(3 * S, |n| {
        assert_eq!(n.pod("p")["status"]["phase"], "Running");
    });
    let after = n.pod("p");
    assert_eq!(after["status"]["podIP"], before["status"]["podIP"]);
    let c = cs(&after, "containerStatuses", "c");
    assert_eq!(c["restartCount"], 1);
    assert_eq!(c["lastState"]["terminated"]["reason"], "Unknown");
    assert!(c["state"]["running"].is_object());
    assert_eq!(
        cs(&after, "initContainerStatuses", "init")["state"],
        cs(&before, "initContainerStatuses", "init")["state"],
        "init containers are not rerun"
    );
}

#[test]
fn qos() {
    let p = |res: Value| json!({"spec": {"containers": [{"resources": res}]}});
    assert_eq!(qos_class(&p(json!({}))), "BestEffort");
    assert_eq!(
        qos_class(&p(json!({"requests": {"cpu": "1"}}))),
        "Burstable"
    );
    assert_eq!(
        qos_class(&p(json!({"limits": {"cpu": "1", "memory": "1"}}))),
        "Guaranteed"
    );
}

/// ADR 0020: a missing env key is a `CreateContainerConfigError` until it
/// appears; a missing Secret volume keeps the pod Pending without a sandbox; a
/// ConfigMap update reaches the executor's files; the token is mounted.
#[test]
fn config_refs_gate_containers_and_updates_reach_files() {
    let mut n = Node::new(5, "10.244.0.0/24");
    let exec = SimExecutor::new(n.sim.env.clone());
    let record = exec.record();
    n.m = Manager::new(vec![
        Box::new(crate::serviceaccount::ServiceAccountController),
        Box::new(crate::rootca::RootCaPublisher),
        Box::new(crate::nodeipam::NodeIpamController::new(
            "10.244.0.0/24".parse().unwrap(),
        )),
        Box::new(Kubelet::new(n.sim.env.clone(), "n1", Box::new(exec))),
    ]);
    n.run(S);
    let cms = "/api/v1/namespaces/default/configmaps";
    let post = |n: &mut Node, path: &str, body: Value| {
        let s = n
            .api
            .handle("c", &HttpRequest::new("POST", path).json(&body))
            .status();
        assert_eq!(s, 201, "{path}");
    };
    post(
        &mut n,
        cms,
        json!({"metadata": {"name": "cfg"}, "data": {"a": "1"}}),
    );
    let env_ref =
        json!({"name": "K", "valueFrom": {"configMapKeyRef": {"name": "cfg", "key": "k"}}});
    n.create(
        "env",
        json!({"containers": [{"name": "c", "image": "i", "env": [env_ref]}]}),
        json!({}),
    );
    n.create(
        "vol",
        json!({"containers": [{"name": "c", "image": "i",
                "volumeMounts": [{"name": "s", "mountPath": "/s"}, {"name": "cm", "mountPath": "/cm"}]}],
               "volumes": [{"name": "s", "secret": {"secretName": "sec"}},
                           {"name": "cm", "configMap": {"name": "cfg"}}]}),
        json!({}),
    );
    n.run(3 * S);
    let p = n.pod("env");
    let w = &cs(&p, "containerStatuses", "c")["state"]["waiting"];
    assert_eq!(w["reason"], "CreateContainerConfigError");
    assert_eq!(w["message"], "couldn't find key k in ConfigMap default/cfg");
    let v = n.pod("vol");
    assert_eq!(v["status"]["phase"], "Pending");
    assert!(cs(&v, "containerStatuses", "c")["state"]["running"].is_null());
    let vol_uid = object::uid(&v).unwrap().to_owned();
    assert!(!record.lock().volumes.contains_key(&vol_uid), "no sandbox");

    // The key and the Secret appear: both pods start.
    let mut cm = n
        .api
        .handle("c", &HttpRequest::new("GET", &format!("{cms}/cfg")))
        .response()
        .value()
        .unwrap();
    cm["data"]["k"] = json!("v1");
    let put = |n: &mut Node, cm: &Value| {
        let s = n
            .api
            .handle(
                "c",
                &HttpRequest::new("PUT", &format!("{cms}/cfg")).json(cm),
            )
            .status();
        assert_eq!(s, 200);
    };
    put(&mut n, &cm);
    post(
        &mut n,
        "/api/v1/namespaces/default/secrets",
        json!({"metadata": {"name": "sec"}, "stringData": {"pw": "x"}}),
    );
    n.run(3 * S);
    for name in ["env", "vol"] {
        assert_eq!(n.pod(name)["status"]["phase"], "Running", "{name}");
    }
    let env_uid = object::uid(&n.pod("env")).unwrap().to_owned();
    {
        let r = record.lock();
        assert_eq!(
            r.containers[&env_uid]["c"]["env"][0],
            json!({"name": "K", "value": "v1"})
        );
        let vs = &r.volumes[&vol_uid];
        assert_eq!(vs["s"].files["pw"].data, b"x");
        assert_eq!(vs["cm"].files["k"].data, b"v1");
        // Admission's kube-api-access volume carries token, CA, namespace.
        let api_access = vs
            .iter()
            .find(|(k, _)| k.starts_with("kube-api-access-"))
            .map(|(_, f)| f)
            .expect("token volume");
        let names: Vec<&str> = api_access.files.keys().map(String::as_str).collect();
        assert_eq!(names, ["ca.crt", "namespace", "token"]);
        let pki = n.api.pki("c").unwrap();
        assert_eq!(api_access.files["ca.crt"].data, pki.ca_pem().as_bytes());
        let jwt = String::from_utf8(api_access.files["token"].data.clone()).unwrap();
        let claims = token::claims(&jwt).unwrap();
        assert_eq!(claims["kubernetes.io"]["pod"]["uid"], vol_uid.as_str());
        // Signed with the cluster's key: it authenticates as the pod's SA.
        let now = n.api.env().clock.wall().0 / 1_000_000_000;
        let cs = n.api.store().cluster("c").unwrap();
        let (user, _) = token::authenticate(pki, cs, &jwt, &[], now).unwrap();
        assert_eq!(user.name, "system:serviceaccount:default:default");
        assert_eq!(
            user.extra["authentication.kubernetes.io/pod-uid"],
            std::slice::from_ref(&vol_uid)
        );
    }

    // An update reaches the running pod's files, not its env.
    cm["data"]["k"] = json!("v2");
    cm["metadata"]
        .as_object_mut()
        .unwrap()
        .remove("resourceVersion");
    put(&mut n, &cm);
    n.run(S);
    let r = record.lock();
    assert_eq!(r.volumes[&vol_uid]["cm"].files["k"].data, b"v2");
    assert_eq!(
        r.containers[&env_uid]["c"]["env"][0],
        json!({"name": "K", "value": "v1"})
    );
}

#[test]
fn pull_secrets_gate_private_images_and_failed_pulls_back_off() {
    let mut n = Node::new(5, "10.244.0.0/24");
    n.run(S);
    let image = format!("{SIM_PRIVATE_REGISTRY}/app:1");
    let spec = json!({"containers": [{"name": "c", "image": image}],
        "imagePullSecrets": [{"name": "gone"}, {"name": "opaque"}, {"name": "pull"}]});
    // An Opaque Secret with the right key does not count, as upstream.
    let cfg = |host: &str| {
        kubemu_api::base64::encode(
            format!(r#"{{"auths":{{"https://{host}/v1/":{{"auth":"YTpi"}}}}}}"#).as_bytes(),
        )
    };
    let secret = |name: &str, ty: &str, data: String| json!({"metadata": {"name": name}, "type": ty, "data": {".dockerconfigjson": data}});
    let post = |n: &mut Node, s: Value| {
        let r = HttpRequest::new("POST", "/api/v1/namespaces/default/secrets").json(&s);
        assert_eq!(n.api.handle("c", &r).status(), 201);
    };
    post(
        &mut n,
        secret("opaque", "Opaque", cfg(SIM_PRIVATE_REGISTRY)),
    );
    n.create("p", spec, json!({}));
    let mut seen = Vec::new();
    n.run_with(15 * S, |n| {
        let p = n.pod("p");
        let w = &cs(&p, "containerStatuses", "c")["state"]["waiting"];
        if let Some(r) = w["reason"].as_str()
            && seen.last().is_none_or(|(l, _)| l != r)
        {
            seen.push((r.to_owned(), n.secs()));
        }
    });
    let reasons: Vec<&str> = seen.iter().map(|(r, _)| r.as_str()).collect();
    // ErrImagePull, back-off, the retry 10 s later fails again.
    assert_eq!(
        reasons[..5],
        [
            "ContainerCreating",
            "ErrImagePull",
            "ImagePullBackOff",
            "ContainerCreating",
            "ErrImagePull"
        ],
        "{seen:?}"
    );
    let retry = seen[3].1 - seen[1].1;
    assert!((10.0..11.0).contains(&retry), "{seen:?}");
    let p = n.pod("p");
    assert_eq!(cs(&p, "containerStatuses", "c")["restartCount"], 0);

    // A secret for another registry does not help; one for this does,
    // at the next retry (20 s after the second failure).
    post(
        &mut n,
        secret("pull", "kubernetes.io/dockerconfigjson", cfg("ghcr.io")),
    );
    n.run(25 * S);
    assert_eq!(n.pod("p")["status"]["phase"], "Pending");
    let r = HttpRequest::new("DELETE", "/api/v1/namespaces/default/secrets/pull");
    assert_eq!(n.api.handle("c", &r).status(), 200);
    post(
        &mut n,
        secret(
            "pull",
            "kubernetes.io/dockerconfigjson",
            cfg(SIM_PRIVATE_REGISTRY),
        ),
    );
    n.run(80 * S);
    let p = n.pod("p");
    assert_eq!(p["status"]["phase"], "Running", "{}", p["status"]);
    assert_eq!(cs(&p, "containerStatuses", "c")["restartCount"], 0);
}

/// The pod's Events in store order: (reason, count, message), and their
/// names.
fn events_of(n: &mut Node, pod: &str) -> (Vec<(String, i64, String)>, Vec<String>) {
    let p = format!("/api/v1/namespaces/default/events?fieldSelector=involvedObject.name={pod}");
    let list = n.api.handle("c", &HttpRequest::new("GET", &p)).response();
    let items = list.value().unwrap()["items"].as_array().cloned().unwrap();
    let mut items: Vec<Value> = items;
    items.sort_by_key(|e| {
        e["metadata"]["resourceVersion"]
            .as_str()
            .unwrap()
            .parse::<u64>()
            .unwrap()
    });
    let rows = items
        .iter()
        .map(|e| {
            let r = e["reason"].as_str().unwrap().to_owned();
            (
                r,
                e["count"].as_i64().unwrap(),
                e["message"].as_str().unwrap().to_owned(),
            )
        })
        .collect();
    let names = items.iter().map(|e| object::name(e).to_owned()).collect();
    (rows, names)
}

/// The kubelet's Events, with upstream's reasons and messages, counted
/// up on one object per (reason, message) instead of flooding the store,
/// and the same for the same seed (ADR 0023).
#[test]
fn kubelet_events_aggregate_and_repeat_per_seed() {
    let run = || {
        let mut n = Node::new(21, "10.244.0.0/24");
        let spec = json!({"containers": [{"name": "c", "image": "i"}]});
        n.create("crash", spec, json!({"kubemu.dev/sim-exit.c": "1"}));
        let image = format!("{SIM_PRIVATE_REGISTRY}/app:1");
        n.create(
            "pull",
            json!({"containers": [{"name": "c", "image": image}]}),
            json!({}),
        );
        let probe =
            json!({"exec": {"command": ["true"]}, "periodSeconds": 2, "failureThreshold": 2});
        let spec = json!({"containers": [{"name": "c", "image": "i", "livenessProbe": probe}]});
        n.create("dead", spec, json!({SIM_FAIL_HANDLERS: "c:liveness"}));
        n.run(Duration::from_secs(600));
        n.delete("dead");
        n.run(5 * S);
        (
            events_of(&mut n, "crash"),
            events_of(&mut n, "pull"),
            n.get("dead").is_none(),
        )
    };
    let (crash, pull, dead_gone) = run();
    assert!(dead_gone);
    let count = |rows: &[(String, i64, String)], reason: &str, msg: &str| {
        rows.iter()
            .filter(|(r, _, m)| r == reason && m.starts_with(msg))
            .map(|(_, c, _)| *c)
            .collect::<Vec<_>>()
    };

    let rows = &crash.0;
    let backoff = count(
        rows,
        "BackOff",
        "Back-off restarting failed container c in pod crash_default(",
    );
    // Restarts at 0, 10, 20, 40, 80, 160, 300 s of back-off: one object,
    // one count per wait.
    assert_eq!(backoff.len(), 1, "{rows:?}");
    assert!(backoff[0] >= 5, "{rows:?}");
    let started = count(rows, "Started", "Container started");
    assert_eq!(started.len(), 1);
    assert!(started[0] >= 6, "{rows:?}");
    assert_eq!(count(rows, "Created", "Container created"), started);
    assert_eq!(
        count(
            rows,
            "Pulled",
            "Container image \"i\" already present on machine"
        ),
        started
    );
    assert!(
        rows.len() <= 4,
        "a crash loop is a handful of objects: {rows:?}"
    );

    let rows = &pull.0;
    let image = format!("{SIM_PRIVATE_REGISTRY}/app:1");
    let failures = count(rows, "Failed", &format!("Failed to pull image {image:?}: "));
    assert_eq!(failures.len(), 1, "{rows:?}");
    assert!(failures[0] >= 3, "{rows:?}");
    assert_eq!(
        count(rows, "Pulling", &format!("Pulling image {image:?}")),
        failures
    );
    assert_eq!(count(rows, "Failed", "Error: ErrImagePull"), failures);
    assert_eq!(
        count(
            rows,
            "BackOff",
            &format!("Back-off pulling image {image:?}")
        )
        .len(),
        1
    );
    assert_eq!(count(rows, "Failed", "Error: ImagePullBackOff").len(), 1);

    // Same seed, same Events, names included.
    assert_eq!(run().0, crash);
}

#[test]
fn probe_and_kill_events() {
    let mut n = Node::new(22, "10.244.0.0/24");
    let probe = json!({"exec": {"command": ["true"]}, "periodSeconds": 2, "failureThreshold": 2});
    let spec = json!({"containers": [{"name": "c", "image": "i", "livenessProbe": probe}]});
    n.create(
        "dead",
        spec.clone(),
        json!({SIM_FAIL_HANDLERS: "c:liveness"}),
    );
    n.create("live", spec, json!({}));
    n.run(8 * S);
    n.delete("live");
    n.run(5 * S);
    let has = |rows: &[(String, i64, String)], reason: &str, msg: &str| {
        rows.iter()
            .any(|(r, _, m)| r == reason && m.starts_with(msg))
    };
    let (rows, _) = events_of(&mut n, "dead");
    assert!(
        has(&rows, "Unhealthy", "Liveness probe failed: "),
        "{rows:?}"
    );
    let killed = "Container c failed liveness probe, will be restarted";
    assert!(has(&rows, "Killing", killed), "{rows:?}");
    let (rows, _) = events_of(&mut n, "live");
    assert!(has(&rows, "Killing", "Stopping container c"), "{rows:?}");
    assert!(!has(&rows, "Unhealthy", ""), "{rows:?}");
}

/// The sim, with `edit` applied to every observed container.
#[derive(Debug)]
struct Edited {
    sim: SimExecutor,
    edit: fn(&str, &mut ContainerRuntime),
}

impl Edited {
    /// A node whose kubelet runs on this executor.
    fn node(seed: u64, edit: fn(&str, &mut ContainerRuntime)) -> Node {
        let mut n = Node::new(seed, "10.244.0.0/24");
        let exec = Edited {
            sim: SimExecutor::new(n.sim.env.clone()),
            edit,
        };
        n.m = Manager::new(vec![
            Box::new(crate::serviceaccount::ServiceAccountController),
            Box::new(crate::rootca::RootCaPublisher),
            Box::new(crate::nodeipam::NodeIpamController::new(
                "10.244.0.0/24".parse().unwrap(),
            )),
            Box::new(Kubelet::new(n.sim.env.clone(), "n1", Box::new(exec))),
        ]);
        n
    }
}

impl WorkloadExecutor for Edited {
    fn create_sandbox(&mut self, pod: &Value, ip: &str, volumes: &Volumes) {
        self.sim.create_sandbox(pod, ip, volumes);
    }
    fn update_volume(&mut self, uid: &str, volume: &str, files: &executor::VolumeFiles) {
        self.sim.update_volume(uid, volume, files);
    }
    fn start_container(&mut self, uid: &str, c: &Value, attempt: u32, secrets: &[Vec<u8>]) {
        self.sim.start_container(uid, c, attempt, secrets);
    }
    fn stop_container(&mut self, uid: &str, name: &str, grace: Duration) {
        self.sim.stop_container(uid, name, grace);
    }
    fn run_handler(
        &mut self,
        uid: &str,
        c: &str,
        kind: HandlerKind,
        h: &Value,
        timeout: Duration,
    ) -> HandlerId {
        self.sim.run_handler(uid, c, kind, h, timeout)
    }
    fn remove_sandbox(&mut self, uid: &str) {
        self.sim.remove_sandbox(uid);
    }
    fn observe(&mut self, now: MonoTime) -> executor::RuntimeState {
        let mut s = self.sim.observe(now);
        for p in s.pods.values_mut() {
            for (name, c) in &mut p.containers {
                (self.edit)(name, c);
            }
        }
        s
    }
    fn next_change(&self) -> Option<MonoTime> {
        self.sim.next_change()
    }
}

/// Issue #29: a container whose image the executor downloaded gets
/// `Pulling` and upstream's `Successfully pulled`, not `already present`;
/// one whose image was present gets only `already present`.
#[test]
fn downloaded_image_events() {
    let mut n = Edited::node(29, |name, c| {
        if name == "fresh" {
            c.pull = Some(Pull {
                started_at: MonoTime(7),
                done: Some((MonoTime(7 + 61_234_567_891), 2_154_272)),
            });
        }
    });
    let spec =
        json!({"containers": [{"name": "fresh", "image": "a"}, {"name": "cached", "image": "b"}]});
    n.create("p", spec, json!({}));
    n.run(5 * S);
    let (rows, _) = events_of(&mut n, "p");
    let msgs: Vec<(&str, &str)> = rows
        .iter()
        .filter(|(r, _, _)| r.starts_with("Pull"))
        .map(|(r, c, m)| {
            assert_eq!(*c, 1, "{rows:?}");
            (r.as_str(), m.as_str())
        })
        .collect();
    assert_eq!(
        msgs,
        [
            ("Pulling", "Pulling image \"a\""),
            (
                "Pulled",
                "Successfully pulled image \"a\" in 1m1.234s (1m1.234s including waiting). Image size: 2154272 bytes."
            ),
            ("Pulled", "Container image \"b\" already present on machine"),
        ],
        "{rows:?}"
    );
}

/// Issue #53: a container the executor cannot configure (an unsupported
/// pod feature) gets upstream's `Failed` Event with the reason, once per
/// attempt, not only a waiting state.
#[test]
fn executor_config_error_is_an_event() {
    let mut n = Edited::node(53, |name, c| {
        if name == "reloader" {
            c.state = ContainerState::Waiting {
                reason: "CreateContainerConfigError".into(),
                message: "shareProcessNamespace is not supported by kubemu yet".into(),
            };
        }
    });
    let spec = json!({"containers": [{"name": "server", "image": "i"},
        {"name": "reloader", "image": "i"}]});
    n.create("p", spec, json!({}));
    n.run(30 * S);
    let p = n.pod("p");
    let w = &cs(&p, "containerStatuses", "reloader")["state"]["waiting"];
    assert_eq!(w["reason"], "CreateContainerConfigError");
    let (rows, _) = events_of(&mut n, "p");
    let failed: Vec<_> = rows.iter().filter(|(r, _, _)| r == "Failed").collect();
    assert_eq!(
        failed,
        [&(
            "Failed".to_owned(),
            1,
            "Error: shareProcessNamespace is not supported by kubemu yet".to_owned()
        )],
        "{rows:?}"
    );
}

/// ADR 0029: RuntimeDefault is not applied, and each container that asks
/// for it (its own profile first, then the pod's) gets a Warning saying so.
#[test]
fn runtime_default_seccomp_warns() {
    let mut n = Node::new(5, "10.244.0.0/24");
    let spec = json!({
    "securityContext": {"seccompProfile": {"type": "RuntimeDefault"}},
    "containers": [
        {"name": "inherits", "image": "i"},
        {"name": "opts-out", "image": "i",
            "securityContext": {"seccompProfile": {"type": "Unconfined"}}},
    ]});
    n.create("p", spec, json!({}));
    n.run(2 * S);
    assert_eq!(n.pod("p")["status"]["phase"], "Running");
    let p = "/api/v1/namespaces/default/events?fieldSelector=reason=SeccompNotApplied";
    let list = n.api.handle("c", &HttpRequest::new("GET", p)).response();
    let items = list.value().unwrap()["items"].as_array().cloned().unwrap();
    let on: Vec<(&str, &str)> = items
        .iter()
        .map(|e| {
            (
                e["involvedObject"]["fieldPath"].as_str().unwrap(),
                e["type"].as_str().unwrap(),
            )
        })
        .collect();
    assert_eq!(on, [("spec.containers{inherits}", "Warning")]);
}

/// ADR 0034: a scripted pod kill restarts only the targeted pod's
/// containers (exit 137); a node kill restarts every pod as after a
/// reboot. Each is logged and named in a warning Event.
#[test]
fn scripted_kills() {
    let mut n = Node::new(5, "10.244.0.0/24");
    let spec = json!({"containers": [{"name": "c", "image": "i"}]});
    n.create("db", spec.clone(), json!({}));
    n.create("web", spec, json!({}));
    let schedule = json!({"scripted": [
        {"at": "10s", "fault": "pod-kill", "target": {"name": "d*"}},
        {"at": "30s", "fault": "node-kill"},
    ]});
    let s = n.api.parse_faults(&schedule).unwrap();
    n.api.faults("c").unwrap().apply(s);
    n.run(5 * S);
    let restarts =
        |n: &mut Node, p: &str| cs(&n.pod(p), "containerStatuses", "c")["restartCount"].as_i64();
    assert_eq!(
        (restarts(&mut n, "db"), restarts(&mut n, "web")),
        (Some(0), Some(0))
    );
    n.run(10 * S);
    assert_eq!(
        (restarts(&mut n, "db"), restarts(&mut n, "web")),
        (Some(1), Some(0))
    );
    let db = n.pod("db");
    let last = &cs(&db, "containerStatuses", "c")["lastState"]["terminated"];
    assert_eq!(last["exitCode"], 137);
    n.run(20 * S);
    assert_eq!(
        (restarts(&mut n, "db"), restarts(&mut n, "web")),
        (Some(2), Some(1))
    );
    for p in ["db", "web"] {
        assert_eq!(n.pod(p)["status"]["phase"], "Running", "{p}");
    }
    let log: Vec<String> = n
        .api
        .faults("c")
        .unwrap()
        .log()
        .iter()
        .map(|i| i.logged().to_string())
        .collect();
    assert_eq!(
        log,
        ["pod default/db #0: pod-kill", "node n1 #0: node-kill"]
    );
    let (events, _) = events_of(&mut n, "web");
    assert!(
        events
            .iter()
            .any(|(r, _, m)| r == "FaultInjected" && m.contains("node-kill")),
        "{events:?}"
    );
}
