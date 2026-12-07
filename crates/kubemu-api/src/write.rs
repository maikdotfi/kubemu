//! Writes: create, update (incl. `/status`), patch, delete and
//! deletecollection, with built-in admission (namespace lifecycle,
//! service accounts), preconditions, finalizers and graceful deletion.

use std::sync::Arc;

use kubemu_api_types::ResourceDescriptor;
use kubemu_store::{ObjectKey, StoreError};
use serde_json::{Map, Value, json};

use crate::decode::{FieldValidation, decode};
use crate::http::{HttpRequest, HttpResponse, body_type};
use crate::managed::{self, FieldManager};
use crate::meta;
use crate::networking;
use crate::object::{self as o, key, meta_mut};
use crate::read::Filter;
use crate::services;
use crate::ssa_schema::{CustomNode, SchemaType};
use crate::status::{self, ApiError, ApiResult, Cause};
use crate::storage;
use crate::strategy;
use crate::webhook;
use crate::{Api, Ctx, Query};

fn parse_json(body: &[u8]) -> ApiResult<Value> {
    serde_json::from_slice(body).map_err(|e| {
        ApiError::bad_request(format!("couldn't get version/kind; json parse error: {e}"))
    })
}

/// A create or update body as JSON: JSON as sent, or a typed client's
/// protobuf decoded to the JSON Go would make of it (ADR 0014). An
/// envelope without type meta is taken as `api_version`/`kind`.
pub(crate) fn body_value(req: &HttpRequest, api_version: &str, kind: &str) -> ApiResult<Value> {
    match body_type(req.content_type.as_deref()).as_str() {
        "application/json" | "" | "*/*" => parse_json(&req.body),
        kubemu_proto::CONTENT_TYPE => {
            kubemu_proto::decode(&req.body, api_version, kind).map_err(|e| match e {
                kubemu_proto::Error::Malformed(m) => ApiError::bad_request(format!(
                    "the body of the request could not be decoded as protobuf: {m}"
                )),
                e => ApiError::unsupported_media_type(format!(
                    "the body of the request was in an unsupported format ({}): {e}",
                    kubemu_proto::CONTENT_TYPE
                )),
            })
        }
        other => Err(ApiError::unsupported_media_type(format!(
            "the body of the request was in an unknown format ({other}) - accepted media types include: application/json, application/vnd.kubernetes.protobuf"
        ))),
    }
}

/// A Secret's `stringData` merged into `data` (base64), as the v1
/// conversion does: `stringData` wins, and is never stored.
fn merge_string_data(obj: &mut Value) {
    let Some(sd) = obj.as_object_mut().and_then(|m| m.remove("stringData")) else {
        return;
    };
    let Some(sd) = sd.as_object().filter(|m| !m.is_empty()) else {
        return;
    };
    if !obj["data"].is_object() {
        obj["data"] = json!({});
    }
    for (k, v) in sd {
        obj["data"][k] = json!(crate::base64::encode(v.as_str().unwrap_or("").as_bytes()));
    }
}

/// Whether a write records managed fields itself, or brings them along
/// (apply and `/scale` compute their own).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Fields {
    Track,
    Keep,
}

/// An apply body: JSON, as kubectl and Helm send it, else YAML.
pub(crate) fn apply_body(body: &[u8]) -> ApiResult<Value> {
    let v: Value = match serde_json::from_slice(body) {
        Ok(v) => v,
        Err(_) => crate::yaml::to_json(body)
            .map_err(|e| ApiError::bad_request(format!("error decoding patch: {e}")))?,
    };
    match v {
        Value::Object(_) => Ok(v),
        Value::Null => Ok(json!({})),
        other => Err(ApiError::bad_request(format!(
            "error decoding patch: json: cannot unmarshal {} into Go value of type map[string]interface {{}}",
            match other {
                Value::Array(_) => "array",
                Value::String(_) => "string",
                Value::Number(_) => "number",
                _ => "bool",
            }
        ))),
    }
}

/// System-owned metadata a client may not set; carried over on update.
const SYSTEM_META: [&str; 6] = [
    "uid",
    "creationTimestamp",
    "deletionTimestamp",
    "deletionGracePeriodSeconds",
    "generation",
    "managedFields",
];

impl Api {
    /// Decodes an object for `ctx.r`: kind and apiVersion checked or filled
    /// in, unknown fields handled per `fieldValidation`.
    pub(crate) fn decode_object(&self, ctx: &Ctx<'_>, v: Value) -> ApiResult<(Value, Vec<String>)> {
        let r = ctx.r;
        let Value::Object(m) = &v else {
            return Err(ApiError::bad_request(
                "couldn't get version/kind; json parse error: expected an object",
            ));
        };
        let want = r.api_version();
        if let Some(av) = m
            .get("apiVersion")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            && av != want
        {
            return Err(ApiError::bad_request(format!(
                "the API version in the data ({av}) does not match the expected API version ({want})"
            )));
        }
        if let Some(k) = m
            .get("kind")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            && k != r.kind
        {
            return Err(ApiError::bad_request(format!(
                "the kind in the data ({k}) does not match the expected kind ({})",
                r.kind
            )));
        }
        let fv = FieldValidation::parse(ctx.query.get("fieldValidation"))?;
        let d = if let Some(custom) = ctx.custom {
            let mut value = v;
            let mut unknown = Vec::new();
            custom.schema.normalize(&mut value, "", true, &mut unknown);
            crate::decode::Decoded { value, unknown }
        } else {
            let schema = kubemu_api_types::resource(r.group, r.version, r.plural)
                .expect("builtin route")
                .schema();
            decode(v, schema, r.kind, r.version)?
        };
        let warnings = d.check(fv, r.kind, r.version)?;
        let mut obj = d.value;
        obj["apiVersion"] = json!(want);
        obj["kind"] = json!(r.kind);
        // The scheme's defaulters run as part of decoding.
        kubemu_validation::default(r.group, r.kind, &mut obj);
        if r.group == crate::crd::GROUP && r.plural == crate::crd::PLURAL {
            crate::crd::default_definition(&mut obj);
        }
        if (r.group, r.kind) == ("", "Secret") {
            merge_string_data(&mut obj);
        }
        Ok((obj, warnings))
    }

    /// Fills or checks `metadata.namespace` against the URL.
    fn set_namespace(&self, ctx: &Ctx<'_>, obj: &mut Value) -> ApiResult<()> {
        let m = meta_mut(obj);
        if !ctx.r.namespaced {
            m.remove("namespace");
            return Ok(());
        }
        match m
            .get("namespace")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
        {
            Some(ns) if ns != ctx.ns() => Err(ApiError::bad_request(
                "the namespace of the provided object does not match the namespace sent on the request",
            )),
            _ => {
                m.insert("namespace".into(), json!(ctx.ns()));
                Ok(())
            }
        }
    }

    /// NamespaceLifecycle admission for creates.
    /// RBAC's escalation checks on Roles and bindings (ADR 0036).
    fn check_escalation(&self, ctx: &Ctx<'_>, obj: &Value, old: Option<&Value>) -> ApiResult<()> {
        if ctx.r.group != "rbac.authorization.k8s.io" {
            return Ok(());
        }
        crate::authz::check_escalation(
            self.authorization,
            self.cluster(ctx.cluster)?,
            &ctx.user,
            ctx.r.plural,
            ctx.ns(),
            ctx.name.as_deref().unwrap_or(""),
            obj,
            old,
        )
    }

    fn admit_namespace(&self, ctx: &Ctx<'_>, name: &str) -> ApiResult<()> {
        if !ctx.r.namespaced {
            return Ok(());
        }
        let ns_res = kubemu_api_types::resource("", "v1", "namespaces").expect("served");
        let cs = self.cluster(ctx.cluster)?;
        match cs.get(&key(ns_res, "", ctx.ns())) {
            None => Err(ApiError::not_found(status::Subject {
                group: "",
                resource: "namespaces",
                name: ctx.ns(),
            })),
            Some(ns) if o::is_deleting(&ns.value) => Err(ApiError::forbidden(
                ctx.subject(name),
                &format!(
                    "unable to create new content in namespace {} because it is being terminated",
                    ctx.ns()
                ),
            )),
            Some(_) => Ok(()),
        }
    }

    /// `DefaultStorageClass` and `StorageObjectInUseProtection` for
    /// creates (ADR 0018).
    fn admit_storage(&self, ctx: &Ctx<'_>, obj: &mut Value) -> ApiResult<()> {
        match (ctx.r.group, ctx.r.plural) {
            ("", "persistentvolumeclaims") => {
                let sc = kubemu_api_types::resource("storage.k8s.io", "v1", "storageclasses")
                    .expect("served");
                let (classes, _) = self
                    .cluster(ctx.cluster)?
                    .list(&o::storage_resource(sc), None);
                storage::admit_claim(obj, classes.iter().map(|(_, c)| c.value.as_ref()));
                storage::add_protection(obj, storage::PVC_PROTECTION);
            }
            ("", "persistentvolumes") => storage::add_protection(obj, storage::PV_PROTECTION),
            _ => {}
        }
        Ok(())
    }

    /// `DefaultIngressClass` for creates.
    fn admit_ingress(&self, ctx: &Ctx<'_>, obj: &mut Value) -> ApiResult<()> {
        if (ctx.r.group, ctx.r.plural) == ("networking.k8s.io", "ingresses") {
            let ic = kubemu_api_types::resource("networking.k8s.io", "v1", "ingressclasses")
                .expect("served");
            let (classes, _) = self
                .cluster(ctx.cluster)?
                .list(&o::storage_resource(ic), None);
            networking::admit_ingress(obj, classes.iter().map(|(_, c)| c.value.as_ref()));
        }
        Ok(())
    }

    /// ServiceAccount admission for pod creates: the ServiceAccount must
    /// exist, a pod without `imagePullSecrets` gets the ServiceAccount's,
    /// and unless automounting is off, every container mounts a
    /// `kube-api-access-*` projected volume (ADR 0020). Upstream waits up
    /// to a second or two for a missing `default` ServiceAccount, which its
    /// controller is about to create; kubemu cannot wait inside a request,
    /// so a missing `default` is let through and the kubelet waits for it
    /// before minting the token.
    fn admit_service_account(&self, ctx: &Ctx<'_>, obj: &mut Value) -> ApiResult<()> {
        if (ctx.r.group, ctx.r.plural) != ("", "pods") || !obj["spec"].is_object() {
            return Ok(());
        }
        let name = obj["spec"]["serviceAccountName"]
            .as_str()
            .unwrap_or("default")
            .to_owned();
        let sa_res = kubemu_api_types::resource("", "v1", "serviceaccounts").expect("served");
        let sa = self
            .cluster(ctx.cluster)?
            .get(&key(sa_res, ctx.ns(), &name))
            .map(|o| (*o.value).clone());
        if sa.is_none() && name != "default" {
            return Err(ApiError::forbidden(
                ctx.subject(o::name(obj)),
                &format!(
                    "error looking up service account {}/{name}: serviceaccount {name:?} not found",
                    ctx.ns()
                ),
            ));
        }
        // A pod without pull secrets gets its ServiceAccount's.
        let has_pull_secrets = obj["spec"]["imagePullSecrets"]
            .as_array()
            .is_some_and(|a| !a.is_empty());
        if let Some(refs) = sa.as_ref().and_then(|sa| sa["imagePullSecrets"].as_array())
            && !refs.is_empty()
            && !has_pull_secrets
        {
            let refs: Vec<Value> = refs.iter().map(|r| json!({"name": r["name"]})).collect();
            obj["spec"]["imagePullSecrets"] = json!(refs);
        }
        let automount = obj["spec"]["automountServiceAccountToken"]
            .as_bool()
            .or_else(|| sa.as_ref()?["automountServiceAccountToken"].as_bool())
            .unwrap_or(true);
        if automount {
            strategy::mount_service_account_token(obj, &meta::name_suffix(&self.env));
            // As stored by upstream, where admission sees a decoded pod:
            // the new volume and mounts carry their defaults.
            kubemu_validation::default("", "Pod", obj);
        }
        Ok(())
    }

    /// Metadata and per-kind validation (ADR 0013); `old` for updates,
    /// `sub` the subresource updated.
    fn validate(
        &self,
        ctx: &Ctx<'_>,
        obj: &Value,
        old: Option<&Value>,
        sub: Option<&str>,
    ) -> ApiResult<()> {
        let r = ctx.r;
        let mut causes = match old {
            None => kubemu_validation::validate(r, obj),
            Some(old) if sub == Some("status") => {
                kubemu_validation::validate_status_update(r, obj, old)
            }
            Some(old) => kubemu_validation::validate_update(r, obj, old),
        };
        if let Some(v) = ctx.custom {
            let mut budget = 10_000_000;
            v.schema.validate(obj, old, "", &mut budget, &mut causes);
        }
        if causes.is_empty() {
            Ok(())
        } else {
            Err(ApiError::invalid(r.kind, r.group, o::name(obj), causes))
        }
    }

    /// The cluster's CIDRs and the cluster IPs and node ports its Services
    /// hold.
    fn service_ips(
        &self,
        ctx: &Ctx<'_>,
    ) -> ApiResult<(kubemu_net::ClusterNetwork, services::InUse)> {
        let net = *self
            .networks
            .get(ctx.cluster)
            .ok_or_else(|| ApiError::not_found_path(format!("cluster {}", ctx.cluster)))?;
        let (items, _) = self
            .cluster(ctx.cluster)?
            .list(&o::storage_resource(ctx.r), None);
        let used = services::in_use(items.iter().map(|(_, v)| v.value.as_ref()));
        Ok((net, used))
    }

    fn store_err(&self, ctx: &Ctx<'_>, name: &str, e: StoreError) -> ApiError {
        match e {
            StoreError::AlreadyExists(_) => ApiError::already_exists(ctx.subject(name)),
            StoreError::NotFound(_) => ApiError::not_found(ctx.subject(name)),
            StoreError::Conflict { .. } => ApiError::modified(ctx.subject(name)),
            other => ApiError::internal(other.to_string()),
        }
    }

    /// Writes `obj` with its resourceVersion set to the one the store is
    /// about to assign (every write bumps it by one).
    fn prepare_definition(&self, ctx: &Ctx<'_>, obj: &mut Value) -> ApiResult<()> {
        if ctx.r.group == crate::crd::GROUP && ctx.r.plural == crate::crd::PLURAL {
            crate::crd::compile(obj)?;
            crate::crd::establish(
                obj,
                &self.catalogs[ctx.cluster],
                &meta::now_rfc3339(&self.env),
            );
        }
        Ok(())
    }

    fn remove_definition(&mut self, ctx: &Ctx<'_>, name: &str) -> ApiResult<()> {
        if ctx.r.group == crate::crd::GROUP && ctx.r.plural == crate::crd::PLURAL {
            let cs = self.cluster_mut(ctx.cluster)?;
            let builtin = kubemu_api_types::RESOURCES
                .iter()
                .any(|r| o::storage_resource(r) == name);
            let keys = cs
                .list(name, None)
                .0
                .into_iter()
                .map(|(k, _)| k.clone())
                .collect::<Vec<_>>();
            for k in keys.into_iter().filter(|_| !builtin) {
                cs.delete(&k, None)
                    .map_err(|e| ApiError::internal(e.to_string()))?;
            }
            self.catalogs
                .get_mut(ctx.cluster)
                .expect("cluster exists")
                .remove(name);
            self.reconcile_definitions(ctx)?;
        }
        Ok(())
    }

    fn reconcile_definitions(&mut self, ctx: &Ctx<'_>) -> ApiResult<()> {
        let pending: Vec<_> = self
            .cluster(ctx.cluster)?
            .list(&o::storage_resource(ctx.r), None)
            .0
            .into_iter()
            .filter(|(_, o)| {
                o.value["status"]["conditions"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .any(|c| c["type"] == "NamesAccepted" && c["status"] == "False")
            })
            .map(|(k, o)| (k.clone(), o.value.clone()))
            .collect();
        let now = meta::now_rfc3339(&self.env);
        for (k, old) in pending {
            let mut def = (*old).clone();
            crate::crd::establish(&mut def, &self.catalogs[ctx.cluster], &now);
            if def["status"] == old["status"] {
                continue;
            }
            let versions = crate::crd::served(&def)?;
            let cs = self.cluster_mut(ctx.cluster)?;
            o::set_resource_version(&mut def, cs.resource_version() + 1);
            cs.update(&k, Arc::new(def), None)
                .map_err(|e| ApiError::internal(e.to_string()))?;
            self.catalogs
                .get_mut(ctx.cluster)
                .expect("cluster exists")
                .publish(versions);
        }
        Ok(())
    }

    pub(crate) fn put(
        &mut self,
        ctx: &Ctx<'_>,
        k: ObjectKey,
        mut obj: Value,
        expected: Option<u64>,
        create: bool,
    ) -> ApiResult<Value> {
        let name = k.name.clone();
        let versions = if ctx.r.group == crate::crd::GROUP && ctx.r.plural == crate::crd::PLURAL {
            Some(crate::crd::served(&obj)?)
        } else {
            None
        };
        if let Some(custom) = ctx.custom {
            obj["apiVersion"] = json!(format!("{}/{}", custom.group, custom.storage));
        }
        let cs = self.cluster_mut(ctx.cluster)?;
        let rv = cs.resource_version() + 1;
        o::set_resource_version(&mut obj, rv);
        let shared = Arc::new(obj.clone());
        let res = if create {
            cs.create(k, shared)
        } else {
            cs.update(&k, shared, expected)
        };
        match res {
            Ok(got) => {
                debug_assert_eq!(got, rv);
                if let Some(versions) = versions {
                    let catalog = self.catalogs.get_mut(ctx.cluster).expect("cluster exists");
                    catalog.remove(&name);
                    catalog.publish(versions);
                    self.reconcile_definitions(ctx)?;
                }
                Ok(ctx.present(obj))
            }
            Err(e) => Err(self.store_err(ctx, &name, e)),
        }
    }

    /// `POST pods/<name>/binding`: how a scheduler assigns a node.
    fn bind(&mut self, ctx: &Ctx<'_>, req: &HttpRequest) -> ApiResult<HttpResponse> {
        let b = body_value(req, "v1", "Binding")?;
        let name = ctx.name.clone().unwrap_or_default();
        let node = b["target"]["name"].as_str().unwrap_or("").to_owned();
        if node.is_empty() {
            return Err(ApiError::invalid(
                "Binding",
                "",
                &name,
                vec![meta::required("target.name", "")],
            ));
        }
        // The Binding goes to webhooks as a CREATE of pods/binding.
        let op = webhook::Op {
            kind: Some(("", "v1", "Binding")),
            ..webhook::Op::write(ctx, "CREATE", "CreateOptions", None)?
        };
        let (b, warnings) = self.admit_webhooks(ctx, &op, None, b)?;
        let node = b["target"]["name"].as_str().unwrap_or("").to_owned();
        let k = key(ctx.r, ctx.ns(), &name);
        let old = self
            .cluster(ctx.cluster)?
            .get(&k)
            .map(|o| o.value.clone())
            .ok_or_else(|| ApiError::not_found(ctx.subject(&name)))?;
        if let Some(n) = old["spec"]["nodeName"].as_str().filter(|n| !n.is_empty()) {
            return Err(ApiError::conflict(
                ctx.subject(&name),
                &format!("pod {name} is already assigned to node {n:?}"),
            ));
        }
        if o::is_deleting(&old) {
            return Err(ApiError::conflict(
                ctx.subject(&name),
                "pod is being deleted",
            ));
        }
        let mut obj = (*old).clone();
        obj["spec"]["nodeName"] = json!(node);
        let mut conds: Vec<Value> = obj["status"]["conditions"]
            .as_array()
            .cloned()
            .unwrap_or_default()
            .into_iter()
            .filter(|c| c["type"] != "PodScheduled")
            .collect();
        conds.push(json!({
            "type": "PodScheduled",
            "status": "True",
            "lastProbeTime": null,
            "lastTransitionTime": meta::now_rfc3339(&self.env),
        }));
        obj["status"]["conditions"] = json!(conds);
        if !ctx.dry_run()? {
            let expected = o::resource_version(&old).and_then(|s| s.parse().ok());
            self.put(ctx, k, obj, expected, false)?;
        }
        Ok(with_warnings(
            HttpResponse::json(
                201,
                json!({"kind": "Status", "apiVersion": "v1", "metadata": {}, "status": "Success", "code": 201}),
            ),
            warnings,
        ))
    }

    pub(crate) fn create(&mut self, ctx: &Ctx<'_>, req: &HttpRequest) -> ApiResult<HttpResponse> {
        if ctx.subresource.as_deref() == Some("binding") {
            return self.bind(ctx, req);
        }
        if ctx.subresource.as_deref() == Some("eviction") {
            return self.evict(ctx, req);
        }
        let body = body_value(req, &ctx.r.api_version(), ctx.r.kind)?;
        let (obj, warnings) = self.decode_object(ctx, body)?;
        if crate::is_virtual(ctx.r.group) {
            return Ok(with_warnings(self.review(ctx, obj)?, warnings));
        }
        self.create_value(ctx, obj, warnings, Fields::Track)
    }

    /// The field manager of a write to `ctx`'s resource and subresource
    /// (ADR 0025).
    pub(crate) fn field_manager<'a>(&self, ctx: &'a Ctx<'_>) -> FieldManager<'a> {
        let sub = ctx.subresource.as_deref();
        let reset = match ctx.custom {
            Some(v) => {
                managed::custom_reset_fields(v.descriptor().subresource("status").is_some(), sub)
            }
            None => managed::reset_fields(ctx.r.group, ctx.r.kind, sub),
        };
        FieldManager {
            ty: self.ssa_type(ctx),
            api_version: ctx.r.api_version(),
            kind: ctx.r.kind,
            subresource: sub,
            reset,
            now: meta::now_rfc3339(&self.env),
        }
    }

    /// The schema server-side apply and managed fields read for `ctx`'s
    /// resource: the built-in arena, or the CRD version's structural
    /// schema (ADR 0025, ADR 0026).
    pub(crate) fn ssa_type(&self, ctx: &Ctx<'_>) -> SchemaType {
        match ctx.custom {
            Some(v) => SchemaType::Custom(CustomNode::root(v.source.clone())),
            None => SchemaType::Builtin(
                kubemu_api_types::resource(ctx.r.group, ctx.r.version, ctx.r.plural)
                    .expect("builtin route")
                    .schema(),
            ),
        }
    }

    pub(crate) fn create_value(
        &mut self,
        ctx: &Ctx<'_>,
        obj: Value,
        warnings: Vec<String>,
        fields: Fields,
    ) -> ApiResult<HttpResponse> {
        let r = ctx.r;
        // Apply is the only create that brings its own managed fields.
        let options = if fields == Fields::Keep {
            "PatchOptions"
        } else {
            "CreateOptions"
        };
        let op = webhook::Op::write(ctx, "CREATE", options, None)?;
        let (mut obj, mut warnings, mut adm, answers) = match self.take_continuation("CREATE", None)
        {
            Some(c) => (c.obj, c.warnings, c.admission, c.answers),
            None => (
                self.admit_create(ctx, obj, fields)?,
                warnings,
                webhook::Admission::default(),
                Vec::new(),
            ),
        };
        let name = o::name(&obj).to_owned();
        let mut answers = Some(answers);
        let cont = |obj: Value, warnings: Vec<String>, admission: webhook::Admission| {
            webhook::Continuation {
                req: HttpRequest::default(),
                op: "CREATE",
                old_rv: None,
                obj,
                warnings,
                admission,
                answers: Vec::new(),
                collection: None,
            }
        };
        if !adm.mutated {
            let a = answers.take().unwrap_or_default();
            if let Some(calls) = self.mutate(ctx, &mut adm, &op, &mut obj, &mut warnings, a)? {
                return Err(self.suspend(ctx, calls, cont(obj, warnings, adm)));
            }
            self.check_escalation(ctx, &obj, None)?;
            strategy::stamp_phase_transition(r, &mut obj, None, &meta::now_rfc3339(&self.env));
            self.prepare_definition(ctx, &mut obj)?;
            if ctx.custom.is_some() {
                obj["metadata"]["generation"] = json!(1);
            }
            self.validate(ctx, &obj, None, None)?;
            strategy::canonicalize(r, &mut obj);
            // A create with the name in its URL is a PUT or an apply that
            // found nothing; the request was authorized for `update` or
            // `patch`, so it needs `create` too (upstream's
            // `withAuthorization`, ADR 0036), after validation and before
            // validating admission.
            if let Some(url_name) = &ctx.name {
                let attrs = crate::authz::Attributes {
                    verb: "create".to_owned(),
                    resource: Some(crate::authz::ResourceAttributes {
                        namespace: ctx.namespace.clone().unwrap_or_default(),
                        group: r.group.to_owned(),
                        resource: r.plural.to_owned(),
                        subresource: String::new(),
                        name: url_name.clone(),
                    }),
                    path: String::new(),
                };
                let d = self.authorize(ctx.cluster, &ctx.user, &attrs)?;
                if !d.allowed {
                    return Err(crate::authz::forbidden(
                        r.group, r.plural, url_name, &d.reason,
                    ));
                }
            }
        }
        let a = answers.take().unwrap_or_default();
        if let Some(calls) = self.validate_hooks(ctx, &mut adm, &op, &obj, &mut warnings, a)? {
            return Err(self.suspend(ctx, calls, cont(obj, warnings, adm)));
        }
        if ctx.dry_run()? {
            return Ok(with_warnings(HttpResponse::json(201, obj), warnings));
        }
        let k = key(r, ctx.ns(), &name);
        let stored = self.put(ctx, k, obj, None, true)?;
        Ok(with_warnings(HttpResponse::json(201, stored), warnings))
    }

    /// A create up to webhook admission: system metadata, name, UID,
    /// managed fields, built-in admission and the strategy's preparation.
    fn admit_create(&mut self, ctx: &Ctx<'_>, mut obj: Value, fields: Fields) -> ApiResult<Value> {
        let r = ctx.r;
        self.set_namespace(ctx, &mut obj)?;
        let m = meta_mut(&mut obj);
        let sent_fields = m.get("managedFields").cloned();
        if m.get("resourceVersion")
            .and_then(Value::as_str)
            .is_some_and(|s| !s.is_empty())
        {
            return Err(ApiError::bad_request(
                "resourceVersion should not be set on objects to be created",
            ));
        }
        for f in SYSTEM_META {
            m.remove(f);
        }
        if m.get("name")
            .and_then(Value::as_str)
            .unwrap_or("")
            .is_empty()
        {
            match m
                .get("generateName")
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty())
            {
                Some(prefix) => {
                    let n = meta::generate_name(prefix, &self.env);
                    m.insert("name".into(), json!(n));
                }
                None => {
                    return Err(ApiError::invalid(
                        r.kind,
                        r.group,
                        "",
                        vec![meta::required(
                            "metadata.name",
                            "name or generateName is required",
                        )],
                    ));
                }
            }
        }
        m.insert("uid".into(), json!(meta::uuid_v4(&self.env)));
        m.insert(
            "creationTimestamp".into(),
            json!(meta::now_rfc3339(&self.env)),
        );
        if let Some(f) = sent_fields {
            m.insert("managedFields".into(), f);
        }
        // Before admission and the strategy, as upstream's create handler.
        if fields == Fields::Track {
            ctx.validate_options("CreateOptions", false)?;
            let fm = self.field_manager(ctx);
            let live = managed::zero_object(&fm.ty, &fm.api_version, fm.kind);
            fm.update(&live, &mut obj, &ctx.manager());
        }
        let name = o::name(&obj).to_owned();
        self.admit_namespace(ctx, &name)?;
        self.admit_storage(ctx, &mut obj)?;
        self.admit_ingress(ctx, &mut obj)?;
        if is_service(r) {
            let (net, used) = self.service_ips(ctx)?;
            let rng = self.env.rng.clone();
            services::begin_create(&mut obj, &net, &used, ctx.dry_run()?, rng.as_ref())?;
        }
        strategy::prepare_for_create(r, &mut obj);
        strategy::mark_local_api_service(r, &mut obj, || meta::now_rfc3339(&self.env));
        self.admit_service_account(ctx, &mut obj)?;
        Ok(obj)
    }

    pub(crate) fn update(&mut self, ctx: &Ctx<'_>, req: &HttpRequest) -> ApiResult<HttpResponse> {
        let body = body_value(req, &ctx.r.api_version(), ctx.r.kind)?;
        let (obj, warnings) = self.decode_object(ctx, body)?;
        ctx.validate_options("UpdateOptions", false)?;
        self.update_value(ctx, obj, warnings, None, Fields::Track)
    }

    /// The shared tail of update and patch. `patched_from` is the
    /// resourceVersion a patch was applied to.
    pub(crate) fn update_value(
        &mut self,
        ctx: &Ctx<'_>,
        mut obj: Value,
        mut warnings: Vec<String>,
        patched_from: Option<&str>,
        fields: Fields,
    ) -> ApiResult<HttpResponse> {
        let r = ctx.r;
        let url_name = ctx.name.clone().unwrap_or_default();
        {
            let m = meta_mut(&mut obj);
            match m
                .get("name")
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty())
            {
                Some(n) if n != url_name => {
                    return Err(ApiError::bad_request(format!(
                        "the name of the object ({n}) does not match the name on the URL ({url_name})"
                    )));
                }
                _ => {
                    m.insert("name".into(), json!(url_name));
                }
            }
        }
        self.set_namespace(ctx, &mut obj)?;
        let sub = ctx.subresource.as_deref();
        let k = key(r, ctx.ns(), &url_name);
        let Some(old) = self.cluster(ctx.cluster)?.get(&k).map(|o| o.value.clone()) else {
            if strategy::allow_create_on_update(r) && sub.is_none() && patched_from.is_none() {
                o::meta_mut(&mut obj).remove("resourceVersion");
                return self.create_value(ctx, obj, warnings, fields);
            }
            return Err(ApiError::not_found(ctx.subject(&url_name)));
        };
        let old_rv = o::resource_version(&old).unwrap_or_default().to_owned();
        let sent_rv = o::resource_version(&obj).map(str::to_owned);
        let conflict = match patched_from {
            // A patch may set resourceVersion as a precondition.
            Some(from) => sent_rv.as_deref().is_some_and(|s| s != from) || from != old_rv,
            None => sent_rv.as_deref().is_some_and(|s| s != old_rv),
        };
        if conflict {
            return Err(ApiError::modified(ctx.subject(&url_name)));
        }
        if patched_from.is_none()
            && sent_rv.as_deref().is_none_or(str::is_empty)
            && !strategy::allow_unconditional_update(r, ctx.custom.is_some())
        {
            // Upstream's store names the resource where the kind goes.
            return Err(ApiError::invalid(
                r.plural,
                r.group,
                &url_name,
                vec![kubemu_validation::field::invalid_json(
                    "metadata.resourceVersion",
                    &json!(0),
                    "must be specified for an update",
                )],
            ));
        }
        if let Some(u) = o::uid(&obj)
            && !u.is_empty()
            && Some(u) != o::uid(&old)
        {
            return Err(ApiError::conflict(
                ctx.subject(&url_name),
                &format!(
                    "Precondition failed: UID in precondition: {u}, UID in object meta: {}",
                    o::uid(&old).unwrap_or_default()
                ),
            ));
        }
        {
            let old_meta = o::meta(&old).cloned().unwrap_or_default();
            let m = meta_mut(&mut obj);
            let sent_fields = m.get("managedFields").cloned();
            for f in SYSTEM_META {
                match old_meta.get(f) {
                    Some(v) => m.insert(f.into(), v.clone()),
                    None => m.remove(f),
                };
            }
            m.insert("resourceVersion".into(), json!(old_rv));
            match sent_fields {
                Some(f) => m.insert("managedFields".into(), f),
                None => m.remove("managedFields"),
            };
        }
        // Before the strategy and admission, as upstream's update handler.
        if fields == Fields::Track {
            self.field_manager(ctx)
                .update(&old, &mut obj, &ctx.manager());
        }
        let options = if patched_from.is_some() {
            "PatchOptions"
        } else {
            "UpdateOptions"
        };
        let op = webhook::Op::write(ctx, "UPDATE", options, Some(&old))?;
        let mut adm = webhook::Admission::default();
        let mut answers = Vec::new();
        if let Some(c) = self.take_continuation("UPDATE", Some(&old_rv)) {
            (obj, warnings, adm, answers) = (c.obj, c.warnings, c.admission, c.answers);
        }
        let mut answers = Some(answers);
        let cont = |obj: Value, warnings: Vec<String>, admission: webhook::Admission| {
            webhook::Continuation {
                req: HttpRequest::default(),
                op: "UPDATE",
                old_rv: Some(old_rv.clone()),
                obj,
                warnings,
                admission,
                answers: Vec::new(),
                collection: None,
            }
        };
        if !adm.mutated {
            let a = answers.take().unwrap_or_default();
            if let Some(calls) = self.mutate(ctx, &mut adm, &op, &mut obj, &mut warnings, a)? {
                return Err(self.suspend(ctx, calls, cont(obj, warnings, adm)));
            }
            self.check_escalation(ctx, &obj, Some(&old))?;
            if is_service(r) && sub.is_none() {
                let (net, used) = self.service_ips(ctx)?;
                let rng = self.env.rng.clone();
                services::begin_update(&mut obj, &old, &net, &used, ctx.dry_run()?, rng.as_ref())?;
            }
            strategy::prepare_for_update(r, &mut obj, &old, sub);
            if r.group == crate::crd::GROUP && r.plural == crate::crd::PLURAL && sub.is_none() {
                for path in [
                    "/spec/group",
                    "/spec/names/plural",
                    "/spec/names/kind",
                    "/spec/scope",
                ] {
                    if obj.pointer(path) != old.pointer(path) {
                        let field = path[1..].replace('/', ".");
                        return Err(ApiError::invalid(
                            r.kind,
                            r.group,
                            &url_name,
                            vec![kubemu_validation::field::invalid_json(
                                &field,
                                obj.pointer(path).unwrap_or(&Value::Null),
                                "field is immutable",
                            )],
                        ));
                    }
                }
            }
            if sub == Some("status") {
                let now = meta::now_rfc3339(&self.env);
                strategy::stamp_phase_transition(r, &mut obj, Some(&old), &now);
            }
            if o::is_deleting(&old) {
                let had = o::finalizers(&old);
                if o::finalizers(&obj).iter().any(|f| !had.contains(f)) {
                    return Err(ApiError::invalid(
                        r.kind,
                        r.group,
                        &url_name,
                        vec![Cause {
                            reason: "FieldValueForbidden",
                            message: "Forbidden: no new finalizers can be added if the object is being deleted".into(),
                            field: "metadata.finalizers".into(),
                        }],
                    ));
                }
            }
            self.prepare_definition(ctx, &mut obj)?;
            if ctx.custom.is_some() && sub.is_none() {
                let changed = obj
                    .as_object()
                    .into_iter()
                    .flatten()
                    .filter(|(k, _)| !matches!(k.as_str(), "metadata" | "apiVersion"))
                    .any(|(k, v)| old.get(k) != Some(v))
                    || old
                        .as_object()
                        .into_iter()
                        .flatten()
                        .any(|(k, _)| obj.get(k).is_none());
                obj["metadata"]["generation"] =
                    json!(old["metadata"]["generation"].as_i64().unwrap_or(1) + i64::from(changed));
            }
            self.validate(ctx, &obj, Some(&old), sub)?;
            strategy::canonicalize(r, &mut obj);
            managed::keep_times_if_unchanged(&mut obj, &old);
        }
        let a = answers.take().unwrap_or_default();
        if let Some(calls) = self.validate_hooks(ctx, &mut adm, &op, &obj, &mut warnings, a)? {
            return Err(self.suspend(ctx, calls, cont(obj, warnings, adm)));
        }
        if obj == *old {
            return Ok(with_warnings(HttpResponse::json(200, obj), warnings));
        }
        if ctx.dry_run()? {
            return Ok(with_warnings(HttpResponse::json(200, obj), warnings));
        }
        let expected = old_rv.parse().ok();
        // The last finalizer of a deleting object is gone: delete it. A
        // namespace also waits for its `spec.finalizers` (`/finalize`).
        if o::is_deleting(&obj)
            && o::finalizers(&obj).is_empty()
            && !(r.group.is_empty()
                && r.plural == "namespaces"
                && obj["spec"]["finalizers"]
                    .as_array()
                    .is_some_and(|f| !f.is_empty()))
            && !self.pod_awaits_kubelet(r, &obj)
        {
            self.cluster_mut(ctx.cluster)?
                .delete(&k, expected)
                .map_err(|e| self.store_err(ctx, &url_name, e))?;
            self.remove_definition(ctx, &url_name)?;
            return Ok(with_warnings(HttpResponse::json(200, obj), warnings));
        }
        let stored = self.put(ctx, k, obj, expected, false)?;
        Ok(with_warnings(HttpResponse::json(200, stored), warnings))
    }

    /// A deleting pod on a node stays until its kubelet confirms.
    fn pod_awaits_kubelet(&self, r: &ResourceDescriptor<'_>, obj: &Value) -> bool {
        r.group.is_empty()
            && r.plural == "pods"
            && obj["metadata"]["deletionGracePeriodSeconds"]
                .as_i64()
                .unwrap_or(0)
                > 0
    }

    pub(crate) fn patch(&mut self, ctx: &Ctx<'_>, req: &HttpRequest) -> ApiResult<HttpResponse> {
        let ty = body_type(req.content_type.as_deref());
        let patch = match ty.as_str() {
            "application/json-patch+json"
            | "application/merge-patch+json"
            | "application/strategic-merge-patch+json" => {
                serde_json::from_slice::<Value>(&req.body)
                    .map_err(|e| ApiError::bad_request(format!("error decoding patch: {e}")))?
            }
            "application/apply-patch+yaml" => return self.apply(ctx, req),
            other => {
                return Err(ApiError::unsupported_media_type(format!(
                    "the body of the request was in an unknown format ({other}) - accepted media types include: application/json-patch+json, application/merge-patch+json, application/strategic-merge-patch+json, application/apply-patch+yaml"
                )));
            }
        };
        ctx.validate_options("PatchOptions", false)?;
        let name = ctx.name.clone().unwrap_or_default();
        let current = self
            .cluster(ctx.cluster)?
            .get(&key(ctx.r, ctx.ns(), &name))
            .map(|o| ctx.present((*o.value).clone()))
            .ok_or_else(|| ApiError::not_found(ctx.subject(&name)))?;
        let from = o::resource_version(&current).unwrap_or_default().to_owned();
        let patched = match ty.as_str() {
            "application/json-patch+json" => {
                kubemu_patch::json_patch(&current, &patch).map_err(|e| match e {
                    kubemu_patch::JsonPatchError::Decode(m) => ApiError::bad_request(m),
                    kubemu_patch::JsonPatchError::TooLarge(_) => {
                        ApiError::new(413, "RequestEntityTooLarge", e.to_string())
                    }
                    kubemu_patch::JsonPatchError::Apply(m) => ApiError::unprocessable(m),
                })?
            }
            "application/merge-patch+json" => kubemu_patch::merge_patch(&current, &patch)
                .map_err(|e| ApiError::bad_request(e.to_string()))?,
            _ if ctx.custom.is_some() => {
                return Err(ApiError::unsupported_media_type(
                    "strategic merge patch is not supported for custom resources",
                ));
            }
            _ => kubemu_patch::strategic_merge_patch(
                &current,
                &patch,
                kubemu_api_types::resource(ctx.r.group, ctx.r.version, ctx.r.plural)
                    .expect("builtin route")
                    .schema(),
            )
            .map_err(|e| ApiError::unprocessable(e.to_string()))?,
        };
        let (obj, warnings) = self.decode_object(ctx, patched)?;
        self.update_value(ctx, obj, warnings, Some(&from), Fields::Track)
    }

    /// Server-side apply: PATCH with `application/apply-patch+yaml`.
    fn apply(&mut self, ctx: &Ctx<'_>, req: &HttpRequest) -> ApiResult<HttpResponse> {
        ctx.validate_options("PatchOptions", true)?;
        ctx.dry_run()?;
        let force = ctx.query.bool("force")?;
        let patch = apply_body(&req.body)?;
        let name = ctx.name.clone().unwrap_or_default();
        let current = self
            .cluster(ctx.cluster)?
            .get(&key(ctx.r, ctx.ns(), &name))
            .map(|o| (*o.value).clone());
        let fm = self.field_manager(ctx);
        let manager = ctx.query.get("fieldManager").unwrap_or("");
        // Custom resources are unstructured upstream: no Go zero value to
        // start from, no omitempty to drop empty maps.
        let live = match &current {
            Some(c) => c.clone(),
            None if ctx.custom.is_some() => json!({}),
            None => managed::zero_object(&fm.ty, &fm.api_version, fm.kind),
        };
        let mut obj = fm.apply(&live, &patch, manager, force)?;
        if ctx.custom.is_none() {
            managed::drop_empty_maps(&mut obj, &fm.ty);
        }
        let (mut obj, warnings) = self.decode_object(ctx, obj)?;
        match current {
            Some(c) => {
                let from = o::resource_version(&c).unwrap_or_default().to_owned();
                self.update_value(ctx, obj, warnings, Some(&from), Fields::Keep)
            }
            None if ctx.subresource.is_some() => Err(ApiError::not_found(ctx.subject(&name))),
            None => {
                if let Some(uid) = o::uid(&obj).filter(|u| !u.is_empty()) {
                    return Err(ApiError::conflict(
                        ctx.subject(&name),
                        &format!(
                            "uid mismatch: the provided object specified uid {uid}, and no existing object was found"
                        ),
                    ));
                }
                let m = meta_mut(&mut obj);
                match m
                    .get("name")
                    .and_then(Value::as_str)
                    .filter(|s| !s.is_empty())
                {
                    Some(n) if n != name => {
                        return Err(ApiError::bad_request(format!(
                            "the name of the object ({n}) does not match the name on the URL ({name})"
                        )));
                    }
                    _ => {
                        m.insert("name".into(), json!(name));
                    }
                }
                self.create_value(ctx, obj, warnings, Fields::Keep)
            }
        }
    }

    pub(crate) fn delete(&mut self, ctx: &Ctx<'_>, req: &HttpRequest) -> ApiResult<HttpResponse> {
        let opts = DeleteOptions::parse(ctx, req)?;
        let name = ctx.name.clone().unwrap_or_default();
        self.delete_one(ctx, &name, &opts)
    }

    pub(crate) fn delete_one(
        &mut self,
        ctx: &Ctx<'_>,
        name: &str,
        opts: &DeleteOptions,
    ) -> ApiResult<HttpResponse> {
        let r = ctx.r;
        let k = key(r, ctx.ns(), name);
        let old = self
            .cluster(ctx.cluster)?
            .get(&k)
            .map(|o| o.value.clone())
            .ok_or_else(|| ApiError::not_found(ctx.subject(name)))?;
        if let Some(u) = &opts.uid
            && Some(u.as_str()) != o::uid(&old)
        {
            return Err(ApiError::conflict(
                ctx.subject(name),
                &format!(
                    "Precondition failed: UID in precondition: {u}, UID in object meta: {}",
                    o::uid(&old).unwrap_or_default()
                ),
            ));
        }
        if let Some(rv) = &opts.resource_version
            && Some(rv.as_str()) != o::resource_version(&old)
        {
            return Err(ApiError::conflict(
                ctx.subject(name),
                &format!(
                    "Precondition failed: ResourceVersion in precondition: {rv}, ResourceVersion in object meta: {}",
                    o::resource_version(&old).unwrap_or_default()
                ),
            ));
        }
        let is_ns = r.group.is_empty() && r.plural == "namespaces";
        if is_ns && strategy::UNDELETABLE_NAMESPACES.contains(&name) {
            return Err(ApiError::forbidden(
                ctx.subject(name),
                "this namespace may not be deleted",
            ));
        }
        // After the preconditions, as upstream's store calls its
        // deleteValidation; mutating webhooks see no object to patch.
        let op = webhook::Op {
            name: "DELETE",
            options: opts.review_options(ctx.dry_run()?),
            old: Some(&old),
            kind: None,
        };
        let old_rv = o::resource_version(&old).map(str::to_owned);
        let (_, warnings) = self.admit_webhooks(ctx, &op, old_rv.as_deref(), Value::Null)?;

        let mut obj = (*old).clone();
        let mut fins = o::finalizers(&obj);
        if let Some(f) = opts.propagation_finalizer(r)
            && !fins.iter().any(|x| x == f)
        {
            fins.push(f.to_owned());
        }
        let is_pod = r.group.is_empty() && r.plural == "pods";
        let forced = is_pod && opts.grace_period == Some(0);
        let grace = if is_pod {
            strategy::pod_grace_period(&obj, opts.grace_period)
        } else {
            None
        };
        // Namespaces always go through the namespace controller.
        // Namespaces wait for the namespace controller (spec.finalizers).
        let ns_held = is_ns && !strategy::finalized(r, &json!({"spec": obj["spec"]}));
        let pending = ns_held || !fins.is_empty() || grace.is_some();
        let dry = ctx.dry_run()?;
        if !pending {
            if !dry {
                let expected = o::resource_version(&old).and_then(|s| s.parse().ok());
                self.cluster_mut(ctx.cluster)?
                    .delete(&k, expected)
                    .map_err(|e| self.store_err(ctx, name, e))?;
            }
            if !dry {
                self.remove_definition(ctx, name)?;
            }
            let body = if strategy::returns_deleted_object(r) {
                (*old).clone()
            } else {
                status::success(ctx.subject(name), o::uid(&old))
            };
            return Ok(with_warnings(HttpResponse::json(200, body), warnings));
        }

        let now_secs = self.env.clock.wall().0 / 1_000_000_000;
        {
            let m = meta_mut(&mut obj);
            if !m.contains_key("deletionTimestamp") {
                let g = grace.unwrap_or(0);
                m.insert(
                    "deletionTimestamp".into(),
                    json!(meta::rfc3339(now_secs + g as u64)),
                );
                m.insert("deletionGracePeriodSeconds".into(), json!(g));
            } else if let Some(g) = grace.or(forced.then_some(0)) {
                // A shorter grace period moves the deadline in; a forced
                // (grace 0) delete means the kubelet is done.
                let cur = m
                    .get("deletionGracePeriodSeconds")
                    .and_then(Value::as_i64)
                    .unwrap_or(g);
                if g < cur {
                    m.insert(
                        "deletionTimestamp".into(),
                        json!(meta::rfc3339(now_secs + g as u64)),
                    );
                    m.insert("deletionGracePeriodSeconds".into(), json!(g));
                }
            }
            if !fins.is_empty() {
                m.insert("finalizers".into(), json!(fins));
            }
        }
        if is_ns {
            obj["status"]["phase"] = json!("Terminating");
        }
        if obj == *old || dry {
            return Ok(with_warnings(HttpResponse::json(200, obj), warnings));
        }
        let expected = o::resource_version(&old).and_then(|s| s.parse().ok());
        let stored = self.put(ctx, k, obj, expected, false)?;
        Ok(with_warnings(HttpResponse::json(200, stored), warnings))
    }

    pub(crate) fn delete_collection(
        &mut self,
        ctx: &Ctx<'_>,
        req: &HttpRequest,
    ) -> ApiResult<HttpResponse> {
        let opts = DeleteOptions::parse(ctx, req)?;
        let filter = Filter::parse(&ctx.query, ctx.r.group, ctx.r.plural)?;
        // A resumed deletecollection carries on with the names it had left
        // (ADR 0028); the suspended one's continuation is still there.
        let resumed = self.resuming.as_mut().and_then(|c| c.collection.take());
        let webhook::Collection {
            names,
            mut items,
            mut warnings,
        } = match resumed {
            Some(c) => c,
            None => webhook::Collection {
                names: self
                    .cluster(ctx.cluster)?
                    .list(&o::storage_resource(ctx.r), ctx.namespace.as_deref())
                    .0
                    .into_iter()
                    .filter(|(_, v)| filter.matches(&v.value))
                    .map(|(k, _)| k.name.clone())
                    .collect(),
                ..webhook::Collection::default()
            },
        };
        for (i, n) in names.iter().enumerate() {
            match self.delete_one(ctx, n, &opts) {
                Ok(mut r) => {
                    warnings.append(&mut r.warnings);
                    items.extend(r.value().filter(|v| v["kind"] == ctx.r.kind));
                }
                Err(e) if e.code == 404 => {}
                Err(e) => {
                    if let Some(p) = self.suspended.as_mut() {
                        p.cont.collection = Some(webhook::Collection {
                            names: names[i..].to_vec(),
                            items,
                            warnings,
                        });
                    }
                    return Err(e);
                }
            }
        }
        let rv = self.cluster(ctx.cluster)?.resource_version();
        let list = HttpResponse::json(
            200,
            json!({
                "kind": format!("{}List", ctx.r.kind),
                "apiVersion": ctx.r.api_version(),
                "metadata": {"resourceVersion": rv.to_string()},
                "items": items.iter().map(o::as_list_item).collect::<Vec<_>>(),
            }),
        );
        Ok(with_warnings(list, warnings))
    }
}

fn is_service(r: &ResourceDescriptor<'_>) -> bool {
    r.group.is_empty() && r.plural == "services"
}

fn with_warnings(mut r: HttpResponse, w: Vec<String>) -> HttpResponse {
    r.warnings = w;
    r
}

/// `DeleteOptions`, from the body and the query.
#[derive(Clone, Debug, Default)]
pub(crate) struct DeleteOptions {
    grace_period: Option<i64>,
    propagation: Option<String>,
    orphan_dependents: Option<bool>,
    pub uid: Option<String>,
    pub resource_version: Option<String>,
}

impl DeleteOptions {
    fn parse(ctx: &Ctx<'_>, req: &HttpRequest) -> ApiResult<Self> {
        let b: Map<String, Value> = if req.body.iter().all(u8::is_ascii_whitespace) {
            Map::new()
        } else {
            match body_value(req, &ctx.r.api_version(), "DeleteOptions")? {
                Value::Object(m) => m,
                _ => return Err(ApiError::bad_request("DeleteOptions must be an object")),
            }
        };
        Self::from_body(&b, &ctx.query)
    }

    pub(crate) fn from_body(b: &Map<String, Value>, q: &Query) -> ApiResult<Self> {
        let s = |k: &str| b.get(k).and_then(Value::as_str).map(str::to_owned);
        let o = Self {
            grace_period: b
                .get("gracePeriodSeconds")
                .and_then(Value::as_i64)
                .or(q.int("gracePeriodSeconds")?),
            propagation: s("propagationPolicy")
                .or_else(|| q.get("propagationPolicy").map(str::to_owned)),
            orphan_dependents: b
                .get("orphanDependents")
                .and_then(Value::as_bool)
                .or(q.get("orphanDependents").map(|v| v == "true")),
            uid: b
                .get("preconditions")
                .and_then(|p| p.get("uid"))
                .and_then(Value::as_str)
                .map(str::to_owned),
            resource_version: b
                .get("preconditions")
                .and_then(|p| p.get("resourceVersion"))
                .and_then(Value::as_str)
                .map(str::to_owned),
        };
        if let Some(p) = &o.propagation
            && !matches!(p.as_str(), "Orphan" | "Background" | "Foreground")
        {
            return Err(ApiError::invalid(
                "DeleteOptions",
                "",
                "",
                vec![Cause {
                    reason: "FieldValueNotSupported",
                    message: format!(
                        "Unsupported value: {p:?}: supported values: \"Foreground\", \"Background\", \"Orphan\""
                    ),
                    field: "propagationPolicy".into(),
                }],
            ));
        }
        if o.propagation.is_some() && o.orphan_dependents.is_some() {
            return Err(ApiError::invalid(
                "DeleteOptions",
                "",
                "",
                vec![Cause {
                    reason: "FieldValueInvalid",
                    message: "Invalid value: \"null\": orphanDependents and deletionPropagation cannot be both set".into(),
                    field: "propagationPolicy".into(),
                }],
            ));
        }
        Ok(o)
    }

    /// The `DeleteOptions` a webhook's review carries.
    fn review_options(&self, dry: bool) -> Value {
        let mut v = json!({"kind": "DeleteOptions", "apiVersion": "meta.k8s.io/v1"});
        if let Some(g) = self.grace_period {
            v["gracePeriodSeconds"] = json!(g);
        }
        if let Some(p) = &self.propagation {
            v["propagationPolicy"] = json!(p);
        }
        if let Some(o) = self.orphan_dependents {
            v["orphanDependents"] = json!(o);
        }
        if self.uid.is_some() || self.resource_version.is_some() {
            v["preconditions"] = json!({});
            if let Some(u) = &self.uid {
                v["preconditions"]["uid"] = json!(u);
            }
            if let Some(rv) = &self.resource_version {
                v["preconditions"]["resourceVersion"] = json!(rv);
            }
        }
        if dry {
            v["dryRun"] = json!(["All"]);
        }
        v
    }

    /// The finalizer the requested propagation adds, if any.
    fn propagation_finalizer(&self, r: &ResourceDescriptor<'_>) -> Option<&'static str> {
        match (self.propagation.as_deref(), self.orphan_dependents) {
            (Some("Orphan"), _) | (None, Some(true)) => Some("orphan"),
            (None, None) if strategy::orphans_by_default(r) => Some("orphan"),
            (Some("Foreground"), _) => Some("foregroundDeletion"),
            _ => None,
        }
    }
}
