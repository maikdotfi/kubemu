//! The synchronous API frontend (ADR 0011): everything the apiserver does
//! between parsing HTTP and touching storage, as a plain state machine.
//!
//! [`Api::handle`] takes an [`HttpRequest`] for a cluster and returns a
//! [`Reply`]: a full response, or a [`WatchCursor`] the caller drains with
//! [`Api::watch_poll`]. The tokio shell (`kubemu-apiserver`) and the DST
//! harness (`testing/sim`) both drive it this way; nothing here knows
//! about sockets, threads or real time. Time and randomness (timestamps,
//! UIDs, generated names, watch timeouts) come from [`Env`].
//!
//! Every handled request is recorded in the event trace ([`Api::take_trace`]).
//!
//! Served: discovery (legacy and aggregated v2), OpenAPI v2/v3, `/version`,
//! and get/list/watch/create/update/patch/delete/deletecollection on the
//! resources in `kubemu-api-types` (T0), with `/status`, label and field
//! selectors, resourceVersion semantics, pagination, finalizers,
//! graceful pod deletion and namespace lifecycle. Bodies are JSON, or
//! protobuf for built-in types, decoded to JSON by `kubemu-proto` (ADR
//! 0014); responses are JSON. Server-side apply and managed fields on
//! every write (ADR 0025). Not yet: Table output.

pub mod authz;
pub mod base64;
mod crd;
mod crd_openapi;
mod crd_openapi_pb;
mod decode;
mod discovery;
pub mod eviction;
mod http;
pub mod impersonation;
mod managed;
pub mod meta;
pub mod networking;
pub mod object;
pub mod pki;
mod read;
mod reviews;
pub mod scale;
mod selector;
pub use kubemu_net::selector_matches;
pub use selector::LabelSelector;
mod services;
mod ssa_schema;
mod status;
pub mod storage;
pub mod strategy;
mod stream;
pub mod table;
pub mod token;
mod token_request;
mod watch;
mod webhook;
mod write;
pub mod yaml;

use std::collections::{BTreeMap, VecDeque};
use std::sync::Arc;
use std::time::Duration;

use kubemu_api_types::{RESOURCES, ResourceInfo, resource};
use kubemu_env::{Env, MonoTime};
pub use kubemu_net::{Cidr, ClusterNetwork};
use kubemu_store::{ClusterStore, ResourceVersion, Store};
use serde_json::{Value, json};

pub use decode::FieldValidation;
pub use http::{Body, HttpRequest, HttpResponse, Query, Reply};
pub use managed::{Step as FieldManagerStep, field_manager_steps};
pub use object::Obj;
pub use status::{ApiError, ApiResult, Cause};
pub use stream::{
    LogOptions, LogRequest, LogWriter, PodRef, StdStreams, StreamOp, StreamRequest, tail_start,
};
pub use watch::{WatchBatch, WatchCursor};
pub use webhook::{CallResult, Pending, WebhookCall};

use http::{
    As, Target, accepts_json, negotiate_as, parse_path, wants_aggregated_discovery,
    wants_openapi_v2_protobuf,
};
use object::{as_list_item, key, storage_resource};
use read::{Filter, parse_rv};
use status::Subject;

/// The user agent of objects the API server creates itself, which names
/// their field manager.
pub const SYSTEM_USER_AGENT: &str = "kube-apiserver/v1.37.3 (linux/amd64) kubernetes";

/// Watch event log retained per cluster.
pub const LOG_CAPACITY: usize = 10_000;

/// The frontend over every cluster in one store.
#[derive(Debug)]
pub struct Api {
    env: Env,
    store: Store<Obj>,
    log_capacity: usize,
    trace: Vec<String>,
    /// Each cluster's CIDRs; forks copy their parent's.
    catalogs: BTreeMap<String, crd::Catalog>,
    networks: BTreeMap<String, ClusterNetwork>,
    /// Each cluster's CA and keys (ADR 0027); forks copy their parent's.
    pkis: BTreeMap<String, pki::Pki>,
    /// Each cluster's DNS domain, for the serving certificate's names.
    domain: String,
    /// Where each served cluster's API server is reached from pods, set by
    /// the shell serving it (ADR 0027); forks do not inherit it.
    advertised: BTreeMap<String, std::net::SocketAddr>,
    /// The write being handled suspended for webhook calls (ADR 0028).
    suspended: Option<webhook::Pending>,
    /// The suspended write being resumed.
    resuming: Option<Box<webhook::Continuation>>,
    /// Each cluster's fault schedule and log (ADR 0034); forks start with
    /// their snapshot's schedule.
    faults: BTreeMap<String, kubemu_faults::Faults>,
    /// Where every cluster's fired faults go, with the cluster's name.
    fault_sink: Option<FaultSink>,
    /// How requests are authorized (ADR 0036).
    authorization: authz::Mode,
}

/// Receives each cluster's fired faults (ADR 0034): the shell appends
/// them to the cluster's `faults.jsonl`, the sim to its trace.
#[derive(Clone)]
pub struct FaultSink(pub Arc<FaultSinkFn>);

/// What a [`FaultSink`] calls: the cluster's name and the fired fault.
pub type FaultSinkFn = dyn Fn(&str, &kubemu_faults::Injected) + Send + Sync;

impl std::fmt::Debug for FaultSink {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("FaultSink")
    }
}

/// One cluster as [`Api::capture`] found it: its store, CRD catalog,
/// network and PKI. Cloning it is O(1) in the store's size.
#[derive(Clone, Debug)]
pub struct ClusterState {
    store: ClusterStore<Obj>,
    catalog: crd::Catalog,
    network: ClusterNetwork,
    pki: pki::Pki,
    /// The fault schedule with its counters (ADR 0034).
    faults: Option<kubemu_faults::FaultSchedule>,
}

impl ClusterState {
    pub fn network(&self) -> &ClusterNetwork {
        &self.network
    }

    pub fn store(&self) -> &ClusterStore<Obj> {
        &self.store
    }
}

/// One request, resolved against the resource table.
pub(crate) struct Ctx<'a> {
    pub cluster: &'a str,
    pub r: &'a kubemu_api_types::ResourceDescriptor<'a>,
    pub custom: Option<&'a crd::Version>,
    pub namespace: Option<String>,
    pub name: Option<String>,
    pub subresource: Option<String>,
    pub query: Query,
    /// The request's `User-Agent`.
    pub user_agent: Option<String>,
    /// Who sent it (ADR 0027).
    pub user: token::User,
    /// Whether admission webhooks see it: false for the API server's own
    /// writes (system objects, an eviction's delete, a Scale's update of
    /// its parent), which upstream makes without admission (ADR 0028).
    pub webhooks: bool,
}

impl Ctx<'_> {
    fn present(&self, obj: Value) -> Value {
        if let Some(v) = self.custom {
            v.convert(obj)
        } else {
            obj
        }
    }

    pub fn subject<'s>(&'s self, name: &'s str) -> Subject<'s> {
        Subject {
            group: self.r.group,
            resource: self.r.plural,
            name,
        }
    }

    pub fn ns(&self) -> &str {
        self.namespace.as_deref().unwrap_or("")
    }

    /// The manager of a non-apply write: `fieldManager`, else the user
    /// agent's prefix (`managerOrUserAgent`).
    pub fn manager(&self) -> String {
        match self.query.get("fieldManager").filter(|m| !m.is_empty()) {
            Some(m) => m.to_owned(),
            None => managed::manager_from_user_agent(self.user_agent.as_deref().unwrap_or("")),
        }
    }

    /// `ValidateCreateOptions`/`UpdateOptions`/`PatchOptions` for
    /// `fieldManager`, `force` and `dryRun`: a 422 on `<kind>`.
    pub fn validate_options(&self, kind: &str, apply: bool) -> ApiResult<()> {
        let fm = self.query.get("fieldManager").unwrap_or("");
        let mut causes = Vec::new();
        if apply && fm.is_empty() {
            causes.push(Cause {
                reason: "FieldValueRequired",
                message: "Required value: is required for apply patch".into(),
                field: "fieldManager".into(),
            });
        }
        if !apply && !self.query.all("force").is_empty() {
            causes.push(Cause {
                reason: "FieldValueForbidden",
                message: "Forbidden: may not be specified for non-apply patch".into(),
                field: "force".into(),
            });
        }
        causes.extend(managed::validate_manager(fm));
        if causes.is_empty() {
            return Ok(());
        }
        let list: Vec<String> = causes
            .iter()
            .map(|c| format!("{}: {}", c.field, c.message))
            .collect();
        let message = match list.as_slice() {
            [one] => format!("{kind}.meta.k8s.io \"\" is invalid: {one}"),
            many => format!("{kind}.meta.k8s.io \"\" is invalid: [{}]", many.join(", ")),
        };
        let mut e = ApiError::new(422, "Invalid", message);
        e.details = Some(Box::new(status::Details {
            group: "meta.k8s.io".into(),
            kind: kind.into(),
            causes,
            ..status::Details::default()
        }));
        Err(e)
    }

    pub fn dry_run(&self) -> ApiResult<bool> {
        match self.query.all("dryRun") {
            [] => Ok(false),
            v if v.iter().all(|x| x == "All") => Ok(true),
            v => Err(ApiError::bad_request(format!(
                "dryRun: Unsupported value: {:?}: supported values: \"All\"",
                v.join(",")
            ))),
        }
    }
}

impl Api {
    pub fn new(env: Env) -> Self {
        Self::with_log_capacity(env, LOG_CAPACITY)
    }

    pub fn with_log_capacity(env: Env, log_capacity: usize) -> Self {
        Self {
            env,
            store: Store::new(),
            log_capacity,
            trace: Vec::new(),
            catalogs: BTreeMap::new(),
            networks: BTreeMap::new(),
            pkis: BTreeMap::new(),
            domain: "cluster.local".to_owned(),
            advertised: BTreeMap::new(),
            suspended: None,
            resuming: None,
            faults: BTreeMap::new(),
            fault_sink: None,
            authorization: authz::Mode::default(),
        }
    }

    /// How requests are authorized (ADR 0036): RBAC unless set otherwise.
    pub fn set_authorization(&mut self, mode: authz::Mode) {
        self.authorization = mode;
    }

    pub fn authorization(&self) -> authz::Mode {
        self.authorization
    }

    /// Decides `attrs` for `user` in `cluster` (ADR 0036).
    pub fn authorize(
        &self,
        cluster: &str,
        user: &token::User,
        attrs: &authz::Attributes,
    ) -> ApiResult<authz::Decision> {
        Ok(authz::authorize(
            self.authorization,
            self.cluster(cluster)?,
            user,
            attrs,
        ))
    }

    /// Who `requestor` is for a request with `attrs`, impersonating
    /// `wanted` if it asks to (ADR 0036).
    fn impersonate(
        &self,
        cluster: &str,
        requestor: token::User,
        wanted: Option<&impersonation::Wanted>,
        attrs: &authz::Attributes,
    ) -> ApiResult<token::User> {
        match wanted {
            None => Ok(requestor),
            Some(w) => impersonation::impersonate(
                self.authorization,
                self.cluster(cluster)?,
                &requestor,
                w,
                attrs,
            ),
        }
    }

    /// Fails with upstream's 403 unless `user` may do `attrs`.
    fn require(
        &self,
        cluster: &str,
        user: &token::User,
        attrs: &authz::Attributes,
    ) -> ApiResult<()> {
        let d = self.authorize(cluster, user, attrs)?;
        if d.allowed {
            Ok(())
        } else {
            Err(attrs.forbidden(&user.name, &d.reason))
        }
    }

    pub fn env(&self) -> &Env {
        &self.env
    }

    pub fn schemas(&self, cluster: &str) -> Option<&kubemu_api_types::SchemaRegistry> {
        self.catalogs.get(cluster).map(|c| &c.schemas)
    }

    pub fn store(&self) -> &Store<Obj> {
        &self.store
    }

    /// Creates an empty cluster with the default CIDRs, which every
    /// cluster shares: each has an address space of its own (ADR 0032).
    /// Returns `false` if it already exists.
    pub fn add_cluster(&mut self, name: &str) -> bool {
        self.add_cluster_with(name, ClusterNetwork::default())
    }

    /// Creates an empty cluster with the namespaces and the `kubernetes`
    /// Service the apiserver creates at startup, the default
    /// StorageClass (ADR 0018) and the default IngressClass. Returns
    /// `false` if it already exists.
    pub fn add_cluster_with(&mut self, name: &str, net: ClusterNetwork) -> bool {
        if self.store.cluster(name).is_ok() {
            return false;
        }
        *self.store.add_cluster(name) = ClusterStore::new(self.log_capacity);
        self.catalogs
            .insert(name.to_owned(), crd::Catalog::default());
        self.networks.insert(name.to_owned(), net);
        let svc_ip = std::net::IpAddr::V4(net.service_cidr.first_host());
        let pki = pki::Pki::new(&self.env, &self.domain, &[svc_ip]);
        self.pkis.insert(name.to_owned(), pki);
        self.add_faults(name, kubemu_faults::Faults::default());
        let ns = resource("", "v1", "namespaces").expect("namespaces are served");
        for n in strategy::SYSTEM_NAMESPACES {
            let body = json!({"apiVersion": "v1", "kind": "Namespace", "metadata": {"name": n}});
            self.create_system(name, ns, None, &body);
        }
        for (r, obj) in bootstrap_rbac() {
            let ns = object::namespace(obj);
            self.create_system(name, r, (!ns.is_empty()).then_some(ns), obj);
        }
        let svc = resource("", "v1", "services").expect("services are served");
        self.create_system(name, svc, Some("default"), &kubernetes_service(&net));
        let sc = resource("storage.k8s.io", "v1", "storageclasses").expect("served");
        self.create_system(name, sc, None, &storage::default_class());
        let ic = resource("networking.k8s.io", "v1", "ingressclasses").expect("served");
        self.create_system(name, ic, None, &networking::default_class());
        self.trace(format!(
            "cluster {name} created (pods {}, services {})",
            net.pod_cidr, net.service_cidr
        ));
        true
    }

    fn create_system(
        &mut self,
        cluster: &str,
        r: &'static ResourceInfo,
        namespace: Option<&str>,
        body: &Value,
    ) {
        let req = HttpRequest::new(
            "POST",
            &object::path(r, namespace.unwrap_or(""), None, None),
        )
        .json(body);
        let ctx = Ctx {
            cluster,
            r,
            custom: None,
            namespace: namespace.map(str::to_owned),
            name: None,
            subresource: None,
            query: Query::default(),
            user_agent: Some(SYSTEM_USER_AGENT.to_owned()),
            user: token::User::admin(),
            webhooks: false,
        };
        self.create(&ctx, &req).expect("system objects are valid");
    }

    /// A cluster's CA and keys (ADR 0027).
    pub fn pki(&self, cluster: &str) -> Option<&pki::Pki> {
        self.pkis.get(cluster)
    }

    /// Adds `ips` to the cluster's serving certificate (the addresses the
    /// shell listens on). Returns whether the certificate changed.
    pub fn cover_addresses(&mut self, cluster: &str, ips: &[std::net::IpAddr]) -> bool {
        let (env, domain) = (self.env.clone(), self.domain.clone());
        self.pkis
            .get_mut(cluster)
            .is_some_and(|p| p.cover(&env, &domain, ips))
    }

    /// Who sent `req` (ADR 0027): no credentials is the admin; a bearer
    /// token must be a valid ServiceAccount token of the cluster.
    pub fn authenticate(&self, cluster: &str, req: &HttpRequest) -> ApiResult<token::User> {
        let Some(h) = req
            .authorization
            .as_deref()
            .map(str::trim)
            .filter(|h| !h.is_empty())
        else {
            return Ok(token::User::admin());
        };
        let (scheme, tok) = h.split_once(' ').unwrap_or((h, ""));
        let tok = tok.trim();
        if !scheme.eq_ignore_ascii_case("bearer") || tok.is_empty() {
            return Err(ApiError::unauthorized());
        }
        let (Some(p), Ok(cs)) = (self.pkis.get(cluster), self.cluster(cluster)) else {
            return Err(ApiError::unauthorized());
        };
        let now = self.env.clock.wall().0 / 1_000_000_000;
        token::authenticate(p, cs, tok, &[], now)
            .map(|(u, _)| u)
            .map_err(|_| ApiError::unauthorized())
    }

    fn add_faults(&mut self, cluster: &str, f: kubemu_faults::Faults) {
        f.set_sink(self.fault_sink.clone().map(|s| {
            let name = cluster.to_owned();
            let sink: kubemu_faults::Sink = Arc::new(move |i| (s.0)(&name, i));
            sink
        }));
        self.faults.insert(cluster.to_owned(), f);
    }

    /// A cluster's faults (ADR 0034): its schedule and log, shared with the
    /// proxies, DNS and kubelets that inject them.
    pub fn faults(&self, cluster: &str) -> Option<&kubemu_faults::Faults> {
        self.faults.get(cluster)
    }

    /// Sends every cluster's fired faults, from now on, to `sink`.
    pub fn set_fault_sink(&mut self, sink: FaultSink) {
        self.fault_sink = Some(sink);
        let clusters: Vec<(String, kubemu_faults::Faults)> = self
            .faults
            .iter()
            .map(|(c, f)| (c.clone(), f.clone()))
            .collect();
        for (c, f) in clusters {
            self.add_faults(&c, f);
        }
    }

    /// Parses a `FaultSchedule` object (JSON) for `cluster`: its pod
    /// targets' label selectors are checked too.
    pub fn parse_faults(&self, object: &Value) -> ApiResult<kubemu_faults::FaultSchedule> {
        let s = kubemu_faults::FaultSchedule::new(self.env.clone(), object)
            .map_err(ApiError::bad_request)?;
        for (i, sc) in s.spec().scripted.iter().enumerate() {
            if let Some(sel) = &sc.target.label_selector {
                selector::LabelSelector::parse(sel).map_err(|e| {
                    ApiError::bad_request(format!(
                        "scripted[{i}].target.labelSelector: {}",
                        e.message
                    ))
                })?;
            }
        }
        Ok(s)
    }

    /// Sets the address the `kubernetes` Service's endpoints point at: the
    /// API server's, as pods reach it (ADR 0027). The bootstrap controller
    /// writes them.
    pub fn advertise(&mut self, cluster: &str, addr: std::net::SocketAddr) {
        self.advertised.insert(cluster.to_owned(), addr);
    }

    /// The address set by [`Api::advertise`].
    pub fn advertised(&self, cluster: &str) -> Option<std::net::SocketAddr> {
        self.advertised.get(cluster).copied()
    }

    /// A cluster's CIDRs.
    pub fn network(&self, cluster: &str) -> Option<&ClusterNetwork> {
        self.networks.get(cluster)
    }

    /// Forks cluster `from` into a new cluster `to` in O(1) (ADR 0002).
    pub fn fork_cluster(&mut self, from: &str, to: &str) -> ApiResult<()> {
        let state = self.capture(from)?;
        self.restore(to, &state, from)
    }

    /// Everything the API keeps about `cluster`, in O(1): a snapshot's
    /// API part (ADR 0033).
    pub fn capture(&self, cluster: &str) -> ApiResult<ClusterState> {
        let missing = || ApiError::not_found_path(format!("cluster {cluster}"));
        Ok(ClusterState {
            store: self.cluster(cluster)?.clone(),
            catalog: self.catalogs.get(cluster).ok_or_else(missing)?.clone(),
            network: *self.networks.get(cluster).ok_or_else(missing)?,
            pki: self.pkis.get(cluster).ok_or_else(missing)?.clone(),
            faults: self.faults.get(cluster).and_then(|f| f.schedule()),
        })
    }

    /// Adds cluster `to` with `state`, which came from `from` (for the
    /// trace). Where its API server is advertised is not part of it.
    pub fn restore(&mut self, to: &str, state: &ClusterState, from: &str) -> ApiResult<()> {
        self.store
            .insert_cluster(to, state.store.clone())
            .map_err(|e| ApiError::bad_request(e.to_string()))?;
        self.catalogs.insert(to.to_owned(), state.catalog.clone());
        self.networks.insert(to.to_owned(), state.network);
        self.pkis.insert(to.to_owned(), state.pki.clone());
        let faults = kubemu_faults::Faults::from_schedule(state.faults.clone());
        self.add_faults(to, faults);
        self.trace(format!("cluster {to} forked from {from}"));
        Ok(())
    }

    /// Removes `cluster` and everything kept about it. Returns whether it
    /// existed.
    pub fn remove_cluster(&mut self, cluster: &str) -> bool {
        let found = self.store.remove_cluster(cluster).is_some();
        self.catalogs.remove(cluster);
        self.networks.remove(cluster);
        self.pkis.remove(cluster);
        self.advertised.remove(cluster);
        self.faults.remove(cluster);
        if found {
            self.trace(format!("cluster {cluster} removed"));
        }
        found
    }

    /// Moves `cluster`'s provisioned volumes (ADR 0018) from directory
    /// `from` to `to`: each PersistentVolume provisioned by
    /// `kubemu.dev/dir` under `from` gets the same name under `to`. A
    /// fork's volumes are its own (ADR 0033). The volume source is
    /// immutable through the API, so this writes the store directly, as a
    /// normal modification watchers see. Returns how many moved.
    pub fn rehome_volumes(&mut self, cluster: &str, from: &str, to: &str) -> ApiResult<usize> {
        let r = resource("", "v1", "persistentvolumes").expect("served");
        let cs = self.cluster_mut(cluster)?;
        let prefix = format!("{}/", from.trim_end_matches('/'));
        let moves: Vec<_> = cs
            .list(&object::storage_resource(r), None)
            .0
            .into_iter()
            .filter_map(|(k, o)| {
                let pv = &o.value;
                let path = pv["spec"]["hostPath"]["path"].as_str()?;
                let rest = path.strip_prefix(&prefix)?;
                (pv["metadata"]["annotations"][storage::PROVISIONED_BY] == storage::DIR_PROVISIONER)
                    .then(|| (k.clone(), pv.clone(), rest.to_owned()))
            })
            .collect();
        for (k, pv, rest) in &moves {
            let mut pv = (**pv).clone();
            pv["spec"]["hostPath"]["path"] = json!(format!("{}/{rest}", to.trim_end_matches('/')));
            object::set_resource_version(&mut pv, cs.resource_version() + 1);
            cs.update(k, std::sync::Arc::new(pv), None)
                .map_err(|e| ApiError::internal(e.to_string()))?;
        }
        if !moves.is_empty() {
            self.trace(format!(
                "cluster {cluster}: {} volumes moved from {from} to {to}",
                moves.len()
            ));
        }
        Ok(moves.len())
    }

    /// The event trace since the last call.
    pub fn take_trace(&mut self) -> Vec<String> {
        std::mem::take(&mut self.trace)
    }

    fn trace(&mut self, line: String) {
        let t = self.env.clock.now().0;
        self.trace.push(format!("t={t} {line}"));
    }

    fn now(&self) -> MonoTime {
        self.env.clock.now()
    }

    /// The wall clock in Unix nanoseconds, for Table ages.
    fn wall_ns(&self) -> i128 {
        i128::from(self.env.clock.wall().0)
    }

    pub(crate) fn cluster(&self, name: &str) -> ApiResult<&ClusterStore<Obj>> {
        self.store
            .cluster(name)
            .map_err(|_| ApiError::not_found_path(format!("cluster {name}")))
    }

    pub(crate) fn cluster_mut(&mut self, name: &str) -> ApiResult<&mut ClusterStore<Obj>> {
        self.store
            .cluster_mut(name)
            .map_err(|_| ApiError::not_found_path(format!("cluster {name}")))
    }

    /// Handles one request against `cluster`. A write that needs admission
    /// webhooks returns [`Reply::Admission`]: make its calls without
    /// holding anything that serializes access to the `Api`, then
    /// [`Api::resume`] it (ADR 0028).
    pub fn handle(&mut self, cluster: &str, req: &HttpRequest) -> Reply {
        let resumed = if self.resuming.is_some() {
            "resumed "
        } else {
            ""
        };
        let routed = self.route(cluster, req);
        let suspended = self.suspended.take();
        let reply = match (routed, suspended) {
            (Ok(r), _) => r,
            (Err(e), Some(mut p)) if e.reason == "Suspended" => {
                p.cont.req = req.clone();
                Reply::Admission(p)
            }
            (Err(e), _) => Reply::Response(HttpResponse::error(&e)),
        };
        let rv = self
            .store
            .cluster(cluster)
            .map_or(0, ClusterStore::resource_version);
        let q = if req.query.is_empty() {
            String::new()
        } else {
            format!("?{}", req.query)
        };
        let what = match &reply {
            Reply::Response(r) => r.status.to_string(),
            Reply::Watch(c) => format!("watch from {}", c.rv),
            Reply::Stream(_) => "stream".to_owned(),
            Reply::Admission(p) => format!("admission ({} calls)", p.calls.len()),
        };
        self.trace(format!(
            "{cluster} {resumed}{} {}{q} -> {what} rv={rv}",
            req.method, req.path
        ));
        reply
    }

    /// Advances a watch: the events since the last poll, and whether the
    /// stream is over.
    pub fn watch_poll(&mut self, c: &mut WatchCursor) -> WatchBatch {
        let now = self.now();
        let mut batch = match self.store.cluster(&c.cluster) {
            Ok(cs) => c.poll(cs, now),
            Err(_) => WatchBatch {
                closed: true,
                ..WatchBatch::default()
            },
        };
        self.watch_fault(c, &mut batch);
        if let Some(custom) = &c.custom {
            for event in &mut batch.events {
                if event["type"] != "ERROR" {
                    event["object"]["apiVersion"] = json!(c.api_version);
                }
            }
            if self
                .catalogs
                .get(&c.cluster)
                .and_then(|cat| cat.lookup(&custom.group, &custom.version, &custom.plural))
                .is_none()
            {
                batch.closed = true;
                c.done = true;
            }
        }
        let custom_descriptor = c.custom.as_ref().map(|v| v.descriptor());
        if let (Some(t), Some(info)) = (
            &mut c.table,
            c.resource_info
                .map(|r| &r.descriptor)
                .or(custom_descriptor.as_ref()),
        ) {
            let wall = i128::from(self.env.clock.wall().0);
            for e in &mut batch.events {
                if e["type"] == "ERROR" {
                    continue;
                }
                e["object"] =
                    table::table(info, c.custom.as_deref(), &[&e["object"]], None, t, wall);
                t.headers = false;
            }
        }
        if let Some(v) = c.partial {
            for e in &mut batch.events {
                if e["type"] != "ERROR" {
                    e["object"] = table::partial(&e["object"], v);
                }
            }
        }
        batch
    }

    /// ADR 0034: a watch about to deliver events may break, expire or lag.
    fn watch_fault(&self, c: &mut WatchCursor, batch: &mut WatchBatch) {
        if batch.closed || batch.events.is_empty() {
            return;
        }
        let Some(f) = self.faults.get(&c.cluster) else {
            return;
        };
        let r = kubemu_faults::Request {
            verb: "watch",
            resource: &c.fault_resource,
            namespace: c.namespace.as_deref().unwrap_or(""),
            name: "",
            user_agent: &c.user_agent,
        };
        match f.on_watch(&r, batch.events.len()) {
            Some(kubemu_faults::Fault::WatchGone) => {
                let e = ApiError::gone(format!(
                    "too old resource version: {} (kubemu fault: watch-gone)",
                    c.rv
                ));
                batch.events = vec![WatchCursor::event("ERROR", e.to_status())];
                batch.closed = true;
                c.done = true;
            }
            Some(kubemu_faults::Fault::WatchDrop { deliver }) => {
                batch.events.truncate(deliver);
                batch.closed = true;
                c.done = true;
            }
            Some(kubemu_faults::Fault::WatchDelay { delay }) => batch.delay = Some(delay),
            _ => {}
        }
    }

    fn route(&mut self, cluster: &str, req: &HttpRequest) -> ApiResult<Reply> {
        let requestor = self.authenticate(cluster, req)?;
        let wanted = impersonation::wanted(&req.impersonate)?;
        let target = parse_path(&req.path);
        if !matches!(target, Some(Target::Resource(_))) {
            // Upstream authorizes before it routes (ADR 0036), so an
            // unknown path is 403 before it is 404.
            let attrs = authz::Attributes {
                verb: req.method.to_ascii_lowercase(),
                resource: None,
                path: req.path.clone(),
            };
            let user = self.impersonate(cluster, requestor.clone(), wanted.as_ref(), &attrs)?;
            self.require(cluster, &user, &attrs)?;
        }
        let target = target
            .ok_or_else(|| ApiError::not_found_path(format!("{} {}", req.method, req.path)))?;
        let p = match target {
            Target::Resource(p) => p,
            other => {
                if req.method != "GET" {
                    return Err(ApiError::method_not_allowed(format!(
                        "the server does not allow this method on the requested resource ({} {})",
                        req.method, req.path
                    )));
                }
                return self.non_resource(cluster, other, req).map(Reply::Response);
            }
        };
        let query = Query::parse(&req.query);
        let verb = match (req.method.as_str(), &p.name) {
            ("GET", _) if p.legacy_watch => "watch",
            ("GET", Some(_)) => "get",
            ("GET", None) if query.bool("watch")? => "watch",
            ("GET", None) => "list",
            ("POST", None) => "create",
            ("POST", Some(_)) if p.subresource.is_some() => "create",
            ("PUT", Some(_)) => "update",
            ("PATCH", Some(_)) => "patch",
            ("DELETE", Some(_)) => "delete",
            ("DELETE", None) => "deletecollection",
            _ => "",
        };
        // Before the resource is looked up, as upstream's filter chain
        // impersonates and authorizes before its handlers (ADR 0036).
        let mut attrs = authz::Attributes {
            verb: verb.to_owned(),
            resource: Some(authz::ResourceAttributes {
                namespace: p.namespace.clone().unwrap_or_default(),
                group: p.group.clone(),
                resource: p.resource.clone(),
                subresource: p.subresource.clone().unwrap_or_default(),
                name: p.name.clone().unwrap_or_else(|| {
                    if matches!(verb, "list" | "watch") {
                        name_selector(query.get("fieldSelector").unwrap_or(""))
                    } else {
                        String::new()
                    }
                }),
            }),
            path: req.path.clone(),
        };
        // A resumed request is impersonated again: who it is depends on
        // the mode that allowed it.
        let user = self.impersonate(cluster, requestor, wanted.as_ref(), &attrs)?;
        if self.resuming.is_none() {
            self.require(cluster, &user, &attrs)?;
            // AuthorizePodWebsocketUpgradeCreatePermission (beta, on since
            // 1.35): connecting by GET also needs `create`.
            if p.group.is_empty()
                && p.resource == "pods"
                && matches!(
                    p.subresource.as_deref(),
                    Some("exec" | "attach" | "portforward")
                )
                && verb != "create"
            {
                "create".clone_into(&mut attrs.verb);
                let d = self.authorize(cluster, &user, &attrs)?;
                if !d.allowed {
                    return Err(authz::forbidden(
                        "",
                        "pods",
                        p.name.as_deref().unwrap_or(""),
                        &d.reason,
                    ));
                }
            }
        }
        let (transform, json_ok) = negotiate_as(req.accept.as_deref())?;
        self.cluster(cluster)?;
        let custom = self
            .catalogs
            .get(cluster)
            .and_then(|c| c.lookup(&p.group, &p.version, &p.resource));
        let descriptor = custom.as_ref().map(|v| v.descriptor());
        let r = resource(&p.group, &p.version, &p.resource)
            .map(|r| &r.descriptor)
            .or(descriptor.as_ref())
            .ok_or_else(|| ApiError::not_found_path(format!("{} {}", req.method, req.path)))?;
        if p.namespace.is_some() && !r.namespaced {
            return Err(ApiError::not_found_path(format!(
                "{} {}",
                req.method, req.path
            )));
        }
        if let Some(s) = &p.subresource
            && r.subresource(s).is_none()
        {
            return Err(ApiError::not_found_path(format!(
                "{} {}",
                req.method, req.path
            )));
        }
        let mut ctx = Ctx {
            cluster,
            r,
            custom: custom.as_deref(),
            namespace: p.namespace.clone(),
            name: p.name.clone(),
            subresource: p.subresource.clone(),
            query,
            user_agent: req.user_agent.clone(),
            user,
            webhooks: true,
        };
        let allowed = match &ctx.subresource {
            Some(s) => r.subresource(s).is_some_and(|s| s.verbs.contains(&verb)),
            None => r.has_verb(verb),
        };
        // Across all namespaces, a namespaced resource only lists and watches.
        let cross_ns = r.namespaced && ctx.namespace.is_none() && !matches!(verb, "list" | "watch");
        if !allowed || cross_ns {
            return Err(ApiError::method_not_allowed(format!(
                "the server does not allow this method on the requested resource ({} {})",
                req.method, req.path
            )));
        }
        // ADR 0034: an injected error answers instead of the request. A
        // resumed write was decided on when it first arrived.
        if self.resuming.is_none()
            && let Some(f) = self.faults.get(cluster)
        {
            let resource = match &ctx.subresource {
                Some(s) => format!("{}/{s}", r.plural),
                None => r.plural.to_owned(),
            };
            let fr = kubemu_faults::Request {
                verb,
                resource: &resource,
                namespace: ctx.namespace.as_deref().unwrap_or(""),
                name: ctx.name.as_deref().unwrap_or(""),
                user_agent: ctx.user_agent.as_deref().unwrap_or(""),
            };
            if let Some(fault) = f.on_request(&fr) {
                return Ok(Reply::Response(fault_response(&ctx, fault)));
            }
        }
        if ctx.subresource.as_deref() == Some("token") {
            return self.token_request(&ctx, req).map(Reply::Response);
        }
        if ctx.subresource.as_deref() == Some("scale") {
            return self.scale(&ctx, verb, req).map(Reply::Response);
        }
        if let Some(sub) = ctx.subresource.as_deref().filter(|s| stream::is_connect(s)) {
            // Before the connection is set up, as upstream's connect
            // handler admits it (ADR 0028).
            let kind = match sub {
                "exec" => "PodExecOptions",
                "attach" => "PodAttachOptions",
                _ => "PodPortForwardOptions",
            };
            let op = webhook::Op {
                name: "CONNECT",
                options: Value::Null,
                old: None,
                kind: Some(("", "v1", kind)),
            };
            let opts = stream::connect_options(sub, &ctx.query)?;
            // A stream has no headers to carry warnings (issue #37).
            self.admit_webhooks(&ctx, &op, None, opts)?;
        }
        if ctx.subresource.as_deref().is_some_and(stream::is_stream) {
            return Ok(match self.stream(&ctx, req)? {
                stream::Resolved::Stream(s) => Reply::Stream(s),
                stream::Resolved::Empty(r) => Reply::Response(r),
            });
        }
        let readable = matches!(verb, "get" | "list" | "watch") && ctx.subresource.is_none();
        let mut partial = None;
        let table = match transform {
            Some((As::Table, v))
                if readable
                    && (ctx.custom.is_some() || table::columns(r.group, r.kind).is_some()) =>
            {
                Some(table::TableOptions::parse(v, &ctx.query)?)
            }
            // Upstream's asPartialObjectMetadata(List): asking for one
            // object as a list, or a list as one object, is 406.
            Some((to @ (As::Partial | As::PartialList), v)) if readable => {
                if (to == As::PartialList) != (verb == "list") {
                    return Err(ApiError::not_acceptable(if to == As::PartialList {
                        "you requested PartialObjectMetadataList, but the requested object is not a list".to_owned()
                    } else {
                        format!(
                            "you requested PartialObjectMetadata, but the requested object is a list ({}List)",
                            r.kind
                        )
                    }));
                }
                partial = Some(v);
                None
            }
            _ if !json_ok => {
                return Err(ApiError::not_acceptable(format!(
                    "only the following media types are accepted: application/json (requested: {})",
                    req.accept.as_deref().unwrap_or("")
                )));
            }
            _ => None,
        };
        let ok = |status, v| Ok(Reply::Response(HttpResponse::json(status, v)));
        let ok_table = |v, t: table::TableOptions| {
            let mut r = HttpResponse::json(200, v);
            r.content_type = format!(
                "application/json;as=Table;v={};g=meta.k8s.io",
                t.api_version.trim_start_matches("meta.k8s.io/")
            );
            Ok(Reply::Response(r))
        };
        let ok_partial = |v, api_version: &str, kind: &str| {
            let mut r = HttpResponse::json(200, v);
            r.content_type = format!(
                "application/json;as={kind};v={};g=meta.k8s.io",
                api_version.trim_start_matches("meta.k8s.io/")
            );
            Ok(Reply::Response(r))
        };
        match verb {
            "get" if let Some(v) = partial => ok_partial(
                table::partial(&self.get(&ctx)?, v),
                v,
                "PartialObjectMetadata",
            ),
            "list" if let Some(v) = partial => {
                let (items, meta) = self.list_page(&ctx)?;
                let items: Vec<Value> = items.iter().map(|o| table::partial(o, v)).collect();
                ok_partial(
                    json!({"kind": "PartialObjectMetadataList", "apiVersion": v, "metadata": meta, "items": items}),
                    v,
                    "PartialObjectMetadataList",
                )
            }
            "get" => {
                let obj = self.get(&ctx)?;
                match table {
                    Some(t) => ok_table(
                        table::table(r, ctx.custom, &[&obj], None, &t, self.wall_ns()),
                        t,
                    ),
                    None => ok(200, obj),
                }
            }
            "list" => match table {
                Some(t) => {
                    let (items, meta) = self.list_page(&ctx)?;
                    let items: Vec<&Value> = items.iter().map(|v| &**v).collect();
                    ok_table(
                        table::table(r, ctx.custom, &items, Some(meta), &t, self.wall_ns()),
                        t,
                    )
                }
                None => ok(200, self.list(&ctx)?),
            },
            "watch" => {
                if p.legacy_watch
                    && let Some(n) = ctx.name.take()
                {
                    let fs = ctx.query.get("fieldSelector").unwrap_or("").to_owned();
                    let sel = if fs.is_empty() {
                        format!("metadata.name={n}")
                    } else {
                        format!("{fs},metadata.name={n}")
                    };
                    ctx.query = Query::parse(&format!(
                        "{}&fieldSelector={}",
                        req.query,
                        sel.replace('&', "%26")
                    ));
                }
                let mut c = self.watch(&ctx)?;
                c.custom = custom;
                c.table = table;
                c.partial = partial;
                Ok(Reply::Watch(c))
            }
            "create" => self.create(&ctx, req).map(Reply::Response),
            "update" => self.update(&ctx, req).map(Reply::Response),
            "patch" => self.patch(&ctx, req).map(Reply::Response),
            "delete" => self.delete(&ctx, req).map(Reply::Response),
            "deletecollection" => self.delete_collection(&ctx, req).map(Reply::Response),
            _ => unreachable!("verbs are checked above"),
        }
    }

    fn non_resource(&self, cluster: &str, t: Target, req: &HttpRequest) -> ApiResult<HttpResponse> {
        let empty = crd::Catalog::default();
        let catalog = self.catalogs.get(cluster).unwrap_or(&empty);
        let accept = req.accept.as_deref();
        if let Target::RootDiscovery { core } = t
            && wants_aggregated_discovery(accept)
        {
            return Ok(discovery::aggregated(catalog, core));
        }
        if matches!(t, Target::OpenApiV2) && wants_openapi_v2_protobuf(accept) {
            return Ok(crd_openapi::v2_protobuf(catalog));
        }
        // Upstream's OIDC handlers do not negotiate, and OIDC clients send
        // no Kubernetes Accept.
        if !matches!(
            t,
            Target::Health | Target::OpenIdConfiguration | Target::Jwks
        ) {
            accepts_json(accept)?;
        }
        Ok(match t {
            Target::RootDiscovery { core: true } => {
                HttpResponse::json(200, discovery::api_versions())
            }
            Target::RootDiscovery { core: false } => {
                HttpResponse::json(200, discovery::api_group_list(catalog))
            }
            Target::GroupDiscovery { group } => {
                HttpResponse::json(200, discovery::api_group(catalog, &group)?)
            }
            Target::ResourceList { group, version } => HttpResponse::json(
                200,
                discovery::api_resource_list(catalog, &group, &version)?,
            ),
            Target::Version => HttpResponse::json(200, discovery::version()),
            Target::Health => HttpResponse {
                status: 200,
                content_type: "text/plain; charset=utf-8".into(),
                body: Body::Text("ok".into()),
                warnings: Vec::new(),
                retry_after: None,
                delay: None,
            },
            Target::OpenApiV2 => crd_openapi::v2(catalog),
            Target::OpenApiV3(p) => crd_openapi::v3(catalog, p.as_deref())?,
            // ServiceAccount issuer discovery, as upstream's
            // `serviceaccount.NewOpenIDMetadataProvider`. The JWKS is
            // served under the issuer, which pods resolve to this server
            // (upstream defaults to the API server's external address).
            Target::OpenIdConfiguration => HttpResponse::json(
                200,
                serde_json::json!({
                    "issuer": token::API_AUDIENCE,
                    "jwks_uri": format!("{}/openid/v1/jwks", token::API_AUDIENCE),
                    "response_types_supported": ["id_token"],
                    "subject_types_supported": ["public"],
                    "id_token_signing_alg_values_supported": ["ES256"],
                }),
            ),
            Target::Jwks => {
                let pki = self
                    .pkis
                    .get(cluster)
                    .ok_or_else(|| ApiError::not_found_path(&req.path))?;
                let mut r = HttpResponse::json(200, pki.jwks());
                r.content_type = "application/jwk-set+json".into();
                r
            }
            Target::Resource(_) => unreachable!("handled by the caller"),
        })
    }

    fn get(&self, ctx: &Ctx<'_>) -> ApiResult<Value> {
        let cs = self.cluster(ctx.cluster)?;
        if let Some(rv) = parse_rv(ctx.query.get("resourceVersion"))?
            && rv > cs.resource_version()
        {
            return Err(ApiError::too_large_resource_version(
                rv,
                cs.resource_version(),
            ));
        }
        let name = ctx.name.as_deref().unwrap_or_default();
        cs.get(&key(ctx.r, ctx.ns(), name))
            .map(|o| ctx.present((*o.value).clone()))
            .ok_or_else(|| ApiError::not_found(ctx.subject(name)))
    }

    fn list(&self, ctx: &Ctx<'_>) -> ApiResult<Value> {
        let (items, meta) = self.list_page(ctx)?;
        Ok(json!({
            "kind": ctx.custom.map_or_else(||format!("{}List",ctx.r.kind),|v| v.list_kind.clone()),
            "apiVersion": ctx.r.api_version(),
            "metadata": meta,
            "items": items.iter().map(|v| if ctx.custom.is_some() { ctx.present((**v).clone()) } else { as_list_item(v) }).collect::<Vec<_>>(),
        }))
    }

    /// One page of a list: its items and list metadata.
    fn list_page(&self, ctx: &Ctx<'_>) -> ApiResult<(Vec<Obj>, Value)> {
        let cs = self.cluster(ctx.cluster)?;
        let filter = Filter::parse(&ctx.query, ctx.r.group, ctx.r.plural)?;
        let page = read::list(
            cs,
            &storage_resource(ctx.r),
            ctx.namespace.as_deref(),
            &ctx.query,
            &filter,
        )?;
        let mut meta = json!({"resourceVersion": page.rv.to_string()});
        if let Some(c) = page.cont {
            meta["continue"] = json!(c);
        }
        if let Some(n) = page.remaining {
            meta["remainingItemCount"] = json!(n);
        }
        Ok((page.items, meta))
    }

    fn watch(&mut self, ctx: &Ctx<'_>) -> ApiResult<WatchCursor> {
        let q = &ctx.query;
        let filter = Filter::parse(q, ctx.r.group, ctx.r.plural)?;
        let send_initial = q.bool("sendInitialEvents")?;
        let rv_match = q.get("resourceVersionMatch").unwrap_or("");
        let bookmarks = q.bool("allowWatchBookmarks")?;
        if send_initial && rv_match != "NotOlderThan" {
            return Err(ApiError::bad_request(
                "sendInitialEvents is forbidden for watch unless resourceVersionMatch is NotOlderThan",
            ));
        }
        if !send_initial && !rv_match.is_empty() {
            return Err(ApiError::bad_request(
                "resourceVersionMatch is forbidden for watch unless sendInitialEvents is provided",
            ));
        }
        let rv = parse_rv(q.get("resourceVersion"))?;
        let timeout = match q.int("timeoutSeconds")? {
            Some(t) if t > 0 => Duration::from_secs(t as u64),
            _ => Duration::from_secs(1800 + self.env.rng.below(1800)),
        };
        let now = self.now();
        let resource = storage_resource(ctx.r);
        let cs = self.cluster(ctx.cluster)?;
        let mut cursor = WatchCursor {
            cluster: ctx.cluster.to_owned(),
            resource: resource.clone(),
            namespace: ctx.namespace.clone(),
            filter,
            api_version: ctx.r.api_version(),
            kind: ctx.r.kind.to_owned(),
            rv: 0,
            pending: VecDeque::new(),
            bookmarks,
            last_bookmark: now,
            deadline: MonoTime(now.0.saturating_add(timeout.as_nanos() as u64)),
            done: false,
            custom: None,
            resource_info: kubemu_api_types::resource(ctx.r.group, ctx.r.version, ctx.r.plural),
            table: None,
            partial: None,
            fault_resource: ctx.r.plural.to_owned(),
            user_agent: ctx.user_agent.clone().unwrap_or_default(),
        };
        if send_initial || matches!(rv, None | Some(0)) {
            if let Some(n) = rv
                && n > cs.resource_version()
            {
                return Err(ApiError::too_large_resource_version(
                    n,
                    cs.resource_version(),
                ));
            }
            let snap = read::snapshot(cs, &resource, ctx.namespace.as_deref(), None)?;
            cursor.rv = snap.rv;
            for v in snap.objects.values().filter(|v| cursor.filter.matches(v)) {
                cursor
                    .pending
                    .push_back(WatchCursor::event("ADDED", (**v).clone()));
            }
            if send_initial {
                let b = cursor.bookmark(true);
                cursor.pending.push_back(b);
            }
        } else {
            cursor.rv = rv.unwrap_or_default();
        }
        Ok(cursor)
    }
}

/// All served resources, for callers enumerating them (controllers, GC).
/// The `kubernetes` Service in `default`, with the Service CIDR's first
/// IP, as the API server creates it at startup and its bootstrap
/// controller recreates it (`kubemu_controllers::bootstrap`). Its
/// endpoints (the API server, for pods) wait for TLS.
/// What an injected API fault answers (ADR 0034).
/// The name a list or watch is narrowed to by `fieldSelector`, as
/// upstream's request info (`RequiresExactMatch("metadata.name")` with a
/// valid path segment), so `resourceNames` rules cover single-object
/// informers (ADR 0036).
fn name_selector(selector: &str) -> String {
    selector
        .split(',')
        .find_map(|term| {
            let v = term
                .strip_prefix("metadata.name==")
                .or_else(|| term.strip_prefix("metadata.name="))?;
            let ok = !v.is_empty() && v != "." && v != ".." && !v.contains(['/', '%']);
            ok.then(|| v.to_owned())
        })
        .unwrap_or_default()
}

fn fault_response(ctx: &Ctx<'_>, fault: kubemu_faults::Fault) -> HttpResponse {
    let why = format!("kubemu fault injected: {fault}");
    let e = match fault {
        kubemu_faults::Fault::ApiError { status: 409, .. } => {
            ApiError::conflict(ctx.subject(ctx.name.as_deref().unwrap_or("")), &why)
        }
        kubemu_faults::Fault::ApiError {
            status: 429,
            retry_after,
        } => {
            let mut e = ApiError::new(429, "TooManyRequests", why);
            e.details = Some(Box::new(status::Details {
                retry_after_seconds: retry_after.map(|r| u32::try_from(r).unwrap_or(u32::MAX)),
                ..Default::default()
            }));
            e
        }
        kubemu_faults::Fault::ApiError {
            status: 503,
            retry_after,
        } => {
            let mut e = ApiError::new(503, "ServiceUnavailable", why);
            if let Some(r) = retry_after {
                e.details = Some(Box::new(status::Details {
                    retry_after_seconds: Some(u32::try_from(r).unwrap_or(u32::MAX)),
                    ..Default::default()
                }));
            }
            e
        }
        kubemu_faults::Fault::ApiTimeout { .. } => ApiError::new(
            504,
            "Timeout",
            format!(
                "the server was unable to return a response in the time allotted, but may still be processing the request ({why})"
            ),
        ),
        _ => ApiError::internal(why),
    };
    let mut r = HttpResponse::error(&e);
    if let kubemu_faults::Fault::ApiTimeout { delay } = fault {
        r.delay = Some(delay);
    }
    r
}

pub fn kubernetes_service(net: &ClusterNetwork) -> Value {
    json!({
        "apiVersion": "v1", "kind": "Service",
        "metadata": {"name": "kubernetes", "namespace": "default",
            "labels": {"component": "apiserver", "provider": "kubernetes"}},
        "spec": {
            "clusterIP": net.service_cidr.first_host().to_string(),
            "ports": [{"name": "https", "port": 443, "protocol": "TCP", "targetPort": 6443}],
        },
    })
}

/// Upstream's bootstrap RBAC policy (ADR 0027), as kube-apiserver's
/// `rbac/bootstrap-roles` post-start hook creates it: the default
/// ClusterRoles (`cluster-admin`, `admin`, `edit`, `view`, `system:*`,
/// the controllers' roles), their bindings, and the Roles in `kube-system`
/// and `kube-public`. Vendored from `bootstrappolicy/testdata`
/// (`bootstrap-rbac/VERSION`); enforced since ADR 0036.
fn bootstrap_rbac() -> &'static [(&'static ResourceInfo, Value)] {
    static OBJECTS: std::sync::OnceLock<Vec<(&'static ResourceInfo, Value)>> =
        std::sync::OnceLock::new();
    OBJECTS.get_or_init(|| {
        let files = [
            include_str!("../bootstrap-rbac/cluster-roles.yaml"),
            include_str!("../bootstrap-rbac/cluster-role-bindings.yaml"),
            include_str!("../bootstrap-rbac/controller-roles.yaml"),
            include_str!("../bootstrap-rbac/controller-role-bindings.yaml"),
            include_str!("../bootstrap-rbac/namespace-roles.yaml"),
            include_str!("../bootstrap-rbac/namespace-role-bindings.yaml"),
        ];
        let mut out = Vec::new();
        for f in files {
            let list = yaml::to_json(f.as_bytes()).expect("vendored RBAC is valid YAML");
            for obj in list["items"].as_array().expect("a List").iter() {
                let plural = match obj["kind"].as_str() {
                    Some("ClusterRole") => "clusterroles",
                    Some("ClusterRoleBinding") => "clusterrolebindings",
                    Some("Role") => "roles",
                    Some("RoleBinding") => "rolebindings",
                    k => panic!("unexpected kind {k:?} in the bootstrap RBAC policy"),
                };
                let r = resource("rbac.authorization.k8s.io", "v1", plural).expect("served");
                out.push((r, obj.clone()));
            }
        }
        out
    })
}

/// Whether a group's kinds are reviews: answered on create, never stored
/// (ADR 0011, ADR 0027).
pub fn is_virtual(group: &str) -> bool {
    matches!(group, "authorization.k8s.io" | "authentication.k8s.io")
}

pub fn served() -> &'static [ResourceInfo] {
    RESOURCES
}

/// The resourceVersion of a cluster, for callers that wait on changes.
pub fn cluster_resource_version(api: &Api, cluster: &str) -> Option<ResourceVersion> {
    api.store
        .cluster(cluster)
        .ok()
        .map(ClusterStore::resource_version)
}

#[cfg(test)]
mod tests;
