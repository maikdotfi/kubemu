//! Webhook configurations (ADR 0028) against the oracle: `admission`
//! checks Validating- and MutatingWebhookConfigurations' defaulting and
//! validation (creates and updates) with the `validate` op; `webhook-match`
//! checks which requests a webhook is called for (rules, namespace and
//! object selectors, matchConditions) by sending requests through
//! kubemu's API and asking the oracle's `webhook-match` op, which runs
//! `k8s.io/apiserver`'s `ShouldCallHook`.

use kubemu_api::{Api, HttpRequest, Reply};
use serde_json::{Value, json};

use crate::validation::{mostly, sorted_causes};
use crate::{CaseResult, Gen, Oracle};

const GROUP: &str = "admissionregistration.k8s.io";

fn pick_value(g: &mut Gen, choices: &[Value]) -> Option<Value> {
    let v = mostly(g, choices).clone();
    (!v.is_null()).then_some(v)
}

fn set(obj: &mut Value, key: &str, v: Option<Value>) {
    match v {
        Some(v) => obj[key] = v,
        None => {
            if let Some(m) = obj.as_object_mut() {
                m.remove(key);
            }
        }
    }
}

fn selector(g: &mut Gen) -> Value {
    match g.below(8) {
        0 => json!({}),
        1 => json!({"matchLabels": {"team": "a"}}),
        2 => json!({"matchLabels": {"team": *g.pick(&["a", "b", ""])}, "matchExpressions": [
            {"key": "env", "operator": *g.pick(&["In", "NotIn"]), "values": [*g.pick(&["prod", "dev"])]}]}),
        3 => {
            json!({"matchExpressions": [{"key": "env", "operator": *g.pick(&["Exists", "DoesNotExist"])}]})
        }
        4 => json!({"matchExpressions": [{"key": *g.pick(&["kubernetes.io/metadata.name", "env"]),
            "operator": "NotIn", "values": ["kube-system", "a"]}]}),
        // Mistakes: values with Exists, no values with In, a bad key or operator.
        5 => json!({"matchExpressions": [{"key": "env", "operator": "Exists", "values": ["x"]}]}),
        6 => json!({"matchExpressions": [{"key": *g.pick(&["Bad Key", "env"]),
            "operator": *g.pick(&["In", "Equals"])}]}),
        _ => {
            json!({"matchLabels": {*g.pick(&["team", "-bad", "a/b/c"]): *g.pick(&["a", "b c", ""])}})
        }
    }
}

const OPERATIONS: &[&[&str]] = &[
    &["CREATE"],
    &["CREATE", "UPDATE"],
    &["*"],
    &["DELETE"],
    &["UPDATE"],
    &["CONNECT"],
    &["*", "CREATE"],
    &["PATCH"],
    &[],
    &["CREATE", "CREATE"],
];
const GROUPS: &[&[&str]] = &[
    &[""],
    &["*"],
    &["apps"],
    &["", "apps"],
    &["*", "apps"],
    &[],
    &["a/b"],
];
const VERSIONS: &[&[&str]] = &[&["v1"], &["*"], &["v1", "v2"], &["*", "v1"], &[], &["v1/x"]];
const RESOURCES: &[&[&str]] = &[
    &["configmaps"],
    &["*"],
    &["*/*"],
    &["namespaces"],
    &["deployments/scale"],
    &["deployments", "deployments/*"],
    &["*/scale"],
    &["configmaps", "namespaces", "clusterroles"],
    &[],
    &["configmaps", "*"],
    &["*/*", "configmaps"],
    &["*/status", "deployments/status"],
    &["configmaps/a/b"],
    &["ConfigMaps"],
];

fn rule(g: &mut Gen) -> Value {
    let mut r = json!({
        "operations": *mostly(g, OPERATIONS),
        "apiGroups": *mostly(g, GROUPS),
        "apiVersions": *mostly(g, VERSIONS),
        "resources": *g.pick(RESOURCES),
    });
    let scope = pick_value(
        g,
        &[
            Value::Null,
            json!("*"),
            json!("Namespaced"),
            json!("Cluster"),
            json!("Global"),
        ],
    );
    set(&mut r, "scope", scope);
    r
}

/// matchConditions people write, and get wrong.
const EXPRESSIONS: &[&str] = &[
    "true",
    "object.metadata.name != 'skip'",
    "request.operation == 'CREATE'",
    "has(object.metadata.labels) && 'team' in object.metadata.labels",
    "!(request.namespace in ['kube-system'])",
    "object == null || object.metadata.name.startsWith('a')",
    "oldObject == null",
    "request.resource.resource == 'configmaps'",
    "authorizer.requestResource.check('get').allowed()",
    "1 +",
    "'not a bool'",
    "params.x == 1",
    "",
    "object.metadata.labels.team == 'a'",
];

fn match_conditions(g: &mut Gen) -> Value {
    let n = 1 + g.below(3);
    Value::Array(
        (0..n)
            .map(|i| {
                let name = *mostly(
                    g,
                    &["", "a.example.com/x", "Bad Name", "a/b/c", "dup", "-x"],
                );
                let name = if name.is_empty() {
                    format!("c{i}")
                } else {
                    name.to_owned()
                };
                json!({"name": name, "expression": *g.pick(EXPRESSIONS)})
            })
            .collect(),
    )
}

fn client_config(g: &mut Gen) -> Value {
    let url = json!(*mostly(
        g,
        &[
            "https://10.0.0.1:8443/hook",
            "https://hook.example.com/validate",
            "http://hook.example.com",
            "https://hook.example.com/?x=1",
            "https://user@hook.example.com/",
            "https://hook.example.com/#frag",
            "hook.example.com",
            "",
            "https://[::1]:8443",
        ]
    ));
    let mut service = json!({"namespace": *mostly(g, &["cert-manager", "", "Bad_NS"]),
        "name": *mostly(g, &["webhook", "", "Web.Hook"])});
    let path = pick_value(
        g,
        &[
            Value::Null,
            json!("/validate"),
            json!("validate"),
            json!("/a//b"),
            json!(""),
            json!("/a/../b"),
        ],
    );
    set(&mut service, "path", path);
    let port = pick_value(g, &[Value::Null, json!(443), json!(0), json!(70000)]);
    set(&mut service, "port", port);
    let mut c = match g.below(8) {
        0..=3 => json!({"service": service}),
        4..=5 => json!({"url": url}),
        6 => json!({}),
        _ => json!({"url": url, "service": service}),
    };
    if g.chance(1, 2) {
        c["caBundle"] = json!(*g.pick(&["", "Y2E="]));
    }
    c
}

fn webhook(g: &mut Gen, mutating: bool) -> Value {
    let mut h = json!({
        "name": *mostly(g, &["hook.example.com", "nodots", "Hook.Example.com", "", "x_y.example.com", "a.b"]),
        "clientConfig": client_config(g),
    });
    let rules = (0..g.below(3)).map(|_| rule(g)).collect::<Vec<_>>();
    if !rules.is_empty() || g.chance(1, 2) {
        h["rules"] = json!(rules);
    }
    let v = pick_value(
        g,
        &[
            json!(["v1"]),
            Value::Null,
            json!(["v1beta1"]),
            json!([]),
            json!(["v2"]),
            json!(["v1", "v1"]),
            json!(["v1", "v1beta1"]),
        ],
    );
    set(&mut h, "admissionReviewVersions", v);
    let v = pick_value(
        g,
        &[
            json!("None"),
            Value::Null,
            json!("NoneOnDryRun"),
            json!("Some"),
            json!("Unknown"),
            json!(""),
        ],
    );
    set(&mut h, "sideEffects", v);
    for (key, choices) in [
        (
            "failurePolicy",
            [Value::Null, json!("Fail"), json!("Ignore"), json!("Maybe")],
        ),
        (
            "matchPolicy",
            [Value::Null, json!("Exact"), json!("Equivalent"), json!("X")],
        ),
        (
            "timeoutSeconds",
            [Value::Null, json!(30), json!(0), json!(31)],
        ),
    ] {
        let v = pick_value(g, &choices);
        set(&mut h, key, v);
    }
    if mutating {
        let v = pick_value(
            g,
            &[
                Value::Null,
                json!("IfNeeded"),
                json!("Never"),
                json!("Sometimes"),
            ],
        );
        set(&mut h, "reinvocationPolicy", v);
    }
    if g.chance(1, 4) {
        h["namespaceSelector"] = selector(g);
    }
    if g.chance(1, 4) {
        h["objectSelector"] = selector(g);
    }
    if g.chance(1, 3) {
        h["matchConditions"] = match_conditions(g);
    }
    h
}

fn configuration(g: &mut Gen, mutating: bool) -> Value {
    let kind = if mutating {
        "MutatingWebhookConfiguration"
    } else {
        "ValidatingWebhookConfiguration"
    };
    let n = *mostly(g, &[1, 2, 0, 3]);
    let mut hooks: Vec<Value> = (0..n).map(|_| webhook(g, mutating)).collect();
    if hooks.len() > 1 && g.chance(1, 3) {
        // Duplicate names are refused on create, tolerated on an update of
        // a configuration that already had them.
        hooks[1]["name"] = hooks[0]["name"].clone();
    }
    json!({
        "apiVersion": format!("{GROUP}/v1"),
        "kind": kind,
        "metadata": {"name": *mostly(g, &["cert-manager-webhook", "Bad_Name"])},
        "webhooks": hooks,
    })
}

/// A client's update of a stored configuration.
fn mutate(g: &mut Gen, mutating: bool, old: &Value) -> Value {
    let mut new = old.clone();
    let hooks = new["webhooks"].as_array().map_or(0, Vec::len) as u64;
    match g.below(6) {
        0 => {
            if let Some(list) = new["webhooks"].as_array_mut() {
                list.push(webhook(g, mutating));
            }
        }
        _ if hooks == 0 => new["metadata"]["labels"] = json!({"app": "x"}),
        1 => new["webhooks"][g.below(hooks) as usize] = webhook(g, mutating),
        2 => {
            let i = g.below(hooks) as usize;
            new["webhooks"][i]["matchConditions"] = match_conditions(g);
        }
        3 => {
            let i = g.below(hooks) as usize;
            new["webhooks"][i]["sideEffects"] = json!(*g.pick(&["None", "Some", "Unknown"]));
        }
        4 => {
            let i = g.below(hooks) as usize;
            new["webhooks"][i]["admissionReviewVersions"] =
                json!(*g.pick(&[&["v1"][..], &["v2"], &["v1beta1", "v2"]]));
        }
        _ => new["metadata"]["labels"] = json!({"app": "x"}),
    }
    new
}

/// One validation case: a configuration created, or updated from one
/// kubemu stored (whatever the old one broke; upstream relaxes some rules
/// on updates of configurations that already broke them).
pub fn admission_case(oracle: &mut Oracle, seed: u64) -> CaseResult {
    let mut g = Gen::new(seed);
    // One case in three is a ValidatingAdmissionPolicy or its binding
    // (ADR 0040: stored, never enforced).
    let policy = g.chance(1, 3).then(|| g.chance(1, 2));
    let mutating = policy.is_none() && g.chance(1, 2);
    let plural = match policy {
        Some(false) => "validatingadmissionpolicies",
        Some(true) => "validatingadmissionpolicybindings",
        None if mutating => "mutatingwebhookconfigurations",
        None => "validatingwebhookconfigurations",
    };
    let r = kubemu_api_types::resource(GROUP, "v1", plural).expect("served");
    let obj = match policy {
        Some(binding) => admission_policy(&mut g, binding),
        None => configuration(&mut g, mutating),
    };
    let update = g.chance(1, 3);
    let (sent, old, theirs, causes) = if update {
        let mut old = obj.clone();
        old["metadata"]["name"] = json!("cert-manager-webhook");
        kubemu_validation::default(r.group, r.kind, &mut old);
        old["metadata"]["uid"] = json!("00000000-0000-4000-8000-000000000000");
        old["metadata"]["creationTimestamp"] = json!("1970-01-01T00:00:01Z");
        old["metadata"]["resourceVersion"] = json!("1");
        old["metadata"]["generation"] = json!(1);
        let new = match policy {
            Some(binding) => mutate_policy(&mut g, binding, &old),
            None => mutate(&mut g, mutating, &old),
        };
        let theirs = match oracle.call("validate", json!({"object": new, "old": old}))? {
            Ok(v) => sorted_causes(&v),
            Err(e) => {
                return Ok(Err(format!(
                    "validate update: oracle error {e}\n  object: {new}\n  old: {old}"
                )));
            }
        };
        let mut ours = new.clone();
        kubemu_validation::default(r.group, r.kind, &mut ours);
        kubemu_api::strategy::prepare_for_update(r, &mut ours, &old, None);
        let causes = kubemu_validation::validate_update(r, &ours, &old);
        (new, Some(old), theirs, causes)
    } else {
        let theirs = match oracle.call("validate", json!({"object": obj}))? {
            Ok(v) => sorted_causes(&v),
            Err(e) => return Ok(Err(format!("validate: oracle error {e}\n  object: {obj}"))),
        };
        let mut o = obj.clone();
        kubemu_validation::default(r.group, r.kind, &mut o);
        o["metadata"]["uid"] = json!("00000000-0000-4000-8000-000000000000");
        kubemu_api::strategy::prepare_for_create(r, &mut o);
        let causes = kubemu_validation::validate(r, &o);
        (obj, None, theirs, causes)
    };
    let mut ours: Vec<(String, String, String)> = causes
        .into_iter()
        .map(|c| (c.reason.to_owned(), c.field, c.message))
        .collect();
    ours.sort();
    // CEL compile errors are cel-core's texts, not cel-go's (issue
    // #37): compare that a condition's expression is refused, not why.
    let cel = |v: &mut Vec<(String, String, String)>| {
        for c in v.iter_mut() {
            if c.1.ends_with(".expression") && c.0 == "FieldValueInvalid" {
                c.2 = "<compile error>".into();
            }
        }
        v.sort();
    };
    // The oracle runs without a resource resolver, which makes every
    // well-formed paramRef Forbidden; kubemu does not authorize it.
    let mut theirs: Vec<_> = theirs
        .into_iter()
        .filter(|c| !(c.0 == "FieldValueForbidden" && c.1 == "spec.paramRef"))
        .collect();
    cel(&mut ours);
    cel(&mut theirs);
    Ok(if ours == theirs {
        Ok(!ours.is_empty())
    } else {
        let only = |a: &[(String, String, String)], b: &[(String, String, String)]| {
            a.iter()
                .filter(|x| !b.contains(x))
                .map(|x| format!("\n      {x:?}"))
                .collect::<String>()
        };
        Err(format!(
            "validate {}{} mismatch\n  object: {sent}{}\n  only kubemu:{}\n  only oracle:{}",
            r.kind,
            if update { " update" } else { "" },
            old.map(|o| format!("\n  old: {o}")).unwrap_or_default(),
            only(&ours, &theirs),
            only(&theirs, &ours)
        ))
    })
}

/// Valid CEL only: kubemu does not compile policy expressions (they are
/// never evaluated), so an invalid one is accepted where upstream refuses
/// it; listed in `UNPORTED`.
const POLICY_EXPRESSIONS: &[&str] = &[
    "true",
    "object.metadata.name != 'x'",
    "  ",
    "",
    "oldObject == null || object.spec == oldObject.spec",
];

fn named_rule(g: &mut Gen) -> Value {
    let mut r = rule(g);
    if g.chance(1, 3) {
        r["resourceNames"] = json!(*g.pick(&[&["a"][..], &["a", "a"], &["a/b"], &[".."], &[]]));
    }
    r
}

fn match_resources(g: &mut Gen) -> Value {
    let mut m = json!({});
    let rules: Vec<Value> = (0..*mostly(g, &[1, 0, 2])).map(|_| named_rule(g)).collect();
    if !rules.is_empty() || g.chance(1, 2) {
        m["resourceRules"] = json!(rules);
    }
    if g.chance(1, 4) {
        m["excludeResourceRules"] = json!([named_rule(g)]);
    }
    let v = pick_value(
        g,
        &[Value::Null, json!("Exact"), json!("Equivalent"), json!("X")],
    );
    set(&mut m, "matchPolicy", v);
    for k in ["namespaceSelector", "objectSelector"] {
        if g.chance(1, 4) {
            m[k] = selector(g);
        }
    }
    m
}

fn admission_policy(g: &mut Gen, binding: bool) -> Value {
    let (kind, spec) = if binding {
        let mut spec = json!({
            "policyName": *mostly(g, &["safe-upgrades.gateway.networking.k8s.io", "", "Bad_Name"]),
            "validationActions": *mostly(g, &[&["Deny"][..], &[], &["Deny", "Warn"], &["Audit", "Audit"], &["Block"], &["Warn", "Audit"]]),
        });
        if g.chance(1, 2) {
            spec["matchResources"] = match_resources(g);
        }
        if g.chance(1, 4) {
            let mut pr = json!({});
            let name = pick_value(g, &[json!("params"), Value::Null, json!("a/b")]);
            set(&mut pr, "name", name);
            if g.chance(1, 3) {
                pr["selector"] = selector(g);
            }
            let a = pick_value(
                g,
                &[json!("Deny"), json!("Allow"), Value::Null, json!("Maybe")],
            );
            set(&mut pr, "parameterNotFoundAction", a);
            spec["paramRef"] = pr;
        }
        ("ValidatingAdmissionPolicyBinding", spec)
    } else {
        let mut spec = json!({});
        let f = pick_value(
            g,
            &[Value::Null, json!("Fail"), json!("Ignore"), json!("Maybe")],
        );
        set(&mut spec, "failurePolicy", f);
        if g.chance(4, 5) {
            spec["matchConstraints"] = match_resources(g);
        }
        let n = *mostly(g, &[1, 0, 2]);
        let validations: Vec<Value> = (0..n)
            .map(|_| {
                let mut v = json!({"expression": *mostly(g, POLICY_EXPRESSIONS)});
                let m = pick_value(
                    g,
                    &[
                        Value::Null,
                        json!("denied"),
                        json!(" "),
                        json!("two\nlines"),
                    ],
                );
                set(&mut v, "message", m);
                let r = pick_value(
                    g,
                    &[
                        Value::Null,
                        json!("Invalid"),
                        json!("Forbidden"),
                        json!("Unauthorized"),
                    ],
                );
                set(&mut v, "reason", r);
                v
            })
            .collect();
        if !validations.is_empty() || g.chance(1, 2) {
            spec["validations"] = json!(validations);
        }
        if g.chance(1, 4) {
            let key = *g.pick(&["k", "Bad Key", "dup"]);
            let a = json!({"key": key, "valueExpression": *mostly(g, &["'v'", ""])});
            spec["auditAnnotations"] = if g.chance(1, 3) {
                json!([a, a])
            } else {
                json!([a])
            };
        }
        if g.chance(1, 4) {
            spec["variables"] = json!([{"name": *mostly(g, &["v", "", "1bad", "in", "a-b"]),
                "expression": *mostly(g, &["true", ""])}]);
        }
        if g.chance(1, 4) {
            spec["paramKind"] = json!({
                "apiVersion": *mostly(g, &["v1", "example.com/v1", "", "a/b/c", "Bad_Group/v1", "example.com/", "/"]),
                "kind": *mostly(g, &["ConfigMap", "", "Bad_Kind"]),
            });
        }
        if g.chance(1, 5) {
            spec["matchConditions"] = json!([{"name": *mostly(g, &["c", "", "Bad Name"]),
                "expression": *mostly(g, POLICY_EXPRESSIONS)}]);
        }
        ("ValidatingAdmissionPolicy", spec)
    };
    json!({
        "apiVersion": format!("{GROUP}/v1"),
        "kind": kind,
        "metadata": {"name": *mostly(g, &["safe-upgrades.gateway.networking.k8s.io", "Bad_Name"])},
        "spec": spec,
    })
}

fn mutate_policy(g: &mut Gen, binding: bool, old: &Value) -> Value {
    let mut new = old.clone();
    match g.below(3) {
        0 => new["spec"] = admission_policy(g, binding)["spec"].take(),
        1 => new["metadata"]["labels"] = json!({"app": "x"}),
        _ if binding => new["spec"]["validationActions"] = json!(["Warn"]),
        _ => new["spec"]["failurePolicy"] = json!(*g.pick(&["Ignore", "Never"])),
    }
    new
}

const HOOK: &str = "hook.example.com";

/// A valid webhook whose rules, selectors and matchConditions are drawn
/// from what matters to matching (the `admission` op covers invalid ones).
fn matching_hook(g: &mut Gen, target: (&str, &str)) -> Value {
    const OPS: &[&[&str]] = &[
        &["CREATE"],
        &["UPDATE"],
        &["DELETE"],
        &["*"],
        &["CREATE", "UPDATE"],
    ];
    const GROUPS: &[&[&str]] = &[
        &[""],
        &["*"],
        &["apps"],
        &["rbac.authorization.k8s.io"],
        &["", "apps"],
    ];
    const VERSIONS: &[&[&str]] = &[&["v1"], &["*"], &["v2"]];
    const RESOURCES: &[&[&str]] = &[
        &["configmaps"],
        &["*"],
        &["*/*"],
        &["namespaces"],
        &["clusterroles"],
        &["deployments/scale"],
        &["deployments"],
        &["deployments/*"],
        &["*/scale"],
        &["configmaps", "namespaces"],
        &["secrets"],
    ];
    const EXPRS: &[&str] = &[
        "true",
        "object.metadata.name != 'skip'",
        "request.operation == 'CREATE'",
        "has(object.metadata.labels) && 'team' in object.metadata.labels",
        "!(request.namespace in ['kube-system'])",
        "object == null || object.metadata.name.startsWith('a')",
        "oldObject == null",
        "request.resource.resource == 'configmaps'",
        "request.subResource == 'scale'",
        "authorizer.requestResource.check('get').allowed()",
        // Errors at runtime when the label (or object) is missing.
        "object.metadata.labels.team == 'a'",
        "oldObject.metadata.name == 'a'",
    ];
    const SELECTORS: &[&str] = &[
        r#"{"matchLabels": {"team": "a"}}"#,
        r#"{"matchLabels": {"team": "b", "env": "prod"}}"#,
        r#"{"matchExpressions": [{"key": "env", "operator": "In", "values": ["prod"]}]}"#,
        r#"{"matchExpressions": [{"key": "env", "operator": "NotIn", "values": ["dev"]}]}"#,
        r#"{"matchExpressions": [{"key": "team", "operator": "Exists"}]}"#,
        r#"{"matchExpressions": [{"key": "team", "operator": "DoesNotExist"}]}"#,
        r#"{"matchExpressions": [{"key": "kubernetes.io/metadata.name", "operator": "NotIn", "values": ["kube-system", "ns"]}]}"#,
    ];
    let mut rules: Vec<Value> = (0..1 + g.below(2))
        .map(|_| {
            json!({
                "operations": *g.pick(OPS),
                "apiGroups": *g.pick(GROUPS),
                "apiVersions": *mostly(g, VERSIONS),
                "resources": *g.pick(RESOURCES),
                "scope": *mostly(g, &["*", "Namespaced", "Cluster"]),
            })
        })
        .collect();
    if g.chance(1, 2) {
        // Aimed at the request's resource, so that the rest decides.
        rules[0]["apiGroups"] = json!([target.0]);
        rules[0]["resources"] = json!([target.1]);
    }
    let mut h = json!({
        "name": HOOK,
        "clientConfig": {"url": "https://10.0.0.1:8443/hook"},
        "admissionReviewVersions": ["v1"],
        "sideEffects": "None",
        "failurePolicy": *g.pick(&["Fail", "Ignore"]),
        "rules": rules,
    });
    for key in ["namespaceSelector", "objectSelector"] {
        if g.chance(1, 3) {
            h[key] = serde_json::from_str(g.pick(SELECTORS)).expect("valid JSON");
        }
    }
    if g.chance(1, 2) {
        let n = 1 + g.below(2);
        h["matchConditions"] = (0..n)
            .map(|i| json!({"name": format!("c{i}"), "expression": *g.pick(EXPRS)}))
            .collect();
    }
    h
}

fn labels(g: &mut Gen) -> Value {
    let mut l = serde_json::Map::new();
    if g.chance(1, 2) {
        l.insert("team".into(), json!(*g.pick(&["a", "b"])));
    }
    if g.chance(1, 2) {
        l.insert("env".into(), json!(*g.pick(&["prod", "dev"])));
    }
    Value::Object(l)
}

/// One request kubemu admits, as the oracle's `webhook-match` sees it.
struct Request {
    req: HttpRequest,
    op: &'static str,
    gvk: (&'static str, &'static str, &'static str),
    resource: &'static str,
    subresource: &'static str,
    namespace: String,
    name: String,
    object: Value,
    old: Value,
}

/// One matching case: a namespace and objects stored, one webhook
/// configured, then one request; kubemu calls the webhook (its first
/// suspension names it), skips it, or refuses the request, and the
/// oracle's `ShouldCallHook` must say the same.
pub fn webhook_match_case(oracle: &mut Oracle, seed: u64) -> CaseResult {
    BASE.with_borrow_mut(|base| {
        // A new cluster costs ~20 ms (its keys, bootstrap RBAC); a fork of
        // a pristine one is O(1). The base is rebuilt now and then so the
        // forks do not pile up. Matching draws nothing from the rng, so a
        // case replays alone with the same answer.
        let fresh = base.as_ref().is_none_or(|(_, n)| *n >= 256);
        if fresh {
            let (env, _) = kubemu_env_real::real_env(Some(seed));
            let mut api = Api::new(env);
            api.add_cluster("base");
            *base = Some((api, 0));
        }
        let (api, n) = base.as_mut().expect("set above");
        *n += 1;
        let cluster = format!("c{n}");
        api.fork_cluster("base", &cluster).expect("fresh name");
        match_case(oracle, seed, api, &cluster)
    })
}

thread_local! {
    static BASE: std::cell::RefCell<Option<(Api, u32)>> = const { std::cell::RefCell::new(None) };
}

fn match_case(oracle: &mut Oracle, seed: u64, api: &mut Api, cl: &str) -> CaseResult {
    let mut g = Gen::new(seed);
    let call = |api: &mut Api, req: &HttpRequest| -> Result<Value, String> {
        let r = api.handle(cl, req).response();
        let v = r.value().unwrap_or(Value::Null);
        if r.status >= 300 {
            return Err(format!(
                "setup {} {}: {} {v}",
                req.method, req.path, r.status
            ));
        }
        Ok(v)
    };
    let ns_labels = labels(&mut g);
    let cm_labels = labels(&mut g);
    let setup = [
        (
            "/api/v1/namespaces",
            json!({"metadata": {"name": "ns", "labels": ns_labels}}),
        ),
        (
            "/api/v1/namespaces/ns/configmaps",
            json!({"metadata": {"name": *g.pick(&["a", "skip"]), "labels": cm_labels}, "data": {"k": "v"}}),
        ),
        (
            "/apis/apps/v1/namespaces/ns/deployments",
            json!({"metadata": {"name": "web", "labels": labels(&mut g)},
            "spec": {"selector": {"matchLabels": {"app": "web"}}, "template": {"metadata": {"labels": {"app": "web"}},
            "spec": {"containers": [{"name": "c", "image": "nginx"}]}}}}),
        ),
        (
            "/apis/rbac.authorization.k8s.io/v1/clusterroles",
            json!({"metadata": {"name": "r", "labels": labels(&mut g)}}),
        ),
    ];
    let mut stored = Vec::new();
    for (path, body) in setup {
        match call(api, &HttpRequest::new("POST", path).json(&body)) {
            Ok(v) => stored.push(v),
            Err(e) => return Ok(Err(e)),
        }
    }
    let cm_name = stored[1]["metadata"]["name"]
        .as_str()
        .unwrap_or("a")
        .to_owned();
    let kind = g.below(8);
    let target = match kind {
        0..=2 => ("", "configmaps"),
        3..=5 => ("", "namespaces"),
        6 => ("rbac.authorization.k8s.io", "clusterroles"),
        _ => ("apps", "deployments/scale"),
    };
    let hook = matching_hook(&mut g, target);
    let config = json!({"apiVersion": format!("{GROUP}/v1"), "kind": "MutatingWebhookConfiguration",
        "metadata": {"name": "m"}, "webhooks": [hook]});
    let path = format!("/apis/{GROUP}/v1/mutatingwebhookconfigurations");
    let r = api
        .handle(cl, &HttpRequest::new("POST", &path).json(&config))
        .response();
    if r.status != 201 {
        // Refused (a selector or condition kubemu and upstream both refuse,
        // checked by the `admission` op): nothing to match.
        return Ok(Ok(false));
    }
    let hook = r.value().unwrap_or(Value::Null)["webhooks"][0].clone();

    let new_labels = labels(&mut g);
    let mut name = (*g.pick(&["a", "skip", "b"])).to_owned();
    if name == cm_name {
        // Not the stored ConfigMap's: a create would be a 409.
        name.push('1');
    }
    let cms = "/api/v1/namespaces/ns/configmaps";
    let cm = |name: &str, labels: &Value| {
        json!({"apiVersion": "v1", "kind": "ConfigMap",
        "metadata": {"name": name, "namespace": "ns", "labels": labels}, "data": {"k": "v"}})
    };
    let ns_obj = |name: &str, labels: &Value| {
        json!({"apiVersion": "v1", "kind": "Namespace",
        "metadata": {"name": name, "labels": labels}})
    };
    let cm_kind = ("", "v1", "ConfigMap");
    let ns_kind = ("", "v1", "Namespace");
    let request = match kind {
        0 => {
            let o = cm(&name, &new_labels);
            Request {
                req: HttpRequest::new("POST", cms).json(&o),
                op: "CREATE",
                gvk: cm_kind,
                resource: "configmaps",
                subresource: "",
                namespace: "ns".into(),
                name,
                object: o,
                old: Value::Null,
            }
        }
        1 => {
            let o = cm(&cm_name, &new_labels);
            Request {
                req: HttpRequest::new("PUT", &format!("{cms}/{cm_name}")).json(&o),
                op: "UPDATE",
                gvk: cm_kind,
                resource: "configmaps",
                subresource: "",
                namespace: "ns".into(),
                name: cm_name,
                object: o,
                old: stored[1].clone(),
            }
        }
        2 => Request {
            req: HttpRequest::new("DELETE", &format!("{cms}/{cm_name}")),
            op: "DELETE",
            gvk: cm_kind,
            resource: "configmaps",
            subresource: "",
            namespace: "ns".into(),
            name: cm_name,
            object: Value::Null,
            old: stored[1].clone(),
        },
        3 => {
            let o = ns_obj(&name, &new_labels);
            Request {
                req: HttpRequest::new("POST", "/api/v1/namespaces").json(&o),
                op: "CREATE",
                gvk: ns_kind,
                resource: "namespaces",
                subresource: "",
                namespace: name.clone(),
                name,
                object: o,
                old: Value::Null,
            }
        }
        4 => {
            let o = ns_obj("ns", &new_labels);
            Request {
                req: HttpRequest::new("PUT", "/api/v1/namespaces/ns").json(&o),
                op: "UPDATE",
                gvk: ns_kind,
                resource: "namespaces",
                subresource: "",
                namespace: "ns".into(),
                name: "ns".into(),
                object: o,
                old: stored[0].clone(),
            }
        }
        5 => Request {
            req: HttpRequest::new("DELETE", "/api/v1/namespaces/ns"),
            op: "DELETE",
            gvk: ns_kind,
            resource: "namespaces",
            subresource: "",
            namespace: "ns".into(),
            name: "ns".into(),
            object: Value::Null,
            old: stored[0].clone(),
        },
        6 => {
            let o = json!({"apiVersion": "rbac.authorization.k8s.io/v1", "kind": "ClusterRole",
                "metadata": {"name": name, "labels": new_labels}});
            Request {
                req: HttpRequest::new("POST", "/apis/rbac.authorization.k8s.io/v1/clusterroles")
                    .json(&o),
                op: "CREATE",
                gvk: ("rbac.authorization.k8s.io", "v1", "ClusterRole"),
                resource: "clusterroles",
                subresource: "",
                namespace: String::new(),
                name,
                object: o,
                old: Value::Null,
            }
        }
        _ => {
            let d = &stored[2];
            let scale = |replicas: u64| {
                json!({"apiVersion": "autoscaling/v1", "kind": "Scale",
                "metadata": {"name": "web", "namespace": "ns", "uid": d["metadata"]["uid"],
                    "resourceVersion": d["metadata"]["resourceVersion"],
                    "creationTimestamp": d["metadata"]["creationTimestamp"]},
                "spec": {"replicas": replicas}, "status": {"replicas": 0, "selector": "app=web"}})
            };
            let o = scale(3);
            Request {
                req: HttpRequest::new("PUT", "/apis/apps/v1/namespaces/ns/deployments/web/scale")
                    .json(&o),
                op: "UPDATE",
                gvk: ("autoscaling", "v1", "Scale"),
                resource: "deployments",
                subresource: "scale",
                namespace: "ns".into(),
                name: "web".into(),
                object: o,
                old: scale(1),
            }
        }
    };
    // The request's object as decoded and defaulted (a Namespace gains its
    // kubernetes.io/metadata.name label).
    let mut object = request.object.clone();
    if !object.is_null() && request.gvk.2 != "Scale" {
        kubemu_validation::default(request.gvk.0, request.gvk.2, &mut object);
    }
    let namespaces: Vec<Value> = std::iter::once(stored[0].clone()).collect();
    let (group, version) = if request.resource == "deployments" {
        ("apps", "v1")
    } else {
        (request.gvk.0, request.gvk.1)
    };
    let payload = json!({
        "webhook": hook, "operation": request.op,
        "group": group, "version": version, "kind": request.gvk.2,
        "resource": request.resource, "subresource": request.subresource,
        "namespace": request.namespace, "name": request.name,
        "object": object, "oldObject": request.old, "namespaces": namespaces,
    });
    let theirs = match oracle.call("webhook-match", payload.clone())? {
        Ok(v) => v,
        Err(e) => {
            return Ok(Err(format!(
                "webhook-match: oracle error {e}\n  payload: {payload}"
            )));
        }
    };
    let ours = match api.handle(cl, &request.req) {
        Reply::Admission(p) => json!({"call": p.calls.iter().any(|c| c.webhook == HOOK)}),
        reply => {
            let r = reply.response();
            if r.status < 300 {
                json!({"call": false})
            } else {
                json!({"code": r.status, "message": r.value().unwrap_or(Value::Null)["message"]})
            }
        }
    };
    // Error texts of failed conditions are cel-core's (issue #37).
    let strip = |v: &Value| json!({"call": v["call"], "code": v["code"]});
    Ok(if strip(&ours) == strip(&theirs) {
        Ok(ours["call"] == true)
    } else {
        Err(format!(
            "webhook-match {} {} mismatch\n  payload: {payload}\n  kubemu: {ours}\n  oracle: {theirs}",
            request.op, request.resource
        ))
    })
}
