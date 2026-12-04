//! Admission webhooks (ADR 0028): which webhooks a write needs, the
//! `AdmissionReview`s sent to them, and what their answers do, ported from
//! `k8s.io/apiserver/pkg/admission/plugin/webhook` (v0.37.3).
//!
//! The core never waits. A write that needs a webhook returns its calls as
//! a [`Pending`]; the caller makes them without the API lock and hands the
//! results to [`Api::resume`], which continues the write from where it
//! stopped (or from the top, when an update's object moved meanwhile).
//! Mutating webhooks are called one at a time, each seeing the previous
//! one's patch, then reinvoked once as upstream's `IfNeeded` policy says;
//! validating webhooks are called together after built-in validation.

use std::collections::BTreeSet;
use std::time::Duration;

use serde_json::{Value, json};

use crate::http::HttpRequest;
use crate::object::{self as o, key};
use crate::status::{ApiError, ApiResult, Cause, Details};
use crate::{Api, Ctx};

pub(crate) const GROUP: &str = "admissionregistration.k8s.io";

/// One webhook call for the caller to make: POST `review` as JSON to
/// `address`, over TLS to `server_name` verified against `ca_bundle`,
/// within `timeout`.
#[derive(Clone, Debug, PartialEq)]
pub struct WebhookCall {
    /// The webhook's name.
    pub webhook: String,
    /// The URL as upstream's client builds it, `?timeout=` included: its
    /// path and query are the request's, and errors quote it.
    pub url: String,
    /// Where to connect: `<ip>:<port>`, or the URL's `<host>:<port>`.
    pub address: String,
    /// The TLS server name: `<service>.<namespace>.svc`, or the URL's host.
    pub server_name: String,
    /// PEM certificates the server's chain must verify against. Empty
    /// fails verification (upstream falls back to system roots; issue #37).
    pub ca_bundle: Vec<u8>,
    pub timeout: Duration,
    /// The `AdmissionReview` to send.
    pub review: Value,
}

/// What a [`WebhookCall`] came back with.
#[derive(Clone, Debug, PartialEq)]
pub enum CallResult {
    /// The body of a 200 response.
    Response(Vec<u8>),
    /// Why the call failed (connect, TLS, timeout, another status), as
    /// Go's HTTP client words it: `Post "<url>": <reason>`.
    Failed(String),
}

/// A write waiting for webhook calls (ADR 0028). Make [`Pending::calls`]
/// (concurrently is fine) and pass their results, in the same order, to
/// [`Api::resume`].
#[derive(Debug)]
pub struct Pending {
    pub cluster: String,
    pub calls: Vec<WebhookCall>,
    pub(crate) cont: Box<Continuation>,
}

/// A suspended write's state: enough to carry on without redrawing
/// anything it already drew (names, UIDs, timestamps, cluster IPs).
#[derive(Clone, Debug)]
pub(crate) struct Continuation {
    /// The original request, re-routed on resume.
    pub req: HttpRequest,
    /// The operation, `CREATE`, `UPDATE`, `DELETE` or `CONNECT`.
    pub op: &'static str,
    /// For an update or a delete, the stored object's resourceVersion it
    /// started from.
    pub old_rv: Option<String>,
    pub obj: Value,
    pub warnings: Vec<String>,
    pub admission: Admission,
    pub answers: Vec<CallResult>,
    /// A deletecollection's progress: the names still to delete (the
    /// suspended one first) and what it deleted so far.
    pub collection: Option<Collection>,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Collection {
    pub names: Vec<String>,
    pub items: Vec<Value>,
    pub warnings: Vec<String>,
}

/// Where a write is in webhook admission.
#[derive(Clone, Debug, Default)]
pub(crate) struct Admission {
    started: bool,
    mutating: Vec<Hook>,
    validating: Vec<Hook>,
    /// Mutating webhooks are done.
    pub mutated: bool,
    /// Validating webhooks are done (or called and awaited).
    validated: bool,
    /// 0, or 1 when reinvoking.
    pass: u8,
    next: usize,
    /// Calls in flight: the hook's index and the review's uid.
    calls: Vec<(usize, String)>,
    /// Validating webhooks that failed without a call, awaiting the others.
    local: Vec<(usize, String)>,
    /// `webhookReinvokeContext`.
    previously: BTreeSet<usize>,
    reinvoke: BTreeSet<usize>,
    should_reinvoke: bool,
}

#[derive(Clone, Debug)]
struct Hook {
    spec: Value,
}

impl Hook {
    fn name(&self) -> &str {
        self.spec["name"].as_str().unwrap_or("")
    }

    fn ignore(&self) -> bool {
        self.spec["failurePolicy"] == "Ignore"
    }
}

/// The operation of a request, with what upstream's attributes carry.
pub(crate) struct Op<'a> {
    /// `CREATE`, `UPDATE`, `DELETE` or `CONNECT`.
    pub name: &'static str,
    /// The review's `options`: Create-, Update-, Patch- or DeleteOptions,
    /// null for CONNECT.
    pub options: Value,
    pub old: Option<&'a Value>,
    /// The request's group, version and kind when its object is not the
    /// resource's own: a subresource's (`Scale`, `Eviction`, `Binding`,
    /// connect options). Patches to such objects are applied as they are,
    /// without decoding and defaulting.
    pub kind: Option<(&'static str, &'static str, &'static str)>,
}

impl<'a> Op<'a> {
    /// A create, update or patch of the resource's own kind, with the
    /// options upstream's handler passes (`kind` is `CreateOptions`,
    /// `UpdateOptions` or `PatchOptions`).
    pub fn write(
        ctx: &Ctx<'_>,
        name: &'static str,
        kind: &str,
        old: Option<&'a Value>,
    ) -> ApiResult<Self> {
        let mut options = json!({"kind": kind, "apiVersion": "meta.k8s.io/v1"});
        if ctx.dry_run()? {
            options["dryRun"] = json!(["All"]);
        }
        if let Some(m) = ctx.query.get("fieldManager").filter(|m| !m.is_empty()) {
            options["fieldManager"] = json!(m);
        }
        if kind == "PatchOptions" && ctx.query.bool("force").unwrap_or(false) {
            options["force"] = json!(true);
        }
        Ok(Self {
            name,
            options,
            old,
            kind: None,
        })
    }
}

/// Why a call is not an answer: `ErrCallingWebhook`'s reason.
struct CallError(String);

const REASONS: [&str; 19] = [
    "Unauthorized",
    "Forbidden",
    "NotFound",
    "AlreadyExists",
    "Conflict",
    "Gone",
    "Invalid",
    "ServerTimeout",
    "StoreReadError",
    "Timeout",
    "TooManyRequests",
    "BadRequest",
    "MethodNotAllowed",
    "NotAcceptable",
    "RequestEntityTooLarge",
    "UnsupportedMediaType",
    "InternalError",
    "Expired",
    "ServiceUnavailable",
];

/// `apierrors.NewInternalError`.
fn internal(err: &str) -> ApiError {
    let mut e = ApiError::internal(format!("Internal error occurred: {err}"));
    e.details = Some(Box::new(Details {
        causes: vec![Cause {
            reason: "",
            message: err.to_owned(),
            field: String::new(),
        }],
        ..Details::default()
    }));
    e
}

/// `webhookerrors.ToStatusErr`: a webhook's denial as the request's error.
fn denied(webhook: &str, result: &Value) -> ApiError {
    let by = format!("admission webhook {webhook:?} denied the request");
    let code = result["code"]
        .as_u64()
        .filter(|c| *c >= 400)
        .map_or(400, |c| c.min(u64::from(u16::MAX)) as u16);
    let message = result["message"].as_str().filter(|m| !m.is_empty());
    let reason = result["reason"].as_str().filter(|r| !r.is_empty());
    let text = match (message, reason) {
        (Some(m), _) => format!("{by}: {m}"),
        (None, Some(r)) => format!("{by}: {r}"),
        (None, None) => format!("{by} without explanation"),
    };
    // A reason outside metav1's is dropped (ApiError's reasons are static).
    let reason = reason
        .and_then(|r| REASONS.iter().find(|x| **x == r).copied())
        .unwrap_or("");
    ApiError::new(code, reason, text)
}

fn rule_matches(rule: &Value, ctx: &Ctx<'_>, op: &str) -> bool {
    let r = ctx.r;
    let is_ns_resource = r.group.is_empty() && r.plural == "namespaces";
    let any = |field: &str, want: &str| {
        rule[field]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .any(|x| x == "*" || x == want)
    };
    let scope = match rule["scope"].as_str().unwrap_or("*") {
        "*" => true,
        "Namespaced" => !is_ns_resource && !ctx.ns().is_empty(),
        "Cluster" => is_ns_resource || ctx.ns().is_empty(),
        _ => false,
    };
    let sub = ctx.subresource.as_deref().unwrap_or("");
    let resource = rule["resources"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .any(|res| {
            let (res, s) = res.split_once('/').unwrap_or((res, ""));
            (res == "*" || res == r.plural) && (s == "*" || s == sub)
        });
    scope
        && any("operations", op)
        && any("apiGroups", r.group)
        && any("apiVersions", r.version)
        && resource
}

/// An object as the review carries it: a custom resource at the request's
/// version; a subresource's object and a DELETE's null as they are.
fn present(ctx: &Ctx<'_>, op: &Op<'_>, obj: &Value) -> Value {
    if obj.is_null() || op.kind.is_some() {
        obj.clone()
    } else {
        ctx.present(obj.clone())
    }
}

/// A label selector against labels; an absent selector matches everything
/// (configurations are stored with `{}` defaults).
fn selects(sel: &Value, labels: Option<&Value>) -> bool {
    if !sel.is_object() {
        return true;
    }
    crate::selector_matches(sel, labels.and_then(Value::as_object))
}

fn selector_empty(sel: &Value) -> bool {
    let empty = |f: &str| {
        sel[f].as_array().is_none_or(Vec::is_empty)
            && sel[f].as_object().is_none_or(serde_json::Map::is_empty)
    };
    !sel.is_object() || (empty("matchLabels") && empty("matchExpressions"))
}

/// `host[:port]` of an `https://` URL, and the host without brackets.
fn url_address(url: &str) -> Option<(String, String)> {
    let rest = url.strip_prefix("https://")?;
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    let authority = authority.rsplit('@').next().unwrap_or(authority);
    let (host, port) = match authority.strip_prefix('[') {
        Some(v6) => {
            let (h, after) = v6.split_once(']')?;
            (
                h.to_owned(),
                after.strip_prefix(':').unwrap_or("443").to_owned(),
            )
        }
        None => match authority.rsplit_once(':') {
            Some((h, p)) => (h.to_owned(), p.to_owned()),
            None => (authority.to_owned(), "443".to_owned()),
        },
    };
    let address = if host.contains(':') {
        format!("[{host}]:{port}")
    } else {
        format!("{host}:{port}")
    };
    Some((address, host))
}

/// The request URL with upstream's client `timeout` parameter.
fn with_timeout(url: &str, secs: u64) -> String {
    let (base, frag) = url.split_once('#').map_or((url, ""), |(b, f)| (b, f));
    let sep = if base.contains('?') { '&' } else { '?' };
    let mut u = format!("{base}{sep}timeout={secs}s");
    if !frag.is_empty() {
        u = format!("{u}#{frag}");
    }
    u
}

impl Api {
    /// The webhooks of every configuration of a kind, by configuration
    /// name, then in list order.
    fn hooks(&self, cluster: &str, plural: &str) -> ApiResult<Vec<Hook>> {
        let r = kubemu_api_types::resource(GROUP, "v1", plural).expect("served");
        let (items, _) = self.cluster(cluster)?.list(&o::storage_resource(r), None);
        Ok(items
            .iter()
            .flat_map(|(_, c)| c.value["webhooks"].as_array().cloned().unwrap_or_default())
            .map(|spec| Hook { spec })
            .collect())
    }

    fn start(&self, ctx: &Ctx<'_>, adm: &mut Admission) -> ApiResult<()> {
        if adm.started {
            return Ok(());
        }
        adm.started = true;
        // Configurations never go to webhooks (circular), nor do reviews.
        // Nor do the API server's own writes on behalf of a request (an
        // eviction's delete, a Scale's update of its parent).
        let exempt = ctx.r.group == GROUP || crate::is_virtual(ctx.r.group) || !ctx.webhooks;
        if !exempt {
            adm.mutating = self.hooks(ctx.cluster, "mutatingwebhookconfigurations")?;
            adm.validating = self.hooks(ctx.cluster, "validatingwebhookconfigurations")?;
        }
        Ok(())
    }

    fn namespace_object(&self, ctx: &Ctx<'_>, name: &str) -> ApiResult<Option<Value>> {
        let ns = kubemu_api_types::resource("", "v1", "namespaces").expect("served");
        Ok(self
            .cluster(ctx.cluster)?
            .get(&key(ns, "", name))
            .map(|o| (*o.value).clone()))
    }

    /// `ShouldCallHook`: selectors, rules, then matchConditions.
    fn should_call(&self, ctx: &Ctx<'_>, hook: &Hook, op: &Op<'_>, obj: &Value) -> ApiResult<bool> {
        let spec = &hook.spec;
        let r = ctx.r;
        let is_ns_resource = r.group.is_empty() && r.plural == "namespaces";
        let sub = ctx.subresource.as_deref().unwrap_or("");
        let ns_name = if is_ns_resource {
            ctx.name.as_deref().unwrap_or(o::name(obj))
        } else {
            ctx.ns()
        };
        let mut ns_err = None;
        let mut namespace = None;
        let ns_match = if (ctx.ns().is_empty() && !is_ns_resource)
            || selector_empty(&spec["namespaceSelector"])
        {
            true
        } else if is_ns_resource && sub.is_empty() && matches!(op.name, "CREATE" | "UPDATE") {
            selects(&spec["namespaceSelector"], o::labels(obj))
        } else {
            namespace = self.namespace_object(ctx, ns_name)?;
            match &namespace {
                Some(ns) => selects(&spec["namespaceSelector"], o::labels(ns)),
                None => {
                    ns_err = Some(ApiError::not_found(crate::status::Subject {
                        group: "",
                        resource: "namespaces",
                        name: ns_name,
                    }));
                    false
                }
            }
        };
        if !ns_match && ns_err.is_none() {
            return Ok(false);
        }
        let sel = &spec["objectSelector"];
        // Upstream's object matcher: a missing object (a DELETE's) and one
        // without ObjectMeta (CONNECT's options) never match.
        let matches =
            |v: &Value| !v.is_null() && op.name != "CONNECT" && selects(sel, o::labels(v));
        if !selector_empty(sel) && !(matches(obj) || op.old.is_some_and(matches)) {
            return Ok(false);
        }
        let rules = spec["rules"].as_array().into_iter().flatten();
        if !rules.clone().any(|rule| rule_matches(rule, ctx, op.name)) {
            return Ok(false);
        }
        if let Some(e) = ns_err {
            return Err(e);
        }
        let conditions = spec["matchConditions"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        if conditions.is_empty() {
            return Ok(true);
        }
        if namespace.is_none() && !ns_name.is_empty() && !is_ns_resource {
            namespace = self.namespace_object(ctx, ns_name)?;
        }
        let request = self.review_request(ctx, op, obj, "")["request"].take();
        let object = present(ctx, op, obj);
        let old = op.old.map_or(Value::Null, |v| present(ctx, op, v));
        let ns_obj = namespace.unwrap_or(Value::Null);
        let vars = [
            ("object", &object),
            ("oldObject", &old),
            ("request", &request),
            ("namespaceObject", &ns_obj),
        ];
        let mut errors = Vec::new();
        for c in &conditions {
            let src = c["expression"].as_str().unwrap_or("");
            match kubemu_validation::crd_cel::Condition::compile(src)
                .and_then(|cond| cond.evaluate(&vars))
            {
                Ok(true) => {}
                Ok(false) => return Ok(false),
                Err(e) => errors.push(e),
            }
        }
        match errors.as_slice() {
            [] => Ok(true),
            _ if hook.ignore() => Ok(false),
            [one] => Err(ApiError::forbidden(
                ctx.subject(ctx.name.as_deref().unwrap_or(o::name(obj))),
                one,
            )),
            many => Err(ApiError::forbidden(
                ctx.subject(ctx.name.as_deref().unwrap_or(o::name(obj))),
                &format!("[{}]", many.join(", ")),
            )),
        }
    }

    /// An `AdmissionReview` v1 for the write (`CreateV1AdmissionReview`).
    fn review_request(&self, ctx: &Ctx<'_>, op: &Op<'_>, obj: &Value, uid: &str) -> Value {
        let r = ctx.r;
        let (g, v, k) = op.kind.unwrap_or((r.group, r.version, r.kind));
        let kind = json!({"group": g, "version": v, "kind": k});
        let resource = json!({"group": r.group, "version": r.version, "resource": r.plural});
        let u = &ctx.user;
        let mut user = json!({"username": u.name});
        if !u.uid.is_empty() {
            user["uid"] = json!(u.uid);
        }
        if !u.groups.is_empty() {
            user["groups"] = json!(u.groups);
        }
        if !u.extra.is_empty() {
            user["extra"] = json!(u.extra);
        }
        let dry = ctx.dry_run().unwrap_or(false);
        let mut req = json!({
            "uid": uid,
            "kind": kind,
            "resource": resource,
            "requestKind": kind,
            "requestResource": resource,
            "operation": op.name,
            "userInfo": user,
            "object": present(ctx, op, obj),
            "oldObject": op.old.map_or(Value::Null, |v| present(ctx, op, v)),
            "dryRun": dry,
            "options": op.options,
        });
        if let Some(s) = ctx.subresource.as_deref().filter(|s| !s.is_empty()) {
            req["subResource"] = json!(s);
            req["requestSubResource"] = json!(s);
        }
        let name = ctx.name.as_deref().unwrap_or(o::name(obj));
        if !name.is_empty() {
            req["name"] = json!(name);
        }
        // A request to a namespace is in that namespace, as upstream's
        // RequestInfo (and its create handler) make it.
        let ns = if r.group.is_empty() && r.plural == "namespaces" {
            name
        } else {
            ctx.ns()
        };
        if !ns.is_empty() {
            req["namespace"] = json!(ns);
        }
        json!({"apiVersion": "admission.k8s.io/v1", "kind": "AdmissionReview", "request": req})
    }

    /// The call for `hook`, or why it cannot be made (a Service that does
    /// not resolve fails like a dial error, without suspending).
    fn call(
        &self,
        ctx: &Ctx<'_>,
        hook: &Hook,
        op: &Op<'_>,
        obj: &Value,
    ) -> ApiResult<Result<(WebhookCall, String), CallError>> {
        let spec = &hook.spec;
        if ctx.dry_run()? && !matches!(spec["sideEffects"].as_str(), Some("None" | "NoneOnDryRun"))
        {
            return Err(ApiError::bad_request(format!(
                "admission webhook {:?} does not support dry run",
                hook.name()
            )));
        }
        let timeout = spec["timeoutSeconds"].as_u64().unwrap_or(10);
        let cc = &spec["clientConfig"];
        let (url, address, server_name) = if let Some(u) = cc["url"].as_str() {
            let url = with_timeout(u, timeout);
            let Some((address, host)) = url_address(u) else {
                return Ok(Err(CallError(format!(
                    "failed to call webhook: Post {url:?}: unsupported URL"
                ))));
            };
            (url, address, host)
        } else {
            let s = &cc["service"];
            let (ns, name) = (
                s["namespace"].as_str().unwrap_or(""),
                s["name"].as_str().unwrap_or(""),
            );
            let port = s["port"].as_i64().unwrap_or(443);
            let path = s["path"].as_str().unwrap_or("/");
            let server_name = format!("{name}.{ns}.svc");
            let url = with_timeout(&format!("https://{server_name}:{port}{path}"), timeout);
            let svc_res = kubemu_api_types::resource("", "v1", "services").expect("served");
            let svc = self
                .cluster(ctx.cluster)?
                .get(&key(svc_res, ns, name))
                .map(|o| o.value.clone());
            let resolved = match &svc {
                None => Err(format!("services {name:?} not found")),
                Some(svc) => {
                    let ty = svc["spec"]["type"].as_str().unwrap_or("ClusterIP");
                    let ip = svc["spec"]["clusterIP"].as_str().unwrap_or("");
                    match ty {
                        "ClusterIP" if ip == "None" => {
                            Err(r#"cannot route to service with ClusterIP "None""#.to_owned())
                        }
                        "ClusterIP" | "LoadBalancer" | "NodePort" => {
                            let has_port = svc["spec"]["ports"]
                                .as_array()
                                .into_iter()
                                .flatten()
                                .any(|p| p["port"].as_i64() == Some(port));
                            if !has_port {
                                Err(format!("no service port {port} found for service {name:?}"))
                            } else if ip.contains(':') {
                                Ok(format!("[{ip}]:{port}"))
                            } else {
                                Ok(format!("{ip}:{port}"))
                            }
                        }
                        "ExternalName" => Ok(format!(
                            "{}:{port}",
                            svc["spec"]["externalName"].as_str().unwrap_or("")
                        )),
                        other => Err(format!("unsupported service type {other:?}")),
                    }
                }
            };
            match resolved {
                Ok(a) => (url, a, server_name),
                Err(e) => {
                    return Ok(Err(CallError(format!(
                        "failed to call webhook: Post {url:?}: {e}"
                    ))));
                }
            }
        };
        let uid = crate::meta::uuid_v4(&self.env);
        let ca_bundle = cc["caBundle"]
            .as_str()
            .and_then(crate::base64::decode)
            .unwrap_or_default();
        Ok(Ok((
            WebhookCall {
                webhook: hook.name().to_owned(),
                url,
                address,
                server_name,
                ca_bundle,
                timeout: Duration::from_secs(timeout),
                review: self.review_request(ctx, op, obj, &uid),
            },
            uid,
        )))
    }

    /// Checks a call's answer (`VerifyAdmissionResponse`): the response,
    /// or why it is not one.
    fn verify(result: CallResult, uid: &str, mutating: bool) -> Result<Value, CallError> {
        let body = match result {
            CallResult::Response(b) => b,
            CallResult::Failed(why) => {
                return Err(CallError(format!("failed to call webhook: {why}")));
            }
        };
        let review: Value = serde_json::from_slice(&body)
            .map_err(|e| CallError(format!("failed to call webhook: {e}")))?;
        let invalid = |m: String| CallError(format!("received invalid webhook response: {m}"));
        let resp = &review["response"];
        if !resp.is_object() {
            return Err(invalid("webhook response was absent".into()));
        }
        let got_uid = resp["uid"].as_str().unwrap_or("");
        if got_uid != uid {
            return Err(invalid(format!(
                "expected response.uid={uid:?}, got {got_uid:?}"
            )));
        }
        let (av, k) = (
            review["apiVersion"].as_str().unwrap_or(""),
            review["kind"].as_str().unwrap_or(""),
        );
        if (av, k) != ("admission.k8s.io/v1", "AdmissionReview") {
            return Err(invalid(format!(
                "expected webhook response of admission.k8s.io/v1, Kind=AdmissionReview, got {av}, Kind={k}"
            )));
        }
        let patch = resp["patch"].as_str().filter(|p| !p.is_empty());
        let patch_type = &resp["patchType"];
        if mutating {
            if patch.is_some() && patch_type.is_null() {
                return Err(invalid(
                    "webhook returned response.patch but not response.patchType".into(),
                ));
            }
            if patch.is_none() && !patch_type.is_null() {
                return Err(invalid(
                    "webhook returned response.patchType but not response.patch".into(),
                ));
            }
            if patch_type.as_str() == Some("") {
                return Err(invalid(
                    r#"webhook returned invalid response.patchType of """#.into(),
                ));
            }
        } else {
            if patch.is_some() {
                return Err(invalid(
                    "validating webhook may not return response.patch".into(),
                ));
            }
            if !patch_type.is_null() {
                return Err(invalid(
                    "validating webhook may not return response.patchType".into(),
                ));
            }
        }
        Ok(resp.clone())
    }

    /// A call that failed: `Fail` fails the request, `Ignore` carries on.
    fn failed(hook: &Hook, e: &CallError) -> ApiResult<()> {
        if hook.ignore() {
            return Ok(());
        }
        Err(internal(&format!(
            "failed calling webhook {:?}: {}",
            hook.name(),
            e.0
        )))
    }

    /// Applies a mutating webhook's answer to `obj`: whether it changed it.
    fn mutating_answer(
        &self,
        ctx: &Ctx<'_>,
        op: &Op<'_>,
        (hook, uid): (&Hook, &str),
        answer: Result<CallResult, CallError>,
        obj: &mut Value,
        warnings: &mut Vec<String>,
    ) -> ApiResult<bool> {
        let resp = match answer.and_then(|a| Self::verify(a, uid, true)) {
            Ok(r) => r,
            Err(e) => return Self::failed(hook, &e).map(|()| false),
        };
        warnings.extend(
            resp["warnings"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .map(str::to_owned),
        );
        if resp["allowed"] != true {
            return Err(denied(hook.name(), &resp["status"]));
        }
        let Some(patch) = resp["patch"].as_str().filter(|p| !p.is_empty()) else {
            return Ok(false);
        };
        let call_err = |m: String| Self::failed(hook, &CallError(m)).map(|()| false);
        let patch = match crate::base64::decode(patch)
            .ok_or_else(|| "illegal base64 data".to_owned())
            .and_then(|b| serde_json::from_slice::<Value>(&b).map_err(|e| e.to_string()))
        {
            Ok(p) => p,
            Err(e) => {
                return call_err(format!(
                    "received undecodable patch in webhook response: {e}"
                ));
            }
        };
        if patch.as_array().is_some_and(Vec::is_empty) {
            return Ok(false);
        }
        // A DELETE has no object; CONNECT's options are not patched either
        // (upstream decodes them into the resource's kind, issue #37).
        if obj.is_null() || op.name == "CONNECT" {
            return Err(internal(&format!(
                "admission webhook {:?} attempted to modify the object, which is not supported for this operation",
                hook.name()
            )));
        }
        if resp["patchType"] != "JSONPatch" {
            return call_err(format!(
                "unsupported patch type {:?}",
                resp["patchType"].as_str().unwrap_or("")
            ));
        }
        let current = present(ctx, op, obj);
        let patched =
            kubemu_patch::json_patch(&current, &patch).map_err(|e| internal(&e.to_string()))?;
        // Re-decoded and defaulted, as upstream decodes the patched JSON.
        let patched = if op.kind.is_some() {
            patched
        } else {
            self.decode_object(ctx, patched)
                .map_err(|e| internal(&e.message))?
                .0
        };
        let changed = patched != *obj;
        *obj = patched;
        Ok(changed)
    }

    /// Runs mutating webhooks on `obj` (the mutating dispatcher with
    /// reinvocation): the calls to make next, or `None` when done.
    pub(crate) fn mutate(
        &mut self,
        ctx: &Ctx<'_>,
        adm: &mut Admission,
        op: &Op<'_>,
        obj: &mut Value,
        warnings: &mut Vec<String>,
        answers: Vec<CallResult>,
    ) -> ApiResult<Option<Vec<WebhookCall>>> {
        self.start(ctx, adm)?;
        let mut pending: Option<(usize, String, Result<CallResult, CallError>)> =
            adm.calls.pop().map(|(i, uid)| {
                let a = answers
                    .into_iter()
                    .next()
                    .unwrap_or_else(|| CallResult::Failed("no answer".into()));
                (i, uid, Ok(a))
            });
        loop {
            if let Some((i, uid, answer)) = pending.take() {
                let hook = adm.mutating[i].clone();
                let changed =
                    self.mutating_answer(ctx, op, (&hook, &uid), answer, obj, warnings)?;
                if changed {
                    adm.reinvoke.append(&mut adm.previously);
                    adm.should_reinvoke = true;
                }
                if hook.spec["reinvocationPolicy"] == "IfNeeded" {
                    adm.previously.insert(i);
                }
            }
            if adm.next >= adm.mutating.len() {
                if adm.pass == 0 && adm.should_reinvoke {
                    adm.pass = 1;
                    adm.next = 0;
                    continue;
                }
                adm.mutated = true;
                return Ok(None);
            }
            let i = adm.next;
            adm.next += 1;
            let hook = adm.mutating[i].clone();
            if !self.should_call(ctx, &hook, op, obj)? {
                continue;
            }
            if adm.pass == 1 && !adm.reinvoke.contains(&i) {
                continue;
            }
            match self.call(ctx, &hook, op, obj)? {
                Ok((call, uid)) => {
                    adm.calls.push((i, uid));
                    return Ok(Some(vec![call]));
                }
                Err(e) => pending = Some((i, String::new(), Err(e))),
            }
        }
    }

    /// Runs validating webhooks against the final `obj`: the calls to make,
    /// or `None` when done. The first failure in webhook order wins.
    pub(crate) fn validate_hooks(
        &mut self,
        ctx: &Ctx<'_>,
        adm: &mut Admission,
        op: &Op<'_>,
        obj: &Value,
        warnings: &mut Vec<String>,
        answers: Vec<CallResult>,
    ) -> ApiResult<Option<Vec<WebhookCall>>> {
        self.start(ctx, adm)?;
        let mut outcomes: Vec<(usize, Result<CallResult, CallError>, String)> = adm
            .local
            .drain(..)
            .map(|(i, e)| (i, Err(CallError(e)), String::new()))
            .collect();
        if adm.validated {
            let mut answers = answers.into_iter();
            for (i, uid) in std::mem::take(&mut adm.calls) {
                let a = answers
                    .next()
                    .unwrap_or_else(|| CallResult::Failed("no answer".into()));
                outcomes.push((i, Ok(a), uid));
            }
        } else {
            adm.validated = true;
            let mut calls = Vec::new();
            for (i, hook) in adm.validating.clone().iter().enumerate() {
                if !self.should_call(ctx, hook, op, obj)? {
                    continue;
                }
                match self.call(ctx, hook, op, obj)? {
                    Ok((call, uid)) => {
                        adm.calls.push((i, uid));
                        calls.push(call);
                    }
                    Err(e) => outcomes.push((i, Err(e), String::new())),
                }
            }
            if !calls.is_empty() {
                // Failures known without a call wait for the calls, so the
                // first failure in webhook order wins either way.
                adm.local = outcomes
                    .into_iter()
                    .filter_map(|(i, a, _)| a.err().map(|e| (i, e.0)))
                    .collect();
                return Ok(Some(calls));
            }
        }
        outcomes.sort_by_key(|(i, ..)| *i);
        let mut first = None;
        for (i, answer, uid) in outcomes {
            let hook = &adm.validating[i];
            let res = match answer.and_then(|a| Self::verify(a, &uid, false)) {
                Err(e) => Self::failed(hook, &e),
                Ok(resp) => {
                    warnings.extend(
                        resp["warnings"]
                            .as_array()
                            .into_iter()
                            .flatten()
                            .filter_map(Value::as_str)
                            .map(str::to_owned),
                    );
                    if resp["allowed"] == true {
                        Ok(())
                    } else {
                        Err(denied(hook.name(), &resp["status"]))
                    }
                }
            };
            if let Err(e) = res {
                first.get_or_insert(e);
            }
        }
        first.map_or(Ok(None), Err)
    }

    /// Suspends the write being handled: stores `cont` with `calls` for
    /// [`Api::handle`] to return, and unwinds with a sentinel error.
    pub(crate) fn suspend(
        &mut self,
        ctx: &Ctx<'_>,
        calls: Vec<WebhookCall>,
        cont: Continuation,
    ) -> ApiError {
        self.suspended = Some(Pending {
            cluster: ctx.cluster.to_owned(),
            calls,
            cont: Box::new(cont),
        });
        ApiError::new(0, "Suspended", "waiting for admission webhooks")
    }

    /// The continuation of the write being resumed, if it is the same kind
    /// of write against the same object; dropped otherwise, so the write
    /// runs from the top (an update whose object moved re-runs admission,
    /// as upstream's `GuaranteedUpdate` does on conflict).
    pub(crate) fn take_continuation(
        &mut self,
        op: &str,
        old_rv: Option<&str>,
    ) -> Option<Continuation> {
        let c = self.resuming.take()?;
        (c.op == op && c.old_rv.as_deref() == old_rv).then_some(*c)
    }

    /// Webhook admission of a request whose object is not stored as it is
    /// (a DELETE's null, CONNECT's options, a subresource's `Scale`,
    /// `Eviction` or `Binding`): mutating then validating webhooks, as
    /// upstream's handlers call them. Returns the (patched) object and the
    /// webhooks' warnings, or suspends. `old_rv` identifies the stored
    /// object a resumed request must still find.
    pub(crate) fn admit_webhooks(
        &mut self,
        ctx: &Ctx<'_>,
        op: &Op<'_>,
        old_rv: Option<&str>,
        obj: Value,
    ) -> ApiResult<(Value, Vec<String>)> {
        let (mut obj, mut warnings, mut adm, answers) =
            match self.take_continuation(op.name, old_rv) {
                Some(c) => (c.obj, c.warnings, c.admission, c.answers),
                None => (obj, Vec::new(), Admission::default(), Vec::new()),
            };
        let mut answers = Some(answers);
        let cont = |obj: Value, warnings: Vec<String>, admission: Admission| Continuation {
            req: HttpRequest::default(),
            op: op.name,
            old_rv: old_rv.map(str::to_owned),
            obj,
            warnings,
            admission,
            answers: Vec::new(),
            collection: None,
        };
        if !adm.mutated {
            let a = answers.take().unwrap_or_default();
            if let Some(calls) = self.mutate(ctx, &mut adm, op, &mut obj, &mut warnings, a)? {
                return Err(self.suspend(ctx, calls, cont(obj, warnings, adm)));
            }
        }
        let a = answers.take().unwrap_or_default();
        if let Some(calls) = self.validate_hooks(ctx, &mut adm, op, &obj, &mut warnings, a)? {
            return Err(self.suspend(ctx, calls, cont(obj, warnings, adm)));
        }
        Ok((obj, warnings))
    }

    /// Continues a write suspended for webhook calls, with their results in
    /// the order of [`Pending::calls`]. It may suspend again.
    pub fn resume(&mut self, pending: Pending, answers: Vec<CallResult>) -> crate::Reply {
        let mut cont = pending.cont;
        cont.answers = answers;
        let req = cont.req.clone();
        self.resuming = Some(cont);
        let reply = self.handle(&pending.cluster, &req);
        self.resuming = None;
        reply
    }
}

#[cfg(test)]
mod tests {
    use kubemu_env_sim::SimEnv;
    use serde_json::{Value, json};

    use super::{CallResult, WebhookCall};
    use crate::{Api, HttpRequest, Reply};

    const CMS: &str = "/api/v1/namespaces/default/configmaps";
    const MWC: &str = "/apis/admissionregistration.k8s.io/v1/mutatingwebhookconfigurations";
    const VWC: &str = "/apis/admissionregistration.k8s.io/v1/validatingwebhookconfigurations";

    fn api() -> Api {
        let sim = SimEnv::new(3);
        let mut api = Api::new(sim.env.clone());
        api.add_cluster("c");
        api
    }

    fn hook(name: &str, extra: Value) -> Value {
        let mut h = json!({
            "name": name,
            "clientConfig": {"url": format!("https://{name}:8443/hook")},
            "admissionReviewVersions": ["v1"],
            "sideEffects": "None",
            "rules": [{"operations": ["CREATE", "UPDATE"], "apiGroups": [""],
                "apiVersions": ["v1"], "resources": ["configmaps"]}],
        });
        for (k, v) in extra.as_object().unwrap() {
            h[k] = v.clone();
        }
        h
    }

    fn configure(api: &mut Api, path: &str, name: &str, hooks: Vec<Value>) {
        let kind = if path == MWC {
            "MutatingWebhookConfiguration"
        } else {
            "ValidatingWebhookConfiguration"
        };
        let body = json!({"apiVersion": "admissionregistration.k8s.io/v1", "kind": kind,
            "metadata": {"name": name}, "webhooks": hooks});
        let r = api
            .handle("c", &HttpRequest::new("POST", path).json(&body))
            .response();
        assert_eq!(r.status, 201, "{:?}", r.value());
    }

    /// Runs `req` to its final reply, answering every call with `server`.
    fn drive(
        api: &mut Api,
        req: &HttpRequest,
        mut server: impl FnMut(&mut Api, &WebhookCall) -> CallResult,
    ) -> (crate::HttpResponse, Vec<WebhookCall>) {
        let mut seen = Vec::new();
        let mut reply = api.handle("c", req);
        loop {
            match reply {
                Reply::Admission(p) => {
                    let answers = p.calls.iter().map(|c| server(api, c)).collect();
                    seen.extend(p.calls.iter().cloned());
                    reply = api.resume(p, answers);
                }
                other => return (other.response(), seen),
            }
        }
    }

    fn answer(call: &WebhookCall, response: Value) -> CallResult {
        let mut resp = response;
        resp["uid"] = call.review["request"]["uid"].clone();
        CallResult::Response(
            json!({"apiVersion": "admission.k8s.io/v1", "kind": "AdmissionReview", "response": resp})
                .to_string()
                .into_bytes(),
        )
    }

    fn patch(call: &WebhookCall, ops: Value) -> CallResult {
        answer(
            call,
            json!({"allowed": true, "patchType": "JSONPatch",
                "patch": crate::base64::encode(ops.to_string().as_bytes())}),
        )
    }

    fn allow(call: &WebhookCall) -> CallResult {
        answer(call, json!({"allowed": true}))
    }

    fn cm(name: &str) -> HttpRequest {
        HttpRequest::new("POST", CMS).json(&json!({"apiVersion": "v1", "kind": "ConfigMap",
            "metadata": {"name": name, "labels": {"app": "x"}}, "data": {"k": "v"}}))
    }

    #[test]
    fn mutating_patches_chain_and_validating_sees_the_result() {
        let mut api = api();
        configure(
            &mut api,
            MWC,
            "b",
            vec![hook("second.example.com", json!({}))],
        );
        configure(
            &mut api,
            MWC,
            "a",
            vec![hook("first.example.com", json!({}))],
        );
        configure(
            &mut api,
            VWC,
            "v",
            vec![hook("check.example.com", json!({}))],
        );
        let mut validated = Value::Null;
        let (resp, calls) = drive(&mut api, &cm("one"), |_, c| match c.webhook.as_str() {
            "first.example.com" => patch(
                c,
                json!([{"op": "add", "path": "/data/first", "value": "1"}]),
            ),
            "second.example.com" => {
                // Sees the first webhook's patch.
                assert_eq!(c.review["request"]["object"]["data"]["first"], "1");
                patch(
                    c,
                    json!([{"op": "add", "path": "/data/second", "value": "2"}]),
                )
            }
            _ => {
                validated = c.review["request"]["object"].clone();
                allow(c)
            }
        });
        assert_eq!(resp.status, 201, "{:?}", resp.value());
        let names: Vec<&str> = calls.iter().map(|c| c.webhook.as_str()).collect();
        // Configurations in name order: "a" before "b".
        assert_eq!(
            names,
            [
                "first.example.com",
                "second.example.com",
                "check.example.com"
            ]
        );
        assert_eq!(
            validated["data"],
            json!({"k": "v", "first": "1", "second": "2"})
        );
        let stored = api
            .handle("c", &HttpRequest::new("GET", &format!("{CMS}/one")))
            .response();
        assert_eq!(stored.value().unwrap()["data"], validated["data"]);
        let req = &calls[0].review["request"];
        assert_eq!(req["operation"], "CREATE");
        assert_eq!(req["options"]["kind"], "CreateOptions");
        assert_eq!(req["oldObject"], Value::Null);
        assert_eq!(
            calls[0].url,
            "https://first.example.com:8443/hook?timeout=10s"
        );
        assert_eq!(calls[0].address, "first.example.com:8443");
    }

    #[test]
    fn if_needed_webhooks_are_reinvoked_once_after_a_later_change() {
        let mut api = api();
        configure(
            &mut api,
            MWC,
            "a",
            vec![
                hook(
                    "early.example.com",
                    json!({"reinvocationPolicy": "IfNeeded"}),
                ),
                hook("never.example.com", json!({})),
                hook("late.example.com", json!({})),
            ],
        );
        let (resp, calls) = drive(&mut api, &cm("one"), |_, c| match c.webhook.as_str() {
            "late.example.com" => patch(
                c,
                json!([{"op": "add", "path": "/data/late", "value": "1"}]),
            ),
            _ => allow(c),
        });
        assert_eq!(resp.status, 201);
        let names: Vec<&str> = calls.iter().map(|c| c.webhook.as_str()).collect();
        // "never" has policy Never; "late" changed the object after "early".
        // The reinvocation pass skips "late" itself.
        assert_eq!(
            names,
            [
                "early.example.com",
                "never.example.com",
                "late.example.com",
                "early.example.com"
            ]
        );
        assert_eq!(calls[3].review["request"]["object"]["data"]["late"], "1");
    }

    #[test]
    fn denials_and_failure_policies() {
        let mut api = api();
        configure(
            &mut api,
            VWC,
            "v",
            vec![
                hook("ignored.example.com", json!({"failurePolicy": "Ignore"})),
                hook("deny.example.com", json!({})),
            ],
        );
        let (resp, _) = drive(&mut api, &cm("one"), |_, c| match c.webhook.as_str() {
            "ignored.example.com" => CallResult::Failed("dial tcp: connection refused".into()),
            _ => answer(
                c,
                json!({"allowed": false, "status": {"code": 403, "reason": "Forbidden", "message": "no"}}),
            ),
        });
        assert_eq!(resp.status, 403);
        let v = resp.value().unwrap();
        assert_eq!(v["reason"], "Forbidden");
        assert_eq!(
            v["message"],
            r#"admission webhook "deny.example.com" denied the request: no"#
        );
        let got = api
            .handle("c", &HttpRequest::new("GET", &format!("{CMS}/one")))
            .response();
        assert_eq!(got.status, 404, "a denied object is never stored");

        // A Fail webhook that cannot be called fails the request with 500;
        // a code under 400 in a denial becomes 400.
        let (resp, _) = drive(&mut api, &cm("two"), |_, c| match c.webhook.as_str() {
            "ignored.example.com" => allow(c),
            _ => CallResult::Failed("Post \"x\": context deadline exceeded".into()),
        });
        assert_eq!(resp.status, 500);
        assert_eq!(
            resp.value().unwrap()["message"],
            "Internal error occurred: failed calling webhook \"deny.example.com\": failed to call webhook: Post \"x\": context deadline exceeded"
        );
        let (resp, _) = drive(&mut api, &cm("three"), |_, c| {
            answer(
                c,
                json!({"allowed": c.webhook.starts_with("ignored"), "status": {"code": 200}}),
            )
        });
        assert_eq!(resp.status, 400);
        assert_eq!(
            resp.value().unwrap()["message"],
            r#"admission webhook "deny.example.com" denied the request without explanation"#
        );
        // A wrong uid is an invalid response, under the webhook's policy.
        let (resp, _) = drive(&mut api, &cm("four"), |_, c| {
            let mut c = c.clone();
            c.review["request"]["uid"] = json!("other");
            allow(&c)
        });
        assert_eq!(resp.status, 500);
        assert!(
            resp.value().unwrap()["message"]
                .as_str()
                .unwrap()
                .contains("received invalid webhook response: expected response.uid=")
        );
    }

    #[test]
    fn an_update_whose_object_moved_reruns_admission() {
        let mut api = api();
        let created = api.handle("c", &cm("one")).response();
        assert_eq!(created.status, 201);
        configure(&mut api, MWC, "a", vec![hook("m.example.com", json!({}))]);
        let p = HttpRequest::new("PATCH", &format!("{CMS}/one"))
            .with_body(br#"{"data":{"mine":"1"}}"#.to_vec())
            .with_content_type("application/merge-patch+json");
        let mut first = true;
        let (resp, calls) = drive(&mut api, &p, |api, c| {
            if std::mem::take(&mut first) {
                // Another client writes while the webhook is being called.
                let other = HttpRequest::new("PATCH", &format!("{CMS}/one"))
                    .with_body(br#"{"data":{"theirs":"1"}}"#.to_vec())
                    .with_content_type("application/merge-patch+json");
                let r = api.handle("c", &other);
                assert!(
                    matches!(r, Reply::Admission(_)),
                    "the other write goes through the webhook too"
                );
                if let Reply::Admission(p) = r {
                    let a = p.calls.iter().map(allow).collect();
                    assert_eq!(api.resume(p, a).status(), 200);
                }
            }
            allow(c)
        });
        assert_eq!(resp.status, 200, "{:?}", resp.value());
        assert_eq!(calls.len(), 2, "the conflicting update ran admission again");
        assert_eq!(
            calls[1].review["request"]["oldObject"]["data"]["theirs"],
            "1"
        );
        assert_eq!(calls[1].review["request"]["operation"], "UPDATE");
        assert_eq!(
            calls[1].review["request"]["options"]["kind"],
            "PatchOptions"
        );
        let data = resp.value().unwrap()["data"].clone();
        assert_eq!(data, json!({"k": "v", "mine": "1", "theirs": "1"}));
    }

    #[test]
    fn matching_selectors_rules_and_conditions() {
        let mut api = api();
        configure(
            &mut api,
            VWC,
            "v",
            vec![
                hook(
                    "ns.example.com",
                    json!({"namespaceSelector": {"matchLabels": {"team": "a"}}}),
                ),
                hook(
                    "obj.example.com",
                    json!({"objectSelector": {"matchLabels": {"app": "y"}}}),
                ),
                hook(
                    "delete-only.example.com",
                    json!({"rules": [{"operations": ["DELETE"], "apiGroups": ["*"], "apiVersions": ["*"], "resources": ["*"]}]}),
                ),
                hook(
                    "cond.example.com",
                    json!({"matchConditions": [{"name": "named", "expression": "object.metadata.name == 'two'"}]}),
                ),
                hook(
                    "status.example.com",
                    json!({"rules": [{"operations": ["*"], "apiGroups": [""], "apiVersions": ["v1"], "resources": ["configmaps/status"]}]}),
                ),
            ],
        );
        let (resp, calls) = drive(&mut api, &cm("one"), |_, c| allow(c));
        assert_eq!(resp.status, 201);
        assert!(
            calls.is_empty(),
            "{:?}",
            calls.iter().map(|c| &c.webhook).collect::<Vec<_>>()
        );
        let (_, calls) = drive(&mut api, &cm("two"), |_, c| allow(c));
        let names: Vec<&str> = calls.iter().map(|c| c.webhook.as_str()).collect();
        assert_eq!(names, ["cond.example.com"]);
        let label = HttpRequest::new("PATCH", "/api/v1/namespaces/default")
            .with_body(br#"{"metadata":{"labels":{"team":"a"}}}"#.to_vec())
            .with_content_type("application/merge-patch+json");
        assert_eq!(api.handle("c", &label).status(), 200);
        let (_, calls) = drive(&mut api, &cm("three"), |_, c| allow(c));
        let names: Vec<&str> = calls.iter().map(|c| c.webhook.as_str()).collect();
        assert_eq!(names, ["ns.example.com"]);
    }

    #[test]
    fn deletes_and_namespaces_match_as_upstream() {
        let mut api = api();
        assert_eq!(api.handle("c", &cm("one")).status(), 201);
        configure(
            &mut api,
            VWC,
            "v",
            vec![
                // A DELETE has no object: only the old one can match.
                hook(
                    "unlabelled.example.com",
                    json!({"objectSelector": {"matchExpressions": [{"key": "app", "operator": "DoesNotExist"}]},
                        "rules": [{"operations": ["*"], "apiGroups": [""], "apiVersions": ["v1"], "resources": ["configmaps"]}]}),
                ),
                // A request to a namespace is in that namespace.
                hook(
                    "ns.example.com",
                    json!({"matchConditions": [{"name": "own", "expression": "request.namespace == 'team-a'"}],
                        "rules": [{"operations": ["CREATE"], "apiGroups": [""], "apiVersions": ["v1"], "resources": ["namespaces"]}]}),
                ),
            ],
        );
        let (resp, calls) = drive(
            &mut api,
            &HttpRequest::new("DELETE", &format!("{CMS}/one")),
            |_, c| allow(c),
        );
        assert_eq!(resp.status, 200);
        assert!(
            calls.is_empty(),
            "{:?}",
            calls.iter().map(|c| &c.webhook).collect::<Vec<_>>()
        );
        let ns = HttpRequest::new("POST", "/api/v1/namespaces")
            .json(&json!({"metadata": {"name": "team-a"}}));
        let (resp, calls) = drive(&mut api, &ns, |_, c| allow(c));
        assert_eq!(resp.status, 201, "{:?}", resp.value());
        let names: Vec<&str> = calls.iter().map(|c| c.webhook.as_str()).collect();
        assert_eq!(names, ["ns.example.com"]);
        assert_eq!(calls[0].review["request"]["namespace"], "team-a");
    }

    #[test]
    fn dry_run_and_unresolvable_services() {
        let mut api = api();
        // v1 allows only None and NoneOnDryRun, so every v1 webhook is
        // called on dry runs, told so.
        configure(
            &mut api,
            VWC,
            "v",
            vec![hook(
                "dry.example.com",
                json!({"sideEffects": "NoneOnDryRun"}),
            )],
        );
        let mut req = cm("one");
        req.query = "dryRun=All".into();
        let (resp, calls) = drive(&mut api, &req, |_, c| allow(c));
        assert_eq!(resp.status, 201);
        assert_eq!(calls[0].review["request"]["dryRun"], true);
        assert_eq!(
            calls[0].review["request"]["options"]["dryRun"],
            json!(["All"])
        );
        let got = api
            .handle("c", &HttpRequest::new("GET", &format!("{CMS}/one")))
            .response();
        assert_eq!(got.status, 404);

        let mut api = self::api();
        configure(
            &mut api,
            VWC,
            "v",
            vec![hook(
                "svc.example.com",
                json!({
            "clientConfig": {"service": {"namespace": "default", "name": "hooks", "path": "/v"}}}),
            )],
        );
        let (resp, calls) = drive(&mut api, &cm("one"), |_, c| allow(c));
        assert!(calls.is_empty());
        assert_eq!(resp.status, 500);
        assert_eq!(
            resp.value().unwrap()["message"],
            r#"Internal error occurred: failed calling webhook "svc.example.com": failed to call webhook: Post "https://hooks.default.svc:443/v?timeout=10s": services "hooks" not found"#
        );
        let svc = json!({"apiVersion": "v1", "kind": "Service", "metadata": {"name": "hooks"},
            "spec": {"ports": [{"port": 443, "targetPort": 8443}]}});
        let r = api
            .handle(
                "c",
                &HttpRequest::new("POST", "/api/v1/namespaces/default/services").json(&svc),
            )
            .response();
        let ip = r.value().unwrap()["spec"]["clusterIP"]
            .as_str()
            .unwrap()
            .to_owned();
        let (resp, calls) = drive(&mut api, &cm("two"), |_, c| allow(c));
        assert_eq!(resp.status, 201);
        assert_eq!(calls[0].address, format!("{ip}:443"));
        assert_eq!(calls[0].server_name, "hooks.default.svc");
    }

    fn send(api: &mut Api, method: &str, path: &str, body: Value) -> crate::HttpResponse {
        let mut req = HttpRequest::new(method, path);
        if !body.is_null() {
            req = req.json(&body);
        }
        if method == "PATCH" {
            req.content_type = Some("application/merge-patch+json".into());
        }
        api.handle("c", &req).response()
    }

    fn deny(call: &WebhookCall) -> CallResult {
        answer(
            call,
            json!({"allowed": false, "status": {"code": 403, "message": "no"}}),
        )
    }

    #[test]
    fn deletes_go_to_webhooks_with_the_old_object_only() {
        let mut api = api();
        let rules = json!({"rules": [{"operations": ["DELETE"], "apiGroups": [""],
            "apiVersions": ["v1"], "resources": ["configmaps"]}]});
        configure(
            &mut api,
            MWC,
            "m",
            vec![hook("mut.example.com", rules.clone())],
        );
        configure(&mut api, VWC, "v", vec![hook("val.example.com", rules)]);
        for n in ["one", "two", "three", "four"] {
            assert_eq!(api.handle("c", &cm(n)).response().status, 201);
        }

        let req = HttpRequest::new("DELETE", &format!("{CMS}/one"))
            .json(&json!({"propagationPolicy": "Background"}));
        let (resp, calls) = drive(&mut api, &req, |_, c| match c.webhook.as_str() {
            "val.example.com" => deny(c),
            _ => allow(c),
        });
        assert_eq!(resp.status, 403, "{:?}", resp.value());
        assert_eq!(
            send(&mut api, "GET", &format!("{CMS}/one"), Value::Null).status,
            200
        );
        let names: Vec<&str> = calls.iter().map(|c| c.webhook.as_str()).collect();
        assert_eq!(names, ["mut.example.com", "val.example.com"]);
        let r = &calls[1].review["request"];
        assert_eq!(r["operation"], "DELETE");
        assert_eq!(r["name"], "one");
        assert_eq!(r["object"], Value::Null);
        assert_eq!(r["oldObject"]["metadata"]["name"], "one");
        assert_eq!(
            r["options"],
            json!({"kind": "DeleteOptions", "apiVersion": "meta.k8s.io/v1",
                "propagationPolicy": "Background"})
        );

        // A mutating webhook has nothing to patch on a delete.
        let req = HttpRequest::new("DELETE", &format!("{CMS}/one"));
        let (resp, _) = drive(&mut api, &req, |_, c| {
            patch(c, json!([{"op": "add", "path": "/data/x", "value": "1"}]))
        });
        assert_eq!(resp.status, 500);
        assert_eq!(
            resp.value().unwrap()["message"],
            r#"Internal error occurred: admission webhook "mut.example.com" attempted to modify the object, which is not supported for this operation"#
        );

        // The object changes while the delete waits: admission starts over
        // and validating webhooks see the new object.
        let req = HttpRequest::new("DELETE", &format!("{CMS}/two"));
        let mut changed = false;
        let (resp, calls) = drive(&mut api, &req, |api, c| {
            if !changed {
                changed = true;
                let r = send(
                    api,
                    "PATCH",
                    &format!("{CMS}/two"),
                    json!({"data": {"k": "new"}}),
                );
                assert_eq!(r.status, 200);
            }
            allow(c)
        });
        assert_eq!(resp.status, 200, "{:?}", resp.value());
        let names: Vec<&str> = calls.iter().map(|c| c.webhook.as_str()).collect();
        assert_eq!(
            names,
            ["mut.example.com", "mut.example.com", "val.example.com"]
        );
        assert_eq!(calls[2].review["request"]["oldObject"]["data"]["k"], "new");
        assert_eq!(
            send(&mut api, "GET", &format!("{CMS}/two"), Value::Null).status,
            404
        );

        // A deletecollection admits each object once, across suspensions,
        // with no name (upstream's attributes carry the collection's).
        let req = HttpRequest::new("DELETE", CMS);
        let (resp, calls) = drive(&mut api, &req, |_, c| match c.webhook.as_str() {
            "val.example.com" => {
                let warn = format!(
                    "bye {}",
                    c.review["request"]["oldObject"]["metadata"]["name"]
                );
                answer(c, json!({"allowed": true, "warnings": [warn]}))
            }
            _ => allow(c),
        });
        assert_eq!(resp.status, 200, "{:?}", resp.value());
        let left = send(&mut api, "GET", CMS, Value::Null);
        assert_eq!(left.value().unwrap()["items"], json!([]));
        let seen: Vec<(String, String)> = calls
            .iter()
            .map(|c| {
                assert!(c.review["request"].get("name").is_none());
                let r = &c.review["request"]["oldObject"]["metadata"]["name"];
                (c.webhook.clone(), r.as_str().unwrap().to_owned())
            })
            .collect();
        let want: Vec<(String, String)> = ["four", "one", "three"]
            .iter()
            .flat_map(|n| {
                [
                    ("mut.example.com".to_owned(), (*n).to_owned()),
                    ("val.example.com".to_owned(), (*n).to_owned()),
                ]
            })
            .collect();
        assert_eq!(seen, want);
        assert_eq!(
            resp.warnings,
            ["bye \"four\"", "bye \"one\"", "bye \"three\""]
        );
    }

    #[test]
    fn subresources_and_connect_go_to_webhooks_as_their_own_kinds() {
        let mut api = api();
        let pods = "/api/v1/namespaces/default/pods";
        let deps = "/apis/apps/v1/namespaces/default/deployments";
        let pod = json!({"apiVersion": "v1", "kind": "Pod", "metadata": {"name": "p"},
            "spec": {"containers": [{"name": "c", "image": "i"}]}});
        assert_eq!(send(&mut api, "POST", pods, pod).status, 201);
        let dep = json!({"apiVersion": "apps/v1", "kind": "Deployment", "metadata": {"name": "web"},
            "spec": {"replicas": 1, "selector": {"matchLabels": {"app": "web"}},
                "template": {"metadata": {"labels": {"app": "web"}},
                    "spec": {"containers": [{"name": "c", "image": "i"}]}}}});
        assert_eq!(send(&mut api, "POST", deps, dep).status, 201);
        configure(
            &mut api,
            MWC,
            "m",
            vec![
                hook(
                    "sub.example.com",
                    json!({"rules": [{"operations": ["CREATE", "UPDATE", "CONNECT"],
                        "apiGroups": ["", "apps"], "apiVersions": ["v1"],
                        "resources": ["pods/eviction", "pods/binding", "pods/exec",
                            "deployments/scale"]}]}),
                ),
                // The API server's own writes on their behalf skip webhooks.
                hook(
                    "parent.example.com",
                    json!({"rules": [{"operations": ["*"], "apiGroups": ["", "apps"],
                        "apiVersions": ["v1"], "resources": ["pods", "deployments"]}]}),
                ),
            ],
        );

        let req = HttpRequest::new("POST", &format!("{pods}/p/exec?command=ls&stdout=true"));
        let (resp, calls) = drive(&mut api, &req, |_, c| deny(c));
        assert_eq!(resp.status, 403);
        let r = &calls[0].review["request"];
        assert_eq!(
            (&r["operation"], &r["kind"]["kind"], &r["subResource"]),
            (&json!("CONNECT"), &json!("PodExecOptions"), &json!("exec"))
        );
        assert_eq!(
            r["object"],
            json!({"kind": "PodExecOptions", "apiVersion": "v1", "stdout": true, "command": ["ls"]})
        );
        assert_eq!(r["options"], Value::Null);

        let binding = json!({"apiVersion": "v1", "kind": "Binding", "metadata": {"name": "p"},
            "target": {"kind": "Node", "name": "n1"}});
        let req = HttpRequest::new("POST", &format!("{pods}/p/binding")).json(&binding);
        let (resp, calls) = drive(&mut api, &req, |_, c| {
            // The webhook moves the pod to another node.
            patch(
                c,
                json!([{"op": "replace", "path": "/target/name", "value": "n2"}]),
            )
        });
        assert_eq!(resp.status, 201, "{:?}", resp.value());
        let names: Vec<&str> = calls.iter().map(|c| c.webhook.as_str()).collect();
        assert_eq!(names, ["sub.example.com"]);
        assert_eq!(
            calls[0].review["request"]["kind"],
            json!({"group": "", "version": "v1", "kind": "Binding"})
        );
        let p = send(&mut api, "GET", &format!("{pods}/p"), Value::Null);
        assert_eq!(p.value().unwrap()["spec"]["nodeName"], "n2");

        let req = HttpRequest::new("PATCH", &format!("{deps}/web/scale"));
        let mut req = req.json(&json!({"spec": {"replicas": 3}}));
        req.content_type = Some("application/merge-patch+json".into());
        let (resp, calls) = drive(&mut api, &req, |_, c| {
            patch(
                c,
                json!([{"op": "replace", "path": "/spec/replicas", "value": 5}]),
            )
        });
        assert_eq!(resp.status, 200, "{:?}", resp.value());
        assert_eq!(resp.value().unwrap()["spec"]["replicas"], 5);
        let names: Vec<&str> = calls.iter().map(|c| c.webhook.as_str()).collect();
        assert_eq!(names, ["sub.example.com"]);
        let r = &calls[0].review["request"];
        assert_eq!(
            r["kind"],
            json!({"group": "autoscaling", "version": "v1", "kind": "Scale"})
        );
        assert_eq!(r["resource"]["resource"], "deployments");
        assert_eq!(
            (
                &r["object"]["spec"]["replicas"],
                &r["oldObject"]["spec"]["replicas"]
            ),
            (&json!(3), &json!(1))
        );
        let d = send(&mut api, "GET", &format!("{deps}/web"), Value::Null);
        assert_eq!(d.value().unwrap()["spec"]["replicas"], 5);

        let ev = json!({"apiVersion": "policy/v1", "kind": "Eviction", "metadata": {"name": "p"}});
        let req = HttpRequest::new("POST", &format!("{pods}/p/eviction")).json(&ev);
        let (resp, calls) = drive(&mut api, &req, |_, c| allow(c));
        assert!(resp.status < 300, "{:?}", resp.value());
        let names: Vec<&str> = calls.iter().map(|c| c.webhook.as_str()).collect();
        assert_eq!(names, ["sub.example.com"]);
        let r = &calls[0].review["request"];
        assert_eq!(
            r["kind"],
            json!({"group": "policy", "version": "v1", "kind": "Eviction"})
        );
        assert_eq!(
            (&r["operation"], &r["subResource"]),
            (&json!("CREATE"), &json!("eviction"))
        );
    }
}
