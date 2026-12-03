//! `POST serviceaccounts/<name>/token`: a `TokenRequest` answered with a
//! token, as upstream's `TokenREST.Create` (v1.37.3), minted by
//! [`crate::token`] (signed with the cluster's key, ADR 0027). Nothing is stored.

use serde_json::{Value, json};

use crate::http::{HttpRequest, HttpResponse};
use crate::object::{self as o, key};
use crate::status::{ApiError, ApiResult, Subject};
use crate::token::{self, API_AUDIENCE, Claims};
use crate::write::body_value;
use crate::{Api, Ctx, meta};

const KIND: &str = "TokenRequest";
const GROUP: &str = "authentication.k8s.io";

fn invalid(name: &str, field: &str, value: &Value, detail: &str) -> ApiError {
    let cause = kubemu_validation::field::invalid_json(field, value, detail);
    ApiError::invalid(KIND, GROUP, name, vec![cause])
}

impl Api {
    fn core_object(&self, ctx: &Ctx<'_>, plural: &str, ns: &str, name: &str) -> ApiResult<Value> {
        let r = kubemu_api_types::resource("", "v1", plural).expect("served");
        self.cluster(ctx.cluster)?
            .get(&key(r, ns, name))
            .map(|o| (*o.value).clone())
            .ok_or_else(|| {
                ApiError::not_found(Subject {
                    group: "",
                    resource: plural,
                    name,
                })
            })
    }

    pub(crate) fn token_request(
        &mut self,
        ctx: &Ctx<'_>,
        req: &HttpRequest,
    ) -> ApiResult<HttpResponse> {
        let name = ctx.name.clone().unwrap_or_default();
        let ns = ctx.ns().to_owned();
        let mut tr = body_value(req, "authentication.k8s.io/v1", KIND)?;
        if !tr.is_object() {
            return Err(ApiError::bad_request(
                "couldn't get version/kind; json parse error: expected an object",
            ));
        }
        for (field, want) in [("name", &name), ("namespace", &ns)] {
            if let Some(v) = tr["metadata"][field].as_str().filter(|v| !v.is_empty())
                && v != want
            {
                return Err(invalid(
                    &name,
                    &format!("metadata.{field}"),
                    &json!(v),
                    &format!("must match the service account {field} if specified"),
                ));
            }
        }
        let sa = self.core_object(ctx, "serviceaccounts", &ns, &name)?;
        let sa_uid = o::uid(&sa).unwrap_or("").to_owned();
        if let Some(uid) = tr["metadata"]["uid"].as_str().filter(|u| !u.is_empty())
            && uid != sa_uid
        {
            return Err(ApiError::conflict(
                Subject {
                    group: GROUP,
                    resource: KIND,
                    name: &name,
                },
                &format!(
                    "the UID in the token request ({uid}) does not match the UID of the service account ({sa_uid})"
                ),
            ));
        }
        let spec = &mut tr["spec"];
        if !spec.is_object() {
            *spec = json!({});
        }
        let auds: Vec<String> = match spec["audiences"].as_array().filter(|a| !a.is_empty()) {
            Some(a) => a
                .iter()
                .map(|v| v.as_str().unwrap_or("").to_owned())
                .collect(),
            None => vec![API_AUDIENCE.to_owned()],
        };
        spec["audiences"] = json!(auds);
        // SetDefaults_TokenRequestSpec.
        let exp = match &spec["expirationSeconds"] {
            Value::Null => 3600,
            v => v.as_i64().ok_or_else(|| {
                ApiError::bad_request(format!(
                    "TokenRequest in version \"v1\" cannot be handled as a TokenRequest: spec.expirationSeconds: expected an integer, got {v}"
                ))
            })?,
        };
        spec["expirationSeconds"] = json!(exp);
        if exp < 600 {
            let detail = "may not specify a duration less than 10 minutes";
            return Err(invalid("", "spec.expirationSeconds", &json!(exp), detail));
        }
        if exp > 1 << 32 {
            let detail = "may not specify a duration larger than 2^32 seconds";
            return Err(invalid("", "spec.expirationSeconds", &json!(exp), detail));
        }
        if spec["attestations"]
            .as_object()
            .is_some_and(|a| !a.is_empty())
        {
            let detail = "attestations may only be specified with a webhook bound object reference";
            return Err(invalid(
                "",
                "spec.attestations",
                &spec["attestations"],
                detail,
            ));
        }

        let (mut pod, mut secret, mut node) = (None, None, None);
        let bound = spec["boundObjectRef"].clone();
        if bound.is_object() {
            let api_version = bound["apiVersion"].as_str().unwrap_or("");
            let kind = bound["kind"].as_str().unwrap_or("");
            let rname = bound["name"].as_str().unwrap_or("");
            let (group, version) = api_version.rsplit_once('/').unwrap_or(("", api_version));
            let uid = match (group, kind) {
                ("", "Pod") => {
                    let p = self.core_object(ctx, "pods", &ns, rname)?;
                    if p["spec"]["serviceAccountName"] != name.as_str() {
                        return Err(ApiError::bad_request(format!(
                            "cannot bind token for serviceaccount {name:?} to pod running with different serviceaccount name."
                        )));
                    }
                    if let Some(n) = p["spec"]["nodeName"].as_str().filter(|n| !n.is_empty()) {
                        node = Some(
                            self.core_object(ctx, "nodes", "", n)
                                .unwrap_or_else(|_| json!({"metadata": {"name": n}})),
                        );
                    }
                    pod = Some(p);
                    pod.as_ref().and_then(o::uid)
                }
                ("", "Node") => {
                    node = Some(self.core_object(ctx, "nodes", "", rname)?);
                    node.as_ref().and_then(o::uid)
                }
                ("", "Secret") => {
                    secret = Some(self.core_object(ctx, "secrets", &ns, rname)?);
                    secret.as_ref().and_then(o::uid)
                }
                _ => {
                    return Err(ApiError::bad_request(format!(
                        "cannot bind token to object of type {group}/{version}, Kind={kind}"
                    )));
                }
            }
            .unwrap_or("")
            .to_owned();
            if let Some(want) = bound["uid"].as_str().filter(|u| !u.is_empty())
                && want != uid
            {
                return Err(ApiError::conflict(
                    Subject {
                        group,
                        resource: kind,
                        name: rname,
                    },
                    &format!(
                        "the UID in the bound object reference ({want}) does not match the UID in record. The object might have been deleted and then recreated"
                    ),
                ));
            }
        }

        // Pod-bound admission tokens live a year, warning after 3607 s.
        let exp = exp as u64;
        let extend = pod.is_some()
            && exp == token::WARN_ONLY_EXPIRATION
            && auds.iter().all(|a| a == API_AUDIENCE);
        fn r(v: &Option<Value>) -> Option<token::Ref<'_>> {
            v.as_ref().map(|v| (o::name(v), o::uid(v).unwrap_or("")))
        }
        let pki = self
            .pki(ctx.cluster)
            .ok_or_else(|| ApiError::not_found_path(format!("cluster {}", ctx.cluster)))?;
        let jwt = token::mint(
            &self.env,
            pki,
            &Claims {
                namespace: &ns,
                service_account: (&name, &sa_uid),
                audiences: &auds,
                pod: r(&pod),
                secret: r(&secret),
                node: if secret.is_some() { None } else { r(&node) },
                expiration: if extend {
                    token::EXTENDED_EXPIRATION
                } else {
                    exp
                },
                warn_after: extend.then_some(exp),
            },
        );
        let now = self.env.clock.wall().0 / 1_000_000_000;
        tr["apiVersion"] = json!("authentication.k8s.io/v1");
        tr["kind"] = json!(KIND);
        let m = o::meta_mut(&mut tr);
        m.insert("name".into(), json!(name));
        m.insert("namespace".into(), json!(ns));
        m.insert("uid".into(), json!(sa_uid));
        m.insert("creationTimestamp".into(), json!(meta::rfc3339(now)));
        tr["status"] = json!({
            "token": jwt,
            "expirationTimestamp": meta::rfc3339(now + exp),
        });
        Ok(HttpResponse::json(201, tr))
    }
}
