//! Built-in controllers, as ADR 0001 shapes them:
//! `reconcile(view, now) -> Vec<Action>`. A controller reads a consistent
//! [`View`] of one cluster and returns [`Action`]s: API requests, and when
//! to be woken again. It never writes itself. The [`Manager`] carries the
//! actions out through `kubemu-api`, so controller writes get the same
//! admission, validation and optimistic concurrency as any client's.
//!
//! Controllers are level-triggered and stateless where they can be: each
//! round compares the whole view with what should be and asks for the
//! difference. A failed request (a conflict, an object gone) is simply
//! retried by the next round. That is O(objects) per round, which is fine
//! at test scale; informers and work queues can replace the full scan
//! later without changing the shape.
//!
//! - [`gc::GarbageCollector`]: ownerReferences; background, foreground and
//!   orphan deletion.
//! - [`namespace::NamespaceController`]: empties terminating namespaces,
//!   then finalizes them.
//! - [`serviceaccount::ServiceAccountController`]: a `default`
//!   ServiceAccount in every namespace.
//! - [`rootca::RootCaPublisher`]: a `kube-root-ca.crt` ConfigMap in every
//!   namespace (ADR 0020).
//! - [`endpoints::EndpointsController`]: Endpoints and EndpointSlices from
//!   Services and their ready pods.
//! - [`kubelet::Kubelet`]: a logical node and the pod lifecycle (init
//!   containers, restarts and back-off, probes, hooks, graceful
//!   termination, status) over a `WorkloadExecutor` (ADR 0015);
//!   `standard()` gives it the simulated executor, `standard_with()` any.
//! - [`nodeipam::NodeIpamController`]: a `spec.podCIDR` slice of the
//!   cluster's pod CIDR for every Node.
//! - [`bootstrap::KubernetesServiceController`]: recreates the
//!   `kubernetes` Service.
//! - [`volume::VolumeController`]: binds PersistentVolumeClaims, and
//!   provisions dir-backed `hostPath` volumes under the cluster's volume
//!   root (ADR 0018).
//!
//! - [`hpa::HorizontalPodAutoscalerController`]: keeps HPA targets within
//!   their bounds, without metrics (ADR 0039).
//!
//! - [`gateway::GatewayController`]: GatewayClass `kubemu` and the status
//!   of kubemu's Gateway API objects (ADR 0040); registered by the shell.
//!
//! - [`network::ServiceProxyController`]: the Service proxy's and cluster
//!   DNS's plan, for a `Dataplane` (real pods only, ADR 0003).
//!
//! Controllers also return [`Action::Event`]s; the [`Manager`] correlates
//! and writes them through an [`events::Recorder`] per cluster (ADR 0023).
//!
//! The scheduler lives in `kubemu-scheduler`.

pub mod apiservice;
pub mod bootstrap;
pub mod cronjob;
pub mod daemonset;
pub mod deployment;
pub mod disruption;
pub mod endpoints;
pub mod events;
pub mod gateway;
pub mod gc;
pub mod hpa;
pub mod ingress;
pub mod job;
pub mod kubelet;
pub mod namespace;
pub mod network;
pub mod nodeipam;
pub mod rbac;
pub mod replicaset;
pub mod rootca;
pub mod serviceaccount;
pub mod statefulset;
pub mod volume;
pub mod workload;

use std::fmt;

use kubemu_api::object::{self, Obj, path};
use kubemu_api::{Api, HttpRequest, Reply};
use kubemu_api_types::{RESOURCES, ResourceDescriptor, ResourceInfo, resource};
use kubemu_env::MonoTime;
use kubemu_store::ClusterStore;
use serde_json::{Value, json};

/// What a controller asks the driver to do.
#[derive(Clone, Debug)]
pub enum Action {
    /// An API request against the cluster.
    Request(HttpRequest),
    /// Reconcile again at this time even if nothing changes.
    RequeueAt(MonoTime),
    /// An Event, for the cluster's [`events::Recorder`] (ADR 0023).
    Event(events::Event),
    /// A request, and an Event recorded once it succeeds, with
    /// [`events::CREATED_NAME`] in its message replaced by the name of the
    /// object the request returned.
    RequestThen(HttpRequest, events::Event),
}

impl Action {
    pub fn create(r: &ResourceInfo, ns: &str, body: &Value) -> Self {
        Self::Request(HttpRequest::new("POST", &path(r, ns, None, None)).json(body))
    }

    /// PUT `obj` (with its resourceVersion as the precondition) to the
    /// object or one of its subresources.
    pub fn update(r: &ResourceDescriptor<'_>, obj: &Value, sub: Option<&str>) -> Self {
        let p = path(r, object::namespace(obj), Some(object::name(obj)), sub);
        Self::Request(HttpRequest::new("PUT", &p).json(obj))
    }

    pub fn post(r: &ResourceInfo, ns: &str, name: &str, sub: &str, body: &Value) -> Self {
        Self::Request(HttpRequest::new("POST", &path(r, ns, Some(name), Some(sub))).json(body))
    }

    /// DELETE with a UID precondition, so a recreated object of the same
    /// name is left alone.
    pub fn delete(
        r: &ResourceDescriptor<'_>,
        obj: &Value,
        propagation: &str,
        grace: Option<i64>,
    ) -> Self {
        let p = path(r, object::namespace(obj), Some(object::name(obj)), None);
        let mut opts = json!({"propagationPolicy": propagation});
        if let Some(uid) = object::uid(obj) {
            opts["preconditions"] = json!({"uid": uid});
        }
        if let Some(g) = grace {
            opts["gracePeriodSeconds"] = json!(g);
        }
        Self::Request(HttpRequest::new("DELETE", &p).json(&opts))
    }

    /// `self`'s request, with `event` recorded once it succeeds.
    pub fn then(self, event: events::Event) -> Self {
        match self {
            Self::Request(r) => Self::RequestThen(r, event),
            other => other,
        }
    }
}

/// A served resource by group and plural (the version kubemu serves).
pub fn res(group: &str, plural: &str) -> &'static ResourceInfo {
    RESOURCES
        .iter()
        .find(|r| r.group == group && r.plural == plural)
        .unwrap_or_else(|| panic!("{plural}.{group} is not served"))
}

/// Resources whose objects are stored (not virtual reviews).
pub fn stored() -> impl Iterator<Item = &'static ResourceInfo> {
    RESOURCES
        .iter()
        .filter(|r| !kubemu_api::is_virtual(r.group))
}

/// A consistent, read-only view of one cluster.
#[derive(Clone, Copy)]
pub struct View<'a> {
    cs: &'a ClusterStore<Obj>,
    pki: Option<&'a kubemu_api::pki::Pki>,
    /// Where pods reach the API server ([`Api::advertise`]).
    advertised: Option<std::net::SocketAddr>,
    /// The cluster's faults (ADR 0034), for the kubelet's scripted ones.
    faults: Option<&'a kubemu_faults::Faults>,
}

impl fmt::Debug for View<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "View(rv={})", self.cs.resource_version())
    }
}

impl<'a> View<'a> {
    pub fn new(cs: &'a ClusterStore<Obj>) -> Self {
        Self {
            cs,
            pki: None,
            advertised: None,
            faults: None,
        }
    }

    /// A view of `cluster` with its PKI and advertised address (ADR 0027),
    /// for the controllers that publish the CA, mint tokens or keep the
    /// `kubernetes` Service's endpoints.
    pub fn of(api: &'a Api, cluster: &str) -> Option<Self> {
        Some(Self {
            cs: api.store().cluster(cluster).ok()?,
            pki: api.pki(cluster),
            advertised: api.advertised(cluster),
            faults: api.faults(cluster),
        })
    }

    /// The cluster's faults (ADR 0034); `None` in views made without them.
    pub fn faults(&self) -> Option<&'a kubemu_faults::Faults> {
        self.faults
    }

    /// Where pods reach the API server, if the shell said (ADR 0027).
    pub fn advertised(&self) -> Option<std::net::SocketAddr> {
        self.advertised
    }

    /// The cluster's CA and keys; `None` in views made without them.
    pub fn pki(&self) -> Option<&'a kubemu_api::pki::Pki> {
        self.pki
    }

    /// Objects of `r`, in one namespace or all, in key order.
    pub fn list(&self, r: &ResourceInfo, ns: Option<&str>) -> Vec<&'a Value> {
        self.cs
            .list(&object::storage_resource(r), ns)
            .0
            .into_iter()
            .map(|(_, o)| o.value.as_ref())
            .collect()
    }

    pub fn get(&self, r: &ResourceInfo, ns: &str, name: &str) -> Option<&'a Value> {
        self.cs
            .get(&object::key(r, ns, name))
            .map(|o| o.value.as_ref())
    }

    /// A custom resource, by its group and plural.
    pub fn get_custom(&self, group: &str, plural: &str, ns: &str, name: &str) -> Option<&'a Value> {
        let k = kubemu_store::ObjectKey::new(format!("{plural}.{group}"), ns, name);
        self.cs.get(&k).map(|o| o.value.as_ref())
    }

    /// Custom resources of every namespace, by their group and plural.
    pub fn list_custom(&self, group: &str, plural: &str) -> Vec<&'a Value> {
        self.cs
            .list(&format!("{plural}.{group}"), None)
            .0
            .into_iter()
            .map(|(_, o)| o.value.as_ref())
            .collect()
    }

    pub fn resource_version(&self) -> u64 {
        self.cs.resource_version()
    }

    /// Every stored object of every resource, in key order.
    pub fn objects(&self) -> impl Iterator<Item = (&'a kubemu_store::ObjectKey, &'a Value)> + 'a {
        self.cs.iter().map(|(k, o)| (k, o.value.as_ref()))
    }

    /// An object by its store key.
    pub fn get_key(&self, k: &kubemu_store::ObjectKey) -> Option<&'a Value> {
        self.cs.get(k).map(|o| o.value.as_ref())
    }

    /// The writes after resourceVersion `since`; `None` once the store's
    /// log no longer reaches back that far.
    pub fn events_since(&self, since: u64) -> Option<Vec<kubemu_store::Event<Obj>>> {
        self.cs.events_since(since).ok()
    }
}

/// A controller: reads a view, returns actions.
/// The user agent of kube-controller-manager's controllers, which names
/// the field manager of their writes (ADR 0025).
pub const CONTROLLER_MANAGER_UA: &str = "kube-controller-manager/v1.37.3 (linux/amd64) kubernetes";
pub const KUBELET_UA: &str = "kubelet/v1.37.3 (linux/amd64) kubernetes";
pub const SCHEDULER_UA: &str = "kube-scheduler/v1.37.3 (linux/amd64) kubernetes";

pub trait Controller: Send + fmt::Debug {
    fn name(&self) -> &'static str;
    /// The component upstream runs this controller in, as a user agent.
    fn user_agent(&self) -> &'static str {
        CONTROLLER_MANAGER_UA
    }
    fn reconcile(&mut self, view: View<'_>, now: MonoTime) -> Vec<Action>;
}

/// The controllers of `kubemu up` minus the scheduler, which lives in
/// `kubemu-scheduler`, for a cluster with network `net` whose volumes
/// live under the absolute path `volume_root` (ADR 0018), with one node,
/// `<cluster>-node`, running pods on a [`kubelet::SimExecutor`].
pub fn standard(
    env: &kubemu_env::Env,
    cluster: &str,
    net: kubemu_api::ClusterNetwork,
    volume_root: &str,
) -> Vec<Box<dyn Controller>> {
    let exec = Box::new(kubelet::SimExecutor::new(env.clone()));
    standard_with(env, &format!("{cluster}-node"), net, volume_root, exec)
}

/// [`standard`] with the kubelet serving node `node` and running pods on
/// `executor`. A fork's kubelet serves its snapshot's node (ADR 0033).
pub fn standard_with(
    env: &kubemu_env::Env,
    node: &str,
    net: kubemu_api::ClusterNetwork,
    volume_root: &str,
    executor: Box<dyn kubelet::executor::WorkloadExecutor>,
) -> Vec<Box<dyn Controller>> {
    vec![
        Box::new(namespace::NamespaceController),
        Box::new(serviceaccount::ServiceAccountController),
        Box::new(rootca::RootCaPublisher),
        Box::new(gc::GarbageCollector::default()),
        Box::new(bootstrap::KubernetesServiceController::new(net)),
        Box::new(nodeipam::NodeIpamController::new(net.pod_cidr)),
        Box::new(kubelet::Kubelet::new(env.clone(), node, executor)),
        Box::new(endpoints::EndpointsController),
        Box::new(volume::VolumeController::new(volume_root)),
        Box::new(deployment::DeploymentController::new(env.clone())),
        Box::new(replicaset::ReplicaSetController::new(env.clone())),
        Box::new(daemonset::DaemonSetController::new(env.clone())),
        Box::new(statefulset::StatefulSetController::new(env.clone())),
        Box::new(job::JobController::new(env.clone())),
        Box::new(cronjob::CronJobController::new(env.clone())),
        Box::new(disruption::DisruptionController::new(env.clone())),
        Box::new(rbac::ClusterRoleAggregationController),
        Box::new(apiservice::ApiServiceController::new(env.clone())),
        Box::new(hpa::HorizontalPodAutoscalerController::new(env.clone())),
    ]
}

/// What one round did.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Round {
    /// Requests sent (successful or not), Event writes not counted.
    pub requests: usize,
    /// Requests that changed something (2xx other than no-ops are not
    /// told apart; non-2xx are excluded). Event writes are not counted,
    /// so a back-off loop's Events do not keep [`Manager::settle`] busy.
    pub succeeded: usize,
    /// The earliest requeue any controller asked for.
    pub next_wake: Option<MonoTime>,
}

impl Round {
    /// Counts a request with `status`; whether it succeeded.
    fn count(&mut self, status: u16) -> bool {
        self.requests += 1;
        let ok = (200..300).contains(&status);
        self.succeeded += usize::from(ok);
        ok
    }
}

/// A controller's write waiting for admission webhook calls (ADR 0028):
/// make [`Suspended::pending`]'s calls, then [`Manager::resume`] it.
#[derive(Debug)]
pub struct Suspended {
    pub pending: kubemu_api::Pending,
    /// The Event to record once the write succeeds.
    event: Option<events::Event>,
}

/// Runs controllers against one cluster and carries out their actions.
#[derive(Debug)]
pub struct Manager {
    controllers: Vec<Box<dyn Controller>>,
    wake: Vec<Option<MonoTime>>,
    /// Event correlators by cluster (ADR 0023).
    recorders: std::collections::BTreeMap<String, events::Recorder>,
    /// Writes waiting for webhook calls, for the driver to carry out.
    suspended: Vec<Suspended>,
}

impl Manager {
    pub fn new(controllers: Vec<Box<dyn Controller>>) -> Self {
        let wake = vec![None; controllers.len()];
        Self {
            controllers,
            wake,
            recorders: std::collections::BTreeMap::new(),
            suspended: Vec::new(),
        }
    }

    /// Writes that wait for admission webhook calls (ADR 0028), as
    /// kube-controller-manager's writes go through webhooks too. Their
    /// controllers see the outcome on a later round.
    pub fn take_suspended(&mut self) -> Vec<Suspended> {
        std::mem::take(&mut self.suspended)
    }

    /// Continues a suspended write with its calls' results; it may suspend
    /// again. Returns whether it succeeded.
    pub fn resume(
        &mut self,
        api: &mut Api,
        s: Suspended,
        answers: Vec<kubemu_api::CallResult>,
    ) -> bool {
        let cluster = s.pending.cluster.clone();
        match api.resume(s.pending, answers) {
            Reply::Admission(pending) => {
                self.suspended.push(Suspended {
                    pending,
                    event: s.event,
                });
                false
            }
            reply if (200..300).contains(&reply.status()) => {
                if let Some(mut ev) = s.event {
                    if ev.message.contains(events::CREATED_NAME) {
                        let v = reply.response().value().unwrap_or_default();
                        ev.message = ev.message.replace(events::CREATED_NAME, object::name(&v));
                    }
                    self.record(api, &cluster, &[ev]);
                }
                true
            }
            _ => false,
        }
    }

    pub fn len(&self) -> usize {
        self.controllers.len()
    }

    pub fn is_empty(&self) -> bool {
        self.controllers.is_empty()
    }

    pub fn name(&self, i: usize) -> &'static str {
        self.controllers[i].name()
    }

    /// Runs controller `i` once and applies its actions.
    pub fn step_one(&mut self, i: usize, api: &mut Api, cluster: &str) -> Round {
        let now = api.env().clock.now();
        let actions = match View::of(api, cluster) {
            Some(v) => self.controllers[i].reconcile(v, now),
            None => return Round::default(),
        };
        let mut round = Round::default();
        let ua = self.controllers[i].user_agent();
        self.wake[i] = None;
        let mut events = Vec::new();
        for a in actions {
            match a {
                Action::Request(mut req) => {
                    req.user_agent.get_or_insert_with(|| ua.to_owned());
                    match api.handle(cluster, &req) {
                        Reply::Admission(pending) => {
                            round.count(0);
                            self.suspended.push(Suspended {
                                pending,
                                event: None,
                            });
                        }
                        reply => {
                            round.count(reply.status());
                        }
                    }
                }
                Action::RequestThen(mut req, mut ev) => {
                    req.user_agent.get_or_insert_with(|| ua.to_owned());
                    let reply = api.handle(cluster, &req);
                    if let Reply::Admission(pending) = reply {
                        round.count(0);
                        self.suspended.push(Suspended {
                            pending,
                            event: Some(ev),
                        });
                    } else if round.count(reply.status()) {
                        if ev.message.contains(events::CREATED_NAME) {
                            let v = reply.response().value().unwrap_or_default();
                            ev.message = ev.message.replace(events::CREATED_NAME, object::name(&v));
                        }
                        events.push(ev);
                    }
                }
                Action::Event(ev) => events.push(ev),
                Action::RequeueAt(t) => {
                    self.wake[i] = Some(self.wake[i].map_or(t, |w| w.min(t)));
                }
            }
        }
        self.record(api, cluster, &events);
        round.next_wake = self.next_wake();
        round
    }

    /// Runs every controller once, in order.
    pub fn step(&mut self, api: &mut Api, cluster: &str) -> Round {
        let mut total = Round::default();
        for i in 0..self.controllers.len() {
            let r = self.step_one(i, api, cluster);
            total.requests += r.requests;
            total.succeeded += r.succeeded;
        }
        total.next_wake = self.next_wake();
        total
    }

    /// Rounds until one changes nothing (or `max_rounds`). Returns the
    /// number of successful requests.
    pub fn settle(&mut self, api: &mut Api, cluster: &str, max_rounds: usize) -> usize {
        let mut n = 0;
        for _ in 0..max_rounds {
            let r = self.step(api, cluster);
            n += r.succeeded;
            if r.succeeded == 0 {
                break;
            }
        }
        n
    }

    pub fn next_wake(&self) -> Option<MonoTime> {
        let recorders = self
            .recorders
            .values()
            .filter_map(events::Recorder::next_wake);
        self.wake.iter().flatten().copied().chain(recorders).min()
    }

    /// Correlates `evs` and writes what the recorder asks for, plus the
    /// series writes that are due (ADR 0023). Failures are dropped, as
    /// upstream drops events the server rejects.
    fn record(&mut self, api: &mut Api, cluster: &str, evs: &[events::Event]) {
        let now = api.env().clock.now();
        let wall = api.env().clock.wall();
        let rec = self.recorders.entry(cluster.to_owned()).or_default();
        let mut writes = rec.tick(now);
        writes.extend(evs.iter().filter_map(|e| rec.record(e, now, wall)));
        for w in writes {
            let mut reply = api.handle(cluster, &w.request);
            if reply.status() == 404
                && let Some(c) = &w.create
            {
                reply = api.handle(cluster, c);
            }
            if w.update_state
                && (200..300).contains(&reply.status())
                && let Some(v) = reply.response().value()
            {
                rec.recorded(&v);
            }
        }
    }
}

/// Labels as a map, for selector matching.
pub(crate) fn labels(v: &Value) -> &serde_json::Map<String, Value> {
    static EMPTY: std::sync::OnceLock<serde_json::Map<String, Value>> = std::sync::OnceLock::new();
    object::labels(v)
        .and_then(Value::as_object)
        .unwrap_or_else(|| EMPTY.get_or_init(serde_json::Map::new))
}

/// A map selector (`spec.selector` of a Service): every pair must match.
pub(crate) fn selects(selector: &serde_json::Map<String, Value>, v: &Value) -> bool {
    let l = labels(v);
    selector.iter().all(|(k, want)| l.get(k) == Some(want))
}

/// Namespaces that exist and are not terminating.
pub(crate) fn active_namespaces<'a>(view: View<'a>) -> Vec<&'a Value> {
    view.list(resource("", "v1", "namespaces").expect("served"), None)
        .into_iter()
        .filter(|ns| !object::is_deleting(ns))
        .collect()
}
