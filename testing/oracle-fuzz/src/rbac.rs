//! RBAC (ADR 0036) against the oracle's `rbac` op: random Roles,
//! ClusterRoles and bindings are created in a kubemu cluster (those its
//! validation refuses are left out of both sides), then a random user's
//! request is decided by a SubjectAccessReview through kubemu's API and by
//! kube-apiserver's authorizer union; both must agree on `allowed` and
//! the reason. Random rules are checked for escalation in a namespace by
//! both `ConfirmNoEscalation`s, which must give the same text. Half the
//! cases also impersonate someone with random `Impersonate-*` headers:
//! kubemu's `impersonation::impersonate` and upstream's
//! `WithConstrainedImpersonation` must pass on the same user or refuse
//! with the same status.

use kubemu_api::authz::{Attributes, Mode, ResourceAttributes};
use kubemu_api::{Api, HttpRequest, impersonation, token::User};
use serde_json::{Value, json};

use crate::{CaseResult, Gen, Oracle};

const RBAC: &str = "/apis/rbac.authorization.k8s.io/v1";
const NAMESPACES: [&str; 2] = ["a", "b"];

fn some<'a>(g: &mut Gen, items: &[&'a str], max: u64) -> Vec<&'a str> {
    let n = 1 + g.below(max);
    (0..n).map(|_| *g.pick(items)).collect()
}

fn rule(g: &mut Gen, cluster: bool) -> Value {
    let verbs = some(
        g,
        &[
            "get",
            "list",
            "create",
            "*",
            "escalate",
            "bind",
            "impersonate",
            "impersonate:user-info",
            "impersonate:serviceaccount",
            "impersonate:arbitrary-node",
            "impersonate:associated-node",
            "impersonate-on:user-info:get",
            "impersonate-on:user-info:list",
            "impersonate-on:serviceaccount:get",
            "impersonate-on:arbitrary-node:list",
            "impersonate-on:associated-node:get",
        ],
        3,
    );
    if cluster && g.chance(1, 5) {
        return json!({"verbs": verbs,
            "nonResourceURLs": some(g, &["/healthz", "/api/*", "*", "/metrics", "/api"], 2)});
    }
    let mut r = json!({"verbs": verbs,
        "apiGroups": some(g, &["", "apps", "*", "rbac.authorization.k8s.io", "authentication.k8s.io"], 2),
        "resources": some(g, &["pods", "pods/log", "*/log", "*", "deployments", "roles", "clusterroles",
            "users", "groups", "serviceaccounts", "nodes", "uids", "userextras/acme.io/team", "userextras/*"], 3)});
    if g.chance(1, 4) {
        r["resourceNames"] = json!(some(
            g,
            &["x", "y", "c1", "alice", "devs", "sa", "n1", "*", "u1"],
            2
        ));
    }
    r
}

fn subjects(g: &mut Gen) -> Value {
    let n = 1 + g.below(2);
    (0..n)
        .map(|_| match g.below(3) {
            0 => json!({"kind": "User", "apiGroup": "rbac.authorization.k8s.io",
                "name": *g.pick(&["alice", "bob", "system:serviceaccount:a:sa"])}),
            1 => json!({"kind": "Group", "apiGroup": "rbac.authorization.k8s.io",
                "name": *g.pick(&["devs", "system:authenticated", "system:serviceaccounts:b"])}),
            _ => {
                let mut s = json!({"kind": "ServiceAccount", "name": *g.pick(&["sa", "other"])});
                if g.chance(2, 3) {
                    s["namespace"] = json!(*g.pick(&NAMESPACES));
                }
                s
            }
        })
        .collect()
}

fn role_ref(g: &mut Gen, namespaced: bool) -> Value {
    let kind = if namespaced && g.chance(1, 2) {
        "Role"
    } else {
        "ClusterRole"
    };
    let name = if kind == "Role" {
        *g.pick(&["r1", "r2", "gone"])
    } else {
        *g.pick(&["c1", "c2", "c3", "gone"])
    };
    json!({"apiGroup": "rbac.authorization.k8s.io", "kind": kind, "name": name})
}

/// Creates `obj` as the admin; returns it as stored, or `None` if refused.
fn create(api: &mut Api, cl: &str, path: &str, obj: Value) -> Option<Value> {
    let r = api
        .handle(cl, &HttpRequest::new("POST", path).json(&obj))
        .response();
    (r.status == 201).then(|| r.value().unwrap_or_default())
}

fn user(g: &mut Gen) -> (String, Vec<String>) {
    let name = *g.pick(&[
        "alice",
        "bob",
        "system:serviceaccount:a:sa",
        "system:serviceaccount:b:other",
    ]);
    let mut groups: Vec<String> = some(
        g,
        &["devs", "system:authenticated", "system:serviceaccounts:b"],
        2,
    )
    .into_iter()
    .map(str::to_owned)
    .collect();
    if g.chance(1, 20) {
        groups.push("system:masters".into());
    }
    groups.dedup();
    (name.to_owned(), groups)
}

pub fn rbac_case(oracle: &mut Oracle, seed: u64) -> CaseResult {
    BASE.with_borrow_mut(|base| {
        // A new cluster costs ~20 ms (keys, bootstrap RBAC); a fork of a
        // pristine one is O(1), as in `webhook_match_case`. The base has
        // the bootstrap policy removed, so both sides see only what the
        // case makes and the oracle needs no copy of it.
        if base.as_ref().is_none_or(|(_, n)| *n >= 256) {
            let mut api = Api::new(kubemu_env_real::real_env(Some(seed)).0);
            api.add_cluster("base");
            for kind in ["clusterrolebindings", "clusterroles"] {
                let list = api
                    .handle("base", &HttpRequest::new("GET", &format!("{RBAC}/{kind}")))
                    .response()
                    .value()
                    .unwrap_or_default();
                for o in list["items"].as_array().into_iter().flatten() {
                    let name = o["metadata"]["name"].as_str().unwrap_or("");
                    api.handle(
                        "base",
                        &HttpRequest::new("DELETE", &format!("{RBAC}/{kind}/{name}")),
                    );
                }
            }
            *base = Some((api, 0));
        }
        let (api, n) = base.as_mut().expect("set above");
        *n += 1;
        let cluster = format!("c{n}");
        api.fork_cluster("base", &cluster).expect("fresh name");
        let r = case(oracle, seed, api, &cluster);
        api.remove_cluster(&cluster);
        r
    })
}

thread_local! {
    static BASE: std::cell::RefCell<Option<(Api, u32)>> = const { std::cell::RefCell::new(None) };
}

fn case(oracle: &mut Oracle, seed: u64, api: &mut Api, cl: &str) -> CaseResult {
    let mut g = Gen::new(seed);
    let mut world =
        json!({"roles": [], "roleBindings": [], "clusterRoles": [], "clusterRoleBindings": []});
    for name in ["c1", "c2", "c3"] {
        if g.chance(3, 4) {
            let rules: Vec<Value> = (0..g.below(3)).map(|_| rule(&mut g, true)).collect();
            let o = json!({"metadata": {"name": name}, "rules": rules});
            if let Some(o) = create(api, cl, &format!("{RBAC}/clusterroles"), o) {
                world["clusterRoles"].as_array_mut().unwrap().push(o);
            }
        }
    }
    for name in ["cb1", "cb2", "cb3"] {
        if g.chance(1, 2) {
            let o = json!({"metadata": {"name": name}, "roleRef": role_ref(&mut g, false), "subjects": subjects(&mut g)});
            if let Some(o) = create(api, cl, &format!("{RBAC}/clusterrolebindings"), o) {
                world["clusterRoleBindings"].as_array_mut().unwrap().push(o);
            }
        }
    }
    for ns in NAMESPACES {
        api.handle(
            cl,
            &HttpRequest::new("POST", "/api/v1/namespaces")
                .json(&json!({"metadata": {"name": ns}})),
        );
        for name in ["r1", "r2"] {
            if g.chance(2, 3) {
                let rules: Vec<Value> = (0..g.below(3)).map(|_| rule(&mut g, false)).collect();
                let o = json!({"metadata": {"name": name}, "rules": rules});
                if let Some(o) = create(api, cl, &format!("{RBAC}/namespaces/{ns}/roles"), o) {
                    world["roles"].as_array_mut().unwrap().push(o);
                }
            }
        }
        for name in ["b1", "b2", "b3"] {
            if g.chance(1, 2) {
                let o = json!({"metadata": {"name": name}, "roleRef": role_ref(&mut g, true), "subjects": subjects(&mut g)});
                if let Some(o) = create(api, cl, &format!("{RBAC}/namespaces/{ns}/rolebindings"), o)
                {
                    world["roleBindings"].as_array_mut().unwrap().push(o);
                }
            }
        }
    }

    let (name, groups) = user(&mut g);
    let namespace = if g.chance(2, 3) {
        *g.pick(&NAMESPACES)
    } else {
        ""
    };
    let verb = *g.pick(&[
        "get",
        "list",
        "create",
        "delete",
        "escalate",
        "bind",
        "impersonate",
    ]);
    let resource_request = g.chance(4, 5);
    let (group, resource, subresource, obj_name, path) = (
        *g.pick(&["", "apps", "rbac.authorization.k8s.io"]),
        *g.pick(&["pods", "deployments", "roles", "clusterroles"]),
        *g.pick(&["", "", "log", "status"]),
        *g.pick(&["", "x", "c1"]),
        *g.pick(&["/healthz", "/api", "/api/v1", "/metrics"]),
    );
    let mut spec = json!({"user": name, "groups": groups});
    if resource_request {
        spec["resourceAttributes"] = json!({"verb": verb, "namespace": namespace, "group": group,
            "resource": resource, "subresource": subresource, "name": obj_name});
    } else {
        spec["nonResourceAttributes"] = json!({"verb": verb, "path": path});
    }
    let esc_rules: Vec<Value> = (0..1 + g.below(3))
        .map(|_| rule(&mut g, namespace.is_empty()))
        .collect();

    let impersonate = g.chance(1, 2).then(|| headers(&mut g));
    let requestor_extra: std::collections::BTreeMap<String, Vec<String>> =
        if name.starts_with("system:serviceaccount:") && g.chance(1, 2) {
            [(
                "authentication.kubernetes.io/node-name".to_owned(),
                vec![(*g.pick(&["n1", "n2"])).to_owned()],
            )]
            .into()
        } else {
            Default::default()
        };
    if impersonate.is_some() && g.chance(2, 3) {
        grant_impersonation(&mut g, api, cl, &mut world, &name, verb);
    }
    let mut payload = world;
    for (k, v) in [
        ("user", json!({"name": name, "groups": groups})),
        ("verb", json!(verb)),
        ("resourceRequest", json!(resource_request)),
        (
            "namespace",
            json!(if resource_request { namespace } else { "" }),
        ),
        ("group", json!(group)),
        ("resource", json!(resource)),
        ("subresource", json!(subresource)),
        ("name", json!(obj_name)),
        ("path", json!(path)),
        ("rules", json!(esc_rules)),
        ("escalationNamespace", json!(namespace)),
    ] {
        payload[k] = v;
    }
    if let Some(h) = &impersonate {
        payload["impersonate"] = json!(h);
        payload["requestorExtra"] = json!(requestor_extra);
    }
    let theirs = match oracle.call("rbac", payload.clone())? {
        Ok(v) => v,
        Err(e) => return Ok(Err(format!("rbac: oracle error {e}\n  payload: {payload}"))),
    };

    let review = json!({"apiVersion": "authorization.k8s.io/v1", "kind": "SubjectAccessReview", "spec": spec});
    let r = api
        .handle(
            cl,
            &HttpRequest::new("POST", "/apis/authorization.k8s.io/v1/subjectaccessreviews")
                .json(&review),
        )
        .response();
    let status = r.value().unwrap_or_default()["status"].clone();
    let u = User {
        name,
        uid: String::new(),
        groups,
        extra: requestor_extra,
    };
    let cs = api.store().cluster(cl).expect("cluster");
    let escalation = kubemu_api::authz::confirm_no_escalation(cs, &u, namespace, &esc_rules)
        .err()
        .unwrap_or_default();
    let mut ours = json!({
        "allowed": status["allowed"] == true,
        "reason": status["reason"].as_str().unwrap_or(""),
        "escalation": escalation,
    });
    if let Some(h) = &impersonate {
        let attrs = Attributes {
            verb: verb.to_owned(),
            resource: resource_request.then(|| ResourceAttributes {
                namespace: namespace.to_owned(),
                group: group.to_owned(),
                resource: resource.to_owned(),
                subresource: subresource.to_owned(),
                name: obj_name.to_owned(),
            }),
            path: if resource_request { "" } else { path }.to_owned(),
        };
        let h: Vec<(String, String)> = h
            .iter()
            .map(|[k, v]| (k.to_ascii_lowercase(), v.clone()))
            .collect();
        let result = impersonation::wanted(&h).and_then(|w| match w {
            None => Ok(u.clone()),
            Some(w) => impersonation::impersonate(Mode::Rbac, cs, &u, &w, &attrs),
        });
        ours["impersonation"] = match result {
            Ok(user) => json!({"user": user.to_json()}),
            Err(e) => json!({"code": e.code, "message": e.message}),
        };
    }
    Ok(if ours == theirs {
        Ok(ours["allowed"] == true)
    } else {
        Err(format!(
            "rbac mismatch\n  payload: {payload}\n  kubemu: {ours}\n  oracle: {theirs}"
        ))
    })
}

/// A ClusterRole and binding that let `user` impersonate some of the
/// users, groups, uids and extras [`headers`] asks for, for `verb` in
/// some modes, so cases get past the first check.
fn grant_impersonation(
    g: &mut Gen,
    api: &mut Api,
    cl: &str,
    world: &mut Value,
    user: &str,
    verb: &str,
) {
    let on: Vec<String> = [
        "user-info",
        "serviceaccount",
        "arbitrary-node",
        "associated-node",
    ]
    .iter()
    .filter(|_| g.chance(2, 3))
    .map(|m| format!("impersonate-on:{m}:{verb}"))
    .collect();
    let mut rules = vec![
        json!({"apiGroups": ["*"], "resources": ["*"], "verbs": on}),
        json!({"nonResourceURLs": ["*"], "verbs": on}),
    ];
    for _ in 0..1 + g.below(3) {
        let mut r = json!({
            "apiGroups": some(g, &["", "authentication.k8s.io"], 2),
            "resources": some(g, &["users", "groups", "serviceaccounts", "nodes", "uids", "userextras/acme.io/team", "userextras/*", "*"], 3),
            "verbs": some(g, &["impersonate", "impersonate:user-info", "impersonate:serviceaccount", "impersonate:arbitrary-node", "impersonate:associated-node"], 3),
        });
        if g.chance(1, 3) {
            r["resourceNames"] = json!(some(
                g,
                &[
                    "alice",
                    "devs",
                    "sa",
                    "n1",
                    "*",
                    "u1",
                    "x",
                    "system:anonymous",
                    "system:unauthenticated"
                ],
                3
            ));
        }
        rules.push(r);
    }
    let role = json!({"metadata": {"name": "imp"}, "rules": rules});
    if let Some(o) = create(api, cl, &format!("{RBAC}/clusterroles"), role) {
        world["clusterRoles"].as_array_mut().unwrap().push(o);
    }
    let binding = json!({"metadata": {"name": "imp"},
        "roleRef": {"apiGroup": "rbac.authorization.k8s.io", "kind": "ClusterRole", "name": "imp"},
        "subjects": [{"kind": "User", "apiGroup": "rbac.authorization.k8s.io", "name": user}]});
    if let Some(o) = create(api, cl, &format!("{RBAC}/clusterrolebindings"), binding) {
        world["clusterRoleBindings"].as_array_mut().unwrap().push(o);
    }
}

/// Random `Impersonate-*` headers, with at most one extra key: upstream
/// checks extras in map order, which Go randomizes.
fn headers(g: &mut Gen) -> Vec<[String; 2]> {
    let mut h = Vec::new();
    let mut add = |k: &str, v: &str| h.push([k.to_owned(), v.to_owned()]);
    let user = *g.pick(&[
        "",
        "alice",
        "alice",
        "system:serviceaccount:a:sa",
        "system:serviceaccount:a:Bad",
        "system:serviceaccount:a:sa:x",
        "system:node:n1",
        "system:node:N!",
        "system:anonymous",
    ]);
    if !user.is_empty() || g.chance(1, 4) {
        add("Impersonate-User", user);
    }
    let groups = if g.chance(1, 8) {
        4 + g.below(2)
    } else {
        g.below(3)
    };
    for _ in 0..groups {
        add(
            "Impersonate-Group",
            g.pick(&[
                "devs",
                "devs",
                "",
                "system:masters",
                "system:unauthenticated",
                "system:authenticated",
            ]),
        );
    }
    if g.chance(1, 4) {
        add("Impersonate-Uid", "u1");
    }
    if g.chance(1, 3) {
        let key = *g.pick(&["acme.io/team", "acme.io%2Fteam", "team", "", "acme.io%zz"]);
        for _ in 0..1 + g.below(5) {
            add(&format!("Impersonate-Extra-{key}"), g.pick(&["x", "y", ""]));
        }
    }
    h
}
