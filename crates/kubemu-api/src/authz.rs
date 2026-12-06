//! Authorization (ADR 0036): upstream's RBAC authorizer
//! (`plugin/pkg/auth/authorizer/rbac`, `pkg/registry/rbac/validation`'s
//! rule resolver, `pkg/apis/rbac/v1`'s evaluation helpers, v1.37.3), behind
//! kube-apiserver's privileged-group authorizer for `system:masters`. Roles
//! and bindings are read from the cluster's store on every decision, as
//! upstream reads them from its informers.

use kubemu_store::{ClusterStore, ObjectKey};
use serde_json::{Value, json};

use crate::Obj;
use crate::status::ApiError;
use crate::token::User;

/// How requests are authorized (ADR 0036).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mode {
    /// `system:masters`, then RBAC, as kind's `--authorization-mode`.
    #[default]
    Rbac,
    /// Everything is allowed (ADR 0027's behaviour), said loudly.
    AllowAll,
}

/// The reason every decision gives under [`Mode::AllowAll`].
pub const ALLOW_ALL: &str = "kubemu does not enforce authorization (--authorization allow-all)";

/// What a request asks to do, as upstream's `authorizer.Attributes`.
#[derive(Clone, Debug, Default)]
pub struct Attributes {
    pub verb: String,
    /// `None` for a non-resource request.
    pub resource: Option<ResourceAttributes>,
    /// A non-resource request's path.
    pub path: String,
}

#[derive(Clone, Debug, Default)]
pub struct ResourceAttributes {
    pub namespace: String,
    pub group: String,
    pub resource: String,
    pub subresource: String,
    pub name: String,
}

impl Attributes {
    pub fn namespace(&self) -> &str {
        self.resource.as_ref().map_or("", |r| r.namespace.as_str())
    }

    /// Upstream's `Forbidden` status for a denied request
    /// (`responsewriters.forbiddenMessage` wrapped in `NewForbidden`).
    pub fn forbidden(&self, user: &str, reason: &str) -> ApiError {
        let empty = ResourceAttributes::default();
        let r = self.resource.as_ref().unwrap_or(&empty);
        let msg = if self.resource.is_none() {
            format!("User {user:?} cannot {} path {:?}", self.verb, self.path)
        } else {
            let mut res = r.resource.clone();
            if !r.subresource.is_empty() {
                res = format!("{res}/{}", r.subresource);
            }
            let scope = if r.namespace.is_empty() {
                "at the cluster scope".to_owned()
            } else {
                format!("in the namespace {:?}", r.namespace)
            };
            format!(
                "User {user:?} cannot {} resource {res:?} in API group {:?} {scope}",
                self.verb, r.group
            )
        };
        // `responsewriters.ForbiddenStatusError`'s sanitizer.
        let msg = msg
            .replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;");
        let msg = if reason.is_empty() {
            msg
        } else {
            format!("{msg}: {reason}")
        };
        forbidden(&r.group, &r.resource, &r.name, &msg)
    }
}

/// `apierrors.NewForbidden` of a group, resource and name (all empty for a
/// non-resource request).
pub fn forbidden(group: &str, resource: &str, name: &str, err: &str) -> ApiError {
    let gr = if group.is_empty() {
        resource.to_owned()
    } else {
        format!("{resource}.{group}")
    };
    let message = if gr.is_empty() {
        format!("forbidden: {err}")
    } else if name.is_empty() {
        format!("{gr} is forbidden: {err}")
    } else {
        format!("{gr} {name:?} is forbidden: {err}")
    };
    let mut e = ApiError::new(403, "Forbidden", message);
    e.details = Some(Box::new(crate::status::Details {
        name: name.to_owned(),
        group: group.to_owned(),
        kind: resource.to_owned(),
        ..Default::default()
    }));
    e
}

/// An authorization decision: allowed or not, and upstream's reason.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Decision {
    pub allowed: bool,
    pub reason: String,
}

/// Decides `attrs` for `user` against the cluster's RBAC objects.
pub fn authorize(mode: Mode, cs: &ClusterStore<Obj>, user: &User, attrs: &Attributes) -> Decision {
    if mode == Mode::AllowAll {
        return Decision {
            allowed: true,
            reason: ALLOW_ALL.to_owned(),
        };
    }
    if user.groups.iter().any(|g| g == "system:masters") {
        return Decision {
            allowed: true,
            reason: String::new(),
        };
    }
    let mut errors = Vec::new();
    let mut reason = None;
    visit_rules(
        cs,
        user,
        attrs.namespace(),
        &mut |source, rule| match rule {
            Ok(rule) if rule_allows(attrs, rule) => {
                reason = Some(format!("RBAC: allowed by {source}"));
                false
            }
            Ok(_) => true,
            Err(e) => {
                errors.push(e);
                true
            }
        },
    );
    match reason {
        Some(reason) => Decision {
            allowed: true,
            reason,
        },
        None => Decision {
            allowed: false,
            // kube-apiserver's union names the authorizer of a denial's
            // reason (`--authorization-mode` RBAC is `rbac`).
            reason: if errors.is_empty() {
                String::new()
            } else {
                format!("rbac: RBAC: {}", aggregate(&errors))
            },
        },
    }
}

/// The rules `user` holds in `namespace` (cluster-wide ones included), as
/// upstream's `RulesFor`, with the errors met resolving role references.
pub fn rules_for(
    cs: &ClusterStore<Obj>,
    user: &User,
    namespace: &str,
) -> (Vec<Value>, Vec<String>) {
    let mut rules = Vec::new();
    let mut errors = Vec::new();
    visit_rules(cs, user, namespace, &mut |_, rule| {
        match rule {
            Ok(r) => rules.push(r.clone()),
            Err(e) => errors.push(e),
        }
        true
    });
    (rules, errors)
}

/// `utilerrors.NewAggregate(...).Error()`: repeated messages once, in
/// brackets when more than one is left.
pub fn aggregate(errors: &[String]) -> String {
    let mut seen: Vec<&str> = Vec::new();
    for e in errors {
        if !seen.contains(&e.as_str()) {
            seen.push(e);
        }
    }
    match seen.as_slice() {
        [one] => (*one).to_owned(),
        _ => format!("[{}]", seen.join(", ")),
    }
}

const RBAC: &str = "rbac.authorization.k8s.io";

fn list<'a>(cs: &'a ClusterStore<Obj>, resource: &str, ns: Option<&str>) -> Vec<&'a Value> {
    cs.list(&format!("{resource}.{RBAC}"), ns)
        .0
        .into_iter()
        .map(|(_, o)| &*o.value)
        .collect()
}

fn strs(v: &Value) -> impl Iterator<Item = &str> {
    v.as_array().into_iter().flatten().filter_map(Value::as_str)
}

/// `VisitRulesFor`: every ClusterRoleBinding, then the namespace's
/// RoleBindings, in name order; `visit` returns false to stop. The source
/// is upstream's binding describer.
fn visit_rules(
    cs: &ClusterStore<Obj>,
    user: &User,
    namespace: &str,
    visit: &mut dyn FnMut(&str, Result<&Value, String>) -> bool,
) {
    let mut scopes = vec![(list(cs, "clusterrolebindings", None), "")];
    if !namespace.is_empty() {
        scopes.push((list(cs, "rolebindings", Some(namespace)), namespace));
    }
    for (bindings, ns) in scopes {
        for b in bindings {
            let Some(subject) = applies_to(user, &b["subjects"], ns) else {
                continue;
            };
            let rules = match role_rules(cs, &b["roleRef"], ns) {
                Ok(r) => r,
                Err(e) => {
                    if !visit("", Err(e)) {
                        return;
                    }
                    continue;
                }
            };
            let name = b["metadata"]["name"].as_str().unwrap_or("");
            let source = format!(
                "{} {:?} of {} {:?} to {}",
                if ns.is_empty() {
                    "ClusterRoleBinding"
                } else {
                    "RoleBinding"
                },
                if ns.is_empty() {
                    name.to_owned()
                } else {
                    format!("{name}/{ns}")
                },
                b["roleRef"]["kind"].as_str().unwrap_or(""),
                b["roleRef"]["name"].as_str().unwrap_or(""),
                describe_subject(subject, ns),
            );
            for rule in rules.as_array().into_iter().flatten() {
                if !visit(&source, Ok(rule)) {
                    return;
                }
            }
        }
    }
}

/// `GetRoleReferenceRules`, with the listers' not-found errors.
fn role_rules<'a>(
    cs: &'a ClusterStore<Obj>,
    role_ref: &Value,
    ns: &str,
) -> Result<&'a Value, String> {
    let name = role_ref["name"].as_str().unwrap_or("");
    let (resource, kind, ns) = match role_ref["kind"].as_str().unwrap_or("") {
        "Role" => ("roles", "role", ns),
        "ClusterRole" => ("clusterroles", "clusterrole", ""),
        other => return Err(format!("unsupported role reference kind: {other:?}")),
    };
    cs.get(&ObjectKey::new(format!("{resource}.{RBAC}"), ns, name))
        .map(|o| &o.value["rules"])
        .ok_or_else(|| format!("{kind}.{RBAC} {name:?} not found"))
}

fn applies_to<'a>(user: &User, subjects: &'a Value, ns: &str) -> Option<&'a Value> {
    subjects
        .as_array()?
        .iter()
        .find(|s| applies_to_user(user, s, ns))
}

fn applies_to_user(user: &User, subject: &Value, ns: &str) -> bool {
    let name = subject["name"].as_str().unwrap_or("");
    match subject["kind"].as_str().unwrap_or("") {
        "User" => user.name == name,
        "Group" => user.groups.iter().any(|g| g == name),
        "ServiceAccount" => {
            let sa_ns = subject["namespace"]
                .as_str()
                .filter(|n| !n.is_empty())
                .unwrap_or(ns);
            !sa_ns.is_empty() && user.name == format!("system:serviceaccount:{sa_ns}:{name}")
        }
        _ => false,
    }
}

fn describe_subject(s: &Value, binding_ns: &str) -> String {
    let kind = s["kind"].as_str().unwrap_or("");
    let name = s["name"].as_str().unwrap_or("");
    if kind == "ServiceAccount" {
        let ns = s["namespace"]
            .as_str()
            .filter(|n| !n.is_empty())
            .unwrap_or(binding_ns);
        format!("{kind} {:?}", format!("{name}/{ns}"))
    } else {
        format!("{kind} {name:?}")
    }
}

/// `RuleAllows`.
pub fn rule_allows(attrs: &Attributes, rule: &Value) -> bool {
    let verb_matches = strs(&rule["verbs"]).any(|v| v == "*" || v == attrs.verb);
    match &attrs.resource {
        Some(r) => {
            let combined = if r.subresource.is_empty() {
                r.resource.clone()
            } else {
                format!("{}/{}", r.resource, r.subresource)
            };
            verb_matches
                && strs(&rule["apiGroups"]).any(|g| g == "*" || g == r.group)
                && strs(&rule["resources"]).any(|res| {
                    res == "*"
                        || res == combined
                        || (!r.subresource.is_empty()
                            && res.len() == r.subresource.len() + 2
                            && res.starts_with("*/")
                            && res.ends_with(&r.subresource))
                })
                && (rule["resourceNames"].as_array().is_none_or(Vec::is_empty)
                    || strs(&rule["resourceNames"]).any(|n| n == r.name))
        }
        None => {
            verb_matches
                && strs(&rule["nonResourceURLs"]).any(|u| {
                    u == "*"
                        || u == attrs.path
                        || (u.ends_with('*') && attrs.path.starts_with(u.trim_end_matches('*')))
                })
        }
    }
}

/// `SelfSubjectRulesReview`'s status: the privileged group's `*` rules,
/// then the RBAC rules split by kind, as upstream's union of authorizers.
pub fn rules_review(mode: Mode, cs: &ClusterStore<Obj>, user: &User, namespace: &str) -> Value {
    let star = || {
        (
            vec![json!({"verbs": ["*"], "apiGroups": ["*"], "resources": ["*"]})],
            vec![json!({"verbs": ["*"], "nonResourceURLs": ["*"]})],
        )
    };
    if mode == Mode::AllowAll {
        let (res, nonres) = star();
        return json!({
            "resourceRules": res,
            "nonResourceRules": nonres,
            "incomplete": false,
            "evaluationError": ALLOW_ALL,
        });
    }
    let (mut res, mut nonres) = if user.groups.iter().any(|g| g == "system:masters") {
        star()
    } else {
        (Vec::new(), Vec::new())
    };
    let (rules, errors) = rules_for(cs, user, namespace);
    for r in rules {
        let pick = |k: &str| {
            r.get(k)
                .filter(|v| v.as_array().is_some_and(|a| !a.is_empty()))
        };
        let verbs = r.get("verbs").cloned().unwrap_or_else(|| json!([]));
        if pick("resources").is_some() {
            let mut rr = json!({"verbs": verbs});
            for k in ["apiGroups", "resources", "resourceNames"] {
                if let Some(v) = pick(k) {
                    rr[k] = v.clone();
                }
            }
            res.push(rr);
        }
        if let Some(urls) = pick("nonResourceURLs") {
            nonres.push(json!({"verbs": verbs, "nonResourceURLs": urls}));
        }
    }
    let mut status = json!({"resourceRules": res, "nonResourceRules": nonres, "incomplete": false});
    if !errors.is_empty() {
        status["evaluationError"] = json!(aggregate(&errors));
    }
    status
}

/// A policy rule as `rbacv1.PolicyRule`, for coverage checks.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Rule {
    verbs: Vec<String>,
    groups: Vec<String>,
    resources: Vec<String>,
    names: Vec<String>,
    urls: Vec<String>,
}

impl Rule {
    fn from(v: &Value) -> Self {
        let f = |k: &str| strs(&v[k]).map(str::to_owned).collect();
        Self {
            verbs: f("verbs"),
            groups: f("apiGroups"),
            resources: f("resources"),
            names: f("resourceNames"),
            urls: f("nonResourceURLs"),
        }
    }

    /// `BreakdownRule`: one verb, group, resource and name each.
    fn breakdown(&self) -> Vec<Rule> {
        let one = |s: &String| vec![s.clone()];
        let mut out = Vec::new();
        for g in &self.groups {
            for r in &self.resources {
                for v in &self.verbs {
                    let base = Rule {
                        verbs: one(v),
                        groups: one(g),
                        resources: one(r),
                        ..Rule::default()
                    };
                    if self.names.is_empty() {
                        out.push(base);
                    } else {
                        for n in &self.names {
                            out.push(Rule {
                                names: one(n),
                                ..base.clone()
                            });
                        }
                    }
                }
            }
        }
        for u in &self.urls {
            for v in &self.verbs {
                out.push(Rule {
                    verbs: one(v),
                    urls: one(u),
                    ..Rule::default()
                });
            }
        }
        out
    }

    /// `ruleCovers`: whether this owner rule covers a broken-down rule.
    fn covers(&self, sub: &Rule) -> bool {
        let has = |set: &[String], e: &str| set.iter().any(|s| s == e);
        let has_all = |set: &[String], c: &[String]| c.iter().all(|e| has(set, e));
        let verbs = has(&self.verbs, "*") || has_all(&self.verbs, &sub.verbs);
        let groups = has(&self.groups, "*") || has_all(&self.groups, &sub.groups);
        let resources = has(&self.resources, "*")
            || has_all(&self.resources, &sub.resources)
            || sub.resources.iter().all(|path| {
                has(&self.resources, path)
                    || path
                        .split_once('/')
                        .is_some_and(|(_, s)| has(&self.resources, &format!("*/{s}")))
            });
        let urls = sub.urls.iter().all(|path| {
            self.urls.iter().any(|o| {
                o == path || (o.ends_with('*') && path.starts_with(o.trim_end_matches('*')))
            })
        });
        let names = if sub.names.is_empty() {
            self.names.is_empty()
        } else {
            self.names.is_empty() || has_all(&self.names, &sub.names)
        };
        verbs && groups && resources && names && urls
    }

    /// `rbacv1helpers.CompactString`.
    fn compact_string(&self) -> String {
        let mut parts = Vec::new();
        for (k, v) in [
            ("APIGroups", &self.groups),
            ("Resources", &self.resources),
            ("NonResourceURLs", &self.urls),
            ("ResourceNames", &self.names),
            ("Verbs", &self.verbs),
        ] {
            if !v.is_empty() {
                parts.push(format!("{k}:{}", go_quoted(v)));
            }
        }
        format!("{{{}}}", parts.join(", "))
    }
}

/// Go's `%q` of a `[]string`: `["a" "b"]`.
fn go_quoted(v: &[String]) -> String {
    let q: Vec<String> = v.iter().map(|s| format!("{s:?}")).collect();
    format!("[{}]", q.join(" "))
}

/// `Covers`: the broken-down servant rules no owner rule covers.
fn uncovered(owner: &[Rule], servant: &[Rule]) -> Vec<Rule> {
    servant
        .iter()
        .flat_map(Rule::breakdown)
        .filter(|sub| !owner.iter().any(|o| o.covers(sub)))
        .collect()
}

/// `CompactRules` then `CompactString`, sorted and deduplicated as the
/// `sets.String` upstream lists them from.
fn describe_missing(missing: Vec<Rule>) -> String {
    let mut simple: Vec<Rule> = Vec::new();
    let mut lines = std::collections::BTreeSet::new();
    for r in missing {
        let is_simple = r.names.len() <= 1
            && r.urls.is_empty()
            && r.groups.len() == 1
            && r.resources.len() == 1;
        if !is_simple {
            lines.insert(r.compact_string());
            continue;
        }
        match simple
            .iter_mut()
            .find(|s| s.groups == r.groups && s.resources == r.resources && s.names == r.names)
        {
            Some(s) => s.verbs.extend(r.verbs),
            None => simple.push(r),
        }
    }
    lines.extend(simple.iter().map(Rule::compact_string));
    lines.into_iter().collect::<Vec<_>>().join("\n")
}

/// `ConfirmNoEscalation`: `user` holds every rule in `rules` (policy
/// rules as JSON) in `namespace`; else upstream's error text.
pub fn confirm_no_escalation(
    cs: &ClusterStore<Obj>,
    user: &User,
    namespace: &str,
    rules: &[Value],
) -> Result<(), String> {
    let rules: Vec<Rule> = rules.iter().map(Rule::from).collect();
    let (owner, errors) = rules_for(cs, user, namespace);
    let owner: Vec<Rule> = owner.iter().map(Rule::from).collect();
    let missing = uncovered(&owner, &rules);
    if missing.is_empty() {
        return Ok(());
    }
    let mut msg = format!(
        "user {:?} (groups={}) is attempting to grant RBAC permissions not currently held:\n{}",
        user.name,
        go_quoted(&user.groups),
        describe_missing(missing)
    );
    if !errors.is_empty() {
        msg = format!("{msg}; resolution errors: [{}]", aggregate(&errors));
    }
    Err(msg)
}

/// Whether `new` differs from `old` only in the fields the garbage
/// collector writes (`IsOnlyMutatingGCFields`); managed fields and the
/// resourceVersion are left out of the comparison.
fn only_gc_fields(new: &Value, old: &Value) -> bool {
    let strip = |v: &Value| {
        let mut v = v.clone();
        if let Some(m) = v.get_mut("metadata").and_then(Value::as_object_mut) {
            for f in [
                "ownerReferences",
                "finalizers",
                "managedFields",
                "resourceVersion",
            ] {
                m.remove(f);
            }
        }
        v
    };
    strip(new) == strip(old)
}

/// The escalation checks of upstream's RBAC storage
/// (`pkg/registry/rbac/*/policybased`): a Role or ClusterRole may hold only
/// rules its writer holds (or may `escalate`); a binding may reference only
/// a role whose rules its writer holds (or may `bind`). `system:masters`
/// skips both. `obj` is the object after mutating admission, `old` the
/// stored one on an update.
#[allow(clippy::too_many_arguments)]
pub fn check_escalation(
    mode: Mode,
    cs: &ClusterStore<Obj>,
    user: &User,
    resource: &str,
    namespace: &str,
    url_name: &str,
    obj: &Value,
    old: Option<&Value>,
) -> Result<(), ApiError> {
    let is_role = matches!(resource, "roles" | "clusterroles");
    if mode == Mode::AllowAll
        || !(is_role || matches!(resource, "rolebindings" | "clusterrolebindings"))
        || user.groups.iter().any(|g| g == "system:masters")
        || old.is_some_and(|old| only_gc_fields(obj, old))
    {
        return Ok(());
    }
    let name = obj["metadata"]["name"].as_str().unwrap_or("");
    let deny = |e: &str| forbidden(RBAC, resource, name, e);
    let allowed = |verb: &str, resource: &str, name: &str| {
        let attrs = Attributes {
            verb: verb.to_owned(),
            resource: Some(ResourceAttributes {
                namespace: namespace.to_owned(),
                group: RBAC.to_owned(),
                resource: resource.to_owned(),
                subresource: String::new(),
                name: name.to_owned(),
            }),
            path: String::new(),
        };
        authorize(mode, cs, user, &attrs).allowed
    };
    if is_role {
        if allowed("escalate", resource, url_name) {
            return Ok(());
        }
        let rules = obj["rules"].as_array().cloned().unwrap_or_default();
        confirm_no_escalation(cs, user, namespace, &rules).map_err(|e| deny(&e))?;
        let aggregates = |v: &Value| {
            v["aggregationRule"]["clusterRoleSelectors"]
                .as_array()
                .is_some_and(|a| !a.is_empty())
        };
        if resource == "clusterroles" && (aggregates(obj) || old.is_some_and(aggregates)) {
            let full = [
                json!({"verbs": ["*"], "apiGroups": ["*"], "resources": ["*"]}),
                json!({"verbs": ["*"], "nonResourceURLs": ["*"]}),
            ];
            confirm_no_escalation(cs, user, namespace, &full).map_err(|_| {
                deny("must have cluster-admin privileges to use the aggregationRule")
            })?;
        }
        return Ok(());
    }
    let role_ref = &obj["roleRef"];
    let ref_resource = match role_ref["kind"].as_str().unwrap_or("") {
        "ClusterRole" => "clusterroles",
        "Role" => "roles",
        _ => "",
    };
    // `BindingAuthorized` checks the roleRef's own API group.
    if !ref_resource.is_empty() {
        let attrs = Attributes {
            verb: "bind".to_owned(),
            resource: Some(ResourceAttributes {
                namespace: namespace.to_owned(),
                group: role_ref["apiGroup"].as_str().unwrap_or("").to_owned(),
                resource: ref_resource.to_owned(),
                subresource: String::new(),
                name: role_ref["name"].as_str().unwrap_or("").to_owned(),
            }),
            path: String::new(),
        };
        if authorize(mode, cs, user, &attrs).allowed {
            return Ok(());
        }
    }
    let rules = role_rules(cs, role_ref, namespace).map_err(|e| {
        if e.ends_with("not found") {
            let kind = if ref_resource == "roles" {
                "role"
            } else {
                "clusterrole"
            };
            let mut err = ApiError::new(404, "NotFound", e);
            err.details = Some(Box::new(crate::status::Details {
                name: role_ref["name"].as_str().unwrap_or("").to_owned(),
                group: RBAC.to_owned(),
                kind: kind.to_owned(),
                ..Default::default()
            }));
            err
        } else {
            ApiError::new(500, "InternalError", e)
        }
    })?;
    let rules = rules.as_array().cloned().unwrap_or_default();
    confirm_no_escalation(cs, user, namespace, &rules).map_err(|e| deny(&e))
}
