//! DST harness (PLAN.md §10). Drives the API frontend (`kubemu-api`) with
//! random clients under a seeded [`SimEnv`], checks invariants
//! continuously, and records a trace whose hash must be identical for
//! identical seeds.
//!
//! Every client goes through the real request path (ADR 0011):
//! - writers create, update (sometimes with a stale resourceVersion),
//!   patch (merge, strategic, JSON), delete, and hold or release objects
//!   with finalizers;
//! - informers list (paginated) and watch with bookmarks, like client-go's
//!   reflector, under injected watch drops and 410s, relisting when told
//!   their history is gone;
//! - paginated listers read one page per step while writes go on between
//!   pages;
//! - clusters are forked mid-run, and informers follow onto the fork;
//! - owners and dependents are created and deleted with every propagation
//!   policy; pods and Services come and go (Services with allocated,
//!   requested or no cluster IPs, in CIDRs small enough to run out); the
//!   `team` namespace is deleted and recreated; Deployments are created
//!   (random strategies and history limits), rolled, scaled through
//!   `/scale` and deleted with every propagation policy;
//! - ServiceAccount tokens are minted (some bound to pods) and sent as
//!   bearer tokens and to TokenReview, as they are, forged, or to another
//!   cluster; PodDisruptionBudgets come and go over the Deployments' pods,
//!   which are evicted at random; three leader-election candidates contend
//!   for a Lease from stale copies (ADR 0027);
//! - admission webhook configurations come and go, and simulated webhook
//!   servers answer their calls at seeded odds: allow, deny, patch a
//!   label, warn, time out, refuse the connection or answer malformed,
//!   under `Fail` and `Ignore`; labelled ConfigMaps are created (some as
//!   dry runs), updated while another client writes between a suspension
//!   and its resume, patched, applied, deleted and deletecollected, and
//!   controllers' suspended writes are resumed the same way (ADR 0028);
//! - NetworkPolicies come and go over the bare pods and namespaces are
//!   relabelled; pods (or the node) connect to Services and query DNS
//!   (ADR 0037);
//! - Gateway API's CRDs are installed; Gateways (of kubemu's class or
//!   another implementation's), HTTPRoutes and ReferenceGrants come and
//!   go (ADR 0040);
//! - the built-in controllers (`kubemu-controllers`, `kubemu-scheduler`)
//!   are actors too, stepped one at a time between client requests.
//!
//! Invariants: no unexpected response codes, watch resourceVersions
//! strictly increase, no lost events (every informer mirrors the cluster
//! once caught up), a paginated list equals the list at its
//! resourceVersion, and no two live objects share an IP (Service cluster
//! IPs and pod IPs, each inside its CIDR). Once clients stop and controllers settle (virtual time
//! advancing to their requeues): nothing is left terminating, no
//! dependent outlives all its owners (GC eventually consistent), every
//! namespace has its default ServiceAccount, every pod is bound and
//! Running, Endpoints list exactly the ready pods, every Deployment is
//! rolled out (observed, and all its replicas updated, ready and
//! available), every ReplicaSet controls exactly its replicas, and no pod
//! made from a template is left without its controller, every
//! PodDisruptionBudget's status is current, the `kubernetes` Service's
//! endpoints point at the advertised address, the aggregated
//! ClusterRoles hold their parts, and every APIService's `Available`
//! condition matches its Service (ADR 0030). Throughout: tokens authenticate exactly
//! while valid, evictions never take more disruptions than a budget
//! allows, Lease writes from stale copies are refused, no write succeeds
//! that a webhook denied or a `Fail` webhook failed on, a patch a
//! mutating webhook returned is in the stored object and validating
//! webhooks see it, no webhook runs more than twice for one object, and
//! an update whose object moved while it waited re-ran admission, and the
//! Service proxy's plan and NetworkPolicy verdicts are those over the
//! store (and agree with what the policies make plain), and every served
//! HTTPRoute rule belongs to a kubemu Gateway its route names, routing to
//! the ready endpoints of a Service it may reference. Once settled,
//! kubemu's Gateways count exactly their attached routes, and no other
//! implementation's Gateway or parent entry is written.

pub mod fixture;

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use kubemu_api::object;
use kubemu_api::{Api, Cidr, ClusterNetwork, HttpRequest, Reply, WatchCursor};
use kubemu_controllers::kubelet::{SimExecutor, SimRecord};
use kubemu_controllers::network::Objects as NetObjects;
use kubemu_controllers::{Manager, View, stored};
use kubemu_env::Rng;
use kubemu_env_sim::SimEnv;
use kubemu_ingress::{Objects, Table, Target};
use kubemu_net::policy::{self, Conn, Protocol};
use kubemu_net::proxy::Plan;
use serde_json::{Value, json};

pub const CLUSTERS: [&str; 3] = ["alpha", "beta", "gamma"];
const NAMESPACES: [&str; 2] = ["default", "team"];
const FINALIZER: &str = "sim.kubemu.dev/hold";

/// A create may meet an existing name (409) or a namespace that is
/// terminating (403) or gone (404).
const CREATE_OK: &[u16] = &[201, 403, 404, 409];

/// Service names; more than a cluster's Service CIDR holds.
const SERVICES: [&str; 6] = ["web", "db", "api", "cache", "queue", "search"];

/// Deployment names (in each namespace), and the most replicas the sim
/// asks for.
const DEPLOYMENTS: [&str; 2] = ["app-0", "app-1"];
const MAX_REPLICAS: u64 = 3;

/// Workload kinds other than Deployments, by plural, with the names the
/// sim uses for them.
const WORKLOADS: [(&str, &str, [&str; 2]); 4] = [
    ("apps", "statefulsets", ["set-0", "set-1"]),
    ("apps", "daemonsets", ["ds-0", "ds-1"]),
    ("batch", "jobs", ["job-0", "job-1"]),
    ("batch", "cronjobs", ["cron-0", "cron-1"]),
];

/// Cluster `i`'s CIDRs: room for every pod the sim makes (bare pods and
/// every workload mid-rollout in 2 namespaces) in each node's `/26`
/// slice of the pod CIDR, and for fewer Services
/// than it makes, so allocation runs out and freed IPs are reused.
fn network(i: u8) -> ClusterNetwork {
    let c = |s: String| s.parse::<Cidr>().expect("valid CIDR");
    ClusterNetwork::new(
        c(format!("10.{}.0.0/24", 64 + i)),
        c(format!("10.{}.0.0/29", 128 + i)),
    )
    .expect("disjoint")
}

/// Where root cluster `i`'s API server is advertised for the `kubernetes`
/// Service's endpoints (ADR 0027); forks advertise nothing.
fn advertised(i: u8) -> std::net::SocketAddr {
    std::net::SocketAddr::from(([192, 0, 2, 1 + i], 6443))
}

/// A cluster's (fake) volume root: the core never touches it.
fn volume_root(root: &str) -> String {
    format!("/kubemu-sim/volumes/{root}")
}

/// The last routing table the ingress controller applied.
type Applied = Arc<Mutex<Option<Table>>>;

#[derive(Debug)]
struct Recorder(Applied);

impl kubemu_controllers::ingress::IngressDataplane for Recorder {
    fn apply(&mut self, table: &Table) {
        *self.0.lock().expect("recorder") = Some(table.clone());
    }
}

/// What the ingress controller writes into owned Ingresses' status.
const INGRESS_IP: &str = "127.0.0.1";

/// The last plan and objects the Service proxy's controller applied
/// (ADR 0003, 0037).
type Proxied = Arc<Mutex<Option<(Plan, NetObjects)>>>;

#[derive(Debug)]
struct ProxyRecorder(Proxied);

impl kubemu_controllers::network::Dataplane for ProxyRecorder {
    fn apply(&mut self, plan: &Plan, objects: NetObjects) {
        *self.0.lock().expect("recorder") = Some((plan.clone(), objects));
    }
}

/// The controllers of `kubemu up --ingress-port`, for one cluster, plus
/// a second node's kubelet (`<root>-node-2`), so pods spread over two
/// nodes. A fork is a copy of its root cluster, nodes included, so its
/// kubelets are the root's nodes.
/// The Service proxy's controller runs too, with its plans and objects
/// recorded for the NetworkPolicy invariant (ADR 0037).
/// Also returns what its kubelets' executors were handed (ADR 0020).
fn controllers(
    sim: &SimEnv,
    api: &Api,
    cluster: &str,
) -> (Manager, Applied, Vec<SimRecord>, Proxied) {
    let root = cluster.split('.').next().unwrap_or(cluster);
    let net = *api.network(cluster).expect("cluster exists");
    let exec = SimExecutor::new(sim.env.clone());
    let exec2 = SimExecutor::new(sim.env.clone());
    let records = vec![exec.record(), exec2.record()];
    let mut cs = kubemu_controllers::standard_with(
        &sim.env,
        &format!("{root}-node"),
        net,
        &volume_root(cluster),
        Box::new(exec),
    );
    cs.push(Box::new(kubemu_controllers::kubelet::Kubelet::new(
        sim.env.clone(),
        &format!("{root}-node-2"),
        Box::new(exec2),
    )));
    cs.push(Box::new(kubemu_scheduler::Scheduler::new(sim.env.clone())));
    let applied = Applied::default();
    cs.push(Box::new(
        kubemu_controllers::ingress::IngressController::new(
            Box::new(Recorder(applied.clone())),
            INGRESS_IP,
        ),
    ));
    cs.push(Box::new(
        kubemu_controllers::gateway::GatewayController::new(sim.env.clone(), Some(INGRESS_IP)),
    ));
    let proxied = Proxied::default();
    cs.push(Box::new(
        kubemu_controllers::network::ServiceProxyController::new(Box::new(ProxyRecorder(
            proxied.clone(),
        ))),
    ));
    (Manager::new(cs), applied, records, proxied)
}

#[derive(Clone, Debug)]
pub struct Config {
    pub steps: u32,
    pub log_capacity: usize,
    pub keys_per_namespace: u64,
    /// Forks stop once this many clusters exist.
    pub max_clusters: usize,
    /// The `FaultSchedule` (ADR 0034) every cluster runs while clients
    /// do, seeded with the run's seed; forks inherit it. Null: none.
    pub faults: Value,
}

/// The sim's faults: informers' watches break and expire (the M0 watch
/// faults), the built-in controllers' writes fail now and then, and pods
/// and then whole nodes are killed partway through.
pub fn default_faults() -> Value {
    let writes = json!(["create", "update", "patch", "delete"]);
    json!({
        "apiVersion": "kubemu.dev/v1alpha1",
        "kind": "FaultSchedule",
        "generators": [
            {"fault": "watch-gone", "probability": 0.03, "target": {"resources": ["configmaps"]}},
            {"fault": "watch-drop", "probability": 0.1, "target": {"resources": ["configmaps"]}},
            {"fault": "api-error", "status": 500, "probability": 0.02,
             "target": {"verbs": writes, "userAgent": "kube*"}},
            {"fault": "api-error", "status": 409, "probability": 0.02,
             "target": {"verbs": writes, "userAgent": "kube*"}},
            {"fault": "api-error", "status": 429, "probability": 0.01,
             "target": {"verbs": writes, "userAgent": "kube*"}},
        ],
        "scripted": [
            {"at": "120s", "fault": "pod-kill", "target": {"namespace": "default"}},
            {"at": "200s", "fault": "pod-pause", "for": "5s", "target": {"name": "*"}},
            {"at": "300s", "fault": "node-kill"},
        ],
    })
}

impl Default for Config {
    fn default() -> Self {
        Self {
            steps: 500,
            log_capacity: 32,
            keys_per_namespace: 8,
            max_clusters: 6,
            faults: default_faults(),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Outcome {
    pub seed: u64,
    pub trace_hash: u64,
    pub trace_lines: usize,
    pub faults: usize,
    pub forks: u32,
    pub relists: u32,
    /// Connections and DNS queries NetworkPolicies denied (ADR 0037).
    pub denied: usize,
    pub violations: Vec<String>,
}

impl Outcome {
    pub fn ok(&self) -> bool {
        self.violations.is_empty()
    }
}

type Mirror = BTreeMap<(String, String), (String, Value)>;

/// What an informer's cache holds for one object: its resourceVersion
/// and data, keyed by namespace and name.
fn entry(obj: &Value) -> ((String, String), (String, Value)) {
    let m = &obj["metadata"];
    (
        (
            m["namespace"].as_str().unwrap_or("").to_owned(),
            m["name"].as_str().unwrap_or("").to_owned(),
        ),
        (
            m["resourceVersion"].as_str().unwrap_or("").to_owned(),
            obj.get("data").cloned().unwrap_or(Value::Null),
        ),
    )
}

fn rv_of(obj: &Value) -> u64 {
    obj["metadata"]["resourceVersion"]
        .as_str()
        .and_then(|s| s.parse().ok())
        .unwrap_or(0)
}

const CMS: &str = "/api/v1/configmaps";

fn cms(ns: &str) -> String {
    format!("/api/v1/namespaces/{ns}/configmaps")
}

struct Sim<'a> {
    api: Api,
    rng: &'a dyn Rng,
    trace: String,
    violations: Vec<String>,
    step: u32,
    /// The highest restartCount seen per (cluster, pod UID, container).
    restarts: BTreeMap<(String, String, String), i64>,
    /// Each cluster's kubelet executors' records.
    records: BTreeMap<String, Vec<SimRecord>>,
    /// ServiceAccount tokens minted so far (the latest 16).
    tokens: Vec<Minted>,
    /// Each leader-election candidate's last copy of its Lease, by
    /// (cluster, namespace, candidate); null when it saw none.
    leases: BTreeMap<(String, String, String), Value>,
    /// Each cluster's Service proxy dataplane.
    proxies: BTreeMap<String, Proxied>,
}

/// What a request's simulated webhook servers did (ADR 0028), for its
/// invariants.
#[derive(Default)]
struct HookLog {
    /// Calls since admission last started over: (webhook, object name).
    calls: Vec<(String, String)>,
    /// A `Fail` webhook failed, or any webhook denied: the request must
    /// fail.
    decisive: Option<String>,
    /// Labels mutating webhooks set since admission last started over.
    patched: BTreeMap<String, String>,
    /// The stored object moved while the request waited, so admission
    /// started over; and the resourceVersion it moved to.
    moved: Option<Value>,
    /// Reviews made after it moved, and the last one's oldObject.
    after_move: Vec<Value>,
}

impl Sim<'_> {
    /// Sends `req` to its final reply, answering webhook calls with the
    /// simulated servers. `interleave` is written between the first
    /// suspension and its resume, as another client would.
    fn drive(
        &mut self,
        cluster: &str,
        req: &HttpRequest,
        mut interleave: Option<HttpRequest>,
    ) -> Reply {
        let mut reply = self.api.handle(cluster, req);
        let mut log = HookLog::default();
        loop {
            let Reply::Admission(p) = reply else {
                if let Reply::Response(r) = &reply {
                    self.check_hooks(cluster, req, &log, r);
                }
                return reply;
            };
            let answers = p.calls.iter().map(|c| self.serve(c, &mut log)).collect();
            if let Some(other) = interleave.take() {
                let rv = |sim: &mut Sim<'_>| {
                    let get = HttpRequest::new("GET", &req.path);
                    let v = sim.api.handle(cluster, &get).response().value();
                    v.map(|v| v["metadata"]["resourceVersion"].clone())
                };
                let before = rv(self);
                let s = self.drive(cluster, &other, None).status();
                let after = rv(self);
                let _ = writeln!(
                    self.trace,
                    "{} {cluster} interleaved write -> {s}",
                    self.step
                );
                if after != before && before.is_some() {
                    // The core starts admission over (GuaranteedUpdate).
                    // The answers just served are dropped with it.
                    log.calls.clear();
                    log.patched.clear();
                    log.decisive = None;
                    log.moved = Some(after.unwrap_or(Value::Null));
                }
            }
            reply = self.api.resume(p, answers);
        }
    }

    /// A simulated webhook server's answer to `call`. Its name says its
    /// `failurePolicy`; it allows, denies, patches a label of its own
    /// (mutating ones, on CREATE and UPDATE), warns, times out, fails or
    /// answers malformed, at seeded odds.
    fn serve(
        &mut self,
        call: &kubemu_api::WebhookCall,
        log: &mut HookLog,
    ) -> kubemu_api::CallResult {
        use kubemu_api::CallResult;
        let r = &call.review["request"];
        let op = r["operation"].as_str().unwrap_or("");
        let hook = call.webhook.clone();
        let fail = hook.contains("-fail.");
        let mutating = hook.starts_with('m');
        let object = r["oldObject"]["metadata"]["name"]
            .as_str()
            .or(r["name"].as_str())
            .or(r["object"]["metadata"]["name"].as_str())
            .unwrap_or("")
            .to_owned();
        if !mutating {
            // Validating webhooks see the final mutated object.
            for (k, v) in &log.patched {
                if r["object"]["metadata"]["labels"][k] != v.as_str() {
                    self.violations.push(format!(
                        "step {}: {hook} saw {object} without {k}={v} a mutating webhook set",
                        self.step
                    ));
                }
            }
        }
        if log.moved.is_some() {
            log.after_move.push(r["oldObject"].clone());
        }
        log.calls.push((hook.clone(), object));
        let respond = |resp: Value| {
            let mut resp = resp;
            resp["uid"] = r["uid"].clone();
            CallResult::Response(
                json!({"apiVersion": "admission.k8s.io/v1", "kind": "AdmissionReview", "response": resp})
                    .to_string()
                    .into_bytes(),
            )
        };
        let roll = self.rng.below(100);
        let patchable =
            mutating && matches!(op, "CREATE" | "UPDATE") && r["kind"]["kind"] == "ConfigMap";
        let (what, answer) = match roll {
            0..=5 => (
                "deny",
                respond(json!({"allowed": false,
                "status": {"code": 403, "message": format!("{hook} says no")}})),
            ),
            6..=9 => (
                "timeout",
                CallResult::Failed(format!("Post {:?}: context deadline exceeded", call.url)),
            ),
            10..=12 => (
                "refused",
                CallResult::Failed(format!(
                    "Post {:?}: dial tcp {}: connect: connection refused",
                    call.url, call.address
                )),
            ),
            13..=15 => (
                "malformed",
                if self.rng.chance(0.5) {
                    CallResult::Response(b"<html>oops</html>".to_vec())
                } else {
                    let mut b = json!({"apiVersion": "admission.k8s.io/v1", "kind": "AdmissionReview",
                    "response": {"uid": "not-the-uid", "allowed": true}});
                    b["response"]["allowed"] = json!(true);
                    CallResult::Response(b.to_string().into_bytes())
                },
            ),
            16..=25 => (
                "warn",
                respond(json!({"allowed": true, "warnings": [format!("{hook} warns")]})),
            ),
            _ if patchable && roll < 75 => {
                let key = format!("sim.kubemu.dev/{}", hook.split('.').next().unwrap_or(""));
                let value = self.rng.below(1000).to_string();
                let ops = json!([{"op": "add",
                    "path": format!("/metadata/labels/{}", key.replace('~', "~0").replace('/', "~1")),
                    "value": value}]);
                log.patched.insert(key, value);
                (
                    "patch",
                    respond(json!({"allowed": true, "patchType": "JSONPatch",
                    "patch": kubemu_api::base64::encode(ops.to_string().as_bytes())})),
                )
            }
            _ => ("allow", respond(json!({"allowed": true}))),
        };
        if what == "deny" || (fail && matches!(what, "timeout" | "refused" | "malformed")) {
            log.decisive
                .get_or_insert_with(|| format!("{hook} answered {what}"));
        }
        let _ = writeln!(
            self.trace,
            "{} hook {hook} {op} {} -> {what}",
            self.step,
            r["resource"]["resource"].as_str().unwrap_or("")
        );
        answer
    }

    /// ADR 0028's invariants for a request that reached its final reply.
    fn check_hooks(
        &mut self,
        cluster: &str,
        req: &HttpRequest,
        log: &HookLog,
        r: &kubemu_api::HttpResponse,
    ) {
        let ok = (200..300).contains(&r.status);
        let what = format!("step {}: {cluster} {} {}", self.step, req.method, req.path);
        if ok && let Some(d) = &log.decisive {
            self.violations
                .push(format!("{what} -> {} although {d}", r.status));
        }
        let mut counts: BTreeMap<&(String, String), usize> = BTreeMap::new();
        for c in &log.calls {
            *counts.entry(c).or_default() += 1;
        }
        if let Some((c, n)) = counts.into_iter().find(|(_, n)| *n > 2) {
            self.violations
                .push(format!("{what}: {} called {n} times for {}", c.0, c.1));
        }
        if !ok {
            return;
        }
        if let Some(v) = r.value().filter(|v| v["kind"] == "ConfigMap") {
            for (k, val) in &log.patched {
                if v["metadata"]["labels"][k] != val.as_str() {
                    self.violations.push(format!(
                        "{what}: {k}={val} a mutating webhook set is missing"
                    ));
                }
            }
        }
        if let Some(rv) = &log.moved {
            match log.after_move.last() {
                Some(old) if old["metadata"]["resourceVersion"] == *rv => {}
                Some(old) => self.violations.push(format!(
                    "{what}: resumed after a conflict but webhooks last saw rv {} (now {rv})",
                    old["metadata"]["resourceVersion"]
                )),
                None => self.violations.push(format!(
                    "{what}: resumed after a conflict without re-running admission"
                )),
            }
        }
    }

    /// Carries out the controllers' writes that wait for webhooks, as the
    /// shell's controller loop does.
    fn drain_suspended(&mut self, m: &mut Manager) {
        for _ in 0..8 {
            let pending = m.take_suspended();
            if pending.is_empty() {
                return;
            }
            for s in pending {
                let mut log = HookLog::default();
                let answers = s
                    .pending
                    .calls
                    .iter()
                    .map(|c| self.serve(c, &mut log))
                    .collect();
                let ok = m.resume(&mut self.api, s, answers);
                if ok && let Some(d) = &log.decisive {
                    self.violations.push(format!(
                        "step {}: a controller write succeeded although {d}",
                        self.step
                    ));
                }
            }
        }
    }

    fn call(&mut self, cluster: &str, req: HttpRequest, ok: &[u16]) -> (u16, Value) {
        let resp = self.drive(cluster, &req, None).response();
        let v = resp.value().unwrap_or(Value::Null);
        if !ok.contains(&resp.status) {
            self.violations.push(format!(
                "step {}: {cluster} {} {}?{} -> {} {}",
                self.step, req.method, req.path, req.query, resp.status, v["message"]
            ));
        }
        (resp.status, v)
    }

    fn pick<'b>(&self, xs: &[&'b str]) -> &'b str {
        xs[self.rng.below(xs.len() as u64) as usize]
    }
}

/// A client-go-style informer: list, then watch from the list's
/// resourceVersion; relist on 410.
#[derive(Debug, Default)]
struct Informer {
    rv: u64,
    cursor: Option<WatchCursor>,
    mirror: Mirror,
    relists: u32,
}

impl Informer {
    fn relist(&mut self, sim: &mut Sim<'_>, cluster: &str) {
        self.relists += 1;
        self.cursor = None;
        self.mirror.clear();
        let limit = 1 + sim.rng.below(6);
        let mut cont = String::new();
        loop {
            let q = if cont.is_empty() {
                format!("{CMS}?limit={limit}")
            } else {
                format!("{CMS}?limit={limit}&continue={cont}")
            };
            let (s, l) = sim.call(cluster, HttpRequest::new("GET", &q), &[200, 410]);
            if s == 410 {
                // The list fell out of history between pages: start over.
                self.mirror.clear();
                cont.clear();
                continue;
            }
            for item in l["items"].as_array().into_iter().flatten() {
                let (k, v) = entry(item);
                self.mirror.insert(k, v);
            }
            self.rv = l["metadata"]["resourceVersion"]
                .as_str()
                .and_then(|s| s.parse().ok())
                .unwrap_or(0);
            match l["metadata"]["continue"].as_str() {
                Some(c) => cont = c.to_owned(),
                None => break,
            }
        }
    }

    /// Reads the watch; faults (ADR 0034) break or expire it in the API.
    fn sync(&mut self, sim: &mut Sim<'_>, cluster: &str) {
        if self.cursor.is_none() {
            let q = format!(
                "{CMS}?watch=1&allowWatchBookmarks=true&resourceVersion={}",
                self.rv
            );
            match sim.api.handle(cluster, &HttpRequest::new("GET", &q)) {
                Reply::Watch(c) => self.cursor = Some(c),
                Reply::Response(r) => {
                    sim.violations
                        .push(format!("{cluster}: watch refused: {}", r.status));
                    return;
                }
                Reply::Stream(_) | Reply::Admission(_) => {
                    sim.violations.push(format!(
                        "{cluster}: a watch answered as a stream or admission"
                    ));
                    return;
                }
            }
        }
        let mut cursor = self.cursor.take().expect("set above");
        let batch = sim.api.watch_poll(&mut cursor);
        for e in &batch.events {
            let obj = &e["object"];
            let t = e["type"].as_str().unwrap_or("");
            if t == "ERROR" {
                if obj["code"] != 410 {
                    sim.violations.push(format!("{cluster}: watch error {obj}"));
                }
                return self.relist(sim, cluster);
            }
            let rv = rv_of(obj);
            let monotonic = if t == "BOOKMARK" {
                rv >= self.rv
            } else {
                rv > self.rv
            };
            if !monotonic {
                sim.violations.push(format!(
                    "{cluster}: watch went from rv {} to {rv} ({t})",
                    self.rv
                ));
            }
            self.rv = rv;
            let (k, v) = entry(obj);
            match t {
                "ADDED" | "MODIFIED" => {
                    self.mirror.insert(k, v);
                }
                "DELETED" => {
                    self.mirror.remove(&k);
                }
                _ => {}
            }
        }
        // A closed stream (expired, or broken by a fault): rewatch later
        // from what arrived.
        if !batch.closed {
            self.cursor = Some(cursor);
        }
    }
}

/// A list read one page per step, checked against the list at its
/// resourceVersion once complete.
#[derive(Debug)]
struct Pager {
    ns: &'static str,
    limit: u64,
    cont: String,
    rv: String,
    items: Mirror,
}

pub fn run(seed: u64, cfg: &Config) -> Outcome {
    let simenv = SimEnv::new(seed);
    let rng = simenv.env.rng.clone();
    let fired: Arc<Mutex<Vec<String>>> = Arc::default();
    let mut faults = 0usize;
    let mut sim = Sim {
        api: {
            let mut api = Api::with_log_capacity(simenv.env.clone(), cfg.log_capacity);
            let f = Arc::clone(&fired);
            api.set_fault_sink(kubemu_api::FaultSink(Arc::new(move |c, i| {
                f.lock().expect("sink poisoned").push(format!("{c} {i}"));
            })));
            api
        },
        rng: rng.as_ref(),
        trace: String::new(),
        violations: Vec::new(),
        step: 0,
        restarts: BTreeMap::new(),
        records: BTreeMap::new(),
        tokens: Vec::new(),
        leases: BTreeMap::new(),
        proxies: BTreeMap::new(),
    };
    let mut informers: BTreeMap<String, Informer> = BTreeMap::new();
    let mut pagers: BTreeMap<String, Pager> = BTreeMap::new();
    let mut managers: BTreeMap<String, Manager> = BTreeMap::new();
    let mut tables: BTreeMap<String, Applied> = BTreeMap::new();
    for (i, c) in CLUSTERS.into_iter().enumerate() {
        sim.api.add_cluster_with(c, network(i as u8));
        sim.api.advertise(c, advertised(i as u8));
        let (m, t, rec, px) = controllers(&simenv, &sim.api, c);
        sim.proxies.insert(c.to_owned(), px);
        managers.insert(c.to_owned(), m);
        tables.insert(c.to_owned(), t);
        sim.records.insert(c.to_owned(), rec);
        sim.call(
            c,
            HttpRequest::new("POST", "/api/v1/namespaces")
                .json(&json!({"metadata": {"name": "team"}})),
            &[201],
        );
        install_gateway_api(&mut sim, c);
        let mut i = Informer::default();
        i.relist(&mut sim, c);
        informers.insert(c.to_owned(), i);
        if !cfg.faults.is_null() {
            let mut object = cfg.faults.clone();
            object["seed"] = json!(seed);
            let s = sim
                .api
                .parse_faults(&object)
                .expect("the sim's FaultSchedule is valid");
            sim.api.faults(c).expect("cluster exists").apply(s);
        }
    }
    let mut forks = 0u32;
    let mut snapshots: Vec<kubemu_snapshot::Snapshot> = Vec::new();

    for step in 0..cfg.steps {
        sim.step = step;
        simenv.clock.advance(Duration::from_millis(rng.below(2000)));
        let names: Vec<String> = informers.keys().cloned().collect();
        let cluster = names[rng.below(names.len() as u64) as usize].clone();
        let c = cluster.as_str();
        let ns = sim.pick(&NAMESPACES);
        let name = format!("cm-{}", rng.below(cfg.keys_per_namespace));
        let path = format!("{}/{name}", cms(ns));

        let what = match rng.below(57) {
            0..=4 => {
                let mut body =
                    json!({"metadata": {"name": name}, "data": {"v": rng.next_u64().to_string()}});
                if rng.chance(0.3) {
                    body["metadata"]["finalizers"] = json!([FINALIZER]);
                }
                let (s, _) = sim.call(c, HttpRequest::new("POST", &cms(ns)).json(&body), CREATE_OK);
                format!("create {ns}/{name} -> {s}")
            }
            5..=7 => {
                let (s, mut obj) = sim.call(c, HttpRequest::new("GET", &path), &[200, 404]);
                if s == 200 {
                    obj["data"] = json!({"v": rng.next_u64().to_string()});
                    if rng.chance(0.2) {
                        // A stale write: conflicts unless nothing changed.
                        obj["metadata"]["resourceVersion"] = json!((rv_of(&obj) - 1).to_string());
                    }
                    let (s, _) =
                        sim.call(c, HttpRequest::new("PUT", &path).json(&obj), &[200, 409]);
                    format!("update {ns}/{name} -> {s}")
                } else {
                    format!("update {ns}/{name} -> missing")
                }
            }
            8..=10 => {
                let v = rng.next_u64().to_string();
                let (ct, body) = match rng.below(3) {
                    0 => ("application/merge-patch+json", json!({"data": {"v": v}})),
                    1 => (
                        "application/strategic-merge-patch+json",
                        json!({"data": {"v": v}, "metadata": {"labels": {"p": "1"}}}),
                    ),
                    _ => (
                        "application/json-patch+json",
                        json!([{"op": "add", "path": "/data", "value": {"v": v}}]),
                    ),
                };
                let (s, _) = sim.call(
                    c,
                    HttpRequest::new("PATCH", &path)
                        .json(&body)
                        .with_content_type(ct),
                    &[200, 404],
                );
                format!("patch {ns}/{name} {ct} -> {s}")
            }
            11..=13 => {
                let (s, _) = sim.call(c, HttpRequest::new("DELETE", &path), &[200, 404]);
                format!("delete {ns}/{name} -> {s}")
            }
            14 => {
                // Release the finalizer of a deleting object.
                let (s, mut obj) = sim.call(c, HttpRequest::new("GET", &path), &[200, 404]);
                if s == 200 && obj["metadata"]["deletionTimestamp"].is_string() {
                    obj["metadata"]["finalizers"] = json!([]);
                    let (s, _) =
                        sim.call(c, HttpRequest::new("PUT", &path).json(&obj), &[200, 409]);
                    format!("release {ns}/{name} -> {s}")
                } else {
                    format!("release {ns}/{name} -> nothing")
                }
            }
            15 if names.len() < cfg.max_clusters => {
                // Save `c`, then fork a snapshot: usually that one, or one
                // saved earlier, of any cluster (ADR 0033).
                let snap = kubemu_snapshot::Snapshot::save(
                    &sim.api,
                    c,
                    vec![
                        format!("{}-node", root_of(c)),
                        format!("{}-node-2", root_of(c)),
                    ],
                    &volume_root(c),
                )
                .expect("cluster exists");
                snapshots.push(snap);
                let pick = if rng.chance(0.7) {
                    snapshots.len() - 1
                } else {
                    rng.below(snapshots.len() as u64) as usize
                };
                let snap = &snapshots[pick];
                forks += 1;
                let to = format!("{}.{forks}", snap.source());
                snap.fork(&mut sim.api, &to, &volume_root(&to))
                    .expect("fork target is new");
                check_fork(&mut sim, snap, &to);
                // The fork's informer resumes from its parent's state when
                // the snapshot is fresh, else lists afresh.
                let i = match informers.get(snap.source()) {
                    Some(parent) if pick == snapshots.len() - 1 => Informer {
                        rv: parent.rv,
                        cursor: None,
                        mirror: parent.mirror.clone(),
                        relists: 0,
                    },
                    _ => {
                        let mut i = Informer {
                            rv: 0,
                            cursor: None,
                            mirror: Mirror::new(),
                            relists: 0,
                        };
                        i.relist(&mut sim, &to);
                        i
                    }
                };
                informers.insert(to.clone(), i);
                let (m, t, rec, px) = controllers(&simenv, &sim.api, &to);
                sim.proxies.insert(to.clone(), px);
                managers.insert(to.clone(), m);
                tables.insert(to.clone(), t);
                sim.records.insert(to.clone(), rec);
                format!("fork {} of {} -> {to}", pick, snap.source())
            }
            16..=17 => match pagers.remove(c) {
                None => {
                    let p = Pager {
                        ns,
                        limit: 1 + rng.below(3),
                        cont: String::new(),
                        rv: String::new(),
                        items: Mirror::new(),
                    };
                    pagers.insert(c.to_owned(), p);
                    "pager start".into()
                }
                Some(mut p) => {
                    let q = if p.cont.is_empty() {
                        format!("{}?limit={}", cms(p.ns), p.limit)
                    } else {
                        format!("{}?limit={}&continue={}", cms(p.ns), p.limit, p.cont)
                    };
                    let (s, l) = sim.call(c, HttpRequest::new("GET", &q), &[200, 410]);
                    if s == 200 {
                        if !p.rv.is_empty() && l["metadata"]["resourceVersion"] != p.rv.as_str() {
                            sim.violations
                                .push(format!("{c}: page changed resourceVersion"));
                        }
                        p.rv = l["metadata"]["resourceVersion"]
                            .as_str()
                            .unwrap_or("")
                            .to_owned();
                        for item in l["items"].as_array().into_iter().flatten() {
                            let (k, v) = entry(item);
                            p.items.insert(k, v);
                        }
                        match l["metadata"]["continue"].as_str() {
                            Some(cont) => {
                                p.cont = cont.to_owned();
                                pagers.insert(c.to_owned(), p);
                            }
                            None => {
                                // The whole list must equal the list at its rv.
                                let q = format!(
                                    "{}?resourceVersion={}&resourceVersionMatch=Exact",
                                    cms(p.ns),
                                    p.rv
                                );
                                let (s, l) = sim.call(c, HttpRequest::new("GET", &q), &[200, 410]);
                                if s == 200 {
                                    let exact: Mirror = l["items"]
                                        .as_array()
                                        .into_iter()
                                        .flatten()
                                        .map(entry)
                                        .collect();
                                    if exact != p.items {
                                        sim.violations.push(format!(
                                            "{c}: paginated list differs from the list at rv {}",
                                            p.rv
                                        ));
                                    }
                                }
                            }
                        }
                    }
                    format!("pager page -> {s}")
                }
            },
            24..=25 => {
                // A dependent of an existing configmap.
                let (s, owner) = sim.call(c, HttpRequest::new("GET", &path), &[200, 404]);
                if s == 200 {
                    let dep = format!("dep-{}", rng.below(cfg.keys_per_namespace));
                    let body = json!({"metadata": {"name": dep, "ownerReferences": [{
                        "apiVersion": "v1", "kind": "ConfigMap",
                        "name": object::name(&owner), "uid": object::uid(&owner),
                    }]}});
                    let (s, _) =
                        sim.call(c, HttpRequest::new("POST", &cms(ns)).json(&body), CREATE_OK);
                    format!("dependent {ns}/{dep} of {name} -> {s}")
                } else {
                    format!("dependent of {ns}/{name} -> no owner")
                }
            }
            26 => {
                let policy = sim.pick(&["Background", "Foreground", "Orphan"]);
                let req =
                    HttpRequest::new("DELETE", &path).json(&json!({"propagationPolicy": policy}));
                let (s, _) = sim.call(c, req, &[200, 404]);
                format!("delete {ns}/{name} {policy} -> {s}")
            }
            27 => {
                let pod = format!("pod-{}", rng.below(4));
                let p = format!("/api/v1/namespaces/{ns}/pods");
                if rng.chance(0.6) {
                    let app = sim.pick(&["web", "db"]);
                    let (spec, annotations) = pod_spec(&sim);
                    let body = json!({"metadata": {"name": pod, "labels": {"app": app},
                        "annotations": annotations}, "spec": spec});
                    let (s, _) = sim.call(c, HttpRequest::new("POST", &p).json(&body), CREATE_OK);
                    format!("create pod {ns}/{pod} -> {s}")
                } else {
                    let (s, _) = sim.call(
                        c,
                        HttpRequest::new("DELETE", &format!("{p}/{pod}")),
                        &[200, 404],
                    );
                    format!("delete pod {ns}/{pod} -> {s}")
                }
            }
            18..=20 | 28 => {
                let svc = sim.pick(&SERVICES);
                let p = format!("/api/v1/namespaces/{ns}/services");
                let one = format!("{p}/{svc}");
                let cidr = sim.api.network(c).expect("cluster exists").service_cidr;
                match rng.below(6) {
                    0..=3 => {
                        let app = sim.pick(&["web", "db"]);
                        let mut spec = json!({"selector": {"app": app},
                            "ports": [{"port": 80, "targetPort": "http", "protocol": "TCP"}]});
                        // Requested IPs may be taken (422); allocation may
                        // find the CIDR full (500).
                        let ok: &[u16] = match rng.below(4) {
                            0 => {
                                let host = rng.below(6) as u32;
                                let ip =
                                    std::net::Ipv4Addr::from(u32::from(cidr.first_host()) + host);
                                spec["clusterIP"] = json!(ip.to_string());
                                &[201, 403, 404, 409, 422]
                            }
                            1 => {
                                spec["clusterIP"] = json!("None");
                                CREATE_OK
                            }
                            _ => &[201, 403, 404, 409, 500],
                        };
                        let body = json!({"metadata": {"name": svc}, "spec": spec});
                        let (s, _) = sim.call(c, HttpRequest::new("POST", &p).json(&body), ok);
                        format!("create service {ns}/{svc} -> {s}")
                    }
                    4 => {
                        // An update that leaves the cluster IPs out keeps them.
                        let (s, mut obj) = sim.call(c, HttpRequest::new("GET", &one), &[200, 404]);
                        if s == 200 {
                            let before = obj["spec"]["clusterIPs"].clone();
                            if let Some(spec) = obj["spec"].as_object_mut() {
                                spec.remove("clusterIP");
                                spec.remove("clusterIPs");
                            }
                            obj["metadata"]["labels"] = json!({"v": rng.below(9).to_string()});
                            let (s, after) =
                                sim.call(c, HttpRequest::new("PUT", &one).json(&obj), &[200, 409]);
                            if s == 200 && after["spec"]["clusterIPs"] != before {
                                sim.violations.push(format!(
                                    "step {step}: {c} update of {ns}/{svc} moved its IPs from {before} to {}",
                                    after["spec"]["clusterIPs"]
                                ));
                            }
                            format!("update service {ns}/{svc} -> {s}")
                        } else {
                            format!("update service {ns}/{svc} -> missing")
                        }
                    }
                    _ => {
                        // Sometimes the `kubernetes` Service, which the
                        // bootstrap controller recreates.
                        let svc = if ns == "default" && rng.chance(0.25) {
                            "kubernetes"
                        } else {
                            svc
                        };
                        let one = format!("{p}/{svc}");
                        let (s, _) = sim.call(c, HttpRequest::new("DELETE", &one), &[200, 404]);
                        format!("delete service {ns}/{svc} -> {s}")
                    }
                }
            }
            29 => {
                if rng.chance(0.3) {
                    let (s, _) = sim.call(
                        c,
                        HttpRequest::new("DELETE", "/api/v1/namespaces/team"),
                        &[200, 404],
                    );
                    format!("delete namespace team -> {s}")
                } else {
                    let body = json!({"metadata": {"name": "team"}});
                    let (s, _) = sim.call(
                        c,
                        HttpRequest::new("POST", "/api/v1/namespaces").json(&body),
                        &[201, 409],
                    );
                    format!("create namespace team -> {s}")
                }
            }
            34..=36 => deployment_client(&mut sim, c, ns),
            37..=38 => workload_client(&mut sim, c, ns),
            39 if rng.chance(0.5) => storage_client(&mut sim, c, ns),
            39 => ingress_client(&mut sim, c, ns),
            40..=41 => apply_client(&mut sim, c, ns),
            42..=43 => auth_client(&mut sim, c, ns),
            44..=45 => pdb_client(&mut sim, c, ns),
            46..=47 if rng.chance(0.2) => apiservice_client(&mut sim, c, ns),
            46..=47 => lease_client(&mut sim, c, ns),
            48..=51 => webhook_client(&mut sim, c, ns),
            52 => netpol_client(&mut sim, c, ns),
            54..=56 => gateway_client(&mut sim, c, ns),
            53 => {
                let m = managers.get_mut(c).expect("manager exists");
                connect_client(&mut sim, c, m)
            }
            30..=33 => {
                let m = managers.get_mut(c).expect("manager exists");
                let i = rng.below(m.len() as u64) as usize;
                let r = m.step_one(i, &mut sim.api, c);
                sim.drain_suspended(m);
                format!("controller {} -> {} requests", m.name(i), r.requests)
            }
            _ => {
                let i = informers.get_mut(c).expect("informer exists");
                let mut i = std::mem::take(i);
                i.sync(&mut sim, c);
                let out = format!("sync rv={} relists={}", i.rv, i.relists);
                informers.insert(c.to_owned(), i);
                out
            }
        };
        check_ips(&mut sim, c);
        check_placement(&mut sim, c);
        check_pods(&mut sim, c);
        check_volumes(&mut sim, c);
        check_ingress_table(&mut sim, c);
        check_gateway_table(&mut sim, c);
        for f in std::mem::take(&mut *fired.lock().expect("sink poisoned")) {
            faults += 1;
            let _ = writeln!(sim.trace, "{step} {f}");
        }
        for line in sim.api.take_trace() {
            let _ = writeln!(sim.trace, "{step} {line}");
        }
        let _ = writeln!(sim.trace, "{step} {c} {what}");
    }

    // Clients stop: release our finalizers, let controllers settle, with
    // virtual time jumping to their requeues, then check the end state.
    let names: Vec<String> = informers.keys().cloned().collect();
    for c in &names {
        sim.api.faults(c).expect("cluster exists").clear();
    }
    for c in &names {
        remove_webhooks(&mut sim, c);
        sim.drain_suspended(managers.get_mut(c).expect("manager exists"));
        release_holds(&mut sim, c);
        suspend_cronjobs(&mut sim, c);
        let m = managers.get_mut(c).expect("manager exists");
        // Settle, change every ConfigMap the pods mount (ADR 0020: the
        // update must reach their files), then settle again.
        create_pull_secrets(&mut sim, c);
        for round in 0..2 {
            if round == 1 {
                touch_configmaps(&mut sim, c);
            }
            for _ in 0..50 {
                let n = m.settle(&mut sim.api, c, 50);
                check_pods(&mut sim, c);
                check_ips(&mut sim, c);
                check_placement(&mut sim, c);
                let now = simenv.env.clock.now();
                match m.next_wake() {
                    Some(t) if t > now => simenv.clock.advance(t.saturating_since(now)),
                    _ if n == 0 => break,
                    _ => {}
                }
            }
        }
        check_settled(&mut sim, c);
        check_ingress_settled(&mut sim, c, &tables[c]);
        check_gateways_settled(&mut sim, c);
        // Every pod now holds an IP: connect from them (ADR 0037).
        let m = managers.get_mut(c).expect("manager exists");
        for _ in 0..20 {
            let what = connect_client(&mut sim, c, m);
            let _ = writeln!(sim.trace, "final {c} {what}");
        }
    }

    // Invariant: after catching up without faults, every informer mirrors
    // its cluster exactly.
    let mut relists = 0;
    for c in &names {
        let mut i = informers.remove(c).expect("listed");
        i.sync(&mut sim, c);
        let (_, l) = sim.call(c, HttpRequest::new("GET", CMS), &[200]);
        let truth: Mirror = l["items"]
            .as_array()
            .into_iter()
            .flatten()
            .map(entry)
            .collect();
        if i.mirror != truth {
            sim.violations
                .push(format!("{c}: informer mirror diverged from the cluster"));
        }
        let _ = writeln!(
            sim.trace,
            "final {c} rv={} objects={} relists={}",
            l["metadata"]["resourceVersion"],
            truth.len(),
            i.relists
        );
        relists += i.relists;
    }
    for line in sim.api.take_trace() {
        let _ = writeln!(sim.trace, "final {line}");
    }

    Outcome {
        seed,
        trace_hash: fnv1a(sim.trace.as_bytes()),
        trace_lines: sim.trace.lines().count(),
        faults,
        forks,
        relists,
        denied: sim.trace.matches(" denied (").count(),
        violations: sim.violations,
    }
}

/// Creates, rolls, scales and deletes Deployments; the workload
/// controllers make the pods.
fn deployment_client(sim: &mut Sim<'_>, c: &str, ns: &str) -> String {
    let name = sim.pick(&DEPLOYMENTS);
    let coll = format!("/apis/apps/v1/namespaces/{ns}/deployments");
    let one = format!("{coll}/{name}");
    let image = format!("app:{}", sim.rng.below(3));
    match sim.rng.below(5) {
        0 => {
            let app = sim.pick(&["web", "db"]);
            let strategy = match sim.rng.below(3) {
                0 => json!({"type": "Recreate"}),
                1 => json!({"type": "RollingUpdate"}),
                _ => {
                    let pick = |r: &dyn Rng| match r.below(3) {
                        0 => json!(0),
                        1 => json!(1),
                        _ => json!("50%"),
                    };
                    json!({"type": "RollingUpdate", "rollingUpdate": {
                        "maxSurge": pick(sim.rng), "maxUnavailable": pick(sim.rng)}})
                }
            };
            let body = json!({"metadata": {"name": name}, "spec": {
                "replicas": sim.rng.below(MAX_REPLICAS + 1),
                "revisionHistoryLimit": sim.rng.below(3),
                "strategy": strategy,
                "selector": {"matchLabels": {"deploy": name}},
                "template": {"metadata": {"labels": {"deploy": name, "app": app}},
                    "spec": {"containers": [{"name": "c", "image": image,
                        "ports": [{"name": "http", "containerPort": 8080}]}]}},
            }});
            // 422: maxSurge and maxUnavailable both 0.
            let ok = &[201, 403, 404, 409, 422];
            let (s, _) = sim.call(c, HttpRequest::new("POST", &coll).json(&body), ok);
            format!("create deployment {ns}/{name} -> {s}")
        }
        1 | 2 => {
            let (s, mut d) = sim.call(c, HttpRequest::new("GET", &one), &[200, 404]);
            if s != 200 {
                return format!("roll deployment {ns}/{name} -> missing");
            }
            d["spec"]["template"]["spec"]["containers"][0]["image"] = json!(image);
            let (s, _) = sim.call(c, HttpRequest::new("PUT", &one).json(&d), &[200, 409]);
            format!("roll deployment {ns}/{name} to {image} -> {s}")
        }
        3 => {
            let n = sim.rng.below(MAX_REPLICAS + 1);
            let body = json!({"apiVersion": "autoscaling/v1", "kind": "Scale",
                "metadata": {"name": name, "namespace": ns}, "spec": {"replicas": n}});
            let req = HttpRequest::new("PUT", &format!("{one}/scale")).json(&body);
            let (s, _) = sim.call(c, req, &[200, 404]);
            format!("scale deployment {ns}/{name} to {n} -> {s}")
        }
        _ => {
            let policy = sim.pick(&["Background", "Foreground", "Orphan"]);
            let req = HttpRequest::new("DELETE", &one).json(&json!({"propagationPolicy": policy}));
            let (s, _) = sim.call(c, req, &[200, 404]);
            format!("delete deployment {ns}/{name} {policy} -> {s}")
        }
    }
}

/// Invariant: a fork starts as its snapshot, apart from its provisioned
/// volumes, which moved under its own root (ADR 0033).
fn check_fork(sim: &mut Sim<'_>, snap: &kubemu_snapshot::Snapshot, fork: &str) {
    let Ok(cs) = sim.api.store().cluster(fork) else {
        sim.violations.push(format!("{fork}: fork missing"));
        return;
    };
    let was = snap.state().store();
    let (from, to) = (snap.volume_root(), volume_root(fork));
    let mut bad = Vec::new();
    if cs.len() != was.len() {
        bad.push(format!("{} objects, snapshot had {}", cs.len(), was.len()));
    }
    for (k, o) in was.iter() {
        let Some(now) = cs.get(k) else {
            bad.push(format!("{k:?} missing"));
            continue;
        };
        let mut expect = (*o.value).clone();
        if let Some(p) = expect["spec"]["hostPath"]["path"].as_str()
            && k.resource == "persistentvolumes"
            && let Some(rest) = p.strip_prefix(&format!("{from}/"))
        {
            expect["spec"]["hostPath"]["path"] = json!(format!("{to}/{rest}"));
        }
        let mut got = (*now.value).clone();
        for v in [&mut expect, &mut got] {
            v["metadata"]["resourceVersion"] = Value::Null;
        }
        if got != expect {
            bad.push(format!("{k:?} differs"));
        }
    }
    sim.violations.extend(
        bad.into_iter()
            .map(|b| format!("{fork}: not its snapshot: {b}")),
    );
}

/// A token a client minted: the cluster it came from and the JWT.
type Minted = (String, String);

/// The fork lineage a cluster belongs to: forks share their root's keys
/// (ADR 0027).
fn root_of(c: &str) -> &str {
    c.split('.').next().unwrap_or(c)
}

fn now_secs(sim: &Sim<'_>) -> u64 {
    sim.api.env().clock.wall().0 / 1_000_000_000
}

/// Whether `token`, minted in `from`, should authenticate in `c` now, as
/// upstream's validator decides: same keys, unexpired (60 s leeway), its
/// ServiceAccount and bound pod still there with the same UIDs. `None`
/// when the answer depends on a boundary second or a pod mid-deletion.
fn token_should_work(sim: &Sim<'_>, c: &str, from: &str, token: &str) -> Option<bool> {
    if root_of(c) != root_of(from) {
        return Some(false);
    }
    let claims = kubemu_api::token::claims(token)?;
    let k8s = &claims["kubernetes.io"];
    let ns = k8s["namespace"].as_str().unwrap_or("");
    let exp = claims["exp"].as_u64().unwrap_or(0) + 60;
    let now = now_secs(sim);
    if now.abs_diff(exp) <= 1 {
        return None;
    }
    if now > exp {
        return Some(false);
    }
    let cs = sim.api.store().cluster(c).ok()?;
    let get = |plural: &str, name: &str| {
        let r = kubemu_controllers::res("", plural);
        cs.get(&object::key(r, ns, name))
            .map(|o| (*o.value).clone())
    };
    let sa = &k8s["serviceaccount"];
    let sa_ok = get("serviceaccounts", sa["name"].as_str().unwrap_or(""))
        .is_some_and(|o| object::uid(&o) == sa["uid"].as_str());
    if !sa_ok {
        return Some(false);
    }
    let pod = &k8s["pod"];
    if pod.is_null() {
        return Some(true);
    }
    match get("pods", pod["name"].as_str().unwrap_or("")) {
        Some(p) if object::uid(&p) == pod["uid"].as_str() => {
            if object::is_deleting(&p) {
                None
            } else {
                Some(true)
            }
        }
        _ => Some(false),
    }
}

/// ServiceAccount tokens (ADR 0027): minted through TokenRequest, some
/// bound to a pod, then sent as they are, forged, or to another cluster,
/// as a bearer token and to TokenReview. Invariant: a token authenticates
/// exactly when [`token_should_work`] says so; a forged one never does.
fn auth_client(sim: &mut Sim<'_>, c: &str, ns: &str) -> String {
    if sim.tokens.is_empty() || sim.rng.chance(0.3) {
        let mut spec = json!({"expirationSeconds": 600 + sim.rng.below(600)});
        let pods = sim
            .call(
                c,
                HttpRequest::new("GET", &format!("/api/v1/namespaces/{ns}/pods")),
                &[200],
            )
            .1;
        let pods = pods["items"].as_array().cloned().unwrap_or_default();
        if !pods.is_empty() && sim.rng.chance(0.5) {
            let p = &pods[sim.rng.below(pods.len() as u64) as usize];
            spec["boundObjectRef"] = json!({"kind": "Pod", "apiVersion": "v1",
                "name": object::name(p), "uid": object::uid(p)});
        }
        let body =
            json!({"apiVersion": "authentication.k8s.io/v1", "kind": "TokenRequest", "spec": spec});
        let path = format!("/api/v1/namespaces/{ns}/serviceaccounts/default/token");
        let (s, v) = sim.call(
            c,
            HttpRequest::new("POST", &path).json(&body),
            &[201, 403, 404, 409],
        );
        if let Some(t) = v["status"]["token"].as_str() {
            if sim.tokens.len() >= 16 {
                sim.tokens.remove(0);
            }
            sim.tokens.push((c.to_owned(), t.to_owned()));
        }
        return format!("mint token {ns}/default -> {s}");
    }
    let (from, mut token) = sim.tokens[sim.rng.below(sim.tokens.len() as u64) as usize].clone();
    let forged = sim.rng.chance(0.25);
    if forged {
        // Another signature: a flipped character in its last part, not
        // the very last, whose low bits are padding a decoder ignores.
        let i = token.len() - 2 - sim.rng.below(10) as usize;
        let ch = if token.as_bytes()[i] == b'A' {
            "B"
        } else {
            "A"
        };
        token.replace_range(i..=i, ch);
    }
    let want = if forged {
        Some(false)
    } else {
        token_should_work(sim, c, &from, &token)
    };
    if sim.rng.chance(0.5) {
        let bound = rbac_binding(sim, c, ns, &token);
        let req = HttpRequest {
            authorization: Some(format!("Bearer {token}")),
            ..HttpRequest::new("GET", &format!("/api/v1/namespaces/{ns}/configmaps"))
        };
        // Authenticated, the request is 200 exactly when the binding the
        // model keeps grants it, else 403 (ADR 0036).
        let authz = if bound { 200 } else { 403 };
        let ok: &[u16] = match want {
            Some(true) => &[authz],
            Some(false) => &[401],
            None => &[authz, 401],
        };
        let (s, _) = sim.call(c, req, ok);
        format!("request with a token from {from} (forged {forged}, bound {bound}) -> {s}")
    } else {
        let body = json!({"apiVersion": "authentication.k8s.io/v1", "kind": "TokenReview", "spec": {"token": token}});
        let req =
            HttpRequest::new("POST", "/apis/authentication.k8s.io/v1/tokenreviews").json(&body);
        let (s, v) = sim.call(c, req, &[201]);
        let got = v["status"]["authenticated"] == true;
        if want.is_some_and(|w| w != got) {
            sim.violations.push(format!(
                "step {}: {c} TokenReview of a token from {from} (forged {forged}) answered authenticated={got}: {}",
                sim.step, v["status"]
            ));
        }
        format!("review a token from {from} (forged {forged}) -> {s} {got}")
    }
}

/// RBAC for [`auth_client`] (ADR 0036): a ClusterRole `sim-read` that
/// lists ConfigMaps, and in `ns` a RoleBinding `sim-read-<sa namespace>` to
/// the token's ServiceAccount, created or deleted at random as the admin.
/// Returns whether that binding exists now, the reference decision.
fn rbac_binding(sim: &mut Sim<'_>, c: &str, ns: &str, token: &str) -> bool {
    let claims = token
        .split('.')
        .nth(1)
        .and_then(kubemu_api::base64::decode_url)
        .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
        .unwrap_or_default();
    let sub = claims["sub"].as_str().unwrap_or("");
    let Some(sa_ns) = sub
        .strip_prefix("system:serviceaccount:")
        .and_then(|r| r.split_once(':'))
        .map(|(n, _)| n.to_owned())
    else {
        return false;
    };
    let role = json!({"apiVersion": "rbac.authorization.k8s.io/v1", "kind": "ClusterRole",
        "metadata": {"name": "sim-read"},
        "rules": [{"apiGroups": [""], "resources": ["configmaps"], "verbs": ["list"]}]});
    sim.call(
        c,
        HttpRequest::new("POST", "/apis/rbac.authorization.k8s.io/v1/clusterroles").json(&role),
        &[201, 409],
    );
    let coll = format!("/apis/rbac.authorization.k8s.io/v1/namespaces/{ns}/rolebindings");
    let name = format!("sim-read-{sa_ns}");
    if sim.rng.chance(0.3) {
        let binding = json!({"apiVersion": "rbac.authorization.k8s.io/v1", "kind": "RoleBinding",
            "metadata": {"name": name},
            "roleRef": {"apiGroup": "rbac.authorization.k8s.io", "kind": "ClusterRole", "name": "sim-read"},
            "subjects": [{"kind": "ServiceAccount", "name": "default", "namespace": sa_ns}]});
        let (s, _) = sim.call(
            c,
            HttpRequest::new("POST", &coll).json(&binding),
            &[201, 403, 404, 409],
        );
        if s == 409 {
            sim.call(
                c,
                HttpRequest::new("DELETE", &format!("{coll}/{name}")),
                &[200, 404],
            );
        }
    }
    sim.call(
        c,
        HttpRequest::new("GET", &format!("{coll}/{name}")),
        &[200, 404],
    )
    .0 == 200
}

/// Budgets over the Deployments' pods (one per Deployment, and one over
/// every `app: web` pod, so a pod may have two) and evictions of random
/// pods. Invariant: each eviction gets what upstream's rules give for the
/// state it met: never more disruptions than `disruptionsAllowed` (ADR
/// 0027).
fn pdb_client(sim: &mut Sim<'_>, c: &str, ns: &str) -> String {
    let coll = format!("/apis/policy/v1/namespaces/{ns}/poddisruptionbudgets");
    let pods_path = format!("/api/v1/namespaces/{ns}/pods");
    match sim.rng.below(6) {
        0 | 1 => {
            let (name, selector) = if sim.rng.chance(0.25) {
                ("pdb-web".to_owned(), json!({"matchLabels": {"app": "web"}}))
            } else {
                let d = sim.pick(&DEPLOYMENTS);
                (format!("pdb-{d}"), json!({"matchLabels": {"deploy": d}}))
            };
            let mut spec = json!({"selector": selector});
            match sim.rng.below(4) {
                0 => spec["minAvailable"] = json!(sim.rng.below(3)),
                1 => spec["minAvailable"] = json!("50%"),
                2 => spec["maxUnavailable"] = json!(1),
                _ => spec["maxUnavailable"] = json!("50%"),
            }
            if sim.rng.chance(0.3) {
                spec["unhealthyPodEvictionPolicy"] =
                    json!(sim.pick(&["IfHealthyBudget", "AlwaysAllow"]));
            }
            let body = json!({"metadata": {"name": name}, "spec": spec});
            let (s, _) = sim.call(c, HttpRequest::new("POST", &coll).json(&body), CREATE_OK);
            format!("create pdb {ns}/{name} -> {s}")
        }
        2 => {
            let name = sim.pick(&["pdb-app-0", "pdb-app-1", "pdb-web"]);
            let (s, _) = sim.call(
                c,
                HttpRequest::new("DELETE", &format!("{coll}/{name}")),
                &[200, 404],
            );
            format!("delete pdb {ns}/{name} -> {s}")
        }
        _ => {
            let pods = sim.call(c, HttpRequest::new("GET", &pods_path), &[200]).1;
            let pods = pods["items"].as_array().cloned().unwrap_or_default();
            if pods.is_empty() {
                return format!("evict in {ns} -> no pods");
            }
            let pod = pods[sim.rng.below(pods.len() as u64) as usize].clone();
            let name = object::name(&pod).to_owned();
            let budgets: Vec<Value> =
                sim.call(c, HttpRequest::new("GET", &coll), &[200]).1["items"]
                    .as_array()
                    .cloned()
                    .unwrap_or_default()
                    .into_iter()
                    .filter(|b| {
                        kubemu_api::selector_matches(
                            &b["spec"]["selector"],
                            object::labels(&pod).and_then(Value::as_object),
                        )
                    })
                    .collect();
            let phase = pod["status"]["phase"].as_str().unwrap_or("");
            let ready = pod["status"]["conditions"]
                .as_array()
                .into_iter()
                .flatten()
                .any(|c| c["type"] == "Ready" && c["status"] == "True");
            let int = |v: &Value| v.as_i64().unwrap_or(0);
            // (status, Status.status, the budget it must take one from)
            let (want, failure, decrement) = if matches!(phase, "Pending" | "Succeeded" | "Failed")
                || object::is_deleting(&pod)
            {
                (201, false, None)
            } else if budgets.len() > 1 {
                (201, true, None)
            } else if let Some(b) = budgets.first() {
                let st = &b["status"];
                let (h, d) = (int(&st["currentHealthy"]), int(&st["desiredHealthy"]));
                if !ready
                    && (b["spec"]["unhealthyPodEvictionPolicy"] == "AlwaysAllow"
                        || (h >= d && d > 0))
                {
                    (201, false, None)
                } else if int(&st["observedGeneration"]) < int(&b["metadata"]["generation"])
                    || int(&st["disruptionsAllowed"]) <= 0
                {
                    (429, false, None)
                } else {
                    (
                        201,
                        false,
                        Some((object::name(b).to_owned(), int(&st["disruptionsAllowed"]))),
                    )
                }
            } else {
                (201, false, None)
            };
            let body =
                json!({"apiVersion": "policy/v1", "kind": "Eviction", "metadata": {"name": name}});
            let req = HttpRequest::new("POST", &format!("{pods_path}/{name}/eviction")).json(&body);
            let (s, v) = sim.call(c, req, &[want]);
            let got_failure = v["status"] == "Failure";
            if s == 201 && got_failure != failure {
                sim.violations.push(format!(
                    "step {}: {c} eviction of {ns}/{name} answered {v}, want failure={failure}",
                    sim.step
                ));
            }
            if s == 201 && !failure {
                let (gs, after) = sim.call(
                    c,
                    HttpRequest::new("GET", &format!("{pods_path}/{name}")),
                    &[200, 404],
                );
                if gs == 200 && !object::is_deleting(&after) {
                    sim.violations.push(format!(
                        "step {}: {c} evicted pod {ns}/{name} is not being deleted",
                        sim.step
                    ));
                }
            }
            if let (201, Some((b, before))) = (s, decrement) {
                let (_, after) =
                    sim.call(c, HttpRequest::new("GET", &format!("{coll}/{b}")), &[200]);
                let st = &after["status"];
                if int(&st["disruptionsAllowed"]) != before - 1
                    || !st["disruptedPods"][&name].is_string()
                {
                    sim.violations.push(format!("step {}: {c} eviction of {ns}/{name} did not take a disruption from {b}: {st}", sim.step));
                }
            }
            format!("evict pod {ns}/{name} -> {s}")
        }
    }
}

/// Leader-election candidates.
const CANDIDATES: [&str; 3] = ["cand-a", "cand-b", "cand-c"];

/// RFC 3339 with microseconds, as a Lease's `MicroTime`s.
fn micro_time(sim: &Sim<'_>) -> String {
    let ns = sim.api.env().clock.wall().0;
    let s = kubemu_api::meta::rfc3339(ns / 1_000_000_000);
    format!(
        "{}.{:06}Z",
        s.trim_end_matches('Z'),
        (ns % 1_000_000_000) / 1000
    )
}

/// APIServices (ADR 0030) come and go, local or naming a Service in
/// `ns` that may not exist; the settled check reads their conditions.
fn apiservice_client(sim: &mut Sim<'_>, c: &str, ns: &str) -> String {
    let coll = "/apis/apiregistration.k8s.io/v1/apiservices";
    let group = sim.pick(&["local.example.com", "metrics.example.com"]);
    let name = format!("v1.{group}");
    if sim.rng.chance(0.3) {
        let (s, _) = sim.call(
            c,
            HttpRequest::new("DELETE", &format!("{coll}/{name}")),
            &[200, 404],
        );
        return format!("delete apiservice {name} -> {s}");
    }
    let mut spec = json!({"group": group, "version": "v1",
        "groupPriorityMinimum": 100, "versionPriority": 10});
    if group.starts_with("metrics") {
        let svc = sim.pick(&["web", "missing"]);
        spec["service"] = json!({"namespace": ns, "name": svc, "port": 80});
    }
    let body = json!({"metadata": {"name": name}, "spec": spec});
    let (s, _) = sim.call(c, HttpRequest::new("POST", coll).json(&body), CREATE_OK);
    format!("create apiservice {name} -> {s}")
}

/// Leader election as client-go's `LeaseLock` does it: three candidates
/// contend for one Lease per namespace, each acting on the copy it read
/// last, often a stale one. Invariants: a write from a stale copy is
/// refused (409) and one from the current copy succeeds; a candidate
/// takes over only an expired lease, and the holder changes only with
/// `leaseTransitions` + 1.
fn lease_client(sim: &mut Sim<'_>, c: &str, ns: &str) -> String {
    let me = sim.pick(&CANDIDATES);
    let coll = format!("/apis/coordination.k8s.io/v1/namespaces/{ns}/leases");
    let one = format!("{coll}/leader");
    let key = (c.to_owned(), ns.to_owned(), me.to_owned());
    if sim.rng.chance(0.4) || !sim.leases.contains_key(&key) {
        let (s, v) = sim.call(c, HttpRequest::new("GET", &one), &[200, 404]);
        sim.leases
            .insert(key, if s == 200 { v } else { Value::Null });
        return format!("{me} reads lease {ns}/leader -> {s}");
    }
    let copy = sim.leases[&key].clone();
    let (gs, current) = sim.call(c, HttpRequest::new("GET", &one), &[200, 404]);
    let current = if gs == 200 { current } else { Value::Null };
    let now = micro_time(sim);
    let now_s = now_secs(sim);
    if copy.is_null() {
        let body = json!({"metadata": {"name": "leader"}, "spec": {"holderIdentity": me,
            "leaseDurationSeconds": 15, "acquireTime": now, "renewTime": now, "leaseTransitions": 0}});
        // A terminating namespace refuses creates (403) before the store
        // could answer 409.
        let want: &[u16] = if current.is_object() {
            &[403, 409]
        } else {
            &[201, 403, 404]
        };
        let (s, v) = sim.call(c, HttpRequest::new("POST", &coll).json(&body), want);
        sim.leases
            .insert(key, if s == 201 { v } else { Value::Null });
        return format!("{me} creates lease {ns}/leader -> {s}");
    }
    let spec = &copy["spec"];
    let holder = spec["holderIdentity"].as_str().unwrap_or("");
    let renewed = spec["renewTime"]
        .as_str()
        .and_then(kubemu_api::meta::parse_rfc3339)
        .unwrap_or(0);
    let expired = renewed + spec["leaseDurationSeconds"].as_u64().unwrap_or(0) < now_s;
    let mut next = copy.clone();
    let what = if holder == me {
        next["spec"]["renewTime"] = json!(now);
        "renews"
    } else if expired {
        next["spec"]["holderIdentity"] = json!(me);
        next["spec"]["acquireTime"] = json!(now);
        next["spec"]["renewTime"] = json!(now);
        next["spec"]["leaseTransitions"] =
            json!(spec["leaseTransitions"].as_i64().unwrap_or(0) + 1);
        "takes over"
    } else {
        return format!("{me} waits for lease {ns}/leader held by {holder}");
    };
    let fresh = current.is_object()
        && current["metadata"]["resourceVersion"] == copy["metadata"]["resourceVersion"];
    // A PUT to a deleted Lease is a create-on-update: 409 for its stale
    // resourceVersion, or 403 in a terminating namespace.
    let want: &[u16] = if fresh {
        &[200]
    } else if current.is_object() {
        &[409]
    } else {
        &[403, 404, 409]
    };
    let (s, v) = sim.call(c, HttpRequest::new("PUT", &one).json(&next), want);
    if s == 200 {
        let before = &current["spec"];
        let changed = before["holderIdentity"] != v["spec"]["holderIdentity"];
        let t = |x: &Value| x["leaseTransitions"].as_i64().unwrap_or(0);
        if changed && t(&v["spec"]) != t(before) + 1 {
            sim.violations.push(format!(
                "step {}: {c} lease {ns}/leader changed holder without a transition: {}",
                sim.step, v["spec"]
            ));
        }
        sim.leases.insert(key, v);
    } else {
        sim.leases.insert(
            key,
            if current.is_object() {
                current
            } else {
                Value::Null
            },
        );
    }
    format!("{me} {what} lease {ns}/leader -> {s}")
}

/// Webhook configurations the webhook client keeps: (path, name, kind).
const HOOK_CONFIGS: [(&str, &str, &str); 3] = [
    (
        "mutatingwebhookconfigurations",
        "sim-a",
        "MutatingWebhookConfiguration",
    ),
    (
        "mutatingwebhookconfigurations",
        "sim-b",
        "MutatingWebhookConfiguration",
    ),
    (
        "validatingwebhookconfigurations",
        "sim-v",
        "ValidatingWebhookConfiguration",
    ),
];
const HOOKED: &str = "sim.kubemu.dev/hooked";

/// A webhook of configuration `cfg`, its policy in its name, on labelled
/// ConfigMaps only, so other clients' expectations hold.
fn sim_hook(sim: &Sim<'_>, cfg: &str, i: u64) -> Value {
    let policy = sim.pick(&["Fail", "Ignore"]);
    let prefix = if cfg == "sim-v" { "v" } else { "m" };
    let mut h = json!({
        "name": format!("{prefix}{}{i}-{}.sim.kubemu.dev", &cfg[4..], policy.to_lowercase()),
        "clientConfig": {"url": format!("https://{cfg}.hooks.test:8443/{i}")},
        "admissionReviewVersions": ["v1"],
        "sideEffects": sim.pick(&["None", "NoneOnDryRun"]),
        "failurePolicy": policy,
        "objectSelector": {"matchLabels": {HOOKED: "true"}},
        "rules": [{"operations": ["CREATE", "UPDATE", "DELETE"], "apiGroups": [""],
            "apiVersions": ["v1"], "resources": ["configmaps"]}],
    });
    if prefix == "m" {
        h["reinvocationPolicy"] = json!(sim.pick(&["Never", "IfNeeded"]));
    }
    h
}

/// Configures simulated admission webhooks and writes the ConfigMaps they
/// see (ADR 0028): creates (some dry runs), updates that another client
/// races between suspension and resume, patches, applies, deletes and
/// deletecollections. [`Sim::drive`] answers and checks the calls.
fn webhook_client(sim: &mut Sim<'_>, c: &str, ns: &str) -> String {
    let coll = cms(ns);
    let name = format!("hooked-{}", sim.rng.below(4));
    let one = format!("{coll}/{name}");
    // Webhooks may refuse (403) or fail (500, or 400 for a patch they broke).
    const ANY: &[u16] = &[200, 201, 400, 403, 404, 409, 422, 500];
    let mut roll = sim.rng.below(10);
    if (4..=6).contains(&roll) && sim.call(c, HttpRequest::new("GET", &one), &[200, 404]).0 == 404 {
        roll = 2;
    }
    match roll {
        0 | 1 => {
            let (path, cfg, kind) = HOOK_CONFIGS[sim.rng.below(3) as usize];
            let p = format!("/apis/admissionregistration.k8s.io/v1/{path}");
            let hooks: Vec<Value> = (0..1 + sim.rng.below(2))
                .map(|i| sim_hook(sim, cfg, i))
                .collect();
            let body = json!({"apiVersion": "admissionregistration.k8s.io/v1", "kind": kind,
                "metadata": {"name": cfg}, "webhooks": hooks});
            let (s, _) = sim.call(c, HttpRequest::new("POST", &p).json(&body), &[201, 409]);
            if s == 409 {
                let (s, _) = sim.call(c, HttpRequest::new("DELETE", &format!("{p}/{cfg}")), &[200]);
                return format!("delete webhooks {cfg} -> {s}");
            }
            format!("create webhooks {cfg} -> {s}")
        }
        2 | 3 => {
            let body = json!({"metadata": {"name": name, "labels": {HOOKED: "true"}},
                "data": {"v": sim.rng.below(100).to_string()}});
            let dry = if sim.rng.chance(0.2) {
                "?dryRun=All"
            } else {
                ""
            };
            let (s, _) = sim.call(
                c,
                HttpRequest::new("POST", &format!("{coll}{dry}")).json(&body),
                ANY,
            );
            format!("hooked create {ns}/{name}{dry} -> {s}")
        }
        4 | 5 => {
            let (s, mut obj) = sim.call(c, HttpRequest::new("GET", &one), &[200, 404]);
            if s != 200 {
                return format!("hooked update {ns}/{name} -> missing");
            }
            obj["data"] = json!({"v": sim.rng.below(100).to_string()});
            // Unconditional, so a race restarts admission instead of
            // conflicting.
            obj["metadata"]
                .as_object_mut()
                .map(|m| m.remove("resourceVersion"));
            let race = sim.rng.chance(0.5).then(|| {
                HttpRequest::new("PATCH", &one)
                    .json(&json!({"data": {"raced": sim.rng.below(100).to_string()}}))
                    .with_content_type("application/merge-patch+json")
            });
            let resp = sim
                .drive(c, &HttpRequest::new("PUT", &one).json(&obj), race)
                .response();
            if !ANY.contains(&resp.status) {
                sim.violations.push(format!(
                    "step {}: {c} hooked update {ns}/{name} -> {}",
                    sim.step, resp.status
                ));
            }
            format!("hooked update {ns}/{name} -> {}", resp.status)
        }
        6 => {
            let req = HttpRequest::new("PATCH", &one)
                .json(&json!({"data": {"p": sim.rng.below(100).to_string()}}))
                .with_content_type("application/merge-patch+json");
            let (s, _) = sim.call(c, req, ANY);
            format!("hooked patch {ns}/{name} -> {s}")
        }
        7 => {
            let body = json!({"apiVersion": "v1", "kind": "ConfigMap",
                "metadata": {"name": name, "labels": {HOOKED: "true"}},
                "data": {"a": sim.rng.below(100).to_string()}});
            let req = HttpRequest::new("PATCH", &format!("{one}?fieldManager=hooks&force=true"))
                .json(&body)
                .with_content_type("application/apply-patch+yaml");
            let (s, _) = sim.call(c, req, ANY);
            format!("hooked apply {ns}/{name} -> {s}")
        }
        8 => {
            let (s, _) = sim.call(c, HttpRequest::new("DELETE", &one), ANY);
            format!("hooked delete {ns}/{name} -> {s}")
        }
        _ => {
            let q = format!("{coll}?labelSelector={HOOKED}%3Dtrue");
            let (s, _) = sim.call(c, HttpRequest::new("DELETE", &q), ANY);
            format!("hooked deletecollection {ns} -> {s}")
        }
    }
}

/// Removes the webhook configurations once clients stop, so the cluster
/// can settle.
fn remove_webhooks(sim: &mut Sim<'_>, c: &str) {
    for (path, cfg, _) in HOOK_CONFIGS {
        let p = format!("/apis/admissionregistration.k8s.io/v1/{path}/{cfg}");
        sim.call(c, HttpRequest::new("DELETE", &p), &[200, 404]);
    }
}

/// Field managers that server-side apply (ADR 0025).
const APPLIERS: [&str; 3] = ["alice", "bob", "carol"];

/// Server-side apply by several managers over overlapping configurations
/// of the same ConfigMaps and Deployments, with and without force.
/// Invariants: re-applying the same configuration changes nothing (same
/// resourceVersion); after a successful apply the manager owns every
/// field it applied; a conflict names only fields other managers own and
/// never happens under force; managed fields name only fields that exist.
fn apply_client(sim: &mut Sim<'_>, c: &str, ns: &str) -> String {
    let manager = sim.pick(&APPLIERS);
    let force = sim.rng.chance(0.3);
    let (path, body, owned): (String, Value, Vec<Vec<String>>) = if sim.rng.chance(0.7) {
        let name = format!("applied-{}", sim.rng.below(2));
        let mut data = serde_json::Map::new();
        let mut owned = Vec::new();
        for k in ["k0", "k1", "k2"] {
            if sim.rng.chance(0.5) {
                data.insert(k.into(), json!(sim.pick(&["a", "b"])));
                owned.push(vec!["f:data".into(), format!("f:{k}")]);
            }
        }
        // No `data: {}`: Go's omitempty drops it, so applying it again
        // re-adds the field and moves shared ownership, upstream too.
        let mut body = json!({"apiVersion": "v1", "kind": "ConfigMap", "metadata": {"name": name}});
        if !data.is_empty() {
            body["data"] = Value::Object(data);
        }
        if sim.rng.chance(0.5) {
            body["metadata"]["labels"] = json!({"owner": manager});
            owned.push(vec![
                "f:metadata".into(),
                "f:labels".into(),
                "f:owner".into(),
            ]);
        }
        (format!("{}/{name}", cms(ns)), body, owned)
    } else {
        let name = sim.pick(&DEPLOYMENTS);
        let body = json!({"apiVersion": "apps/v1", "kind": "Deployment",
            "metadata": {"name": name}, "spec": {"replicas": sim.rng.below(MAX_REPLICAS + 1)}});
        let path = format!("/apis/apps/v1/namespaces/{ns}/deployments/{name}");
        (path, body, vec![vec!["f:spec".into(), "f:replicas".into()]])
    };
    let q = format!(
        "{path}?fieldManager={manager}{}",
        if force { "&force=true" } else { "" }
    );
    let req = || {
        HttpRequest::new("PATCH", &q)
            .json(&body)
            .with_content_type("application/apply-patch+yaml")
    };
    // 422: a Deployment apply that creates one without a selector or
    // template; 403/404: a terminating or missing namespace.
    let (s, obj) = sim.call(c, req(), &[200, 201, 403, 404, 409, 422]);
    let what = format!("apply {path} as {manager} force={force} -> {s}");
    match s {
        200 | 201 => {
            let entry = obj["metadata"]["managedFields"]
                .as_array()
                .into_iter()
                .flatten()
                .find(|e| {
                    e["manager"] == manager
                        && e["operation"] == "Apply"
                        && e.get("subresource").is_none()
                });
            for p in &owned {
                let has = entry
                    .is_some_and(|e| p.iter().try_fold(&e["fieldsV1"], |v, k| v.get(k)).is_some());
                if !has {
                    sim.violations.push(format!(
                        "step {}: {what}: {manager} does not own {}",
                        sim.step,
                        p.join(".")
                    ));
                }
            }
            if let Some(bad) = stale_managed_fields(&obj) {
                sim.violations.push(format!(
                    "step {}: {what}: managed fields name missing {bad}",
                    sim.step
                ));
            }
            let rv = obj["metadata"]["resourceVersion"].clone();
            let (s2, again) = sim.call(c, req(), &[200]);
            if s2 == 200 && again["metadata"]["resourceVersion"] != rv {
                sim.violations.push(format!(
                    "step {}: {what}: re-apply moved resourceVersion {rv} -> {}",
                    sim.step, again["metadata"]["resourceVersion"]
                ));
            }
        }
        409 => {
            let causes = obj["details"]["causes"]
                .as_array()
                .cloned()
                .unwrap_or_default();
            let foreign = |cause: &Value| {
                cause["reason"] == "FieldManagerConflict"
                    && cause["message"].as_str().is_some_and(|m| {
                        m.starts_with("conflict with ") && !m.contains(&format!("\"{manager}\""))
                    })
            };
            if force || causes.is_empty() || !causes.iter().all(foreign) {
                sim.violations.push(format!(
                    "step {}: {what}: bad conflict {}",
                    sim.step, obj["message"]
                ));
            }
        }
        _ => {}
    }
    what
}

/// A ConfigMap `data` key or label some manager owns that the object no
/// longer has.
fn stale_managed_fields(obj: &Value) -> Option<String> {
    for e in obj["metadata"]["managedFields"]
        .as_array()
        .into_iter()
        .flatten()
    {
        let f = &e["fieldsV1"];
        for (set, at) in [
            (&f["f:data"], &obj["data"]),
            (&f["f:metadata"]["f:labels"], &obj["metadata"]["labels"]),
        ] {
            for k in set.as_object().into_iter().flatten().map(|(k, _)| k) {
                if let Some(k) = k.strip_prefix("f:")
                    && at.get(k).is_none()
                {
                    return Some(format!("{k} (manager {})", e["manager"]));
                }
            }
        }
    }
    None
}

/// A pod template for workload `name`: run-to-completion pods sometimes
/// fail.
fn template(sim: &Sim<'_>, name: &str, restart: &str) -> Value {
    let mut t = json!({"metadata": {"labels": {"wl": name}}, "spec": {
        "restartPolicy": restart,
        "containers": [{"name": "c", "image": format!("app:{}", sim.rng.below(3))}]}});
    if restart != "Always" && sim.rng.chance(0.2) {
        t["metadata"]["annotations"] = json!({kubemu_controllers::kubelet::SIM_EXIT_CODE: "1"});
    }
    t
}

/// Creates, rolls, scales and deletes StatefulSets, DaemonSets, Jobs and
/// CronJobs.
fn workload_client(sim: &mut Sim<'_>, c: &str, ns: &str) -> String {
    let (group, plural, names) = WORKLOADS[sim.rng.below(WORKLOADS.len() as u64) as usize];
    let name = sim.pick(&names);
    let coll = format!("/apis/{group}/v1/namespaces/{ns}/{plural}");
    let one = format!("{coll}/{name}");
    let selector = json!({"matchLabels": {"wl": name}});
    let update = || json!({"type": if sim.rng.chance(0.8) { "RollingUpdate" } else { "OnDelete" }});
    match sim.rng.below(4) {
        0 => {
            let spec = match plural {
                "statefulsets" => {
                    let mut spec = json!({
                        "replicas": sim.rng.below(MAX_REPLICAS + 1),
                        "serviceName": name,
                        "podManagementPolicy": sim.pick(&["OrderedReady", "Parallel"]),
                        "updateStrategy": update(),
                        "selector": selector,
                        "template": template(sim, name, "Always"),
                    });
                    if sim.rng.chance(0.5) {
                        spec["volumeClaimTemplates"] = json!([{"metadata": {"name": "data"},
                            "spec": {"accessModes": ["ReadWriteOnce"],
                                "resources": {"requests": {"storage": "1Gi"}}}}]);
                        spec["template"]["spec"]["containers"][0]["volumeMounts"] =
                            json!([{"name": "data", "mountPath": "/data"}]);
                        spec["persistentVolumeClaimRetentionPolicy"] = json!({
                            "whenDeleted": sim.pick(&["Retain", "Delete"]),
                            "whenScaled": sim.pick(&["Retain", "Delete"]),
                        });
                    }
                    spec
                }
                "daemonsets" => json!({
                    "updateStrategy": update(),
                    "selector": selector,
                    "template": template(sim, name, "Always"),
                }),
                "jobs" => json!({
                    "completions": 1 + sim.rng.below(3),
                    "parallelism": 1 + sim.rng.below(2),
                    "backoffLimit": sim.rng.below(3),
                    "completionMode": sim.pick(&["NonIndexed", "Indexed"]),
                    "template": template(sim, name, sim.pick(&["Never", "OnFailure"])),
                }),
                _ => json!({
                    "schedule": sim.pick(&["* * * * *", "*/2 * * * *", "@hourly"]),
                    "concurrencyPolicy": sim.pick(&["Allow", "Forbid", "Replace"]),
                    "successfulJobsHistoryLimit": sim.rng.below(3),
                    "failedJobsHistoryLimit": sim.rng.below(2),
                    "jobTemplate": {"spec": {
                        "backoffLimit": sim.rng.below(2),
                        "template": template(sim, name, "Never"),
                    }},
                }),
            };
            let body = json!({"metadata": {"name": name}, "spec": spec});
            let (s, _) = sim.call(c, HttpRequest::new("POST", &coll).json(&body), CREATE_OK);
            let mut line = format!("create {plural} {ns}/{name} -> {s}");
            if plural == "statefulsets" && sim.rng.chance(0.5) {
                line.push_str(&autoscale(sim, c, ns, name));
            }
            line
        }
        1 if matches!(plural, "statefulsets" | "daemonsets") => {
            let (s, mut w) = sim.call(c, HttpRequest::new("GET", &one), &[200, 404]);
            if s != 200 {
                return format!("roll {plural} {ns}/{name} -> missing");
            }
            let image = format!("app:{}", sim.rng.below(3));
            w["spec"]["template"]["spec"]["containers"][0]["image"] = json!(image);
            let (s, _) = sim.call(c, HttpRequest::new("PUT", &one).json(&w), &[200, 409]);
            format!("roll {plural} {ns}/{name} to {image} -> {s}")
        }
        2 if plural == "statefulsets" => {
            let n = sim.rng.below(MAX_REPLICAS + 1);
            let body = json!({"apiVersion": "autoscaling/v1", "kind": "Scale",
                "metadata": {"name": name, "namespace": ns}, "spec": {"replicas": n}});
            let req = HttpRequest::new("PUT", &format!("{one}/scale")).json(&body);
            let (s, _) = sim.call(c, req, &[200, 404]);
            format!("scale {plural} {ns}/{name} to {n} -> {s}")
        }
        1 | 2 if plural == "cronjobs" => {
            let suspend = sim.rng.chance(0.5);
            let patch = json!({"spec": {"suspend": suspend}});
            let req = HttpRequest::new("PATCH", &one)
                .json(&patch)
                .with_content_type("application/merge-patch+json");
            let (s, _) = sim.call(c, req, &[200, 404]);
            format!("suspend={suspend} {plural} {ns}/{name} -> {s}")
        }
        _ => {
            // No policy: a Job's pods are orphaned (batch/v1's default).
            let policy = sim.pick(&["", "Background", "Foreground", "Orphan"]);
            let mut req = HttpRequest::new("DELETE", &one);
            if !policy.is_empty() {
                req = req.json(&json!({"propagationPolicy": policy}));
            }
            let (s, _) = sim.call(c, req, &[200, 404]);
            format!("delete {plural} {ns}/{name} {policy} -> {s}")
        }
    }
}

/// Creates or replaces an HPA for StatefulSet `name` (ADR 0039), whose
/// bounds the set's random scaling then strays from.
fn autoscale(sim: &mut Sim<'_>, c: &str, ns: &str, name: &str) -> String {
    let hpas = format!("/apis/autoscaling/v2/namespaces/{ns}/horizontalpodautoscalers");
    sim.call(
        c,
        HttpRequest::new("DELETE", &format!("{hpas}/{name}")),
        &[200, 404],
    );
    let min = 1 + sim.rng.below(MAX_REPLICAS);
    let max = min + sim.rng.below(MAX_REPLICAS - min + 1);
    let body = json!({"metadata": {"name": name}, "spec": {
        "scaleTargetRef": {"apiVersion": "apps/v1", "kind": "StatefulSet", "name": name},
        "minReplicas": min, "maxReplicas": max}});
    let (s, _) = sim.call(c, HttpRequest::new("POST", &hpas).json(&body), CREATE_OK);
    format!("; hpa [{min}, {max}] -> {s}")
}

/// Claims of the default class (provisioned), of class `manual` (bound
/// to static volumes, or Pending), and static volumes coming and going.
/// Bound volumes are not deleted: their protection would hold them for
/// as long as their claim lives, as upstream. Pods with a generic
/// ephemeral volume come and go; `eph-0-scratch` is also a claim name
/// the client takes for itself, which pod `eph-0` must never use.
fn storage_client(sim: &mut Sim<'_>, c: &str, ns: &str) -> String {
    let pvcs = format!("/api/v1/namespaces/{ns}/persistentvolumeclaims");
    let pvs = "/api/v1/persistentvolumes";
    match sim.rng.below(6) {
        4..=5 => {
            let name = sim.pick(&["eph-0", "eph-1"]);
            let pods = format!("/api/v1/namespaces/{ns}/pods");
            if sim.rng.chance(0.4) {
                let (s, _) = sim.call(
                    c,
                    HttpRequest::new("DELETE", &format!("{pods}/{name}")),
                    &[200, 404],
                );
                return format!("delete pod {ns}/{name} -> {s}");
            }
            if name == "eph-0" && sim.rng.chance(0.5) {
                // Take the pod's claim name first.
                let body = json!({"metadata": {"name": "eph-0-scratch"}, "spec": {
                    "accessModes": ["ReadWriteOnce"],
                    "resources": {"requests": {"storage": "1Gi"}}}});
                sim.call(c, HttpRequest::new("POST", &pvcs).json(&body), CREATE_OK);
            }
            let body = json!({"metadata": {"name": name}, "spec": {
                "containers": [{"name": "c", "image": "app:1",
                    "volumeMounts": [{"name": "scratch", "mountPath": "/scratch"}]}],
                "volumes": [{"name": "scratch", "ephemeral": {"volumeClaimTemplate": {"spec": {
                    "accessModes": ["ReadWriteOnce"],
                    "resources": {"requests": {"storage": "1Gi"}}}}}}]}});
            let (s, _) = sim.call(c, HttpRequest::new("POST", &pods).json(&body), CREATE_OK);
            format!("create pod {ns}/{name} with an ephemeral volume -> {s}")
        }
        0 => {
            let name = sim.pick(&["vol-a", "vol-b", "vol-c", "eph-0-scratch"]);
            let mut spec = json!({"accessModes": [sim.pick(&["ReadWriteOnce", "ReadWriteMany"])],
                "resources": {"requests": {"storage": sim.pick(&["1Gi", "2Gi", "5Gi"])}}});
            if sim.rng.chance(0.5) {
                spec["storageClassName"] = json!("manual");
            }
            let body = json!({"metadata": {"name": name}, "spec": spec});
            let (s, _) = sim.call(c, HttpRequest::new("POST", &pvcs).json(&body), CREATE_OK);
            format!("create pvc {ns}/{name} -> {s}")
        }
        1 => {
            let name = sim.pick(&["vol-a", "vol-b", "vol-c", "eph-0-scratch"]);
            let req = HttpRequest::new("DELETE", &format!("{pvcs}/{name}"));
            let (s, _) = sim.call(c, req, &[200, 404]);
            format!("delete pvc {ns}/{name} -> {s}")
        }
        2 => {
            let name = sim.pick(&["pv-1", "pv-2", "pv-3"]);
            let body = json!({"metadata": {"name": name}, "spec": {
                "accessModes": ["ReadWriteOnce", "ReadWriteMany"],
                "capacity": {"storage": sim.pick(&["1Gi", "3Gi"])},
                "storageClassName": "manual",
                "persistentVolumeReclaimPolicy": sim.pick(&["Retain", "Delete"]),
                "hostPath": {"path": format!("/srv/{name}")}}});
            let (s, _) = sim.call(c, HttpRequest::new("POST", pvs).json(&body), CREATE_OK);
            format!("create pv {name} -> {s}")
        }
        _ => {
            let name = sim.pick(&["pv-1", "pv-2", "pv-3"]);
            let one = format!("{pvs}/{name}");
            let (s, pv) = sim.call(c, HttpRequest::new("GET", &one), &[200, 404]);
            if s != 200 || pv["status"]["phase"] == "Bound" {
                return format!("delete pv {name} -> skipped");
            }
            let (s, _) = sim.call(c, HttpRequest::new("DELETE", &one), &[200, 404]);
            format!("delete pv {name} -> {s}")
        }
    }
}

/// Ingress names and the hosts and paths they route.
const INGRESSES: [&str; 3] = ["ing-0", "ing-1", "ing-2"];
const INGRESS_HOSTS: [&str; 4] = ["a.test", "b.test", "*.test", ""];
const INGRESS_PATHS: [&str; 5] = ["/", "/a", "/a/b", "/ab", "/b"];

/// Creates, edits and deletes Ingresses (of kubemu's class, of none, or
/// of an `nginx` class that comes and goes and is sometimes the
/// default), routed to the sim's Services.
fn ingress_client(sim: &mut Sim<'_>, c: &str, ns: &str) -> String {
    let ings = format!("/apis/networking.k8s.io/v1/namespaces/{ns}/ingresses");
    let classes = "/apis/networking.k8s.io/v1/ingressclasses";
    let name = sim.pick(&INGRESSES);
    match sim.rng.below(6) {
        0..=2 => {
            let path = |sim: &Sim<'_>| {
                json!({"path": sim.pick(&INGRESS_PATHS),
                       "pathType": sim.pick(&["Exact", "Prefix", "ImplementationSpecific"]),
                       "backend": {"service": {"name": sim.pick(&SERVICES), "port": {"number": 80}}}})
            };
            let rules: Vec<Value> = (0..1 + sim.rng.below(3))
                .map(|_| {
                    let mut r = json!({"http": {"paths": (0..1 + sim.rng.below(2)).map(|_| path(sim)).collect::<Vec<_>>()}});
                    let h = sim.pick(&INGRESS_HOSTS);
                    if !h.is_empty() {
                        r["host"] = json!(h);
                    }
                    r
                })
                .collect();
            let mut spec = json!({"rules": rules});
            if sim.rng.chance(0.3) {
                spec["defaultBackend"] =
                    json!({"service": {"name": sim.pick(&SERVICES), "port": {"number": 80}}});
            }
            match sim.rng.below(3) {
                0 => spec["ingressClassName"] = json!("kubemu"),
                1 => spec["ingressClassName"] = json!("nginx"),
                _ => {}
            }
            let body = json!({"metadata": {"name": name}, "spec": spec});
            let (s, _) = sim.call(c, HttpRequest::new("POST", &ings).json(&body), CREATE_OK);
            format!("create ingress {ns}/{name} -> {s}")
        }
        3 => {
            let req = HttpRequest::new("DELETE", &format!("{ings}/{name}"));
            let (s, _) = sim.call(c, req, &[200, 404]);
            format!("delete ingress {ns}/{name} -> {s}")
        }
        4 => {
            let mut body = json!({"metadata": {"name": "nginx"},
                "spec": {"controller": "k8s.io/ingress-nginx"}});
            if sim.rng.chance(0.5) {
                body["metadata"]["annotations"] =
                    json!({kubemu_ingress::DEFAULT_CLASS_ANNOTATION: "true"});
            }
            let (s, _) = sim.call(
                c,
                HttpRequest::new("POST", classes).json(&body),
                &[201, 409],
            );
            format!("create ingressclass nginx -> {s}")
        }
        _ => {
            let req = HttpRequest::new("DELETE", &format!("{classes}/nginx"));
            let (s, _) = sim.call(c, req, &[200, 404]);
            format!("delete ingressclass nginx -> {s}")
        }
    }
}

/// Gateway API (ADR 0040): Gateway and HTTPRoute names, the listener
/// names the sim gives Gateways, and an implementation other than kubemu.
const GATEWAYS: [&str; 2] = ["gw-0", "gw-1"];
const ROUTES: [&str; 3] = ["route-0", "route-1", "route-2"];
const LISTENERS: [&str; 3] = ["l0", "l1", "l2"];
const OTHER_GATEWAY_CONTROLLER: &str = "example.com/other-gateway";

/// Gateway API's CRDs (without their schemas) and a GatewayClass of
/// another implementation; the gateway controller adds `kubemu`.
fn install_gateway_api(sim: &mut Sim<'_>, c: &str) {
    let g = kubemu_ingress::gateway::GROUP;
    for (kind, plural, scope) in [
        ("GatewayClass", "gatewayclasses", "Cluster"),
        ("Gateway", "gateways", "Namespaced"),
        ("HTTPRoute", "httproutes", "Namespaced"),
        ("ReferenceGrant", "referencegrants", "Namespaced"),
    ] {
        let crd = json!({"metadata": {"name": format!("{plural}.{g}"),
                "annotations": {"gateway.networking.k8s.io/bundle-version": "v1.7.0"}},
            "spec": {"group": g, "names": {"kind": kind, "plural": plural}, "scope": scope,
                "versions": [{"name": "v1", "served": true, "storage": true, "subresources": {"status": {}},
                    "schema": {"openAPIV3Schema": {"type": "object", "x-kubernetes-preserve-unknown-fields": true}}}]}});
        let req = HttpRequest::new(
            "POST",
            "/apis/apiextensions.k8s.io/v1/customresourcedefinitions",
        )
        .json(&crd);
        sim.call(c, req, &[201]);
    }
    let other = json!({"metadata": {"name": "other"}, "spec": {"controllerName": OTHER_GATEWAY_CONTROLLER}});
    let req = HttpRequest::new("POST", &format!("/apis/{g}/v1/gatewayclasses")).json(&other);
    sim.call(c, req, &[201]);
}

/// Creates and deletes Gateways (of kubemu's class or another's, with
/// HTTP and TCP listeners), HTTPRoutes attached to them by name or
/// listener, across namespaces, with weighted backends in either
/// namespace, and ReferenceGrants for those backends. Listener and route
/// hostnames always intersect, so attachment depends on names,
/// protocols and namespaces only.
fn gateway_client(sim: &mut Sim<'_>, c: &str, ns: &str) -> String {
    let g = kubemu_ingress::gateway::GROUP;
    let other_ns = if ns == "default" { "team" } else { "default" };
    let gws = format!("/apis/{g}/v1/namespaces/{ns}/gateways");
    let routes = format!("/apis/{g}/v1/namespaces/{ns}/httproutes");
    let grants = format!("/apis/{g}/v1/namespaces/{ns}/referencegrants");
    match sim.rng.below(8) {
        0..=1 => {
            let name = sim.pick(&GATEWAYS);
            let listeners: Vec<Value> = LISTENERS[..1 + sim.rng.below(3) as usize]
                .iter()
                .map(|l| {
                    let mut v = json!({"name": l, "port": if sim.rng.chance(0.5) { 80 } else { 8080 },
                        "protocol": sim.pick(&["HTTP", "HTTP", "TCP"]),
                        "allowedRoutes": {"namespaces": {"from": sim.pick(&["Same", "All"])}}});
                    let h = sim.pick(&["", "a.test", "*.test"]);
                    if !h.is_empty() {
                        v["hostname"] = json!(h);
                    }
                    v
                })
                .collect();
            let class = sim.pick(&["kubemu", "kubemu", "other"]);
            let body = json!({"metadata": {"name": name},
                "spec": {"gatewayClassName": class, "listeners": listeners}});
            let (s, _) = sim.call(c, HttpRequest::new("POST", &gws).json(&body), CREATE_OK);
            format!("create gateway {ns}/{name} ({class}) -> {s}")
        }
        2..=4 => {
            let name = sim.pick(&ROUTES);
            let parents: Vec<Value> = (0..1 + sim.rng.below(2))
                .map(|_| {
                    let mut p = json!({"name": sim.pick(&GATEWAYS)});
                    if sim.rng.chance(0.3) {
                        p["namespace"] = json!(other_ns);
                    }
                    if sim.rng.chance(0.4) {
                        p["sectionName"] = json!(sim.pick(&LISTENERS));
                    }
                    p
                })
                .collect();
            let rules: Vec<Value> = (0..1 + sim.rng.below(2))
                .map(|_| {
                    let backends: Vec<Value> = (0..1 + sim.rng.below(2))
                        .map(|_| {
                            let mut b = json!({"name": sim.pick(&SERVICES), "port": 80,
                                "weight": sim.rng.below(3)});
                            if sim.rng.chance(0.2) {
                                b["namespace"] = json!(other_ns);
                            }
                            b
                        })
                        .collect();
                    json!({"matches": [{"path": {"type": sim.pick(&["Exact", "PathPrefix"]),
                        "value": sim.pick(&INGRESS_PATHS)}}], "backendRefs": backends})
                })
                .collect();
            let mut spec = json!({"parentRefs": parents, "rules": rules});
            if sim.rng.chance(0.5) {
                spec["hostnames"] = json!(["a.test"]);
            }
            let body = json!({"metadata": {"name": name}, "spec": spec});
            let (s, _) = sim.call(c, HttpRequest::new("POST", &routes).json(&body), CREATE_OK);
            format!("create httproute {ns}/{name} -> {s}")
        }
        5 => {
            let name = sim.pick(&GATEWAYS);
            let req = HttpRequest::new("DELETE", &format!("{gws}/{name}"));
            let (s, _) = sim.call(c, req, &[200, 404]);
            format!("delete gateway {ns}/{name} -> {s}")
        }
        6 => {
            let name = sim.pick(&ROUTES);
            let req = HttpRequest::new("DELETE", &format!("{routes}/{name}"));
            let (s, _) = sim.call(c, req, &[200, 404]);
            format!("delete httproute {ns}/{name} -> {s}")
        }
        _ if sim.rng.chance(0.5) => {
            // Lets routes in the other namespace use this one's Services.
            let mut to = json!({"group": "", "kind": "Service"});
            if sim.rng.chance(0.5) {
                to["name"] = json!(sim.pick(&SERVICES));
            }
            let body = json!({"metadata": {"name": "grant"}, "spec": {
                "from": [{"group": g, "kind": "HTTPRoute", "namespace": other_ns}], "to": [to]}});
            let (s, _) = sim.call(c, HttpRequest::new("POST", &grants).json(&body), CREATE_OK);
            format!("create referencegrant {ns}/grant -> {s}")
        }
        _ => {
            let req = HttpRequest::new("DELETE", &format!("{grants}/grant"));
            let (s, _) = sim.call(c, req, &[200, 404]);
            format!("delete referencegrant {ns}/grant -> {s}")
        }
    }
}

/// Whether Gateway `gw`'s class is kubemu's, from the stored classes.
fn kubemu_gateway(classes: &[Value], gw: &Value) -> bool {
    !object::is_deleting(gw)
        && classes.iter().any(|k| {
            object::name(k) == gw["spec"]["gatewayClassName"]
                && k["spec"]["controllerName"] == kubemu_ingress::gateway::CONTROLLER
        })
}

/// Gateway API routing invariants after every step (ADR 0040), from the
/// stored objects: every served rule comes from a live HTTPRoute that
/// names a live Gateway of kubemu's class as a parent; a rule's
/// resolved backends are the ready endpoints of the named Service, in
/// another namespace only with a ReferenceGrant there.
fn check_gateway_table(sim: &mut Sim<'_>, c: &str) {
    let o = ingress_objects(sim, c);
    let t = build_table(&o);
    let [_, _, services, slices, _, classes, gws, routes, grants, _] = &o;
    let mut bad = Vec::new();
    for r in t
        .gateway
        .http
        .values()
        .chain(t.gateway.https.values())
        .flatten()
    {
        let mut l = r.listener.splitn(3, '/');
        let (gns, gname) = (l.next().unwrap_or(""), l.next().unwrap_or(""));
        let owned = gws.iter().any(|g| {
            object::namespace(g) == gns && object::name(g) == gname && kubemu_gateway(classes, g)
        });
        if !owned {
            bad.push(format!(
                "{} served for {}, not a kubemu Gateway",
                r.route, r.listener
            ));
        }
        let mut k = r.route.splitn(3, '/');
        let (rns, rname) = (k.next().unwrap_or(""), k.next().unwrap_or(""));
        let names_it = routes.iter().any(|x| {
            object::namespace(x) == rns
                && object::name(x) == rname
                && !object::is_deleting(x)
                && x["spec"]["parentRefs"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .any(|p| p["name"] == gname && p["namespace"].as_str().unwrap_or(rns) == gns)
        });
        if !names_it {
            bad.push(format!(
                "{} served for {} without naming it",
                r.route, r.listener
            ));
        }
        for b in &r.backends {
            let Ok(Target::Service { service, endpoints }) = &b.target else {
                continue;
            };
            let (ns, rest) = service.split_once('/').unwrap_or(("", ""));
            let name = rest.split(':').next().unwrap_or("");
            let exists = services
                .iter()
                .any(|s| object::namespace(s) == ns && object::name(s) == name);
            let granted = ns == rns
                || grants.iter().any(|g| {
                    object::namespace(g) == ns
                        && g["spec"]["from"][0]["namespace"] == rns
                        && g["spec"]["to"][0]["name"]
                            .as_str()
                            .is_none_or(|n| n == name)
                });
            let want = ready_endpoints(slices, ns, name);
            let mut have: Vec<String> = endpoints.iter().map(|e| e.to_string()).collect();
            have.sort();
            if !exists || !granted || have != want {
                bad.push(format!(
                    "{} routes to {service} at {have:?}, want {want:?} (granted: {granted})",
                    r.route
                ));
            }
        }
    }
    for b in bad {
        sim.violations
            .push(format!("step {}: {c}: gateway: {b}", sim.step));
    }
}

/// Once settled: kubemu's Gateways carry the ingress address and, per
/// listener, `attachedRoutes` equal to the live routes that name the
/// Gateway (and the listener, if they name one) from a namespace the
/// listener allows, when its protocol is HTTP; other Gateways have no
/// status; kubemu's HTTPRoute parent entries are exactly the parentRefs
/// to kubemu's Gateways.
fn check_gateways_settled(sim: &mut Sim<'_>, c: &str) {
    let o = ingress_objects(sim, c);
    let [_, _, _, _, _, classes, gws, routes, ..] = &o;
    let ctrl = kubemu_ingress::gateway::CONTROLLER;
    let mut bad = Vec::new();
    let live: Vec<&Value> = routes.iter().filter(|r| !object::is_deleting(r)).collect();
    for g in gws {
        let (gns, gname) = (object::namespace(g), object::name(g));
        if !kubemu_gateway(classes, g) {
            if !g["status"].is_null() {
                bad.push(format!(
                    "{gns}/{gname} of another class has status {}",
                    g["status"]
                ));
            }
            continue;
        }
        if g["status"]["addresses"] != json!([{"type": "IPAddress", "value": INGRESS_IP}]) {
            bad.push(format!(
                "{gns}/{gname} addresses {}",
                g["status"]["addresses"]
            ));
        }
        for l in g["spec"]["listeners"].as_array().into_iter().flatten() {
            let lname = l["name"].as_str().unwrap_or("");
            let takes = l["protocol"] == "HTTP" || l["protocol"] == "HTTPS";
            let all = l["allowedRoutes"]["namespaces"]["from"] == "All";
            let want = live
                .iter()
                .filter(|r| {
                    let rns = object::namespace(r);
                    takes
                        && (all || rns == gns)
                        && r["spec"]["parentRefs"]
                            .as_array()
                            .into_iter()
                            .flatten()
                            .any(|p| {
                                p["name"] == gname
                                    && p["namespace"].as_str().unwrap_or(rns) == gns
                                    && p["sectionName"].as_str().is_none_or(|s| s == lname)
                            })
                })
                .count();
            let have = g["status"]["listeners"]
                .as_array()
                .into_iter()
                .flatten()
                .find(|s| s["name"] == lname)
                .map(|s| s["attachedRoutes"].clone());
            if have != Some(json!(want)) {
                bad.push(format!(
                    "{gns}/{gname}/{lname} attachedRoutes {have:?}, want {want}"
                ));
            }
        }
    }
    for r in &live {
        let rns = object::namespace(r);
        let to_ours = r["spec"]["parentRefs"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|p| {
                let pns = p["namespace"].as_str().unwrap_or(rns);
                gws.iter().any(|g| {
                    object::namespace(g) == pns
                        && object::name(g) == p["name"]
                        && kubemu_gateway(classes, g)
                })
            })
            .count();
        let entries = r["status"]["parents"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|p| p["controllerName"] == ctrl)
            .count();
        if entries != to_ours {
            bad.push(format!(
                "httproute {rns}/{} has {entries} kubemu parents, want {to_ours}",
                object::name(r)
            ));
        }
    }
    for b in bad {
        sim.violations.push(format!("{c}: gateway: {b}"));
    }
}

/// NetworkPolicy names (in each namespace), and the `tier` labels the
/// sim's namespaces take turns at.
const NETPOLS: [&str; 3] = ["np-0", "np-1", "np-2"];
const TIERS: [&str; 2] = ["front", "back"];

/// A random NetworkPolicy peer: pods by label, namespaces by name or
/// tier, the pod CIDR (maybe less the first node's slice), or the node.
fn netpol_peer(sim: &Sim<'_>, pod_cidr: Cidr) -> Value {
    match sim.rng.below(5) {
        0 => json!({"podSelector": {"matchLabels": {"app": sim.pick(&["web", "db"])}}}),
        1 => json!({"namespaceSelector": {"matchLabels":
            {"kubernetes.io/metadata.name": sim.pick(&NAMESPACES)}}}),
        2 => json!({"namespaceSelector": {"matchLabels": {"tier": sim.pick(&TIERS)}},
            "podSelector": {}}),
        3 => {
            let mut b = json!({"cidr": pod_cidr.to_string()});
            if sim.rng.chance(0.5) {
                b["except"] = json!([Cidr::containing(pod_cidr.first_host(), 26).to_string()]);
            }
            json!({"ipBlock": b})
        }
        _ => json!({"ipBlock": {"cidr": format!("{}/32", pod_cidr.first_host())}}),
    }
}

/// Creates and deletes NetworkPolicies (ADR 0037) over the bare pods
/// (`app: web|db`, port `http` 8080) and relabels namespaces.
fn netpol_client(sim: &mut Sim<'_>, c: &str, ns: &str) -> String {
    let coll = format!("/apis/networking.k8s.io/v1/namespaces/{ns}/networkpolicies");
    let name = sim.pick(&NETPOLS);
    let pod_cidr = sim.api.network(c).expect("cluster exists").pod_cidr;
    match sim.rng.below(5) {
        0..=2 => {
            let sel = match sim.rng.below(3) {
                0 => json!({}),
                _ => json!({"matchLabels": {"app": sim.pick(&["web", "db"])}}),
            };
            let types: &[&str] = match sim.rng.below(3) {
                0 => &["Ingress"],
                1 => &["Egress"],
                _ => &["Ingress", "Egress"],
            };
            let mut spec = json!({"podSelector": sel, "policyTypes": types});
            for t in types {
                let (key, peers) = if *t == "Ingress" {
                    ("ingress", "from")
                } else {
                    ("egress", "to")
                };
                // No rules: deny all in that direction.
                let rules: Vec<Value> = (0..sim.rng.below(3))
                    .map(|_| {
                        let mut r = json!({});
                        let n = sim.rng.below(3);
                        if n > 0 {
                            r[peers] = (0..n).map(|_| netpol_peer(sim, pod_cidr)).collect();
                        }
                        match sim.rng.below(4) {
                            0 => {}
                            1 => r["ports"] = json!([{"port": 8080}]),
                            2 => r["ports"] = json!([{"port": "http"}]),
                            _ => r["ports"] = json!([{"protocol": "UDP", "port": 53}]),
                        }
                        r
                    })
                    .collect();
                spec[key] = json!(rules);
            }
            if sim.rng.chance(0.2) {
                // Defaulted from the rules.
                spec.as_object_mut().expect("object").remove("policyTypes");
            }
            let body = json!({"metadata": {"name": name}, "spec": spec});
            let (s, _) = sim.call(c, HttpRequest::new("POST", &coll).json(&body), CREATE_OK);
            format!("create networkpolicy {ns}/{name} -> {s}")
        }
        3 => {
            let one = format!("{coll}/{name}");
            let (s, _) = sim.call(c, HttpRequest::new("DELETE", &one), &[200, 404]);
            format!("delete networkpolicy {ns}/{name} -> {s}")
        }
        _ => {
            let tier = sim.pick(&TIERS);
            let (s, _) = sim.call(
                c,
                HttpRequest::new("PATCH", &format!("/api/v1/namespaces/{ns}"))
                    .json(&json!({"metadata": {"labels": {"tier": tier}}}))
                    .with_content_type("application/merge-patch+json"),
                &[200, 404],
            );
            format!("label namespace {ns} tier={tier} -> {s}")
        }
    }
}

/// The NetworkPolicy invariant (ADR 0037). A pod (or the node) connects
/// to a Service and queries DNS; once the proxy's controller has run,
/// the plan and verdicts the dataplane would serve with are those over
/// the store at that moment, and agree with what is plain from the
/// stored policies alone ([`plain_verdict`]).
fn connect_client(sim: &mut Sim<'_>, c: &str, m: &mut Manager) -> String {
    if let Some(i) = (0..m.len()).find(|&i| m.name(i) == "service-proxy") {
        m.step_one(i, &mut sim.api, c);
    }
    let node = sim
        .api
        .network(c)
        .expect("cluster exists")
        .pod_cidr
        .first_host();
    let proxied = Arc::clone(&sim.proxies[c]);
    let applied = proxied.lock().expect("recorder");
    let Some((plan, objects)) = applied.as_ref() else {
        return "connect -> no plan".into();
    };
    let pods = store_list(sim, c, "", "pods");
    let nss = store_list(sim, c, "", "namespaces");
    let nps = store_list(sim, c, "networking.k8s.io", "networkpolicies");
    let svcs = store_list(sim, c, "", "services");
    let slices = store_list(sim, c, "discovery.k8s.io", "endpointslices");
    fn refs(v: &[Value]) -> Vec<&Value> {
        v.iter().collect()
    }
    let mut bad = Vec::new();
    if *plan != kubemu_net::proxy::plan(&refs(&svcs), &refs(&slices)) {
        bad.push("the proxy's plan differs from the store's".to_owned());
    }
    let by_ip: BTreeMap<std::net::Ipv4Addr, &Value> = pods
        .iter()
        .filter(|p| kubemu_controllers::kubelet::holds_pod_ip(p))
        .flat_map(|p| {
            p["status"]["podIPs"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(move |ip| Some((ip["ip"].as_str()?.parse().ok()?, p)))
        })
        .collect();
    let ips: Vec<_> = by_ip.keys().copied().collect();
    let src = if ips.is_empty() || sim.rng.chance(0.1) {
        node
    } else {
        ips[sim.rng.below(ips.len() as u64) as usize]
    };
    let store = policy::View::new(node, &refs(&pods), &refs(&nss), &refs(&nps));
    let mut check =
        |what: String, got: policy::Verdict, want: policy::Verdict, plain: Option<bool>| {
            if got != want {
                bad.push(format!("{what}: dataplane {got}, store {want}"));
            }
            if plain.is_some_and(|p| p != want.allowed) {
                bad.push(format!(
                    "{what}: {want}, but the policies plainly say otherwise"
                ));
            }
            format!("{what} {want}")
        };
    let src_pod = by_ip.get(&src).copied();
    let mut out = vec![check(
        format!("dns from {src}"),
        objects.decide(node, |v| v.decide_dns(src, Protocol::Udp)),
        store.decide_dns(src, Protocol::Udp),
        plain_verdict(&nps, src == node, src_pod, None),
    )];
    let routes: Vec<_> = plan.listeners.values().collect();
    if !routes.is_empty() {
        let r = routes[sim.rng.below(routes.len() as u64) as usize];
        if let Some(b) = kubemu_net::proxy::pick(&r.backends, sim.rng) {
            let conn = Conn::proxied(src, b);
            out.push(check(
                format!("{src} -> {} ({b})", r.service),
                objects.decide(node, |v| v.decide(&conn)),
                store.decide(&conn),
                plain_verdict(&nps, src == node, src_pod, by_ip.get(b.ip()).copied()),
            ));
        }
    }
    drop(applied);
    for b in bad {
        sim.violations
            .push(format!("step {}: {c}: networkpolicy: {b}", sim.step));
    }
    format!("connect {}", out.join("; "))
}

/// What any evaluator must decide where the stored policies make it plain
/// (`None` elsewhere): the node is allowed; so is a connection between
/// ends no policy isolates; a direction isolated only by policies without
/// rules for it is denied, a pod through a Service to itself too.
fn plain_verdict(
    nps: &[Value],
    from_node: bool,
    src: Option<&Value>,
    dst: Option<&Value>,
) -> Option<bool> {
    if from_node {
        return Some(true);
    }
    let isolating = |pod: Option<&Value>, t: &str| -> Vec<&Value> {
        let Some(pod) = pod else { return Vec::new() };
        nps.iter()
            .filter(|np| {
                object::namespace(np) == object::namespace(pod)
                    && np["spec"]["policyTypes"]
                        .as_array()
                        .is_some_and(|ts| ts.iter().any(|x| x == t))
                    && kubemu_api::selector_matches(
                        &np["spec"]["podSelector"],
                        pod["metadata"]["labels"].as_object(),
                    )
            })
            .collect()
    };
    let (egress, ingress) = (isolating(src, "Egress"), isolating(dst, "Ingress"));
    let deny_all = |nps: &[&Value], key: &str| {
        !nps.is_empty()
            && nps
                .iter()
                .all(|np| np["spec"][key].as_array().is_none_or(Vec::is_empty))
    };
    if deny_all(&egress, "egress") || deny_all(&ingress, "ingress") {
        Some(false)
    } else if egress.is_empty() && ingress.is_empty() {
        Some(true)
    } else {
        None
    }
}

fn store_list(sim: &Sim<'_>, c: &str, group: &str, plural: &str) -> Vec<Value> {
    let Ok(cs) = sim.api.store().cluster(c) else {
        return Vec::new();
    };
    let r = kubemu_controllers::res(group, plural);
    cs.list(&object::storage_resource(r), None)
        .0
        .into_iter()
        .map(|(_, o)| (*o.value).clone())
        .collect()
}

/// Custom resources of every namespace, by group and plural.
fn store_list_custom(sim: &Sim<'_>, c: &str, group: &str, plural: &str) -> Vec<Value> {
    let Ok(cs) = sim.api.store().cluster(c) else {
        return Vec::new();
    };
    cs.list(&format!("{plural}.{group}"), None)
        .0
        .into_iter()
        .map(|(_, o)| (*o.value).clone())
        .collect()
}

/// The routing table of the stored objects, with what it was built from:
/// Ingresses, IngressClasses, Services, EndpointSlices, Secrets, then
/// GatewayClasses, Gateways, HTTPRoutes, ReferenceGrants and Namespaces.
fn ingress_objects(sim: &Sim<'_>, c: &str) -> [Vec<Value>; 10] {
    let gw = kubemu_ingress::gateway::GROUP;
    [
        store_list(sim, c, "networking.k8s.io", "ingresses"),
        store_list(sim, c, "networking.k8s.io", "ingressclasses"),
        store_list(sim, c, "", "services"),
        store_list(sim, c, "discovery.k8s.io", "endpointslices"),
        store_list(sim, c, "", "secrets"),
        store_list_custom(sim, c, gw, "gatewayclasses"),
        store_list_custom(sim, c, gw, "gateways"),
        store_list_custom(sim, c, gw, "httproutes"),
        store_list_custom(sim, c, gw, "referencegrants"),
        store_list(sim, c, "", "namespaces"),
    ]
}

fn build_table(o: &[Vec<Value>; 10]) -> Table {
    Table::build(&Objects {
        ingresses: o[0].iter().collect(),
        classes: o[1].iter().collect(),
        services: o[2].iter().collect(),
        slices: o[3].iter().collect(),
        secrets: o[4].iter().collect(),
        gateway_classes: o[5].iter().collect(),
        gateways: o[6].iter().collect(),
        http_routes: o[7].iter().collect(),
        reference_grants: o[8].iter().collect(),
        namespaces: o[9].iter().collect(),
    })
}

/// The ready `ip:port` endpoints of Service `ns/name`'s slices, sorted,
/// read from the slices without the proxy's own logic.
fn ready_endpoints(slices: &[Value], ns: &str, name: &str) -> Vec<String> {
    let mut want: Vec<String> = slices
        .iter()
        .filter(|s| {
            object::namespace(s) == ns
                && s["metadata"]["labels"]["kubernetes.io/service-name"] == name
        })
        .filter(|s| s["ports"][0]["port"].is_u64())
        .flat_map(|s| {
            let port = s["ports"][0]["port"].clone();
            s["endpoints"]
                .as_array()
                .cloned()
                .unwrap_or_default()
                .into_iter()
                .filter(|e| e["conditions"]["ready"] != false)
                .flat_map(move |e| {
                    let port = port.clone();
                    e["addresses"]
                        .as_array()
                        .cloned()
                        .unwrap_or_default()
                        .into_iter()
                        .map(move |a| format!("{}:{port}", a.as_str().unwrap_or("")))
                })
        })
        .collect();
    want.sort();
    want.dedup();
    want
}

/// Routing table invariants after every step (ADR 0022), checked against
/// the stored objects without the table's own logic: every route comes
/// from an Ingress kubemu owns (its class is kubemu's, or it names none
/// and kubemu's is the only default) that has that host, path and type;
/// of those Ingresses, the oldest wins; and a route's endpoints are
/// exactly the ready addresses of its Service's slices.
fn check_ingress_table(sim: &mut Sim<'_>, c: &str) {
    let o = ingress_objects(sim, c);
    let t = build_table(&o);
    let [ings, classes, services, slices, ..] = &o;
    let ours: Vec<&str> = classes
        .iter()
        .filter(|k| k["spec"]["controller"] == kubemu_ingress::CONTROLLER)
        .map(object::name)
        .collect();
    // The sim marks only `kubemu` and `nginx` default; with both, the
    // newer wins, and a tie goes to the first name (`kubemu`).
    let default_ts = |n: &str| {
        classes
            .iter()
            .find(|k| {
                object::name(k) == n
                    && k["metadata"]["annotations"][kubemu_ingress::DEFAULT_CLASS_ANNOTATION]
                        == "true"
            })
            .map(|k| k["metadata"]["creationTimestamp"].as_str().unwrap_or(""))
    };
    let classless_ours = match (default_ts("kubemu"), default_ts("nginx")) {
        (Some(k), Some(n)) => k >= n,
        (Some(_), None) => true,
        _ => false,
    };
    let owned = |i: &Value| match i["spec"]["ingressClassName"].as_str() {
        Some(n) => ours.contains(&n),
        None => classless_ours,
    };
    let mut live: Vec<&Value> = ings
        .iter()
        .filter(|i| !object::is_deleting(i) && owned(i))
        .collect();
    let age = |i: &Value| {
        (
            i["metadata"]["creationTimestamp"]
                .as_str()
                .unwrap_or("")
                .to_owned(),
            object::namespace(i).to_owned(),
            object::name(i).to_owned(),
        )
    };
    live.sort_by_key(|i| age(i));
    let mut bad = Vec::new();
    let want_owned: std::collections::BTreeSet<(String, String)> = live
        .iter()
        .map(|i| (object::namespace(i).to_owned(), object::name(i).to_owned()))
        .collect();
    if t.owned != want_owned {
        bad.push(format!("owns {:?}, want {want_owned:?}", t.owned));
    }
    for (host, rules) in &t.hosts {
        for r in rules {
            let ty = |p: &Value| {
                if p["pathType"] == "Exact" {
                    kubemu_ingress::PathType::Exact
                } else {
                    kubemu_ingress::PathType::Prefix
                }
            };
            let first = live.iter().find(|i| {
                i["spec"]["rules"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .any(|rule| {
                        rule["host"].as_str().unwrap_or("") == host
                            && rule["http"]["paths"]
                                .as_array()
                                .into_iter()
                                .flatten()
                                .any(|p| {
                                    p["path"].as_str() == Some(r.path.as_str())
                                        && ty(p) == r.path_type
                                })
                    })
            });
            let want = first.map(|i| format!("{}/{}", object::namespace(i), object::name(i)));
            if want.as_deref() != Some(r.backend.ingress.as_str()) {
                bad.push(format!(
                    "{host}{} ({:?}) routed by {}, want {want:?}",
                    r.path, r.path_type, r.backend.ingress
                ));
            }
            if let Target::Service { service, endpoints } = &r.backend.target {
                let (ns, rest) = service.split_once('/').unwrap_or(("", ""));
                let name = rest.split(':').next().unwrap_or("");
                let want = ready_endpoints(slices, ns, name);
                let mut have: Vec<String> = endpoints.iter().map(|e| e.to_string()).collect();
                have.sort();
                let exists = services
                    .iter()
                    .any(|s| object::namespace(s) == ns && object::name(s) == name);
                if !exists || have != want {
                    bad.push(format!("{service} routes to {have:?}, want {want:?}"));
                }
            }
        }
    }
    for b in bad {
        sim.violations
            .push(format!("step {}: {c}: ingress: {b}", sim.step));
    }
}

/// Once settled: the controller applied the table of the stored objects,
/// owned Ingresses carry the listener's address and others none of ours.
fn check_ingress_settled(sim: &mut Sim<'_>, c: &str, applied: &Applied) {
    let o = ingress_objects(sim, c);
    let want = build_table(&o);
    let have = applied.lock().expect("recorder").clone();
    if have.as_ref() != Some(&want) {
        sim.violations.push(format!(
            "{c}: ingress: applied table differs from the store's"
        ));
    }
    for i in &o[0] {
        let key = (object::namespace(i).to_owned(), object::name(i).to_owned());
        let st = &i["status"]["loadBalancer"]["ingress"];
        let ours = *st == json!([{"ip": INGRESS_IP}]);
        if want.owned.contains(&key) != ours {
            sim.violations.push(format!(
                "{c}: ingress {}/{}: status {st} (owned: {})",
                key.0,
                key.1,
                want.owned.contains(&key)
            ));
        }
    }
}

/// Volume binding invariants after every step, from the store (ADR
/// 0018): a volume serves at most one claim and a claim one volume; a
/// Bound claim's volume exists and points back at it; every provisioned
/// volume is a directory under its cluster's volume root; a pod with a
/// sandbox that is not deleting has its ephemeral volumes' claims, owned
/// by it (the M5 amendment).
fn check_volumes(sim: &mut Sim<'_>, c: &str) {
    let Ok(cs) = sim.api.store().cluster(c) else {
        return;
    };
    let list = |plural: &str| {
        let r = kubemu_controllers::res("", plural);
        cs.list(&object::storage_resource(r), None)
            .0
            .into_iter()
            .map(|(_, o)| o.value.clone())
            .collect::<Vec<_>>()
    };
    let (claims, pvs) = (list("persistentvolumeclaims"), list("persistentvolumes"));
    let root = volume_root(c);
    let mut bad = Vec::new();
    for p in list("pods") {
        if p["status"]["podIP"].is_null() || object::is_deleting(&p) {
            continue;
        }
        let ns = object::namespace(&p);
        for v in p["spec"]["volumes"].as_array().into_iter().flatten() {
            if !v["ephemeral"].is_object() {
                continue;
            }
            let name = kubemu_controllers::volume::claim_name(&p, v).unwrap_or_default();
            let claim = claims
                .iter()
                .find(|c| object::namespace(c) == ns && object::name(c) == name);
            let uid = object::uid(&p).unwrap_or("");
            if !claim.is_some_and(|c| kubemu_controllers::workload::controlled_by(c, uid)) {
                bad.push(format!(
                    "pod {ns}/{} runs without its own ephemeral claim {name}",
                    object::name(&p)
                ));
            }
        }
    }
    let mut by_claim: BTreeMap<&str, &str> = BTreeMap::new();
    for pv in &pvs {
        let name = object::name(pv);
        if let Some(u) = pv["spec"]["claimRef"]["uid"]
            .as_str()
            .filter(|u| !u.is_empty())
            && let Some(other) = by_claim.insert(u, name)
        {
            bad.push(format!("volumes {other} and {name} both claimed by {u}"));
        }
        if pv["metadata"]["annotations"][kubemu_controllers::volume::PROVISIONED_BY]
            == kubemu_api::storage::DIR_PROVISIONER
            && pv["spec"]["hostPath"]["path"] != format!("{root}/{name}").as_str()
        {
            bad.push(format!(
                "volume {name} not under {root}: {}",
                pv["spec"]["hostPath"]
            ));
        }
    }
    let mut by_volume: BTreeMap<&str, String> = BTreeMap::new();
    for claim in &claims {
        let who = format!("{}/{}", object::namespace(claim), object::name(claim));
        let Some(vn) = claim["spec"]["volumeName"]
            .as_str()
            .filter(|v| !v.is_empty())
        else {
            continue;
        };
        if let Some(other) = by_volume.insert(vn, who.clone()) {
            bad.push(format!("claims {other} and {who} both on volume {vn}"));
        }
        if claim["status"]["phase"] == "Bound" {
            let pv = pvs.iter().find(|p| object::name(p) == vn);
            let back = pv
                .is_some_and(|p| p["spec"]["claimRef"]["uid"] == object::uid(claim).unwrap_or(""));
            if !back {
                bad.push(format!(
                    "claim {who} Bound to {vn}, which does not point back"
                ));
            }
        }
    }
    for b in bad {
        sim.violations.push(format!("{c} step {}: {b}", sim.step));
    }
}

/// Clients stop, so CronJobs stop scheduling: otherwise they never
/// settle.
fn suspend_cronjobs(sim: &mut Sim<'_>, c: &str) {
    let (_, l) = sim.call(
        c,
        HttpRequest::new("GET", "/apis/batch/v1/cronjobs"),
        &[200],
    );
    for cj in l["items"].as_array().cloned().unwrap_or_default() {
        let p = format!(
            "/apis/batch/v1/namespaces/{}/cronjobs/{}",
            object::namespace(&cj),
            object::name(&cj)
        );
        let req = HttpRequest::new("PATCH", &p)
            .json(&json!({"spec": {"suspend": true}}))
            .with_content_type("application/merge-patch+json");
        sim.call(c, req, &[200, 404]);
    }
}

/// Removes the sim's finalizer from every object: whoever owned it is
/// done, so nothing it held can stay stuck.
fn release_holds(sim: &mut Sim<'_>, c: &str) {
    let (_, l) = sim.call(c, HttpRequest::new("GET", CMS), &[200]);
    for item in l["items"].as_array().cloned().unwrap_or_default() {
        if !object::finalizers(&item).iter().any(|f| f == FINALIZER) {
            continue;
        }
        let mut obj = item.clone();
        obj["kind"] = json!("ConfigMap");
        obj["apiVersion"] = json!("v1");
        let fins: Vec<String> = object::finalizers(&item)
            .into_iter()
            .filter(|f| f != FINALIZER)
            .collect();
        obj["metadata"]["finalizers"] = json!(fins);
        let p = format!("{}/{}", cms(object::namespace(&item)), object::name(&item));
        sim.call(c, HttpRequest::new("PUT", &p).json(&obj), &[200]);
    }
}

/// Creates `pull-0` (credentials for the sim's private registry) and
/// `pull-1` (for another registry) in every namespace: failed pulls must be
/// retried and pick them up.
fn create_pull_secrets(sim: &mut Sim<'_>, c: &str) {
    let cfg = |host: &str| {
        let json = format!(r#"{{"auths":{{"{host}":{{"auth":"a3ViZW11Omt1YmVtdQ=="}}}}}}"#);
        kubemu_api::base64::encode(json.as_bytes())
    };
    let hosts = [kubemu_controllers::kubelet::SIM_PRIVATE_REGISTRY, "ghcr.io"];
    for ns in NAMESPACES {
        for (name, host) in PULL_SECRETS.iter().zip(hosts) {
            let body = json!({"metadata": {"name": name},
                "type": "kubernetes.io/dockerconfigjson",
                "data": {".dockerconfigjson": cfg(host)}});
            let p = format!("/api/v1/namespaces/{ns}/secrets");
            sim.call(c, HttpRequest::new("POST", &p).json(&body), CREATE_OK);
        }
    }
}

/// Whether pod `p` waits for its private image because its pull secret has no
/// credentials for the private registry (missing, or for another one): a
/// pod whose secret has them must have been retried and run.
fn pull_error_explained(sim: &mut Sim<'_>, c: &str, p: &Value) -> bool {
    // (Mid-retry it may be `ContainerCreating` as well as `ErrImagePull`
    // or `ImagePullBackOff`.)
    let registry = kubemu_controllers::kubelet::SIM_PRIVATE_REGISTRY;
    let w = &p["status"]["containerStatuses"][0]["state"]["waiting"];
    if w.is_null()
        || !p["spec"]["containers"][0]["image"]
            .as_str()
            .is_some_and(|i| i.starts_with(registry))
    {
        return false;
    }
    let Some(secret) = p["spec"]["imagePullSecrets"][0]["name"].as_str() else {
        return false;
    };
    let path = format!(
        "/api/v1/namespaces/{}/secrets/{secret}",
        object::namespace(p)
    );
    let (s, obj) = sim.call(c, HttpRequest::new("GET", &path), &[200, 404]);
    let has = s == 200
        && obj["data"][".dockerconfigjson"]
            .as_str()
            .and_then(kubemu_api::base64::decode)
            .is_some_and(|cfg| {
                kubemu_controllers::kubelet::sim::docker_config_has(
                    &cfg,
                    kubemu_controllers::kubelet::SIM_PRIVATE_REGISTRY,
                )
            });
    !has
}

/// Gives every live `cm-*` ConfigMap a new `v`.
fn touch_configmaps(sim: &mut Sim<'_>, c: &str) {
    let (_, l) = sim.call(c, HttpRequest::new("GET", CMS), &[200]);
    for item in l["items"].as_array().cloned().unwrap_or_default() {
        if !object::name(&item).starts_with("cm-") || object::is_deleting(&item) {
            continue;
        }
        let mut obj = item.clone();
        obj["kind"] = json!("ConfigMap");
        obj["apiVersion"] = json!("v1");
        obj["data"]["v"] = json!(format!("touched-{}", sim.rng.next_u64()));
        let p = format!("{}/{}", cms(object::namespace(&item)), object::name(&item));
        sim.call(c, HttpRequest::new("PUT", &p).json(&obj), &[200]);
    }
}

/// No two live objects of cluster `c` share an IP, and each is in its
/// CIDR: Services in the Service CIDR; nodes' podCIDRs disjoint slices of
/// the pod CIDR, each node's IP its slice's first host; pod IPs in their
/// node's podCIDR. Reads the store directly, so the check leaves no trace.
fn check_ips(sim: &mut Sim<'_>, c: &str) {
    let Some(net) = sim.api.network(c).copied() else {
        return;
    };
    let Ok(cs) = sim.api.store().cluster(c) else {
        return;
    };
    let list = |plural: &str| {
        let r = kubemu_controllers::res("", plural);
        cs.list(&object::storage_resource(r), None)
            .0
            .into_iter()
            .map(|(_, o)| o.value.clone())
            .collect::<Vec<_>>()
    };
    let mut held: BTreeMap<String, String> = BTreeMap::new();
    let mut bad = Vec::new();
    let mut hold = |ip: &str, cidr: Cidr, who: String| {
        if !ip.parse().is_ok_and(|a| cidr.contains(a)) {
            bad.push(format!("{who} has {ip}, outside {cidr}"));
        }
        if let Some(other) = held.insert(ip.to_owned(), who.clone()) {
            bad.push(format!("{who} and {other} share {ip}"));
        }
    };
    for s in list("services") {
        for ip in s["spec"]["clusterIPs"].as_array().into_iter().flatten() {
            let ip = ip.as_str().unwrap_or("");
            if ip != "None" {
                let who = format!("service {}/{}", object::namespace(&s), object::name(&s));
                hold(ip, net.service_cidr, who);
            }
        }
    }
    let mut slices: BTreeMap<String, Cidr> = BTreeMap::new();
    let mut node_bad = Vec::new();
    for n in list("nodes") {
        let name = object::name(&n).to_owned();
        let Some(slice) = kubemu_controllers::nodeipam::node_pod_cidr(&n) else {
            continue;
        };
        if !net.pod_cidr.contains(slice.network()) || slice.prefix() < net.pod_cidr.prefix() {
            node_bad.push(format!(
                "node {name} has podCIDR {slice}, outside {}",
                net.pod_cidr
            ));
        }
        if let Some((other, _)) = slices.iter().find(|(_, s)| s.overlaps(&slice)) {
            node_bad.push(format!(
                "nodes {name} and {other} have overlapping podCIDRs"
            ));
        }
        // The node's IP is taken: no pod may get it.
        hold(
            &slice.first_host().to_string(),
            slice,
            format!("node {name}"),
        );
        slices.insert(name, slice);
    }
    for p in list("pods") {
        if !kubemu_controllers::kubelet::holds_pod_ip(&p) {
            continue;
        }
        let node = p["spec"]["nodeName"].as_str().unwrap_or("");
        for ip in p["status"]["podIPs"].as_array().into_iter().flatten() {
            let who = format!(
                "pod {}/{} on {node}",
                object::namespace(&p),
                object::name(&p)
            );
            // A pod on a deleted node keeps an IP of the whole pod CIDR.
            let cidr = slices.get(node).copied().unwrap_or(net.pod_cidr);
            hold(ip["ip"].as_str().unwrap_or(""), cidr, who);
        }
    }
    bad.extend(node_bad);
    for b in bad {
        sim.violations.push(format!("step {}: {c}: {b}", sim.step));
    }
}

/// Every bound pod's node matches its `nodeSelector` and required node
/// affinity (DaemonSet pods are pinned by affinity, not `nodeName`).
fn check_placement(sim: &mut Sim<'_>, c: &str) {
    let Ok(cs) = sim.api.store().cluster(c) else {
        return;
    };
    let view = View::new(cs);
    let mut bad = Vec::new();
    for p in view.list(kubemu_controllers::res("", "pods"), None) {
        let Some(node) = p["spec"]["nodeName"].as_str() else {
            continue;
        };
        let Some(n) = view.get(kubemu_controllers::res("", "nodes"), "", node) else {
            continue;
        };
        if !kubemu_controllers::daemonset::node_matches(&p["spec"], n) {
            bad.push(format!(
                "step {}: {c}: pod {}/{} bound to {node}, which it does not select",
                sim.step,
                object::namespace(p),
                object::name(p)
            ));
        }
    }
    sim.violations.extend(bad);
}

/// Pull secrets of private-registry pods: `pull-0` holds credentials for
/// the sim's private registry, `pull-1` for another one, `pull-2` never
/// exists. None exists before clients stop, so those pods wait in
/// `ImagePullBackOff` until then.
const PULL_SECRETS: [&str; 3] = ["pull-0", "pull-1", "pull-2"];

/// A bare pod's spec and annotations: plain (maybe from the sim's private
/// registry, with a pull secret), with init containers and a
/// sidecar, with a readiness probe (failing half the time), crash-looping,
/// or with a short grace period, a `preStop` hook and maybe a container
/// that ignores SIGTERM.
fn pod_spec(sim: &Sim<'_>) -> (Value, Value) {
    use kubemu_controllers::kubelet::{SIM_EXIT_PREFIX, SIM_FAIL_HANDLERS, SIM_IGNORE_SIGTERM};
    let mut spec = json!({"containers": [
        {"name": "c", "image": "app:1", "ports": [{"name": "http", "containerPort": 8080}]}
    ]});
    let mut ann = json!({});
    match sim.rng.below(6) {
        0 => {
            if let Some(secret) = PULL_SECRETS.get(sim.rng.below(4) as usize) {
                let registry = kubemu_controllers::kubelet::SIM_PRIVATE_REGISTRY;
                spec["containers"][0]["image"] = json!(format!("{registry}/app:1"));
                spec["imagePullSecrets"] = json!([{"name": secret}]);
            }
        }
        5 => {
            // ADR 0020: env and files from the sim's ConfigMaps, which
            // clients update and delete; files must follow updates.
            let cm = format!("cm-{}", sim.rng.below(4));
            let optional = sim.rng.chance(0.5);
            spec["containers"][0]["env"] = json!([
                {"name": "CFG", "valueFrom": {"configMapKeyRef":
                    {"name": cm, "key": "v", "optional": optional}}},
                {"name": "POD", "valueFrom": {"fieldRef": {"fieldPath": "metadata.name"}}},
                {"name": "BOTH", "value": "$(POD)-$(CFG)"},
            ]);
            spec["containers"][0]["envFrom"] =
                json!([{"configMapRef": {"name": cm, "optional": true}, "prefix": "CM_"}]);
            spec["containers"][0]["volumeMounts"] = json!([{"name": "cfg", "mountPath": "/cfg"}, {"name": "meta", "mountPath": "/meta"}]);
            spec["volumes"] = json!([
                {"name": "cfg", "configMap": {"name": cm, "optional": true, "defaultMode": 0o440}},
                {"name": "meta", "downwardAPI": {"items": [
                    {"path": "labels", "fieldRef": {"fieldPath": "metadata.labels"}},
                    {"path": "ns/name", "fieldRef": {"fieldPath": "metadata.name"}, "mode": 0o400},
                ]}},
            ]);
        }
        1 => {
            spec["initContainers"] = json!([
                {"name": "init", "image": "app:1"},
                {"name": "side", "image": "app:1", "restartPolicy": "Always"},
            ]);
        }
        2 => {
            spec["containers"][0]["readinessProbe"] =
                json!({"httpGet": {"path": "/", "port": 8080}, "periodSeconds": 20});
            if sim.rng.chance(0.5) {
                ann[SIM_FAIL_HANDLERS] = json!("c:readiness");
            }
        }
        3 => ann[format!("{SIM_EXIT_PREFIX}c")] = json!("1"),
        _ => {
            spec["terminationGracePeriodSeconds"] = json!(1 + sim.rng.below(5));
            spec["containers"][0]["lifecycle"] = json!({"preStop": {"sleep": {"seconds": 1}}});
            if sim.rng.chance(0.5) {
                ann[SIM_IGNORE_SIGTERM] = json!("true");
            }
        }
    }
    (spec, ann)
}

/// Pod lifecycle invariants after every step, from the store: no app
/// container ran before the init containers finished, restart counts
/// never go down, and a pod whose readiness probe fails is never Ready.
fn check_pods(sim: &mut Sim<'_>, c: &str) {
    let Ok(cs) = sim.api.store().cluster(c) else {
        return;
    };
    let r = kubemu_controllers::res("", "pods");
    let pods: Vec<Value> = cs
        .list(&object::storage_resource(r), None)
        .0
        .into_iter()
        .map(|(_, o)| o.value.as_ref().clone())
        .collect();
    let mut bad = Vec::new();
    for p in &pods {
        let who = format!("pod {}/{}", object::namespace(p), object::name(p));
        let st = &p["status"];
        let statuses = |k: &str| st[k].as_array().cloned().unwrap_or_default();
        let ran =
            |s: &Value| !s["state"]["running"].is_null() || !s["state"]["terminated"].is_null();
        let regular: Vec<&str> = p["spec"]["initContainers"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|c| c["restartPolicy"] != "Always")
            .filter_map(|c| c["name"].as_str())
            .collect();
        let inits = statuses("initContainerStatuses");
        let inits_done = regular.iter().all(|n| {
            inits
                .iter()
                .any(|s| s["name"] == *n && s["state"]["terminated"]["exitCode"] == 0)
        });
        if statuses("containerStatuses").iter().any(ran) && !inits_done {
            bad.push(format!(
                "{who}: an app container ran before its init containers finished"
            ));
        }
        let uid = object::uid(p).unwrap_or("").to_owned();
        for s in inits.iter().chain(statuses("containerStatuses").iter()) {
            let n = s["restartCount"].as_i64().unwrap_or(0);
            let key = (
                c.to_owned(),
                uid.clone(),
                s["name"].as_str().unwrap_or("").to_owned(),
            );
            let prev = sim.restarts.insert(key, n).unwrap_or(0);
            if n < prev {
                bad.push(format!(
                    "{who}: restartCount of {} went from {prev} to {n}",
                    s["name"]
                ));
            }
        }
        let failing = p["metadata"]["annotations"][kubemu_controllers::kubelet::SIM_FAIL_HANDLERS]
            .as_str()
            .is_some_and(|h| h.contains("c:readiness"));
        let ready = st["conditions"]
            .as_array()
            .into_iter()
            .flatten()
            .any(|c| c["type"] == "Ready" && c["status"] == "True");
        if failing && ready {
            bad.push(format!("{who}: Ready while its readiness probe fails"));
        }
    }
    for b in bad {
        let v = format!("step {}: {c}: {b}", sim.step);
        if !sim.violations.contains(&v) {
            sim.violations.push(v);
        }
    }
}

/// Whether pod `p` waits with `CreateContainerConfigError` because the
/// ConfigMap its env needs is really missing (ADR 0020): a stuck pod
/// whose cause is gone would be a bug.
fn config_error_explained(sim: &mut Sim<'_>, c: &str, p: &Value) -> bool {
    let w = &p["status"]["containerStatuses"][0]["state"]["waiting"];
    let r = &p["spec"]["containers"][0]["env"][0]["valueFrom"]["configMapKeyRef"];
    if w["reason"] != "CreateContainerConfigError" || r["optional"] != false {
        return false;
    }
    let cm = r["name"].as_str().unwrap_or("");
    let path = format!("{}/{cm}", cms(object::namespace(p)));
    let (s, obj) = sim.call(c, HttpRequest::new("GET", &path), &[200, 404]);
    let want = if s == 404 {
        format!("configmap {cm:?} not found")
    } else if obj["data"]["v"].is_null() {
        format!(
            "couldn't find key v in ConfigMap {}/{cm}",
            object::namespace(p)
        )
    } else {
        return false;
    };
    w["message"] == want.as_str()
}

/// What the kubelet handed the executor matches the store once settled
/// (ADR 0020): every live sandbox's resolved volumes hold what their
/// sources resolve to now (so updates reached them; tokens aside, which
/// are minted), and every started container's env is literal.
fn check_config(sim: &mut Sim<'_>, c: &str) {
    use kubemu_controllers::kubelet::config::{self, PodContext};
    let Some(recs) = sim.records.get(c).cloned() else {
        return;
    };
    let Ok(cs) = sim.api.store().cluster(c) else {
        return;
    };
    let view = View::new(cs);
    let recs: Vec<_> = recs.iter().map(|r| r.lock()).collect();
    let mut bad = Vec::new();
    let alloc = json!({});
    for p in view.list(kubemu_controllers::res("", "pods"), None) {
        let uid = object::uid(p).unwrap_or("");
        let who = format!("pod {}/{}", object::namespace(p), object::name(p));
        let ctrs = recs.iter().find_map(|r| r.containers.get(uid));
        for (name, ctr) in ctrs.into_iter().flatten() {
            let literal = ctr.get("envFrom").is_none()
                && ctr["env"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .all(|e| e.get("valueFrom").is_none() && !e["value"].is_null());
            if !literal {
                bad.push(format!("{who}: container {name} started unresolved"));
            }
            if let Some(both) = ctr["env"]
                .as_array()
                .into_iter()
                .flatten()
                .find(|e| e["name"] == "BOTH")
                && !both["value"]
                    .as_str()
                    .is_some_and(|v| v.starts_with(&format!("{}-", object::name(p))))
            {
                bad.push(format!("{who}: BOTH not expanded: {both}"));
            }
        }
        let Some(vols) = recs.iter().find_map(|r| r.volumes.get(uid)) else {
            continue;
        };
        if object::is_deleting(p) {
            continue;
        }
        let cx = PodContext {
            view,
            pod: p,
            pod_ip: None,
            host_ip: None,
            allocatable: &alloc,
        };
        let spec_vols = p["spec"]["volumes"].as_array().into_iter().flatten();
        for v in spec_vols.filter(|v| config::is_resolved_volume(v)) {
            let name = v["name"].as_str().unwrap_or("");
            let Ok(mut want) = config::volume_files(&cx, v, &mut |_| Ok(String::new())) else {
                // A source went missing: the kubelet keeps the last files.
                continue;
            };
            let Some(have) = vols.get(name) else {
                bad.push(format!("{who}: volume {name} not handed to the executor"));
                continue;
            };
            let mut have = have.clone();
            if v["projected"].is_object() {
                want.files.remove("token");
                if have.files.remove("token").is_none_or(|t| t.data.is_empty()) {
                    bad.push(format!("{who}: volume {name} has no token"));
                }
            }
            if have != want {
                bad.push(format!("{who}: volume {name} is stale"));
            }
        }
    }
    drop(recs);
    for b in bad {
        sim.violations.push(format!("{c} settled: {b}"));
    }
}

/// A pod whose ephemeral volume's claim name another claim took stays
/// unschedulable, as upstream (ADR 0018's M5 amendment).
fn claim_not_owned(pod: &Value) -> bool {
    pod["status"]["conditions"]
        .as_array()
        .into_iter()
        .flatten()
        .any(|c| {
            c["type"] == "PodScheduled"
                && c["message"]
                    .as_str()
                    .is_some_and(|m| m.ends_with("(pod is not owner)."))
        })
}

/// Every HPA whose target exists and has replicas keeps it within
/// `[minReplicas, maxReplicas]` (ADR 0039).
fn check_autoscalers(all: &[(&str, Value)], bad: &mut Vec<String>) {
    for (_, h) in all.iter().filter(|(p, _)| *p == "horizontalpodautoscalers") {
        let ns = object::namespace(h);
        let t = &h["spec"]["scaleTargetRef"];
        let Some((_, target)) = all.iter().find(|(p, o)| {
            *p == "statefulsets" && object::namespace(o) == ns && object::name(o) == t["name"]
        }) else {
            continue;
        };
        let n = target["spec"]["replicas"].as_i64().unwrap_or(0);
        let (min, max) = (
            h["spec"]["minReplicas"].as_i64().unwrap_or(1),
            h["spec"]["maxReplicas"].as_i64().unwrap_or(0),
        );
        if n != 0 && !(min..=max).contains(&n) {
            bad.push(format!(
                "hpa {ns}/{} leaves its target at {n} replicas, outside [{min}, {max}]",
                object::name(h)
            ));
        }
    }
}

/// End-state invariants once controllers have settled.
fn check_settled(sim: &mut Sim<'_>, c: &str) {
    check_config(sim, c);
    let mut all: Vec<(&str, Value)> = Vec::new();
    for r in stored() {
        let p = object::path(r, "", None, None);
        let (_, l) = sim.call(c, HttpRequest::new("GET", &p), &[200]);
        for item in l["items"].as_array().cloned().unwrap_or_default() {
            all.push((r.plural, item));
        }
    }
    let uids: Vec<&str> = all.iter().filter_map(|(_, v)| object::uid(v)).collect();
    let mut bad = Vec::new();
    check_autoscalers(&all, &mut bad);
    for (plural, v) in &all {
        let what = format!("{plural} {}/{}", object::namespace(v), object::name(v));
        if object::is_deleting(v) {
            bad.push(format!(
                "{what} still terminating ({:?})",
                object::finalizers(v)
            ));
        }
        let refs = object::owner_refs(v);
        if !refs.is_empty()
            && !refs
                .iter()
                .any(|r| uids.contains(&r["uid"].as_str().unwrap_or("")))
        {
            bad.push(format!("{what} outlived all its owners"));
        }
        let finished = matches!(v["status"]["phase"].as_str(), Some("Succeeded" | "Failed"))
            && v["spec"]["restartPolicy"] != "Always";
        if *plural == "pods"
            && (v["spec"]["nodeName"].is_null() || (v["status"]["phase"] != "Running" && !finished))
            && !config_error_explained(sim, c, v)
            && !pull_error_explained(sim, c, v)
            && !claim_not_owned(v)
        {
            bad.push(format!("{what} not running: {}", v["status"]));
        }
    }
    fn of<'a>(all: &'a [(&str, Value)], plural: &'a str) -> impl Iterator<Item = &'a Value> + 'a {
        all.iter()
            .filter(move |(p, _)| *p == plural)
            .map(|(_, v)| v)
    }
    for ns in of(&all, "namespaces") {
        let n = object::name(ns);
        if !of(&all, "serviceaccounts")
            .any(|sa| object::namespace(sa) == n && object::name(sa) == "default")
        {
            bad.push(format!("namespace {n} has no default ServiceAccount"));
        }
    }
    // The `kubernetes` Service is back with the first IP, unless another
    // Service took that IP while it was gone.
    let first = sim
        .api
        .network(c)
        .map(|n| n.service_cidr.first_host().to_string());
    // (It is recreated with that IP, so: some Service holds it.)
    if !of(&all, "services").any(|s| s["spec"]["clusterIP"].as_str() == first.as_deref()) {
        bad.push("the kubernetes Service was not recreated".to_owned());
    }
    for svc in of(&all, "services") {
        let ns = object::namespace(svc);
        let app = &svc["spec"]["selector"]["app"];
        if app.is_null() {
            continue;
        }
        let ready = |p: &Value| {
            p["status"]["conditions"]
                .as_array()
                .into_iter()
                .flatten()
                .any(|c| c["type"] == "Ready" && c["status"] == "True")
        };
        let mut want: Vec<&str> = of(&all, "pods")
            .filter(|p| object::namespace(p) == ns && p["metadata"]["labels"]["app"] == *app)
            .filter(|p| ready(p))
            .filter_map(|p| p["status"]["podIP"].as_str())
            .collect();
        want.sort_unstable();
        let ep = of(&all, "endpoints")
            .find(|e| object::namespace(e) == ns && object::name(e) == object::name(svc));
        let mut have: Vec<&str> = ep
            .and_then(|e| e["subsets"][0]["addresses"].as_array())
            .into_iter()
            .flatten()
            .filter_map(|a| a["ip"].as_str())
            .collect();
        have.sort_unstable();
        if ep.is_none() || have != want {
            let name = object::name(svc);
            bad.push(format!("endpoints {ns}/{name} are {have:?}, want {want:?}"));
        }
    }
    // Workloads: every Deployment rolled out, every ReplicaSet holds
    // exactly its replicas, and no pod made from a template is left
    // without its controller.
    for d in of(&all, "deployments") {
        let st = &d["status"];
        let want = &d["spec"]["replicas"];
        let done = st["observedGeneration"] == d["metadata"]["generation"]
            && [
                "replicas",
                "updatedReplicas",
                "readyReplicas",
                "availableReplicas",
            ]
            .iter()
            .all(|f| st[*f].as_i64().unwrap_or(0) == want.as_i64().unwrap_or(0));
        if !done {
            let n = object::name(d);
            bad.push(format!(
                "deployment {}/{n} not rolled out to {want}: {st}",
                object::namespace(d)
            ));
        }
    }
    for rs in of(&all, "replicasets") {
        let uid = object::uid(rs).unwrap_or("");
        let have = of(&all, "pods")
            .filter(|p| kubemu_controllers::workload::controlled_by(p, uid))
            .count() as i64;
        let want = rs["spec"]["replicas"].as_i64().unwrap_or(1);
        if have != want || rs["status"]["readyReplicas"].as_i64().unwrap_or(0) != want {
            let n = object::name(rs);
            bad.push(format!(
                "replicaset {}/{n} has {have} pods, want {want}: {}",
                object::namespace(rs),
                rs["status"]
            ));
        }
    }
    let rolled = |w: &Value| w["spec"]["updateStrategy"]["type"] != "OnDelete";
    for ss in of(&all, "statefulsets") {
        let st = &ss["status"];
        let want = ss["spec"]["replicas"].as_i64().unwrap_or(1);
        let n = |f: &str| st[f].as_i64().unwrap_or(0);
        let done = st["observedGeneration"] == ss["metadata"]["generation"]
            && n("replicas") == want
            && n("readyReplicas") == want
            && (!rolled(ss)
                || (n("updatedReplicas") == want && st["currentRevision"] == st["updateRevision"]));
        if !done {
            bad.push(format!(
                "statefulset {}/{} not rolled out to {want}: {st}",
                object::namespace(ss),
                object::name(ss)
            ));
        }
    }
    let nodes = of(&all, "nodes").count() as i64;
    for ds in of(&all, "daemonsets") {
        let st = &ds["status"];
        let n = |f: &str| st[f].as_i64().unwrap_or(0);
        let done = st["observedGeneration"] == ds["metadata"]["generation"]
            && n("desiredNumberScheduled") == nodes
            && n("numberReady") == nodes
            && n("numberMisscheduled") == 0
            && (!rolled(ds) || n("updatedNumberScheduled") == nodes);
        if !done {
            bad.push(format!(
                "daemonset {}/{} not on all {nodes} nodes: {st}",
                object::namespace(ds),
                object::name(ds)
            ));
        }
    }
    for job in of(&all, "jobs") {
        let st = &job["status"];
        let finished = st["conditions"].as_array().into_iter().flatten().any(|c| {
            matches!(c["type"].as_str(), Some("Complete" | "Failed")) && c["status"] == "True"
        });
        if !finished || st["active"].as_i64().unwrap_or(0) != 0 {
            bad.push(format!(
                "job {}/{} not finished: {st}",
                object::namespace(job),
                object::name(job)
            ));
        }
    }
    // Storage: every claim a provisioner serves is Bound, and every
    // Bound volume's claim exists.
    for claim in of(&all, "persistentvolumeclaims") {
        let class = claim["spec"]["storageClassName"].as_str().unwrap_or("");
        if class == "standard" && claim["status"]["phase"] != "Bound" {
            bad.push(format!(
                "claim {}/{} not bound: {}",
                object::namespace(claim),
                object::name(claim),
                claim["status"]
            ));
        }
    }
    for pv in of(&all, "persistentvolumes") {
        let uid = &pv["spec"]["claimRef"]["uid"];
        if pv["status"]["phase"] == "Bound"
            && !of(&all, "persistentvolumeclaims").any(|c| object::uid(c) == uid.as_str())
        {
            bad.push(format!(
                "volume {} Bound to a missing claim",
                object::name(pv)
            ));
        }
    }
    for p in of(&all, "pods") {
        if p["metadata"]["labels"]["pod-template-hash"].is_string()
            && kubemu_controllers::workload::controller_of(p).is_none()
        {
            bad.push(format!(
                "pod {}/{} orphaned",
                object::namespace(p),
                object::name(p)
            ));
        }
    }
    // Budgets (ADR 0027): synced, counting the Ready pods they select,
    // with the disruptions upstream would allow and no pending evictions.
    let int = |v: &Value| v.as_i64().unwrap_or(0);
    for b in of(&all, "poddisruptionbudgets") {
        let st = &b["status"];
        let ns = object::namespace(b);
        let healthy = of(&all, "pods")
            .filter(|p| object::namespace(p) == ns && !object::is_deleting(p))
            .filter(|p| {
                kubemu_api::selector_matches(
                    &b["spec"]["selector"],
                    object::labels(p).and_then(Value::as_object),
                )
            })
            .filter(|p| {
                p["status"]["conditions"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .any(|c| c["type"] == "Ready" && c["status"] == "True")
            })
            .count() as i64;
        let allowed = if int(&st["expectedPods"]) <= 0 {
            0
        } else {
            (healthy - int(&st["desiredHealthy"])).max(0)
        };
        if st["observedGeneration"] != b["metadata"]["generation"]
            || int(&st["currentHealthy"]) != healthy
            || int(&st["disruptionsAllowed"]) != allowed
            || st["disruptedPods"]
                .as_object()
                .is_some_and(|m| !m.is_empty())
        {
            bad.push(format!(
                "pdb {ns}/{} has {healthy} healthy pods, {allowed} disruptions allowed: {st}",
                object::name(b)
            ));
        }
    }
    // APIServices (ADR 0030): local ones available, the others not, saying
    // ServiceNotFound exactly when their Service is missing.
    for a in of(&all, "apiservices") {
        let cond = a["status"]["conditions"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|c| c["type"] == "Available");
        let svc = &a["spec"]["service"];
        let ok = match cond {
            None => false,
            Some(cond) if svc.is_null() => cond["status"] == "True" && cond["reason"] == "Local",
            Some(cond) => {
                let present = of(&all, "services").any(|s| {
                    object::namespace(s) == svc["namespace"].as_str().unwrap_or("")
                        && object::name(s) == svc["name"].as_str().unwrap_or("")
                });
                cond["status"] == "False" && (cond["reason"] == "ServiceNotFound") != present
            }
        };
        if !ok {
            bad.push(format!(
                "apiservice {} has {}",
                object::name(a),
                a["status"]
            ));
        }
    }
    // The kubernetes Service's endpoints point at the advertised address.
    if let Some(addr) = sim.api.advertised(c) {
        let ep = of(&all, "endpoints")
            .find(|e| object::namespace(e) == "default" && object::name(e) == "kubernetes");
        let ip = ep.map(|e| &e["subsets"][0]["addresses"][0]["ip"]);
        if ip.and_then(Value::as_str) != Some(addr.ip().to_string().as_str()) {
            bad.push(format!(
                "endpoints default/kubernetes are {ip:?}, want {addr}"
            ));
        }
    }
    // Aggregated ClusterRoles: view within edit within admin.
    let rules = |n: &str| -> Vec<Value> {
        of(&all, "clusterroles")
            .find(|r| object::name(r) == n)
            .and_then(|r| r["rules"].as_array().cloned())
            .unwrap_or_default()
    };
    let (view, edit, admin) = (rules("view"), rules("edit"), rules("admin"));
    if view.is_empty()
        || !view.iter().all(|r| edit.contains(r))
        || !edit.iter().all(|r| admin.contains(r))
    {
        bad.push("clusterroles view, edit and admin are not aggregated".to_owned());
    }
    for b in bad {
        sim.violations.push(format!("{c} settled: {b}"));
    }
}

/// FNV-1a 64: stable, dependency-free trace fingerprint.
pub fn fnv1a(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |h, b| {
        (h ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One seed only: a debug run takes ~15 s (issue #33). The DST sweep
    /// (`scripts/dst-sweep.sh`) checks determinism for every seed it runs.
    /// Seed 1 injects faults and forks clusters (see the test below).
    #[test]
    fn same_seed_same_trace() {
        let cfg = Config::default();
        assert_eq!(run(1, &cfg).trace_hash, run(1, &cfg).trace_hash);
    }

    #[test]
    fn forks_faults_and_relists_happen() {
        let cfg = Config::default();
        // Any seed that draws faults, forks and denials; seed 3 stopped
        // drawing a denied connection once the workload client gained
        // HPAs (seeds 2, 4, 5 and 7 do all four).
        let o = run(2, &cfg);
        assert!(o.faults > 0, "default config should inject faults");
        assert!(o.forks > 0, "default config should fork clusters");
        assert!(o.denied > 0, "NetworkPolicies should deny some connections");
        assert!(
            o.relists > CLUSTERS.len() as u32,
            "faults and compaction should force relists"
        );
        let quiet = Config {
            faults: Value::Null,
            ..Config::default()
        };
        assert_eq!(run(0, &quiet).faults, 0);
    }

    #[test]
    fn different_seeds_diverge() {
        let cfg = Config::default();
        assert_ne!(run(1, &cfg).trace_hash, run(2, &cfg).trace_hash);
    }

    /// Replays every seed in `testing/sim/regressions.txt`.
    #[test]
    fn regression_seeds_pass() {
        let mut n = 0;
        for line in include_str!("../regressions.txt").lines() {
            let line = line.split('#').next().unwrap_or("").trim();
            if line.is_empty() {
                continue;
            }
            let num = |s: Option<&str>| -> u64 {
                s.and_then(|s| s.parse().ok())
                    .unwrap_or_else(|| panic!("regressions.txt: want `<seed> <steps>`: {line:?}"))
            };
            let mut words = line.split_whitespace();
            let seed = num(words.next());
            let cfg = Config {
                steps: u32::try_from(num(words.next())).expect("steps fit u32"),
                ..Config::default()
            };
            assert!(
                words.next().is_none(),
                "regressions.txt: extra words: {line:?}"
            );
            let o = run(seed, &cfg);
            assert!(
                o.ok(),
                "regression seed {seed} ({} steps): {:?}",
                cfg.steps,
                o.violations
            );
            n += 1;
        }
        assert!(n > 0, "regressions.txt lists no seeds");
    }

    #[test]
    fn invariants_hold_across_seeds() {
        let cfg = Config::default();
        for seed in 0..100 {
            let o = run(seed, &cfg);
            assert!(o.ok(), "seed {seed}: {:?}", o.violations);
        }
    }
}
