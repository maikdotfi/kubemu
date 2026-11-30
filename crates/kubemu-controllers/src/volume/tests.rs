use std::sync::{Arc, Mutex};
use std::time::Duration;

use super::*;
use crate::Manager;
use crate::kubelet::Kubelet;
use kubemu_api::{Api, HttpRequest};
use kubemu_env_sim::SimEnv;

const ROOT: &str = "/vols/c";
const PVCS: &str = "/api/v1/namespaces/default/persistentvolumeclaims";
const PVS: &str = "/api/v1/persistentvolumes";

struct Cluster {
    sim: SimEnv,
    api: Api,
    m: Manager,
    /// What the volume sweep was told to keep, call by call.
    kept: Arc<Mutex<Vec<BTreeSet<String>>>>,
}

#[derive(Debug)]
struct Kept(Arc<Mutex<Vec<BTreeSet<String>>>>);
impl VolumeDirs for Kept {
    fn keep(&mut self, paths: &BTreeSet<String>) {
        self.0.lock().unwrap().push(paths.clone());
    }
}

impl Cluster {
    fn new(seed: u64) -> Self {
        let sim = SimEnv::new(seed);
        let mut api = Api::new(sim.env.clone());
        api.add_cluster("c");
        let pod_cidr = api.network("c").unwrap().pod_cidr;
        let kept: Arc<Mutex<Vec<BTreeSet<String>>>> = Arc::default();
        let m = Manager::new(vec![
            Box::new(crate::serviceaccount::ServiceAccountController),
            Box::new(crate::rootca::RootCaPublisher),
            Box::new(VolumeController::new(ROOT)),
            Box::new(crate::nodeipam::NodeIpamController::new(pod_cidr)),
            Box::new(Kubelet::sim(sim.env.clone(), "n1")),
            Box::new(VolumeSweepController::new(Box::new(Kept(kept.clone())))),
        ]);
        Self { sim, api, m, kept }
    }

    fn req(&mut self, method: &str, path: &str, body: Option<Value>) -> (u16, Value) {
        let mut r = HttpRequest::new(method, path);
        if let Some(b) = body {
            r = r.json(&b);
        }
        let resp = self.api.handle("c", &r).response();
        (resp.status, resp.value().unwrap_or(Value::Null))
    }

    fn post(&mut self, path: &str, body: Value) {
        let (s, v) = self.req("POST", path, Some(body));
        assert_eq!(s, 201, "{v}");
    }

    fn get(&mut self, path: &str) -> Option<Value> {
        let (s, v) = self.req("GET", path, None);
        (s == 200).then_some(v)
    }

    fn claim(&mut self, name: &str) -> Value {
        self.get(&format!("{PVCS}/{name}")).expect("claim exists")
    }

    /// Rounds for `secs` of virtual time, 100 ms apart.
    fn run(&mut self, secs: u64) {
        for _ in 0..secs * 10 {
            self.m.settle(&mut self.api, "c", 20);
            self.sim.clock.advance(Duration::from_millis(100));
        }
        self.m.settle(&mut self.api, "c", 20);
    }
}

fn claim(name: &str, size: &str, class: Option<&str>) -> Value {
    let mut c = json!({"metadata": {"name": name}, "spec": {
        "accessModes": ["ReadWriteOnce"],
        "resources": {"requests": {"storage": size}}}});
    if let Some(cl) = class {
        c["spec"]["storageClassName"] = json!(cl);
    }
    c
}

fn host_pv(name: &str, size: &str, class: &str, reclaim: &str) -> Value {
    json!({"metadata": {"name": name}, "spec": {
        "accessModes": ["ReadWriteOnce", "ReadOnlyMany"],
        "capacity": {"storage": size},
        "storageClassName": class,
        "persistentVolumeReclaimPolicy": reclaim,
        "hostPath": {"path": format!("/data/{name}")}}})
}

#[test]
fn provisions_a_dir_backed_volume_and_binds_both_ways() {
    let mut c = Cluster::new(1);
    c.post(PVCS, claim("data", "1Gi", None));
    c.run(1);
    let pvc = c.claim("data");
    let uid = object::uid(&pvc).unwrap().to_owned();
    let pv_name = format!("pvc-{uid}");
    assert_eq!(
        pvc["spec"]["storageClassName"], "standard",
        "DefaultStorageClass"
    );
    assert_eq!(pvc["spec"]["volumeName"], pv_name.as_str());
    assert_eq!(pvc["metadata"]["annotations"][BIND_COMPLETED], "yes");
    assert_eq!(pvc["status"]["phase"], "Bound");
    assert_eq!(pvc["status"]["capacity"]["storage"], "1Gi");
    assert_eq!(pvc["status"]["accessModes"], json!(["ReadWriteOnce"]));
    assert!(object::finalizers(&pvc).contains(&PVC_PROTECTION.to_owned()));

    let pv = c.get(&format!("{PVS}/{pv_name}")).expect("provisioned");
    assert_eq!(
        pv["spec"]["hostPath"],
        json!({"path": format!("{ROOT}/{pv_name}"), "type": "DirectoryOrCreate"})
    );
    assert_eq!(pv["spec"]["claimRef"]["uid"], uid.as_str());
    assert_eq!(pv["spec"]["persistentVolumeReclaimPolicy"], "Delete");
    assert_eq!(
        pv["metadata"]["annotations"][PROVISIONED_BY],
        DIR_PROVISIONER
    );
    assert_eq!(pv["status"]["phase"], "Bound");
    assert!(pv["status"]["lastPhaseTransitionTime"].is_string());
}

#[test]
fn static_binding_picks_the_smallest_volume_that_fits() {
    let mut c = Cluster::new(2);
    c.post(PVS, host_pv("big", "10Gi", "manual", "Retain"));
    c.post(PVS, host_pv("small", "2Gi", "manual", "Retain"));
    c.post(PVS, host_pv("tiny", "500Mi", "manual", "Retain"));
    c.post(PVS, host_pv("other-class", "1Gi", "slow", "Retain"));
    c.run(1);
    c.post(PVCS, claim("data", "1Gi", Some("manual")));
    c.run(1);
    let pvc = c.claim("data");
    assert_eq!(pvc["spec"]["volumeName"], "small");
    assert_eq!(pvc["status"]["phase"], "Bound");
    // Bound to the volume's capacity, not the request.
    assert_eq!(pvc["status"]["capacity"]["storage"], "2Gi");
    let small = c.get(&format!("{PVS}/small")).unwrap();
    assert_eq!(small["metadata"]["annotations"][BOUND_BY_CONTROLLER], "yes");
    for n in ["big", "tiny", "other-class"] {
        let pv = c.get(&format!("{PVS}/{n}")).unwrap();
        assert_eq!(pv["status"]["phase"], "Available", "{n}");
    }
    // Nothing matches and the class has no provisioner here: Pending.
    c.post(PVCS, claim("huge", "100Gi", Some("manual")));
    c.run(1);
    assert_eq!(c.claim("huge")["status"]["phase"], "Pending");
    let huge = format!("{PVS}/pvc-{}", object::uid(&c.claim("huge")).unwrap());
    assert!(c.get(&huge).is_none());
}

#[test]
fn deleting_a_claim_releases_and_reclaims_its_volume() {
    let mut c = Cluster::new(3);
    c.post(PVS, host_pv("kept", "1Gi", "manual", "Retain"));
    c.post(PVCS, claim("keep", "1Gi", Some("manual")));
    c.post(PVCS, claim("data", "1Gi", None));
    c.run(1);
    let provisioned = format!("pvc-{}", object::uid(&c.claim("data")).unwrap());
    assert!(c.get(&format!("{PVS}/{provisioned}")).is_some());
    for n in ["keep", "data"] {
        let (s, _) = c.req("DELETE", &format!("{PVCS}/{n}"), None);
        assert_eq!(s, 200);
    }
    c.run(1);
    assert!(c.get(&format!("{PVCS}/data")).is_none());
    assert!(c.get(&format!("{PVS}/{provisioned}")).is_none(), "Delete");
    let kept = c.get(&format!("{PVS}/kept")).unwrap();
    assert_eq!(kept["status"]["phase"], "Released", "Retain");
    // The shell is told once per change, and the deleted volume's
    // directory is no longer kept: its data goes with it (ADR 0018).
    let calls = c.kept.lock().unwrap().clone();
    let with = BTreeSet::from(["/data/kept".to_owned(), format!("{ROOT}/{provisioned}")]);
    let without = BTreeSet::from(["/data/kept".to_owned()]);
    assert!(calls.contains(&with), "{calls:?}");
    assert_eq!(calls.last(), Some(&without));
    assert!(calls.windows(2).all(|w| w[0] != w[1]), "{calls:?}");
}

#[test]
fn pods_wait_for_their_claims_and_protect_them() {
    let mut c = Cluster::new(4);
    let pod = json!({"metadata": {"name": "db"}, "spec": {
        "nodeName": "n1",
        "containers": [{"name": "pg", "image": "postgres",
            "volumeMounts": [{"name": "d", "mountPath": "/var/lib/postgresql"}]}],
        "volumes": [{"name": "d", "persistentVolumeClaim": {"claimName": "data"}}]}});
    c.post("/api/v1/namespaces/default/pods", pod);
    c.run(3);
    let p = c.get("/api/v1/namespaces/default/pods/db").unwrap();
    assert_eq!(p["status"]["phase"], "Pending");
    assert!(
        p["status"]["podIP"].is_null(),
        "no sandbox without the claim"
    );

    c.post(PVCS, claim("data", "1Gi", None));
    c.run(3);
    let p = c.get("/api/v1/namespaces/default/pods/db").unwrap();
    assert_eq!(p["status"]["phase"], "Running");

    // The sandbox sees the volume's hostPath, not the claim.
    let view = View::new(c.api.store().cluster("c").unwrap());
    let sandbox = resolve_claims(view, &p).unwrap();
    let pv = format!("pvc-{}", object::uid(&c.claim("data")).unwrap());
    assert_eq!(
        sandbox["spec"]["volumes"][0],
        json!({"name": "d", "hostPath": {"path": format!("{ROOT}/{pv}"), "type": "DirectoryOrCreate"}})
    );

    // In use: deleting the claim waits for the pod.
    c.req("DELETE", &format!("{PVCS}/data"), None);
    c.run(1);
    assert!(object::is_deleting(&c.claim("data")));
    c.req(
        "DELETE",
        "/api/v1/namespaces/default/pods/db",
        Some(json!({"gracePeriodSeconds": 0})),
    );
    c.run(2);
    assert!(c.get(&format!("{PVCS}/data")).is_none());
    assert!(c.get(&format!("{PVS}/{pv}")).is_none());
}

#[test]
fn scheduler_messages_for_claims() {
    let mut c = Cluster::new(5);
    let pod = json!({"metadata": {"name": "p", "namespace": "default"}, "spec": {
        "volumes": [{"name": "d", "persistentVolumeClaim": {"claimName": "data"}}]}});
    let msg =
        |c: &Cluster| unschedulable_claims(View::new(c.api.store().cluster("c").unwrap()), &pod);
    assert_eq!(
        msg(&c).as_deref(),
        Some("persistentvolumeclaim \"data\" not found")
    );
    c.post(PVCS, claim("data", "1Gi", Some("none")));
    assert_eq!(
        msg(&c).as_deref(),
        Some("pod has unbound immediate PersistentVolumeClaims")
    );
}
