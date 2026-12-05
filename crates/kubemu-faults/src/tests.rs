use std::time::Duration;

use kubemu_env_sim::SimEnv;
use serde_json::{Value, json};

use super::*;

fn schedule(sim: &SimEnv, v: Value) -> Faults {
    let f = Faults::default();
    f.apply(FaultSchedule::new(sim.env.clone(), &v).unwrap());
    f
}

fn resets(seed: u64, p: f64) -> Value {
    json!({"seed": seed, "generators": [
        {"fault": "connection-reset", "target": {"service": "default/db"}, "probability": p, "afterBytes": [10, 20]},
    ]})
}

/// The decisions for `n` connections to each of `services`, in the
/// order given.
fn run(f: &Faults, order: &[&str]) -> BTreeMap<String, Vec<Option<Fault>>> {
    let mut out: BTreeMap<String, Vec<Option<Fault>>> = BTreeMap::new();
    for s in order {
        out.entry((*s).to_owned())
            .or_default()
            .push(f.on_connection(s, 5432));
    }
    out
}

#[test]
fn decisions_depend_on_point_target_and_n_only() {
    let sim = SimEnv::new(0);
    let gen_all = json!({"seed": 7, "generators": [
        {"fault": "connection-reset", "target": {"service": "default/*"}, "probability": 0.3},
    ]});
    let interleaved = run(
        &schedule(&sim, gen_all.clone()),
        &[
            "default/a",
            "default/b",
            "default/a",
            "default/b",
            "default/a",
            "default/b",
        ],
    );
    // The same connections per Service in another order, and with extra
    // connections to a third: each Service's decisions are unchanged.
    let grouped = run(
        &schedule(&sim, gen_all.clone()),
        &[
            "default/b",
            "default/c",
            "default/b",
            "default/c",
            "default/b",
            "default/a",
            "default/a",
            "default/c",
            "default/a",
        ],
    );
    assert_eq!(interleaved["default/a"], grouped["default/a"]);
    assert_eq!(interleaved["default/b"], grouped["default/b"]);
    // And a long enough run fires and skips, with another seed giving
    // other decisions.
    let order: Vec<&str> = std::iter::repeat_n("default/a", 200).collect();
    let a = run(&schedule(&sim, gen_all), &order);
    let fired = a["default/a"].iter().filter(|f| f.is_some()).count();
    assert!((30..90).contains(&fired), "{fired} of 200 at p=0.3");
    let other = json!({"seed": 8, "generators": [
        {"fault": "connection-reset", "target": {"service": "default/*"}, "probability": 0.3},
    ]});
    assert_ne!(a, run(&schedule(&sim, other), &order));
}

#[test]
fn drawn_parameters_stay_in_range() {
    let sim = SimEnv::new(0);
    let f = schedule(&sim, resets(1, 1.0));
    let mut seen = BTreeSet::new();
    for _ in 0..300 {
        match f.on_connection("default/db", 5432) {
            Some(Fault::Reset { after_bytes, .. }) => {
                assert!((10..=20).contains(&after_bytes));
                seen.insert(after_bytes);
            }
            other => panic!("{other:?}"),
        }
    }
    assert_eq!(seen.len(), 11, "every value of the range is drawn");
    let f = schedule(
        &sim,
        json!({"generators": [{"fault": "latency", "target": {"host": "*.example.com"}, "delay": ["100ms", "300ms"]}]}),
    );
    for _ in 0..100 {
        match f.on_ingress("Shop.Example.com") {
            Some(Fault::Latency { delay }) => {
                assert!((100..=300).contains(&delay.as_millis()));
            }
            other => panic!("{other:?}"),
        }
    }
    assert_eq!(f.on_ingress("example.org"), None);
}

#[test]
fn targets_select() {
    let sim = SimEnv::new(0);
    let f = schedule(
        &sim,
        json!({"generators": [
            {"fault": "refuse", "target": {"service": "default/db", "port": 5432}},
            {"fault": "api-error", "status": 429, "target": {"verbs": ["update", "patch"], "resources": ["leases"], "userAgent": "cnpg*"}},
            {"fault": "dns", "answer": "nxdomain", "target": {"name": "*.team.svc.cluster.local"}},
        ]}),
    );
    assert_eq!(f.on_connection("default/db", 5432), Some(Fault::Refuse));
    assert_eq!(f.on_connection("default/db", 8080), None);
    assert_eq!(f.on_connection("team/db", 5432), None);
    let req = |verb, resource, ua| Request {
        verb,
        resource,
        namespace: "default",
        name: "leader",
        user_agent: ua,
    };
    let want = Some(Fault::ApiError {
        status: 429,
        retry_after: Some(1),
    });
    assert_eq!(f.on_request(&req("update", "leases", "cnpg/1.27")), want);
    assert_eq!(f.on_request(&req("get", "leases", "cnpg/1.27")), None);
    assert_eq!(f.on_request(&req("update", "leases/status", "cnpg")), None);
    assert_eq!(
        f.on_request(&req("update", "leases", "kubectl/v1.37")),
        None
    );
    assert_eq!(
        f.on_dns("db.team.svc.cluster.local.", "A"),
        Some(Fault::DnsNxDomain)
    );
    assert_eq!(f.on_dns("db.default.svc.cluster.local.", "A"), None);
    // The log names each with its point, target and n.
    let log: Vec<String> = f.log().iter().map(|i| i.logged().to_string()).collect();
    assert_eq!(
        log,
        [
            "connection default/db:5432 #0: refuse",
            "api update leases default/leader (cnpg/1.27) #0: api-error status=429 retryAfter=1",
            "dns db.team.svc.cluster.local A #0: dns nxdomain",
        ]
    );
}

#[test]
fn windows_follow_the_env_clock_from_apply() {
    let sim = SimEnv::new(0);
    sim.clock.advance(Duration::from_secs(100));
    let f = schedule(
        &sim,
        json!({"generators": [{"fault": "stall", "target": {"service": "default/db"}, "window": {"after": "10s", "for": "5s"}}]}),
    );
    let at = |s: u64| {
        let now = sim.env.clock.now().0;
        sim.clock
            .advance(Duration::from_secs(100 + s).saturating_sub(Duration::from_nanos(now)));
        f.on_connection("default/db", 1)
    };
    assert_eq!(at(9), None);
    assert_eq!(at(10), Some(Fault::Stall));
    assert_eq!(at(14), Some(Fault::Stall));
    assert_eq!(at(15), None);
    let log = f.log();
    assert_eq!(log[0].offset, Duration::from_secs(10));
    assert_eq!((log[0].n, log[1].n), (1, 2), "windows gate, counters count");
}

#[test]
fn watch_faults() {
    let sim = SimEnv::new(0);
    let f = schedule(
        &sim,
        json!({"generators": [{"fault": "watch-drop", "target": {"resources": ["configmaps"]}}]}),
    );
    let w = Request {
        verb: "watch",
        resource: "configmaps",
        namespace: "",
        name: "",
        user_agent: "",
    };
    assert_eq!(f.on_watch(&w, 0), None, "nothing pending, nothing to drop");
    for pending in 1..50 {
        match f.on_watch(&w, pending) {
            Some(Fault::WatchDrop { deliver }) => assert!(deliver < pending),
            other => panic!("{other:?}"),
        }
    }
    let pods = Request {
        resource: "pods",
        ..w
    };
    assert_eq!(f.on_watch(&pods, 3), None);
}

#[test]
fn untargeted_requests_take_no_decision() {
    let sim = SimEnv::new(0);
    let f = schedule(&sim, resets(1, 1.0));
    let r = Request {
        verb: "get",
        resource: "pods",
        namespace: "default",
        name: "a",
        user_agent: "",
    };
    assert_eq!(f.on_request(&r), None);
    assert_eq!(f.describe().unwrap()["status"]["decisions"], json!({}));
    f.on_connection("default/db", 1);
    // Untargeted Services take no decision and keep no counter.
    assert_eq!(f.on_connection("default/web", 1), None);
    assert_eq!(
        f.describe().unwrap()["status"]["decisions"],
        json!({"connection": 1})
    );
    assert!(f.clear());
    assert_eq!(f.on_connection("default/db", 1), None);
    assert_eq!(f.log().len(), 1, "the log outlives the schedule");
}

#[test]
fn scripted_faults_come_due_once_per_node() {
    let sim = SimEnv::new(0);
    let f = schedule(
        &sim,
        json!({"scripted": [
            {"at": "30s", "fault": "pod-kill", "target": {"namespace": "default", "labelSelector": "app=db"}},
            {"at": "10s", "fault": "node-pause", "for": "5s", "target": {"node": "n2"}},
        ]}),
    );
    assert_eq!(f.next_due("n1"), Some(MonoTime(30_000_000_000)));
    assert_eq!(f.next_due("n2"), Some(MonoTime(10_000_000_000)));
    sim.clock.advance(Duration::from_secs(10));
    assert!(f.take_due("n1").is_empty());
    let d = f.take_due("n2");
    assert_eq!(d.len(), 1);
    assert_eq!(
        d[0].fault,
        Fault::NodePause {
            length: Duration::from_secs(5)
        }
    );
    assert!(f.take_due("n2").is_empty(), "taken once");
    sim.clock.advance(Duration::from_secs(25));
    let (d1, d2) = (f.take_due("n1"), f.take_due("n2"));
    assert_eq!((d1.len(), d2.len()), (1, 1), "each node takes a pod fault");
    assert_eq!(d1[0].target.label_selector.as_deref(), Some("app=db"));
    f.record(&d1[0], Point::Pod, "default/db-0");
    f.record(&d1[0], Point::Pod, "default/db-0");
    let n: Vec<u64> = f.log().iter().map(|i| i.n).collect();
    assert_eq!(n, [0, 1]);
    assert_eq!(f.next_due("n1"), None);
}

#[test]
fn a_snapshot_continues_where_it_was_taken() {
    let sim = SimEnv::new(0);
    let f = schedule(&sim, resets(3, 0.5));
    for _ in 0..20 {
        f.on_connection("default/db", 1);
    }
    let fork = Faults::from_schedule(f.schedule());
    let rest: Vec<_> = (0..20).map(|_| f.on_connection("default/db", 1)).collect();
    let forked: Vec<_> = (0..20)
        .map(|_| fork.on_connection("default/db", 1))
        .collect();
    assert_eq!(rest, forked);
    assert_eq!(
        fork.log().len(),
        forked.iter().flatten().count(),
        "a fork's log starts empty"
    );
}

#[test]
fn replay_finds_the_first_divergence() {
    let sim = SimEnv::new(0);
    let first = schedule(&sim, resets(5, 0.4));
    for _ in 0..30 {
        first.on_connection("default/db", 1);
    }
    let log: Vec<Logged> = first.log().iter().map(Injected::logged).collect();
    let text: String = first
        .log()
        .iter()
        .map(|i| format!("{}\n", i.to_json()))
        .collect();
    assert_eq!(Logged::parse_log(&text).unwrap(), log);

    // The same schedule, fewer and then more connections: no divergence.
    let again = Faults::default();
    again.replay(
        FaultSchedule::new(sim.env.clone(), &resets(5, 0.4)).unwrap(),
        &log,
    );
    for _ in 0..40 {
        again.on_connection("default/db", 1);
    }
    let st = again.replay_status().unwrap();
    assert_eq!(st.divergence, None);
    assert_eq!((st.matched, st.total), (log.len(), log.len()));

    // Another seed diverges, and says where.
    let other = Faults::default();
    other.replay(
        FaultSchedule::new(sim.env.clone(), &resets(6, 0.4)).unwrap(),
        &log,
    );
    for _ in 0..30 {
        other.on_connection("default/db", 1);
    }
    let d = other.replay_status().unwrap().divergence.unwrap();
    assert!(d.starts_with("connection default/db:1 #"), "{d}");
}

#[test]
fn diff_ignores_extra_decisions() {
    let l = |n, f: &str| Logged {
        point: Point::Connection,
        target: "default/db:1".into(),
        n,
        fault: f.into(),
    };
    let a = vec![l(2, "refuse"), l(5, "stall")];
    // b stopped before 5: nothing to compare there.
    assert!(diff(&a, &[l(2, "refuse")]).is_empty());
    // b reached 7 without firing at 5: it diverged at 5.
    let d = diff(&a, &[l(2, "refuse"), l(7, "refuse")]);
    assert_eq!(
        d,
        ["connection default/db:1 #5: first run stall, second run none"]
    );
    let d = diff(&a, &[l(2, "stall"), l(5, "stall")]);
    assert_eq!(
        d,
        ["connection default/db:1 #2: first run refuse, second run stall"]
    );
}
