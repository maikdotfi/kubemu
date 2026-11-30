//! Property tests for the step 2 workload controllers: random sequences
//! of user actions against one cluster run by `kubemu up`'s controllers
//! (a `Manager` on a seeded `SimEnv`), with the rollout and scaling
//! guarantees upstream documents checked after every controller round
//! and once everything settles.

use std::collections::BTreeSet;
use std::time::Duration;

use kubemu_api::{Api, HttpRequest, object};
use kubemu_controllers::Manager;
use kubemu_env_sim::SimEnv;
use proptest::prelude::*;
use proptest::test_runner::RngSeed;
use serde_json::{Value, json};

const NS: &str = "/namespaces/default";
const DEPLOY: &str = "/apis/apps/v1/namespaces/default/deployments/web";
const RSS: &str = "/apis/apps/v1/namespaces/default/replicasets";
const PODS: &str = "/api/v1/namespaces/default/pods";

struct Cluster {
    sim: SimEnv,
    api: Api,
    m: Manager,
}

impl Cluster {
    fn new(seed: u64) -> Self {
        let sim = SimEnv::new(seed);
        let mut api = Api::new(sim.env.clone());
        api.add_cluster("c");
        let pod_cidr = api.network("c").expect("cluster exists").pod_cidr;
        let mut cs = kubemu_controllers::standard(&sim.env, "c", pod_cidr, "/kubemu-sim/volumes/c");
        cs.push(Box::new(kubemu_scheduler::Scheduler::new(sim.env.clone())));
        let mut c = Self {
            sim,
            api,
            m: Manager::new(cs),
        };
        c.settle(&mut |_| {});
        c
    }

    fn req(&mut self, method: &str, path: &str, body: Option<&Value>) -> (u16, Value) {
        let mut r = HttpRequest::new(method, path);
        if let Some(b) = body {
            r = r.json(b);
        }
        let resp = self.api.handle("c", &r).response();
        (resp.status, resp.value().unwrap_or(Value::Null))
    }

    fn get(&mut self, path: &str) -> Value {
        let (s, v) = self.req("GET", path, None);
        assert_eq!(s, 200, "GET {path}: {v}");
        v
    }

    fn items(&mut self, path: &str) -> Vec<Value> {
        self.get(path)["items"]
            .as_array()
            .cloned()
            .unwrap_or_default()
    }

    /// One round of every controller, then `check`; when the round did
    /// nothing, the clock jumps to the next requeue. Whether anything is
    /// left to do: a requeue within 10 minutes (the kubelet always has
    /// one, to refresh projected tokens every ~48 min, ADR 0020).
    fn round(&mut self, check: &mut dyn FnMut(&mut Self)) -> bool {
        let r = self.m.step(&mut self.api, "c");
        check(self);
        if r.succeeded > 0 {
            return true;
        }
        let now = self.sim.env.clock.now().0;
        match r.next_wake.filter(|w| w.0 <= now + 600_000_000_000) {
            Some(w) => {
                self.sim
                    .clock
                    .advance(Duration::from_nanos(w.0.saturating_sub(now).max(1)));
                true
            }
            None => false,
        }
    }

    fn settle(&mut self, check: &mut dyn FnMut(&mut Self)) {
        for _ in 0..2000 {
            if !self.round(check) {
                return;
            }
        }
        panic!("controllers did not settle");
    }
}

fn controlled_by(obj: &Value, owner: &Value) -> bool {
    object::owner_refs(obj)
        .iter()
        .any(|r| r["controller"] == true && r["uid"] == owner["metadata"]["uid"])
}

fn is_terminal(pod: &Value) -> bool {
    matches!(
        pod["status"]["phase"].as_str(),
        Some("Succeeded" | "Failed")
    )
}

fn is_ready(pod: &Value) -> bool {
    pod["status"]["conditions"].as_array().is_some_and(|cs| {
        cs.iter()
            .any(|c| c["type"] == "Ready" && c["status"] == "True")
    })
}

fn replicas(obj: &Value) -> i64 {
    obj["spec"]["replicas"].as_i64().unwrap_or(1)
}

fn image(template: &Value) -> &str {
    template["spec"]["containers"][0]["image"]
        .as_str()
        .unwrap_or("")
}

/// `intstr.GetScaledValueFromIntOrPercent`.
fn scaled(v: &Value, total: i64, round_up: bool) -> i64 {
    match v.as_str() {
        Some(p) => {
            let x = p.trim_end_matches('%').parse::<i64>().unwrap() * total;
            if round_up { (x + 99) / 100 } else { x / 100 }
        }
        None => v.as_i64().unwrap_or(0),
    }
}

/// `maxSurge` and `maxUnavailable` resolved against `spec.replicas`.
fn fenceposts(d: &Value) -> (i64, i64) {
    if d["spec"]["strategy"]["type"] == "Recreate" {
        return (0, replicas(d));
    }
    let ru = &d["spec"]["strategy"]["rollingUpdate"];
    let n = replicas(d);
    let surge = scaled(&ru["maxSurge"], n, true);
    let unavailable = scaled(&ru["maxUnavailable"], n, false);
    if surge == 0 && unavailable == 0 {
        (0, 1.min(n))
    } else {
        (surge, unavailable.min(n))
    }
}

#[derive(Clone, Debug)]
enum Op {
    /// A new pod template (one of a few images).
    Roll(u8),
    /// `PUT .../scale`.
    Scale(i64),
    /// A pod dies (deleted from outside), the `n`th by name.
    Kill(usize),
    Pause(bool),
    /// Some controller rounds, then the user acts mid-rollout.
    Rounds(u8),
    Settle,
}

fn op() -> impl Strategy<Value = Op> {
    prop_oneof![
        3 => (0..3u8).prop_map(Op::Roll),
        2 => (0..7i64).prop_map(Op::Scale),
        1 => any::<usize>().prop_map(Op::Kill),
        1 => any::<bool>().prop_map(Op::Pause),
        3 => (1..6u8).prop_map(Op::Rounds),
        1 => Just(Op::Settle),
    ]
}

fn int_or_percent() -> impl Strategy<Value = Value> {
    prop_oneof![
        (0..3i64).prop_map(|n| json!(n)),
        prop::sample::select(vec!["0%", "25%", "50%", "100%"]).prop_map(|p| json!(p)),
    ]
}

fn strategy() -> impl Strategy<Value = Value> {
    prop_oneof![
        1 => Just(json!({"type": "Recreate"})),
        3 => (int_or_percent(), int_or_percent()).prop_map(|(s, u)| json!({
            "type": "RollingUpdate",
            "rollingUpdate": {"maxSurge": s, "maxUnavailable": u},
        })),
    ]
}

/// What the Deployment's ReplicaSets and pods look like now.
struct Snapshot {
    d: Value,
    rss: Vec<Value>,
    /// The Deployment's ReplicaSets' pods that are not finished.
    pods: Vec<Value>,
}

impl Snapshot {
    fn take(c: &mut Cluster) -> Self {
        let d = c.get(DEPLOY);
        let rss: Vec<Value> = c
            .items(RSS)
            .into_iter()
            .filter(|r| controlled_by(r, &d))
            .collect();
        let pods = c
            .items(PODS)
            .into_iter()
            .filter(|p| !is_terminal(p) && rss.iter().any(|r| controlled_by(p, r)))
            .collect();
        Self { d, rss, pods }
    }

    fn observed(&self) -> bool {
        self.d["status"]["observedGeneration"] == self.d["metadata"]["generation"]
    }

    fn live(&self) -> impl Iterator<Item = &Value> {
        self.pods.iter().filter(|p| !object::is_deleting(p))
    }
}

/// After every round: once the controller has seen the current spec, a
/// rolling update stays within `replicas + maxSurge` ReplicaSet replicas
/// and live pods, and keeps `replicas - maxUnavailable` pods ready if it
/// started from a settled, fully ready state; a Recreate never runs pods
/// of two templates at once.
fn check_round(c: &mut Cluster, ready_floor: Option<i64>) {
    let s = Snapshot::take(c);
    let recreate = s.d["spec"]["strategy"]["type"] == "Recreate";
    if recreate {
        let images: BTreeSet<&str> = s.pods.iter().map(image).collect();
        assert!(
            images.len() <= 1,
            "Recreate runs old and new pods together: {images:?}"
        );
    }
    if !s.observed() {
        return;
    }
    let (surge, _) = fenceposts(&s.d);
    let ceiling = replicas(&s.d) + surge;
    let total: i64 = s.rss.iter().map(replicas).sum();
    assert!(
        total <= ceiling,
        "ReplicaSets want {total} > {ceiling} replicas: {:?}",
        s.rss
            .iter()
            .map(|r| (object::name(r), replicas(r)))
            .collect::<Vec<_>>()
    );
    let live = s.live().count() as i64;
    assert!(live <= ceiling, "{live} live pods > {ceiling}");
    if let Some(floor) = ready_floor {
        let ready = s.live().filter(|p| is_ready(p)).count() as i64;
        assert!(ready >= floor, "only {ready} ready pods, want >= {floor}");
    }
}

/// Once settled: every ReplicaSet runs exactly its replicas; unpaused,
/// the rollout is complete (the ReplicaSet of the current template has
/// all replicas, ready and reported, the others none, and at most
/// `revisionHistoryLimit` of them are kept).
fn check_settled(c: &mut Cluster) {
    let s = Snapshot::take(c);
    for rs in &s.rss {
        let n = s.live().filter(|p| controlled_by(p, rs)).count() as i64;
        assert_eq!(n, replicas(rs), "{} runs {n} pods", object::name(rs));
        assert_eq!(rs["status"]["replicas"], replicas(rs), "{}", rs["status"]);
    }
    if s.d["spec"]["paused"] == true {
        return;
    }
    let want = replicas(&s.d);
    let st = &s.d["status"];
    assert!(s.observed(), "{st}");
    for f in [
        "replicas",
        "updatedReplicas",
        "readyReplicas",
        "availableReplicas",
    ] {
        assert_eq!(st[f].as_i64().unwrap_or(0), want, "status.{f}: {st}");
    }
    let current = image(&s.d["spec"]["template"]);
    let (new, old): (Vec<&Value>, Vec<&Value>) = s
        .rss
        .iter()
        .partition(|r| image(&r["spec"]["template"]) == current);
    assert_eq!(new.len(), 1, "one ReplicaSet per template");
    assert_eq!(replicas(new[0]), want);
    assert!(old.iter().all(|r| replicas(r) == 0), "old ReplicaSets run");
    let limit = s.d["spec"]["revisionHistoryLimit"].as_u64().unwrap_or(10) as usize;
    assert!(
        old.len() <= limit,
        "{} old ReplicaSets > {limit}",
        old.len()
    );
    assert!(s.live().all(|p| image(p) == current));
}

fn run_deployment(seed: u64, initial: i64, strat: Value, min_ready: i64, history: u64, ops: &[Op]) {
    let mut c = Cluster::new(seed);
    let body = json!({"metadata": {"name": "web"}, "spec": {
        "replicas": initial,
        "minReadySeconds": min_ready,
        "revisionHistoryLimit": history,
        "strategy": strat,
        "selector": {"matchLabels": {"app": "web"}},
        "template": {"metadata": {"labels": {"app": "web"}},
            "spec": {"containers": [{"name": "c", "image": "app:0"}]}},
    }});
    let (s, v) = c.req(
        "POST",
        &format!("/apis/apps/v1{NS}/deployments"),
        Some(&body),
    );
    if s == 422 {
        // maxSurge and maxUnavailable both 0.
        return;
    }
    assert_eq!(s, 201, "{v}");
    c.settle(&mut |c| check_round(c, None));
    check_settled(&mut c);

    // The ready floor holds while the rollout started from a settled
    // state and nothing since took pods away from outside or changed the
    // replica count.
    let mut steady = true;
    for op in ops {
        let floor = |c: &mut Cluster| {
            let d = c.get(DEPLOY);
            replicas(&d) - fenceposts(&d).1
        };
        match op {
            Op::Roll(i) => {
                let mut d = c.get(DEPLOY);
                d["spec"]["template"]["spec"]["containers"][0]["image"] = json!(format!("app:{i}"));
                let (s, v) = c.req("PUT", DEPLOY, Some(&d));
                assert_eq!(s, 200, "{v}");
            }
            Op::Scale(n) => {
                let body = json!({"apiVersion": "autoscaling/v1", "kind": "Scale",
                    "metadata": {"name": "web", "namespace": "default"}, "spec": {"replicas": n}});
                let (s, v) = c.req("PUT", &format!("{DEPLOY}/scale"), Some(&body));
                assert_eq!(s, 200, "{v}");
                steady = false;
            }
            Op::Kill(i) => {
                let pods = Snapshot::take(&mut c).pods;
                if !pods.is_empty() {
                    let p = &pods[i % pods.len()];
                    let (s, v) = c.req("DELETE", &format!("{PODS}/{}", object::name(p)), None);
                    assert_eq!(s, 200, "{v}");
                    steady = false;
                }
            }
            Op::Pause(p) => {
                let mut d = c.get(DEPLOY);
                d["spec"]["paused"] = json!(p);
                let (s, v) = c.req("PUT", DEPLOY, Some(&d));
                assert_eq!(s, 200, "{v}");
            }
            Op::Rounds(n) => {
                for _ in 0..*n {
                    let f = steady.then(|| floor(&mut c));
                    c.round(&mut |c| check_round(c, f));
                }
            }
            Op::Settle => {
                let f = steady.then(|| floor(&mut c));
                c.settle(&mut |c| check_round(c, f));
                check_settled(&mut c);
                steady = true;
            }
        }
    }
    let mut d = c.get(DEPLOY);
    d["spec"]["paused"] = json!(false);
    let (s, v) = c.req("PUT", DEPLOY, Some(&d));
    assert_eq!(s, 200, "{v}");
    c.settle(&mut |c| check_round(c, None));
    check_settled(&mut c);
}

#[derive(Clone, Debug)]
enum RsOp {
    Scale(i64),
    Kill(usize),
    /// A bare pod the ReplicaSet selects: adopted, then counted.
    Orphan,
    /// A pod's labels change so the ReplicaSet no longer selects it:
    /// released and replaced.
    Relabel(usize),
    Rounds(u8),
    Settle,
}

fn rs_op() -> impl Strategy<Value = RsOp> {
    prop_oneof![
        2 => (0..6i64).prop_map(RsOp::Scale),
        1 => any::<usize>().prop_map(RsOp::Kill),
        1 => Just(RsOp::Orphan),
        1 => any::<usize>().prop_map(RsOp::Relabel),
        2 => (1..4u8).prop_map(RsOp::Rounds),
        1 => Just(RsOp::Settle),
    ]
}

fn run_replicaset(seed: u64, initial: i64, ops: &[RsOp]) {
    let rs_path = format!("{RSS}/web");
    let mut c = Cluster::new(seed);
    let template = json!({"metadata": {"labels": {"app": "web"}},
        "spec": {"containers": [{"name": "c", "image": "app:0"}]}});
    let body = json!({"metadata": {"name": "web"}, "spec": {
        "replicas": initial,
        "selector": {"matchLabels": {"app": "web"}},
        "template": template,
    }});
    let (s, v) = c.req("POST", RSS, Some(&body));
    assert_eq!(s, 201, "{v}");
    let mut orphans = 0;
    let selected = |c: &mut Cluster| -> Vec<Value> {
        c.items(&format!("{PODS}?labelSelector=app%3Dweb"))
            .into_iter()
            .filter(|p| !object::is_deleting(p) && !is_terminal(p))
            .collect()
    };
    // Each round reads a view taken after the last round's writes, so
    // after every round the ReplicaSet has adopted every live pod it
    // selects and created or deleted pods to have exactly its replicas.
    // (Its status counts the pods it saw, so it lags a round, as
    // upstream's does.)
    let check_round = |c: &mut Cluster| {
        let rs = c.get(&rs_path);
        let pods = selected(c);
        let names: Vec<&str> = pods.iter().map(object::name).collect();
        assert!(
            pods.iter().all(|p| controlled_by(p, &rs)),
            "unadopted pods: {names:?}"
        );
        assert_eq!(pods.len() as i64, replicas(&rs), "live pods: {names:?}");
    };
    for op in ops {
        match op {
            RsOp::Scale(n) => {
                let body = json!({"apiVersion": "autoscaling/v1", "kind": "Scale",
                    "metadata": {"name": "web", "namespace": "default"}, "spec": {"replicas": n}});
                let (s, v) = c.req("PUT", &format!("{rs_path}/scale"), Some(&body));
                assert_eq!(s, 200, "{v}");
            }
            RsOp::Kill(i) | RsOp::Relabel(i) => {
                let pods = selected(&mut c);
                if pods.is_empty() {
                    continue;
                }
                let path = format!("{PODS}/{}", object::name(&pods[i % pods.len()]));
                let (s, v) = if matches!(op, RsOp::Kill(_)) {
                    c.req("DELETE", &path, None)
                } else {
                    let mut p = c.get(&path);
                    p["metadata"]["labels"]["app"] = json!("released");
                    c.req("PUT", &path, Some(&p))
                };
                assert_eq!(s, 200, "{v}");
            }
            RsOp::Orphan => {
                orphans += 1;
                let mut p = template.clone();
                p["metadata"]["name"] = json!(format!("orphan-{orphans}"));
                let (s, v) = c.req("POST", PODS, Some(&p));
                assert_eq!(s, 201, "{v}");
            }
            RsOp::Rounds(n) => {
                for _ in 0..*n {
                    c.round(&mut |c| check_round(c));
                }
            }
            RsOp::Settle => c.settle(&mut |c| check_round(c)),
        }
    }
    c.settle(&mut |c| check_round(c));
    let rs = c.get(&rs_path);
    let pods = selected(&mut c);
    assert_eq!(pods.len() as i64, replicas(&rs), "selected pods");
    assert!(pods.iter().all(|p| controlled_by(p, &rs) && is_ready(p)));
    let st = &rs["status"];
    assert_eq!(
        st["observedGeneration"], rs["metadata"]["generation"],
        "{st}"
    );
    for f in [
        "replicas",
        "fullyLabeledReplicas",
        "readyReplicas",
        "availableReplicas",
    ] {
        assert_eq!(
            st[f].as_i64().unwrap_or(0),
            replicas(&rs),
            "status.{f}: {st}"
        );
    }
    // Released pods are let go, not deleted.
    for p in c.items(&format!("{PODS}?labelSelector=app%3Dreleased")) {
        assert!(!controlled_by(&p, &rs), "{} still owned", object::name(&p));
    }
}

const SETS: &str = "/apis/apps/v1/namespaces/default/statefulsets";
const SET: &str = "/apis/apps/v1/namespaces/default/statefulsets/db";

#[derive(Clone, Debug)]
enum SetOp {
    Roll(u8),
    Scale(i64),
    Kill(usize),
    Partition(i64),
    Rounds(u8),
    Settle,
}

fn set_op() -> impl Strategy<Value = SetOp> {
    prop_oneof![
        2 => (0..3u8).prop_map(SetOp::Roll),
        2 => (0..5i64).prop_map(SetOp::Scale),
        1 => any::<usize>().prop_map(SetOp::Kill),
        1 => (0..4i64).prop_map(SetOp::Partition),
        3 => (1..6u8).prop_map(SetOp::Rounds),
        1 => Just(SetOp::Settle),
    ]
}

/// The set's pods by ordinal.
fn set_pods(c: &mut Cluster) -> (Value, std::collections::BTreeMap<i64, Value>) {
    let set = c.get(SET);
    let pods = c
        .items(PODS)
        .into_iter()
        .filter(|p| controlled_by(p, &set))
        .map(|p| {
            let ord = object::name(&p)
                .strip_prefix("db-")
                .and_then(|o| o.parse().ok())
                .expect("pods are named db-<ordinal>");
            (ord, p)
        })
        .collect();
    (set, pods)
}

fn healthy(pod: &Value) -> bool {
    !object::is_deleting(pod) && pod["status"]["phase"] == "Running" && is_ready(pod)
}

/// Healthy, and Ready for the set's `minReadySeconds` at Unix second `now`.
fn available(pod: &Value, set: &Value, now: u64) -> bool {
    let min_ready = set["spec"]["minReadySeconds"].as_u64().unwrap_or(0);
    let since = pod["status"]["conditions"]
        .as_array()
        .and_then(|cs| cs.iter().find(|c| c["type"] == "Ready"))
        .and_then(|c| c["lastTransitionTime"].as_str())
        .and_then(object::parse_rfc3339);
    healthy(pod) && (min_ready == 0 || since.is_some_and(|t| t + min_ready <= now))
}

/// What one round may do to a set's pods (upstream's StatefulSet
/// guarantees): with OrderedReady it creates at most one pod, and only
/// once every lower ordinal is Running and Ready; it deletes a pod past
/// `replicas` only when that pod is the highest and nothing else is
/// terminating. A rolling update deletes at most `maxUnavailable` pods,
/// none below `partition` and none already at the update revision.
fn check_set_round(
    before: &(Value, std::collections::BTreeMap<i64, Value>),
    after: &(Value, std::collections::BTreeMap<i64, Value>),
    now: u64,
) {
    // Controllers run in order within a round, so the StatefulSet
    // controller sees what the kubelet did earlier in the same round:
    // compare against the pods and status after it.
    let (set, old) = before;
    let (set_after, new) = after;
    let uid = |p: &Value| p["metadata"]["uid"].clone();
    let created: Vec<i64> = new
        .iter()
        .filter(|(o, p)| old.get(o).is_none_or(|q| uid(q) != uid(p)))
        .map(|(o, _)| *o)
        .collect();
    let deleted: Vec<i64> = old
        .iter()
        .filter(|(o, p)| {
            !object::is_deleting(p)
                && new
                    .get(o)
                    .is_none_or(|q| uid(q) != uid(p) || object::is_deleting(q))
        })
        .map(|(o, _)| *o)
        .collect();
    let start = set["spec"]["ordinals"]["start"].as_i64().unwrap_or(0);
    let n = replicas(set);
    if set["spec"]["podManagementPolicy"] != "Parallel" {
        assert!(
            created.len() <= 1,
            "OrderedReady created {created:?} at once"
        );
        for k in &created {
            for lower in start..*k {
                assert!(
                    new.get(&lower).is_some_and(healthy),
                    "created db-{k} before db-{lower} was Running and Ready"
                );
            }
        }
        for k in deleted.iter().filter(|k| **k >= start + n) {
            for (o, p) in new.iter().filter(|(o, _)| *o != k) {
                assert!(*o < *k, "scaled down db-{k} before db-{o}");
                assert!(
                    !object::is_deleting(p),
                    "scaled down db-{k} while db-{o} terminates"
                );
            }
        }
    }
    let rolled: Vec<i64> = deleted
        .iter()
        .copied()
        .filter(|k| (start..start + n).contains(k))
        .collect();
    if set["spec"]["updateStrategy"]["type"] == "RollingUpdate" && !rolled.is_empty() {
        let ru = &set["spec"]["updateStrategy"]["rollingUpdate"];
        let max = match &ru["maxUnavailable"] {
            Value::Null => 1,
            v => scaled(v, n, false).max(1),
        };
        let partition = ru["partition"].as_i64().unwrap_or(0);
        let update = set_after["status"]["updateRevision"].as_str();
        // Parallel also replaces every old pod that is already
        // unavailable; only available ones count against the budget.
        let counted = rolled
            .iter()
            .filter(|k| {
                set["spec"]["podManagementPolicy"] != "Parallel" || available(&old[k], set, now)
            })
            .count();
        assert!(counted as i64 <= max, "rolled {rolled:?} > {max} at once");
        for k in &rolled {
            assert!(*k >= start + partition, "rolled db-{k} below the partition");
            let rev = old[k]["metadata"]["labels"]["controller-revision-hash"].as_str();
            assert!(
                update.is_none_or(|u| !u.ends_with(rev.unwrap_or("-"))),
                "rolled db-{k}, already at the update revision"
            );
        }
    }
}

/// Once settled: exactly the ordinals `start..start + replicas`, all
/// Running and Ready, at the update revision from the partition up (all
/// of them without a partition, which completes the update), and the
/// status says so.
fn check_set_settled(c: &mut Cluster) {
    let (set, pods) = set_pods(c);
    let start = set["spec"]["ordinals"]["start"].as_i64().unwrap_or(0);
    let n = replicas(&set);
    let ords: Vec<i64> = pods.keys().copied().collect();
    assert_eq!(ords, (start..start + n).collect::<Vec<_>>(), "ordinals");
    assert!(pods.values().all(healthy), "pods not Running and Ready");
    let st = &set["status"];
    assert_eq!(
        st["observedGeneration"], set["metadata"]["generation"],
        "{st}"
    );
    for f in ["replicas", "readyReplicas", "availableReplicas"] {
        assert_eq!(st[f].as_i64().unwrap_or(0), n, "status.{f}: {st}");
    }
    if set["spec"]["updateStrategy"]["type"] != "RollingUpdate" {
        return;
    }
    let update = st["updateRevision"].as_str().unwrap_or("");
    let partition = set["spec"]["updateStrategy"]["rollingUpdate"]["partition"]
        .as_i64()
        .unwrap_or(0);
    for (k, p) in &pods {
        let rev = p["metadata"]["labels"]["controller-revision-hash"].as_str();
        if *k >= start + partition {
            assert_eq!(rev, Some(update), "db-{k} not updated: {st}");
        }
    }
    if partition == 0 {
        assert_eq!(st["currentRevision"], update, "update not complete: {st}");
        assert_eq!(st["currentReplicas"].as_i64().unwrap_or(0), n, "{st}");
        assert_eq!(st["updatedReplicas"].as_i64().unwrap_or(0), n, "{st}");
    }
}

#[allow(clippy::too_many_arguments)]
fn run_statefulset(
    seed: u64,
    initial: i64,
    start: i64,
    parallel: bool,
    strategy: Value,
    min_ready: i64,
    ops: &[SetOp],
) {
    let mut c = Cluster::new(seed);
    let body = json!({"metadata": {"name": "db"}, "spec": {
        "replicas": initial,
        "ordinals": {"start": start},
        "minReadySeconds": min_ready,
        "podManagementPolicy": if parallel { "Parallel" } else { "OrderedReady" },
        "updateStrategy": strategy,
        "serviceName": "db",
        "selector": {"matchLabels": {"app": "db"}},
        "template": {"metadata": {"labels": {"app": "db"}},
            "spec": {"containers": [{"name": "c", "image": "app:0"}]}},
    }});
    let (s, v) = c.req("POST", SETS, Some(&body));
    assert_eq!(s, 201, "{v}");
    let rounds = |c: &mut Cluster, n: Option<u8>| {
        let mut before = set_pods(c);
        let mut check = |c: &mut Cluster| {
            let after = set_pods(c);
            let now = c.sim.env.clock.wall().0 / 1_000_000_000;
            check_set_round(&before, &after, now);
            before = after;
        };
        match n {
            Some(n) => {
                for _ in 0..n {
                    c.round(&mut check);
                }
            }
            None => c.settle(&mut check),
        }
    };
    rounds(&mut c, None);
    check_set_settled(&mut c);
    for op in ops {
        let edit = |c: &mut Cluster, f: &dyn Fn(&mut Value)| {
            let mut set = c.get(SET);
            f(&mut set);
            let (s, v) = c.req("PUT", SET, Some(&set));
            assert_eq!(s, 200, "{v}");
        };
        match op {
            SetOp::Roll(i) => edit(&mut c, &|s| {
                s["spec"]["template"]["spec"]["containers"][0]["image"] = json!(format!("app:{i}"));
            }),
            SetOp::Scale(n) => edit(&mut c, &|s| s["spec"]["replicas"] = json!(n)),
            SetOp::Partition(p) => {
                let set = c.get(SET);
                if set["spec"]["updateStrategy"]["type"] == "RollingUpdate" {
                    edit(&mut c, &|s| {
                        s["spec"]["updateStrategy"]["rollingUpdate"]["partition"] = json!(p);
                    });
                }
            }
            SetOp::Kill(i) => {
                let (_, pods) = set_pods(&mut c);
                let live: Vec<&Value> = pods.values().filter(|p| !object::is_deleting(p)).collect();
                if !live.is_empty() {
                    let name = object::name(live[i % live.len()]).to_owned();
                    let (s, v) = c.req("DELETE", &format!("{PODS}/{name}"), None);
                    assert_eq!(s, 200, "{v}");
                }
            }
            SetOp::Rounds(n) => rounds(&mut c, Some(*n)),
            SetOp::Settle => {
                rounds(&mut c, None);
                check_set_settled(&mut c);
            }
        }
    }
    edit_partition_zero(&mut c);
    rounds(&mut c, None);
    check_set_settled(&mut c);
}

/// Ends a partitioned rollout, so the final check sees it complete.
fn edit_partition_zero(c: &mut Cluster) {
    let mut set = c.get(SET);
    if set["spec"]["updateStrategy"]["type"] == "RollingUpdate" {
        set["spec"]["updateStrategy"]["rollingUpdate"]["partition"] = json!(0);
        let (s, v) = c.req("PUT", SET, Some(&set));
        assert_eq!(s, 200, "{v}");
    }
}

fn set_strategy() -> impl Strategy<Value = Value> {
    prop_oneof![
        1 => Just(json!({"type": "OnDelete"})),
        3 => prop_oneof![Just(json!(null)), Just(json!(1)), Just(json!(2)), Just(json!("50%"))]
            .prop_map(|m| {
                let mut ru = json!({"partition": 0});
                if !m.is_null() {
                    ru["maxUnavailable"] = m;
                }
                json!({"type": "RollingUpdate", "rollingUpdate": ru})
            }),
    ]
}

proptest! {
    // Fixed seed: the property run is reproducible like everything else.
    #![proptest_config(ProptestConfig {
        cases: 64,
        rng_seed: RngSeed::Fixed(0x6b75_6265_6d75),
        failure_persistence: None,
        ..ProptestConfig::default()
    })]

    #[test]
    fn deployment_rollouts_and_scaling(
        seed: u64,
        initial in 0..7i64,
        strat in strategy(),
        min_ready in prop::sample::select(vec![0i64, 5]),
        history in 0..3u64,
        ops in prop::collection::vec(op(), 0..12),
    ) {
        run_deployment(seed, initial, strat, min_ready, history, &ops);
    }

    #[test]
    fn replicaset_owns_exactly_its_replicas(
        seed: u64,
        initial in 0..6i64,
        ops in prop::collection::vec(rs_op(), 0..12),
    ) {
        run_replicaset(seed, initial, &ops);
    }

    #[test]
    fn statefulset_ordering_and_rolling_updates(
        seed: u64,
        initial in 0..5i64,
        start in prop::sample::select(vec![0i64, 3]),
        parallel in proptest::bool::weighted(0.3),
        strategy in set_strategy(),
        min_ready in prop::sample::select(vec![0i64, 5]),
        ops in prop::collection::vec(set_op(), 0..12),
    ) {
        run_statefulset(seed, initial, start, parallel, strategy, min_ready, &ops);
    }
}
