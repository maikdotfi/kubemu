use std::time::Duration;

use kubemu_api::{Api, HttpRequest};
use kubemu_controllers::Manager;
use kubemu_env_sim::SimEnv;
use serde_json::{Value, json};

use crate::Snapshot;

const NS: &str = "/api/v1/namespaces/default";

fn manager(sim: &SimEnv, api: &Api, cluster: &str, node: &str, root: &str) -> Manager {
    let net = *api.network(cluster).expect("cluster exists");
    let exec = kubemu_controllers::kubelet::SimExecutor::new(sim.env.clone());
    let mut cs = kubemu_controllers::standard_with(&sim.env, node, net, root, Box::new(exec));
    cs.push(Box::new(kubemu_scheduler::Scheduler::new(sim.env.clone())));
    Manager::new(cs)
}

/// Runs `m` on `cluster` until `done` holds, for at most a virtual minute.
fn run_until(
    sim: &SimEnv,
    api: &mut Api,
    m: &mut Manager,
    cluster: &str,
    done: impl Fn(&mut Api) -> bool,
) {
    for _ in 0..600 {
        m.settle(api, cluster, 50);
        if done(api) {
            return;
        }
        sim.clock.advance(Duration::from_millis(100));
    }
    panic!("{cluster} never got there");
}

fn get(api: &mut Api, cluster: &str, path: &str) -> Option<Value> {
    let r = api
        .handle(cluster, &HttpRequest::new("GET", path))
        .response();
    (r.status == 200).then(|| r.value().expect("json"))
}

fn ready(api: &mut Api, cluster: &str) -> bool {
    get(api, cluster, &format!("{NS}/pods/db")).is_some_and(|p| {
        p["status"]["conditions"]
            .as_array()
            .into_iter()
            .flatten()
            .any(|c| c["type"] == "Ready" && c["status"] == "True")
    })
}

fn pv_path(api: &mut Api, cluster: &str, pv: &str) -> Value {
    get(api, cluster, &format!("/api/v1/persistentvolumes/{pv}")).expect("pv")["spec"]["hostPath"]
        ["path"]
        .clone()
}

/// A fork is its parent as after a node reboot: the same pod, UID and IP
/// on the same node, its container restarted, its volume moved to the
/// fork's own directory; and the two never see each other's writes.
#[test]
fn a_fork_restarts_its_pods_on_its_own_volumes() {
    let sim = SimEnv::new(3);
    let mut api = Api::new(sim.env.clone());
    api.add_cluster("base");
    let mut m = manager(&sim, &api, "base", "base-node", "/v/base");
    let claim = json!({"metadata": {"name": "data"}, "spec": {
        "accessModes": ["ReadWriteOnce"], "resources": {"requests": {"storage": "1Gi"}}}});
    let pod = json!({"metadata": {"name": "db"}, "spec": {
        "containers": [{"name": "pg", "image": "postgres"}],
        "volumes": [{"name": "d", "persistentVolumeClaim": {"claimName": "data"}}]}});
    for (kind, body) in [("persistentvolumeclaims", claim), ("pods", pod)] {
        let r = api.handle(
            "base",
            &HttpRequest::new("POST", &format!("{NS}/{kind}")).json(&body),
        );
        assert_eq!(r.status(), 201, "{kind}");
    }
    run_until(&sim, &mut api, &mut m, "base", |a| ready(a, "base"));
    let before = get(&mut api, "base", &format!("{NS}/pods/db")).expect("pod");
    let pv = get(
        &mut api,
        "base",
        &format!("{NS}/persistentvolumeclaims/data"),
    )
    .expect("claim")["spec"]["volumeName"]
        .as_str()
        .expect("bound")
        .to_owned();

    let snap = Snapshot::save(&api, "base", vec!["base-node".into()], "/v/base").unwrap();
    // The parent goes on after the snapshot; the fork does not see it.
    let s = api
        .handle(
            "base",
            &HttpRequest::new("DELETE", &format!("{NS}/pods/db")),
        )
        .status();
    assert_eq!(s, 200);
    assert_eq!(snap.fork(&mut api, "f", "/v/f").unwrap(), 1);
    assert!(
        snap.fork(&mut api, "f", "/v/f2").is_err(),
        "names are unique"
    );

    let mut fm = manager(&sim, &api, "f", &snap.nodes()[0], "/v/f");
    run_until(&sim, &mut api, &mut fm, "f", |a| {
        ready(a, "f")
            && get(a, "f", &format!("{NS}/pods/db")).unwrap()["status"]["containerStatuses"][0]["restartCount"]
                == 1
    });
    let after = get(&mut api, "f", &format!("{NS}/pods/db")).expect("pod");
    for f in ["/metadata/uid", "/spec/nodeName", "/status/podIP"] {
        assert_eq!(after.pointer(f), before.pointer(f), "{f}");
    }
    assert_eq!(
        after["status"]["containerStatuses"][0]["lastState"]["terminated"]["reason"],
        "Unknown"
    );
    assert_eq!(pv_path(&mut api, "f", &pv), format!("/v/f/{pv}").as_str());
    assert_eq!(
        pv_path(&mut api, "base", &pv),
        format!("/v/base/{pv}").as_str()
    );
    assert!(get(&mut api, "f", "/api/v1/nodes/f-node").is_none());
    assert!(
        get(&mut api, "base", &format!("{NS}/pods/db"))
            .is_none_or(|p| { p["metadata"]["deletionTimestamp"].is_string() })
    );
}
