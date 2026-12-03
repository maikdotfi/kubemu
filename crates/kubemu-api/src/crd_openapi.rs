//! Runtime OpenAPI documents. Only parse the built-in document when a CRD contributes to it.
use crate::{
    crd::{Catalog, Version},
    discovery,
    http::HttpResponse,
    status::ApiResult,
};
use kubemu_api_types::{OPENAPI_V2, OPENAPI_V3};
use serde_json::{Value, json};

fn key(v: &Version, kind: &str) -> String {
    let group = v.group.split('.').rev().collect::<Vec<_>>().join(".");
    format!("{group}.{}.{kind}", v.version)
}

fn add(v: &Version, doc: &mut Value, v3: bool) {
    let prefix = if v3 {
        "#/components/schemas/"
    } else {
        "#/definitions/"
    };
    let name = key(v, &v.kind);
    let list = key(v, &v.list_kind);
    let reference = |name: &str| json!({"$ref":format!("{prefix}{name}")});
    let type_meta = |schema: &mut Value, kind: &str, meta: &str| {
        schema["x-kubernetes-group-version-kind"] =
            json!([{"group":v.group,"version":v.version,"kind":kind}]);
        schema["properties"]["metadata"] =
            reference(&format!("io.k8s.apimachinery.pkg.apis.meta.v1.{meta}"));
        for k in ["apiVersion", "kind"] {
            schema["properties"][k] = json!({"type":"string"});
        }
    };
    let mut schema = v.schema.source().clone();
    type_meta(&mut schema, &v.kind, "ObjectMeta");
    let mut list_schema = json!({"type":"object","required":["items"],"properties":{"items":{"type":"array","items":reference(&name)}}});
    type_meta(&mut list_schema, &v.list_kind, "ListMeta");
    let defs = if v3 {
        &mut doc["components"]["schemas"]
    } else {
        &mut doc["definitions"]
    };
    defs[&name] = schema;
    defs[&list] = list_schema;
    let base = format!("/apis/{}/{}", v.group, v.version);
    let collection = if v.namespaced {
        format!("{base}/namespaces/{{namespace}}/{}", v.plural)
    } else {
        format!("{base}/{}", v.plural)
    };
    let item = format!("{collection}/{{name}}");
    let mut route = |path: &str, method: &str, verb: &str, response: &str| {
        let schema = reference(response);
        let mut op = json!({"x-kubernetes-action":verb,"x-kubernetes-group-version-kind":{"group":v.group,"version":v.version,"kind":v.kind},"responses":{"200":{"description":"OK"}}});
        if v3 {
            op["responses"]["200"]["content"]["application/json"]["schema"] = schema;
        } else {
            op["responses"]["200"]["schema"] = schema;
        }
        doc["paths"][path][method] = op;
        let params = ["namespace", "name"]
            .into_iter()
            .filter(|k| path.contains(&format!("{{{k}}}")))
            .map(|name| {
                let mut p = json!({"name":name,"in":"path","required":true});
                if v3 {
                    p["schema"] = json!({"type":"string"});
                } else {
                    p["type"] = json!("string");
                }
                p
            })
            .collect::<Vec<_>>();
        if !params.is_empty() {
            doc["paths"][path]["parameters"] = json!(params);
        }
    };
    if v.namespaced {
        route(&format!("{base}/{}", v.plural), "get", "list", &list);
    }
    for (method, verb) in [
        ("get", "list"),
        ("post", "post"),
        ("delete", "deletecollection"),
    ] {
        route(
            &collection,
            method,
            verb,
            if method == "get" { &list } else { &name },
        );
    }
    for (method, verb) in [
        ("get", "get"),
        ("put", "put"),
        ("patch", "patch"),
        ("delete", "delete"),
    ] {
        route(&item, method, verb, &name);
    }
    for sub in &v.subs {
        let path = format!("{item}/{}", sub.name);
        let response = if sub.name == "scale" {
            "io.k8s.api.autoscaling.v1.Scale"
        } else {
            &name
        };
        for method in ["get", "put", "patch"] {
            route(&path, method, method, response);
        }
    }
}

pub fn v2_protobuf(catalog: &Catalog) -> HttpResponse {
    let mut resp = discovery::openapi_v2_protobuf();
    if catalog.versions().next().is_some() {
        let mut delta = json!({});
        for v in catalog.versions() {
            add(v, &mut delta, false);
        }
        resp.body = crate::Body::Bytes(crate::crd_openapi_pb::document(&delta).into());
    }
    resp
}

pub fn v2(catalog: &Catalog) -> HttpResponse {
    if catalog.versions().next().is_none() {
        return discovery::openapi_v2();
    }
    let mut doc = serde_json::from_str(OPENAPI_V2).expect("builtin swagger");
    for v in catalog.versions() {
        add(v, &mut doc, false);
    }
    HttpResponse::json(200, doc)
}

fn group_doc(catalog: &Catalog, path: &str) -> Option<Value> {
    let mut versions = catalog
        .versions()
        .filter(|v| path == format!("apis/{}/{}", v.group, v.version))
        .peekable();
    versions.peek()?;
    let mut doc=OPENAPI_V3.iter().find(|d|d.path==path).map(|d|serde_json::from_str(d.document).expect("builtin spec"))
        .unwrap_or_else(||json!({"openapi":"3.0.0","info":{"title":"Kubernetes","version":"unversioned"},"paths":{},"components":{"schemas":{}}}));
    for v in versions {
        add(v, &mut doc, true);
    }
    // Copy only the built-in definitions reached by the custom document.
    let mut refs = std::collections::BTreeSet::new();
    fn references(v: &Value, out: &mut std::collections::BTreeSet<String>) {
        match v {
            Value::Object(m) => {
                if let Some(name) = m
                    .get("$ref")
                    .and_then(Value::as_str)
                    .and_then(|r| r.strip_prefix("#/components/schemas/"))
                {
                    out.insert(name.into());
                }
                for child in m.values() {
                    references(child, out);
                }
            }
            Value::Array(a) => {
                for child in a {
                    references(child, out);
                }
            }
            _ => {}
        }
    }
    references(&doc, &mut refs);
    let builtins: Value = serde_json::from_str(
        OPENAPI_V3
            .iter()
            .find(|d| d.path == "apis/apps/v1")
            .expect("served")
            .document,
    )
    .unwrap();
    let defs = &mut doc["components"]["schemas"];
    while let Some(k) = refs.pop_first() {
        if defs.get(&k).is_none()
            && let Some(v) = builtins["components"]["schemas"].get(&k)
        {
            references(v, &mut refs);
            defs[k] = v.clone();
        }
    }
    Some(doc)
}

pub fn v3(catalog: &Catalog, path: Option<&str>) -> ApiResult<HttpResponse> {
    if let Some(path) = path {
        return group_doc(catalog, path)
            .map(|doc| Ok(HttpResponse::json(200, doc)))
            .unwrap_or_else(|| discovery::openapi_v3(Some(path)));
    }
    let base = discovery::openapi_v3(None)?;
    if catalog.versions().next().is_none() {
        return Ok(base);
    }
    let mut doc = base.value().expect("index");
    let paths = catalog
        .versions()
        .map(|v| format!("apis/{}/{}", v.group, v.version))
        .collect::<std::collections::BTreeSet<_>>();
    for path in paths {
        let spec = group_doc(catalog, &path).expect("installed version");
        let hash = spec
            .to_string()
            .bytes()
            .fold(0xcbf29ce484222325u64, |h, b| {
                (h ^ u64::from(b)).wrapping_mul(0x100000001b3)
            });
        doc["paths"][&path] =
            json!({"serverRelativeURL":format!("/openapi/v3/{path}?hash={hash:016X}")});
    }
    Ok(HttpResponse::json(200, doc))
}
