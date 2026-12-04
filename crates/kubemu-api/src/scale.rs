//! The `scale` subresource of Deployments, ReplicaSets and StatefulSets:
//! an `autoscaling/v1` Scale view of `spec.replicas`, as upstream's
//! `ScaleREST` (`pkg/registry/apps/*/storage`) serves it. Writing a Scale
//! sets `spec.replicas` and goes through the resource's own update, so
//! its strategy, validation and preconditions apply.

use serde_json::{Value, json};

use crate::http::{HttpRequest, HttpResponse, body_type};
use crate::managed::{self, FieldManager};
use crate::object::{self as o, key};
use crate::ssa_schema::SchemaType;
use crate::status::{ApiError, ApiResult, Cause};
use crate::write::Fields;
use crate::{Api, Ctx};

/// `labels.Selector.String()` of a `metav1.LabelSelector`: requirements
/// sorted by key, values sorted; empty for a missing or empty selector.
pub fn selector_string(sel: &Value) -> String {
    let mut reqs: Vec<(String, String)> = Vec::new();
    if let Some(m) = sel["matchLabels"].as_object() {
        for (k, v) in m {
            reqs.push((k.clone(), format!("{k}={}", v.as_str().unwrap_or(""))));
        }
    }
    for e in sel["matchExpressions"].as_array().into_iter().flatten() {
        let k = e["key"].as_str().unwrap_or("");
        let mut vals: Vec<&str> = e["values"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .collect();
        vals.sort_unstable();
        vals.dedup();
        let s = match e["operator"].as_str().unwrap_or("") {
            "In" => format!("{k} in ({})", vals.join(",")),
            "NotIn" => format!("{k} notin ({})", vals.join(",")),
            "Exists" => k.to_owned(),
            "DoesNotExist" => format!("!{k}"),
            _ => continue,
        };
        reqs.push((k.to_owned(), s));
    }
    // A stable sort by key, as Go's `sort.Sort(ByKey)` leaves equal keys
    // in insertion order for these small lists.
    reqs.sort_by(|a, b| a.0.cmp(&b.0));
    reqs.into_iter()
        .map(|(_, s)| s)
        .collect::<Vec<_>>()
        .join(",")
}

/// The Scale of a stored object.
fn scale_path<'a>(obj: &'a Value, path: &str) -> Option<&'a Value> {
    path.strip_prefix('.')?
        .split('.')
        .try_fold(obj, |v, k| v.get(k))
}

fn to_scale(obj: &Value, custom: Option<&crate::crd::Version>) -> ApiResult<Value> {
    let m = &obj["metadata"];
    let mut meta = json!({});
    for f in [
        "name",
        "namespace",
        "uid",
        "resourceVersion",
        "creationTimestamp",
    ] {
        if let Some(v) = m.get(f) {
            meta[f] = v.clone();
        }
    }
    let mut status = json!({"replicas": obj["status"]["replicas"].as_i64().unwrap_or(0)});
    let mut replicas = obj["spec"]["replicas"].as_i64().unwrap_or(0);
    let sel = if let Some(v) = custom {
        let path = v.scale["specReplicasPath"].as_str().unwrap_or("");
        replicas = scale_path(obj, path)
            .and_then(Value::as_i64)
            .ok_or_else(|| {
                ApiError::internal(format!("the spec replicas field {path} does not exist"))
            })?;
        status["replicas"] = json!(
            scale_path(obj, v.scale["statusReplicasPath"].as_str().unwrap_or(""))
                .and_then(Value::as_i64)
                .unwrap_or(0)
        );
        scale_path(obj, v.scale["labelSelectorPath"].as_str().unwrap_or(""))
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_owned()
    } else {
        selector_string(&obj["spec"]["selector"])
    };
    if !sel.is_empty() {
        status["selector"] = json!(sel);
    }
    Ok(json!({
        "kind": "Scale",
        "apiVersion": "autoscaling/v1",
        "metadata": meta,
        "spec": {"replicas": replicas},
        "status": status,
    }))
}

impl Api {
    /// GET, PUT or PATCH of `<resource>/<name>/scale`.
    pub(crate) fn scale(
        &mut self,
        ctx: &Ctx<'_>,
        verb: &str,
        req: &HttpRequest,
    ) -> ApiResult<HttpResponse> {
        let name = ctx.name.clone().unwrap_or_default();
        let current = self
            .cluster(ctx.cluster)?
            .get(&key(ctx.r, ctx.ns(), &name))
            .map(|o| (*o.value).clone())
            .ok_or_else(|| ApiError::not_found(ctx.subject(&name)))?;
        let mut old = to_scale(&current, ctx.custom)?;
        if verb == "get" {
            return Ok(HttpResponse::json(200, old));
        }
        // The parent's owners of its replicas field own the Scale's
        // (`ScaleHandler`, ADR 0025): `spec.replicas`, or a custom
        // resource's `specReplicasPath`.
        let replicas_path: Vec<String> = ctx
            .custom
            .and_then(|v| v.scale["specReplicasPath"].as_str())
            .unwrap_or(".spec.replicas")
            .trim_start_matches('.')
            .split('.')
            .map(str::to_owned)
            .collect();
        let parent_version = ctx.r.api_version();
        let parent_fields = current["metadata"]["managedFields"].clone();
        let sub_fields =
            managed::scale_to_subresource(&parent_fields, &parent_version, &replicas_path);
        if !sub_fields.is_null() {
            old["metadata"]["managedFields"] = sub_fields;
        }
        let ty = body_type(req.content_type.as_deref());
        let apply = verb == "patch" && ty == "application/apply-patch+yaml";
        let fm = FieldManager {
            ty: SchemaType::Builtin(
                kubemu_api_types::Schema::definition("io.k8s.api.autoscaling.v1.Scale")
                    .expect("served with the scale subresource"),
            ),
            api_version: "autoscaling/v1".into(),
            kind: "Scale",
            subresource: Some("scale"),
            reset: None,
            now: crate::meta::now_rfc3339(&self.env),
        };
        let mut scale = match verb {
            _ if apply => {
                ctx.validate_options("PatchOptions", true)?;
                let patch = crate::write::apply_body(&req.body)?;
                let manager = ctx.query.get("fieldManager").unwrap_or("");
                fm.apply(&old, &patch, manager, ctx.query.bool("force")?)?
            }
            "update" => serde_json::from_slice::<Value>(&req.body).map_err(|e| {
                ApiError::bad_request(format!("couldn't get version/kind; json parse error: {e}"))
            })?,
            _ => {
                let patch: Value = serde_json::from_slice(&req.body)
                    .map_err(|e| ApiError::bad_request(format!("error decoding patch: {e}")))?;
                match body_type(req.content_type.as_deref()).as_str() {
                    "application/json-patch+json" => kubemu_patch::json_patch(&old, &patch)
                        .map_err(|e| ApiError::unprocessable(e.to_string()))?,
                    "application/merge-patch+json" => kubemu_patch::merge_patch(&old, &patch)
                        .map_err(|e| ApiError::bad_request(e.to_string()))?,
                    "application/strategic-merge-patch+json" => {
                        let schema =
                            kubemu_api_types::Schema::definition("io.k8s.api.autoscaling.v1.Scale")
                                .expect("served with the scale subresource");
                        kubemu_patch::strategic_merge_patch(&old, &patch, schema)
                            .map_err(|e| ApiError::unprocessable(e.to_string()))?
                    }
                    other => {
                        return Err(ApiError::unsupported_media_type(format!(
                            "the body of the request was in an unknown format ({other}) - accepted media types include: application/json-patch+json, application/merge-patch+json, application/strategic-merge-patch+json, application/apply-patch+yaml"
                        )));
                    }
                }
            }
        };
        if !apply {
            ctx.validate_options(
                if verb == "update" {
                    "UpdateOptions"
                } else {
                    "PatchOptions"
                },
                false,
            )?;
            fm.update(&old, &mut scale, &ctx.manager());
        }
        // Webhooks see the Scale (UPDATE of `<resource>/scale`), not the
        // parent the API server then updates (ADR 0028).
        let op = crate::webhook::Op {
            kind: Some(("autoscaling", "v1", "Scale")),
            ..crate::webhook::Op::write(
                ctx,
                "UPDATE",
                if verb == "update" {
                    "UpdateOptions"
                } else {
                    "PatchOptions"
                },
                Some(&old),
            )?
        };
        let old_rv = o::resource_version(&current).map(str::to_owned);
        let (scale, warnings) = self.admit_webhooks(ctx, &op, old_rv.as_deref(), scale)?;
        let replicas = &scale["spec"]["replicas"];
        let n = match replicas {
            Value::Null => 0,
            v => v.as_i64().ok_or_else(|| {
                ApiError::bad_request(format!(
                    "Scale in version \"v1\" cannot be handled as a Scale: spec.replicas: expected an integer, got {v}"
                ))
            })?,
        };
        if n < 0 {
            return Err(ApiError::invalid(
                "Scale",
                "autoscaling",
                &name,
                vec![Cause {
                    reason: "FieldValueInvalid",
                    message: format!("Invalid value: {n}: must be greater than or equal to 0"),
                    field: "spec.replicas".into(),
                }],
            ));
        }
        let mut obj = current;
        let mut dest = &mut obj;
        for k in &replicas_path {
            dest = &mut dest[k.as_str()];
        }
        *dest = json!(n);
        let fields = managed::scale_to_parent(
            &parent_fields,
            &scale["metadata"]["managedFields"],
            &parent_version,
            &replicas_path,
        );
        match fields {
            Value::Null => o::meta_mut(&mut obj).remove("managedFields"),
            f => o::meta_mut(&mut obj).insert("managedFields".into(), f),
        };
        // The Scale's resourceVersion, if any, is the update's precondition;
        // without one the stored object's stays, so custom resources (which
        // refuse unconditional updates) still scale, as upstream.
        if let Some(rv) = o::resource_version(&scale).filter(|s| !s.is_empty()) {
            o::meta_mut(&mut obj).insert("resourceVersion".into(), json!(rv));
        }
        let main = Ctx {
            cluster: ctx.cluster,
            r: ctx.r,
            custom: ctx.custom,
            namespace: ctx.namespace.clone(),
            name: ctx.name.clone(),
            subresource: None,
            query: ctx.query.clone(),
            user_agent: ctx.user_agent.clone(),
            user: ctx.user.clone(),
            webhooks: false,
        };
        let resp = self.update_value(&main, obj, Vec::new(), None, Fields::Keep)?;
        let stored = resp.value().unwrap_or_default();
        let mut resp = HttpResponse::json(200, to_scale(&stored, ctx.custom)?);
        resp.warnings = warnings;
        Ok(resp)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selector_strings() {
        assert_eq!(selector_string(&Value::Null), "");
        assert_eq!(
            selector_string(&json!({
                "matchLabels": {"b": "2", "a": "1"},
                "matchExpressions": [
                    {"key": "env", "operator": "NotIn", "values": ["prod", "dev"]},
                    {"key": "c", "operator": "Exists"},
                    {"key": "z", "operator": "DoesNotExist"},
                ],
            })),
            "a=1,b=2,c,env notin (dev,prod),!z"
        );
    }
}
