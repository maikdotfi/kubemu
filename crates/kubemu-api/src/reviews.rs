//! Reviews: answered on create, never stored (ADR 0011, ADR 0027).
//!
//! - `authentication.k8s.io/v1` `TokenReview` checks a token as request
//!   authentication does; `SelfSubjectReview` says who the caller is.
//! - `authorization.k8s.io/v1` access and rules reviews always allow:
//!   kubemu does not enforce authorization. Their specs are validated as
//!   upstream's (`pkg/apis/authorization/validation`, v1.37.3).

use serde_json::{Value, json};

use crate::http::HttpResponse;
use crate::status::{ApiError, ApiResult};
use crate::{Api, Ctx, token};

/// The reason every access review gives.
pub const ALLOW_ALL: &str = "kubemu does not enforce authorization (allow-all, ADR 0027)";

fn invalid(ctx: &Ctx<'_>, causes: Vec<crate::Cause>) -> ApiResult<()> {
    if causes.is_empty() {
        return Ok(());
    }
    Err(ApiError::invalid(ctx.r.kind, ctx.r.group, "", causes))
}

fn cause(field: &str, value: &Value, detail: &str) -> crate::Cause {
    kubemu_validation::field::invalid_json(field, value, detail)
}

/// `metadata` with only the fields upstream tolerates on a review.
fn meta_empty(obj: &Value, allow_namespace: bool) -> bool {
    obj["metadata"].as_object().is_none_or(|m| {
        m.iter().all(|(k, v)| {
            v.is_null()
                || k == "managedFields"
                || (allow_namespace && k == "namespace")
                || v.as_str().is_some_and(str::is_empty)
                || v.as_object().is_some_and(serde_json::Map::is_empty)
        })
    })
}

fn access_spec(spec: &Value, self_review: bool) -> Vec<crate::Cause> {
    let mut c = Vec::new();
    let res = !spec["resourceAttributes"].is_null();
    let nonres = !spec["nonResourceAttributes"].is_null();
    if res == nonres {
        c.push(cause(
            "spec",
            &spec["nonResourceAttributes"],
            "exactly one of nonResourceAttributes or resourceAttributes must be specified",
        ));
    }
    let user = spec["user"].as_str().unwrap_or("");
    let groups = spec["groups"].as_array().is_some_and(|g| !g.is_empty());
    if !self_review && user.is_empty() && !groups {
        c.push(cause(
            "spec.user",
            &json!(user),
            "at least one of user or group must be specified",
        ));
    }
    c
}

impl Api {
    pub(crate) fn review(&self, ctx: &Ctx<'_>, mut obj: Value) -> ApiResult<HttpResponse> {
        let kind = ctx.r.kind;
        match kind {
            "TokenReview" => {
                let tok = obj["spec"]["token"].as_str().unwrap_or("").to_owned();
                if tok.is_empty() {
                    return Err(ApiError::bad_request(
                        "token is required for TokenReview in authentication",
                    ));
                }
                let auds: Vec<String> = obj["spec"]["audiences"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|a| a.as_str().map(str::to_owned))
                    .collect();
                let now = self.env.clock.wall().0 / 1_000_000_000;
                let r = match (self.pki(ctx.cluster), self.cluster(ctx.cluster)) {
                    (Some(p), Ok(cs)) => token::authenticate(p, cs, &tok, &auds, now),
                    _ => Err(String::new()),
                };
                obj["status"] = match r {
                    Ok((user, auds)) => json!({
                        "authenticated": true,
                        "user": user.to_json(),
                        "audiences": auds,
                    }),
                    Err(e) if e.is_empty() => json!({"user": {}}),
                    Err(e) => json!({"user": {}, "error": e}),
                };
            }
            "SelfSubjectReview" => {
                obj["status"] = json!({"userInfo": ctx.user.to_json()});
            }
            "SelfSubjectRulesReview" => {
                obj["status"] = json!({
                    "resourceRules": [{"verbs": ["*"], "apiGroups": ["*"], "resources": ["*"]}],
                    "nonResourceRules": [{"verbs": ["*"], "nonResourceURLs": ["*"]}],
                    "incomplete": false,
                    "evaluationError": ALLOW_ALL,
                });
            }
            _ => {
                let spec = &obj["spec"];
                let local = kind == "LocalSubjectAccessReview";
                let mut c = access_spec(spec, kind == "SelfSubjectAccessReview");
                if !meta_empty(&obj, local) {
                    let detail = if local {
                        "must be empty except for namespace"
                    } else {
                        "must be empty"
                    };
                    c.push(cause("metadata", &obj["metadata"], detail));
                }
                if local {
                    let ns = ctx.ns();
                    let ra = &spec["resourceAttributes"];
                    if !ra.is_null() && ra["namespace"].as_str().unwrap_or("") != ns {
                        c.push(cause(
                            "spec.resourceAttributes.namespace",
                            &ra["namespace"],
                            "must match metadata.namespace",
                        ));
                    }
                    if !spec["nonResourceAttributes"].is_null() {
                        c.push(cause(
                            "spec.nonResourceAttributes",
                            &spec["nonResourceAttributes"],
                            "disallowed on this kind of request",
                        ));
                    }
                }
                invalid(ctx, c)?;
                obj["status"] = json!({"allowed": true, "reason": ALLOW_ALL});
            }
        }
        if let Some(m) = obj.get_mut("metadata").and_then(Value::as_object_mut) {
            m.insert("creationTimestamp".into(), Value::Null);
        }
        Ok(HttpResponse::json(201, obj))
    }
}
