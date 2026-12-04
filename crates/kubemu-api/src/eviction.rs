//! `POST pods/<name>/eviction` (ADR 0027), as upstream's `EvictionREST`
//! (`pkg/registry/core/pod/storage/eviction.go`, v1.37.3): a pod is
//! deleted only if the PodDisruptionBudget selecting it allows one more
//! disruption, which the eviction takes from the budget's status
//! (`disruptionsAllowed`, `disruptedPods`) for the disruption controller to
//! reconcile. Pending, terminal and terminating pods are deleted without a
//! budget check; a pod selected by several budgets is refused (500);
//! unready pods follow `unhealthyPodEvictionPolicy`.
//!
//! The core handles one request at a time, so upstream's retries on
//! conflicts never trigger here.

use serde_json::{Map, Value, json};

use crate::http::{HttpRequest, HttpResponse, Query};
use crate::meta;
use crate::object::{self as o, key};
use crate::status::{ApiError, ApiResult, Cause, Details, Subject};
use crate::write::{DeleteOptions, body_value};
use crate::{Api, Ctx};

/// `MaxDisruptedPodSize`.
const MAX_DISRUPTED_POD_SIZE: usize = 2000;

fn success() -> HttpResponse {
    HttpResponse::json(
        201,
        json!({"kind": "Status", "apiVersion": "v1", "metadata": {}, "status": "Success", "code": 201}),
    )
}

/// A 429 whose cause names the budget, as upstream's
/// `NewTooManyRequests` with a `DisruptionBudget` cause.
fn too_many(retry_after: u32, cause: String) -> ApiError {
    let mut e = ApiError::new(
        429,
        "TooManyRequests",
        "Cannot evict pod as it would violate the pod's disruption budget.",
    );
    e.details = Some(Box::new(Details {
        causes: vec![Cause {
            reason: "DisruptionBudget",
            message: cause,
            field: String::new(),
        }],
        retry_after_seconds: (retry_after > 0).then_some(retry_after),
        ..Details::default()
    }));
    e
}

/// `createTooManyRequestsError`.
fn still_processing(pdb: &str) -> ApiError {
    too_many(
        10,
        format!("The disruption budget {pdb} is still being processed by the server."),
    )
}

fn forbidden(pdb: &str, why: &str, cause: String) -> ApiError {
    let s = Subject {
        group: "policy",
        resource: "poddisruptionbudget",
        name: pdb,
    };
    let mut e = ApiError::forbidden(s, why);
    if let Some(d) = e.details.as_mut() {
        d.causes.push(Cause {
            reason: "DisruptionBudget",
            message: cause,
            field: String::new(),
        });
    }
    e
}

fn phase(pod: &Value) -> &str {
    pod["status"]["phase"].as_str().unwrap_or("")
}

fn is_ready(pod: &Value) -> bool {
    pod["status"]["conditions"]
        .as_array()
        .into_iter()
        .flatten()
        .any(|c| c["type"] == "Ready" && c["status"] == "True")
}

fn int(v: &Value) -> i64 {
    v.as_i64().unwrap_or(0)
}

impl Api {
    pub(crate) fn evict(&mut self, ctx: &Ctx<'_>, req: &HttpRequest) -> ApiResult<HttpResponse> {
        let ev = body_value(req, "policy/v1", "Eviction")?;
        // The Eviction itself goes to webhooks as a CREATE of
        // pods/eviction; the delete it makes does not (ADR 0028).
        let op = crate::webhook::Op {
            kind: Some(("policy", "v1", "Eviction")),
            ..crate::webhook::Op::write(ctx, "CREATE", "CreateOptions", None)?
        };
        let (ev, warnings) = self.admit_webhooks(ctx, &op, None, ev)?;
        let mut resp = self.evict_admitted(ctx, ev)?;
        resp.warnings.extend(warnings);
        Ok(resp)
    }

    fn evict_admitted(&mut self, ctx: &Ctx<'_>, ev: Value) -> ApiResult<HttpResponse> {
        let name = ctx.name.clone().unwrap_or_default();
        if ev["kind"].as_str().is_some_and(|k| k != "Eviction") {
            return Err(ApiError::bad_request(format!(
                "not a Eviction object: {}",
                ev["kind"].as_str().unwrap_or("")
            )));
        }
        if ev["metadata"]["name"].as_str().unwrap_or("") != name {
            return Err(ApiError::bad_request(
                "name in URL does not match name in Eviction object",
            ));
        }
        let opts = &ev["deleteOptions"];
        if opts["ignoreStoreReadErrorWithClusterBreakingPotential"] == true {
            return Err(ApiError::invalid(
                "Eviction",
                "policy",
                &name,
                vec![Cause {
                    reason: "FieldValueInvalid",
                    message: "Invalid value: true: can not be set for pod eviction, try after removing the option".into(),
                    field: "deleteOptions.ignoreStoreReadErrorWithClusterBreakingPotential".into(),
                }],
            ));
        }
        // propagateDryRun: the query's and the body's dryRun must agree.
        let query_dry: Vec<String> = ctx.query.all("dryRun").to_vec();
        let body_dry: Vec<String> = opts["dryRun"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|v| v.as_str().map(str::to_owned))
            .collect();
        if !query_dry.is_empty() && !body_dry.is_empty() && query_dry != body_dry {
            return Err(ApiError::internal(format!(
                "Non-matching dry-run options in request and content: {query_dry:?} and {body_dry:?}"
            )));
        }
        let dry = if body_dry.is_empty() {
            query_dry
        } else {
            body_dry
        };
        let dq = dry
            .iter()
            .map(|d| format!("dryRun={d}"))
            .collect::<Vec<_>>()
            .join("&");
        let pod_ctx = Ctx {
            cluster: ctx.cluster,
            r: ctx.r,
            custom: None,
            namespace: ctx.namespace.clone(),
            name: Some(name.clone()),
            subresource: None,
            query: Query::parse(&dq),
            user_agent: ctx.user_agent.clone(),
            user: ctx.user.clone(),
            webhooks: false,
        };
        let dry = pod_ctx.dry_run()?;
        let empty = Map::new();
        let mut delete =
            DeleteOptions::from_body(opts.as_object().unwrap_or(&empty), &pod_ctx.query)?;
        let user_rv = delete.resource_version.is_some();

        let ns = ctx.ns().to_owned();
        let pod = self
            .cluster(ctx.cluster)?
            .get(&key(ctx.r, &ns, &name))
            .map(|o| (*o.value).clone())
            .ok_or_else(|| ApiError::not_found(ctx.subject(&name)))?;
        let deleting = o::is_deleting(&pod);
        if matches!(phase(&pod), "Succeeded" | "Failed" | "Pending") || deleting {
            // Already disrupted or never running: no budget to check.
            let enforce = !matches!(phase(&pod), "Succeeded" | "Failed") && !deleting;
            if enforce && !user_rv {
                delete.resource_version = o::resource_version(&pod).map(str::to_owned);
            }
            self.condition_and_delete(&pod_ctx, &pod, delete, dry)?;
            return Ok(success());
        }

        let pdbr = crate::resource("policy", "v1", "poddisruptionbudgets").expect("served");
        let pdbs: Vec<Value> = self
            .cluster(ctx.cluster)?
            .list(&o::storage_resource(pdbr), Some(&ns))
            .0
            .into_iter()
            .map(|(_, v)| (*v.value).clone())
            .filter(|p| {
                crate::selector_matches(
                    &p["spec"]["selector"],
                    o::labels(&pod).and_then(Value::as_object),
                )
            })
            .collect();
        if pdbs.len() > 1 {
            return Ok(HttpResponse::json(
                201,
                json!({"kind": "Status", "apiVersion": "v1", "metadata": {}, "status": "Failure",
                    "message": "This pod has more than one PodDisruptionBudget, which the eviction subresource does not support.",
                    "code": 500}),
            ));
        }
        let mut unhealthy_ok = false;
        let mut budget = None;
        if let Some(pdb) = pdbs.into_iter().next() {
            let st = &pdb["status"];
            let pdb_name = o::name(&pdb).to_owned();
            if !is_ready(&pod)
                && (pdb["spec"]["unhealthyPodEvictionPolicy"] == "AlwaysAllow"
                    || (int(&st["currentHealthy"]) >= int(&st["desiredHealthy"])
                        && int(&st["desiredHealthy"]) > 0))
            {
                unhealthy_ok = true;
            } else {
                self.check_and_decrement(ctx, &pdb, &name, dry)?;
            }
            budget = Some(pdb_name);
        }
        if unhealthy_ok {
            delete.resource_version = o::resource_version(&pod).map(str::to_owned);
        }
        match self.condition_and_delete(&pod_ctx, &pod, delete, dry) {
            Err(e) if e.code == 409 && unhealthy_ok && !user_rv => {
                Err(still_processing(budget.as_deref().unwrap_or("")))
            }
            Err(e) => Err(e),
            Ok(()) => Ok(success()),
        }
    }

    /// `checkAndDecrement`: takes one disruption from the budget, or says
    /// why it cannot.
    fn check_and_decrement(
        &mut self,
        ctx: &Ctx<'_>,
        pdb: &Value,
        pod: &str,
        dry: bool,
    ) -> ApiResult<()> {
        let name = o::name(pdb);
        let st = &pdb["status"];
        let generation = int(&pdb["metadata"]["generation"]);
        if int(&st["observedGeneration"]) < generation {
            return Err(still_processing(name));
        }
        let allowed = int(&st["disruptionsAllowed"]);
        if allowed < 0 {
            return Err(forbidden(
                name,
                "pdb disruptions allowed is negative",
                format!(
                    "The disruption budget {name} does not allow evicting pods currently: pdb disruptions allowed is negative"
                ),
            ));
        }
        if st["disruptedPods"]
            .as_object()
            .is_some_and(|m| m.len() > MAX_DISRUPTED_POD_SIZE)
        {
            return Err(forbidden(
                name,
                "DisruptedPods map too big - too many evictions not confirmed by PDB controller",
                format!(
                    "The disruption budget {name} does not allow evicting pods currently: too many pending evictions not confirmed by PDB controller"
                ),
            ));
        }
        if allowed == 0 {
            let cond = st["conditions"]
                .as_array()
                .into_iter()
                .flatten()
                .find(|c| c["type"] == "DisruptionAllowed");
            let msg = cond.and_then(|c| c["message"].as_str()).unwrap_or("");
            let failed = cond.is_some_and(|c| c["status"] == "False" && !msg.is_empty());
            let reason = cond.and_then(|c| c["reason"].as_str()).unwrap_or("");
            let (healthy, desired) = (int(&st["currentHealthy"]), int(&st["desiredHealthy"]));
            let cause = if failed && reason == "SyncFailed" {
                format!(
                    "The disruption budget {name} does not allow evicting pods currently because it failed sync: {msg}"
                )
            } else if healthy <= desired {
                format!(
                    "The disruption budget {name} needs {desired} healthy pods and has {healthy} currently"
                )
            } else if failed {
                format!(
                    "The disruption budget {name} does not allow evicting pods currently ({reason}): {msg}"
                )
            } else {
                format!("The disruption budget {name} does not allow evicting pods currently")
            };
            return Err(too_many(0, cause));
        }
        if dry {
            return Ok(());
        }
        let now = meta::now_rfc3339(&self.env);
        let mut obj = pdb.clone();
        obj["status"]["disruptionsAllowed"] = json!(allowed - 1);
        if allowed - 1 == 0 {
            update_disruption_allowed(&mut obj["status"], &now);
        }
        if !obj["status"]["disruptedPods"].is_object() {
            obj["status"]["disruptedPods"] = json!({});
        }
        obj["status"]["disruptedPods"][pod] = json!(now);
        let pdbr = crate::resource("policy", "v1", "poddisruptionbudgets").expect("served");
        let pdb_ctx = Ctx {
            cluster: ctx.cluster,
            r: pdbr,
            custom: None,
            namespace: Some(o::namespace(pdb).to_owned()),
            name: Some(name.to_owned()),
            subresource: Some("status".into()),
            query: Query::default(),
            user_agent: ctx.user_agent.clone(),
            user: ctx.user.clone(),
            webhooks: false,
        };
        let expected = o::resource_version(pdb).and_then(|s| s.parse().ok());
        self.put(
            &pdb_ctx,
            key(pdbr, o::namespace(pdb), name),
            obj,
            expected,
            false,
        )?;
        Ok(())
    }

    /// `addConditionAndDeletePod`: marks the pod `DisruptionTarget`
    /// (unless a dry run), then deletes it.
    fn condition_and_delete(
        &mut self,
        ctx: &Ctx<'_>,
        pod: &Value,
        mut opts: DeleteOptions,
        dry: bool,
    ) -> ApiResult<()> {
        let name = o::name(pod).to_owned();
        if !dry {
            let subject = Subject {
                group: "",
                resource: "Pod",
                name: &name,
            };
            if let Some(u) = opts.uid.as_deref().filter(|u| !u.is_empty())
                && Some(u) != o::uid(pod)
            {
                return Err(ApiError::conflict(
                    subject,
                    &format!(
                        "the UID in the precondition ({u}) does not match the UID in record ({}). The object might have been deleted and then recreated",
                        o::uid(pod).unwrap_or("")
                    ),
                ));
            }
            if let Some(rv) = opts.resource_version.as_deref().filter(|r| !r.is_empty())
                && Some(rv) != o::resource_version(pod)
            {
                return Err(ApiError::conflict(
                    subject,
                    &format!(
                        "the ResourceVersion in the precondition ({rv}) does not match the ResourceVersion in record ({}). The object might have been modified",
                        o::resource_version(pod).unwrap_or("")
                    ),
                ));
            }
            let mut obj = pod.clone();
            let now = meta::now_rfc3339(&self.env);
            let mut conds: Vec<Value> = obj["status"]["conditions"]
                .as_array()
                .cloned()
                .unwrap_or_default();
            let new = json!({"type": "DisruptionTarget", "status": "True", "lastProbeTime": null,
                "lastTransitionTime": now, "reason": "EvictionByEvictionAPI", "message": "Eviction API: evicting"});
            match conds.iter().position(|c| c["type"] == "DisruptionTarget") {
                Some(i) => {
                    let mut c = new;
                    if conds[i]["status"] == "True" {
                        c["lastTransitionTime"] = conds[i]["lastTransitionTime"].clone();
                    }
                    conds[i] = c;
                }
                None => conds.push(new),
            }
            obj["status"]["conditions"] = json!(conds);
            if obj != *pod {
                let expected = o::resource_version(pod).and_then(|s| s.parse().ok());
                let stored = self.put(
                    ctx,
                    key(ctx.r, o::namespace(pod), &name),
                    obj,
                    expected,
                    false,
                )?;
                if opts.resource_version.is_some() {
                    opts.resource_version = o::resource_version(&stored).map(str::to_owned);
                }
            }
        }
        self.delete_one(ctx, &name, &opts).map(drop)
    }
}

/// `pdbhelper.UpdateDisruptionAllowedCondition`: the `DisruptionAllowed`
/// condition for the status's `disruptionsAllowed`.
pub fn update_disruption_allowed(status: &mut Value, now: &str) {
    if int(&status["disruptionsAllowed"]) > 0 {
        set_disruption_allowed(status, true, "SufficientPods", "", now);
    } else {
        set_disruption_allowed(status, false, "InsufficientPods", "", now);
    }
}

/// `apimeta.SetStatusCondition` for a budget's `DisruptionAllowed`
/// condition, at the status's `observedGeneration`.
pub fn set_disruption_allowed(
    status: &mut Value,
    allowed: bool,
    reason: &str,
    message: &str,
    now: &str,
) {
    let s = if allowed { "True" } else { "False" };
    let observed = int(&status["observedGeneration"]);
    let mut conds: Vec<Value> = status["conditions"].as_array().cloned().unwrap_or_default();
    let i = conds.iter().position(|c| c["type"] == "DisruptionAllowed");
    let mut c = i.map_or_else(
        || json!({"type": "DisruptionAllowed", "lastTransitionTime": now}),
        |i| conds[i].clone(),
    );
    if c["status"] != s {
        c["lastTransitionTime"] = json!(now);
    }
    c["status"] = json!(s);
    c["reason"] = json!(reason);
    c["message"] = json!(message);
    match c.as_object_mut() {
        Some(m) if observed > 0 => {
            m.insert("observedGeneration".into(), json!(observed));
        }
        Some(m) => {
            m.remove("observedGeneration");
        }
        None => {}
    }
    match i {
        Some(i) => conds[i] = c,
        None => conds.push(c),
    }
    status["conditions"] = json!(conds);
}
