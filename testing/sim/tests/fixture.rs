//! The in-process fixture (`kubemu_sim::fixture`, issue #9): a rollout
//! driven step by step and settled, and a second fixture that starts clean.

use kubemu_sim::fixture::Cluster;
use serde_json::{Value, json};

const DEPLOYS: &str = "/apis/apps/v1/namespaces/default/deployments";
const DEPLOY: &str = "/apis/apps/v1/namespaces/default/deployments/web";
const RSS: &str = "/apis/apps/v1/namespaces/default/replicasets";
const PODS: &str = "/api/v1/namespaces/default/pods";

fn images(c: &mut Cluster) -> Vec<String> {
    let mut v: Vec<String> = c
        .items(PODS)
        .iter()
        .filter(|p| p["metadata"]["deletionTimestamp"].is_null())
        .map(|p| {
            p["spec"]["containers"][0]["image"]
                .as_str()
                .unwrap()
                .to_owned()
        })
        .collect();
    v.sort();
    v
}

fn rs_replicas(c: &mut Cluster) -> Vec<(String, i64)> {
    let mut v: Vec<(String, i64)> = c
        .items(RSS)
        .iter()
        .map(|r| {
            let img = r["spec"]["template"]["spec"]["containers"][0]["image"].as_str();
            (
                img.unwrap().to_owned(),
                r["spec"]["replicas"].as_i64().unwrap(),
            )
        })
        .collect();
    v.sort();
    v
}

#[test]
fn image_change_rolls_out_and_a_new_fixture_starts_clean() {
    let mut c = Cluster::new(1);
    let body = json!({"metadata": {"name": "web"}, "spec": {
        "replicas": 3,
        "strategy": {"type": "RollingUpdate",
            "rollingUpdate": {"maxSurge": 1, "maxUnavailable": 0}},
        "selector": {"matchLabels": {"app": "web"}},
        "template": {"metadata": {"labels": {"app": "web"}},
            "spec": {"containers": [{"name": "c", "image": "app:1"}]}},
    }});
    let (s, v) = c.req("POST", DEPLOYS, Some(&body));
    assert_eq!(s, 201, "{v}");
    c.settle(&mut |_| {});
    assert_eq!(images(&mut c), ["app:1"; 3]);

    // Change the image; one controller round makes the new ReplicaSet at
    // one surge pod while the old one still runs all three.
    let mut d = c.get(DEPLOY);
    d["spec"]["template"]["spec"]["containers"][0]["image"] = json!("app:2");
    let (s, v) = c.req("PUT", DEPLOY, Some(&d));
    assert_eq!(s, 200, "{v}");
    c.step();
    assert_eq!(
        rs_replicas(&mut c),
        [("app:1".to_owned(), 3), ("app:2".to_owned(), 1)]
    );

    c.settle(&mut |c| {
        // maxUnavailable 0: never fewer than 3 pods the old or new
        // ReplicaSet wants, never more than 4 (maxSurge 1).
        let total: i64 = rs_replicas(c).iter().map(|r| r.1).sum();
        assert!((3..=4).contains(&total), "{total}");
    });
    assert_eq!(images(&mut c), ["app:2"; 3]);
    assert_eq!(
        rs_replicas(&mut c),
        [("app:1".to_owned(), 0), ("app:2".to_owned(), 3)]
    );
    let st = &c.get(DEPLOY)["status"];
    assert_eq!(st["updatedReplicas"], 3, "{st}");
    assert_eq!(st["availableReplicas"], 3, "{st}");

    // Same seed, fresh state: none of the first fixture's objects.
    let mut fresh = Cluster::new(1);
    assert_eq!(fresh.req("GET", DEPLOY, None).0, 404);
    assert_eq!(fresh.items(RSS), Vec::<Value>::new());
    assert_eq!(fresh.items(PODS), Vec::<Value>::new());
}
