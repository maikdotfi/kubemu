//! Impersonation (ADR 0036): `Impersonate-*` headers, as kube-apiserver
//! v1.37.3 serves them with `ConstrainedImpersonation` (beta, on by
//! default): `k8s.io/apiserver/pkg/endpoints/filters/impersonation`'s
//! modes tried in order (associated node, arbitrary node, ServiceAccount,
//! user info, then the legacy `impersonate` verb), the first that applies
//! and is allowed deciding who the request is, the first error otherwise.
//! Upstream's caches only save authorizer calls, so they are left out.

use std::collections::BTreeMap;

use kubemu_store::ClusterStore;
use kubemu_validation::meta::{NameRule, name_errors};

use crate::Obj;
use crate::authz::{self, Attributes, Mode, ResourceAttributes};
use crate::status::ApiError;
use crate::token::User;

const AUTHENTICATION: &str = "authentication.k8s.io";
const NODE_NAME_KEY: &str = "authentication.kubernetes.io/node-name";
const MASTERS: &str = "system:masters";
const ANONYMOUS: &str = "system:anonymous";
const AUTHENTICATED: &str = "system:authenticated";
const UNAUTHENTICATED: &str = "system:unauthenticated";

/// Who the headers ask to be, as `processImpersonationHeaders`'
/// `user.DefaultInfo`: the raw header values.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Wanted {
    pub name: String,
    pub uid: String,
    pub groups: Vec<String>,
    pub extra: BTreeMap<String, Vec<String>>,
}

/// `processImpersonationHeaders` over lower-case header names and values
/// in arrival order: `None` when no user is impersonated, 400 when other
/// `Impersonate-*` headers come without `Impersonate-User`.
pub fn wanted(headers: &[(String, String)]) -> Result<Option<Wanted>, ApiError> {
    let first = |h: &str| {
        headers
            .iter()
            .find(|(k, _)| k == h)
            .map_or("", |(_, v)| v.as_str())
            .to_owned()
    };
    let mut w = Wanted {
        name: first("impersonate-user"),
        uid: first("impersonate-uid"),
        ..Wanted::default()
    };
    let mut has_extra = false;
    for (k, v) in headers {
        if k == "impersonate-group" {
            w.groups.push(v.clone());
        } else if let Some(key) = k.strip_prefix("impersonate-extra-") {
            has_extra = true;
            w.extra
                .entry(path_unescape(key))
                .or_default()
                .push(v.clone());
        }
    }
    if w.name.is_empty() {
        if !w.uid.is_empty() || !w.groups.is_empty() || has_extra {
            return Err(ApiError::bad_request(format!(
                "requested {} without impersonating a user name",
                w.go_syntax()
            )));
        }
        return Ok(None);
    }
    Ok(Some(w))
}

impl Wanted {
    /// Go's `%#v` of the `*user.DefaultInfo`.
    fn go_syntax(&self) -> String {
        let strs = |v: &[String]| {
            if v.is_empty() {
                "[]string(nil)".to_owned()
            } else {
                let q: Vec<String> = v.iter().map(|s| format!("{s:?}")).collect();
                format!("[]string{{{}}}", q.join(", "))
            }
        };
        let extra = if self.extra.is_empty() {
            "map[string][]string(nil)".to_owned()
        } else {
            let e: Vec<String> = self
                .extra
                .iter()
                .map(|(k, v)| format!("{k:?}:{}", strs(v)))
                .collect();
            format!("map[string][]string{{{}}}", e.join(", "))
        };
        format!(
            "&user.DefaultInfo{{Name:{:?}, UID:{:?}, Groups:{}, Extra:{extra}}}",
            self.name,
            self.uid,
            strs(&self.groups)
        )
    }

    fn only_username(&self) -> bool {
        self.uid.is_empty() && self.groups.is_empty() && self.extra.is_empty()
    }
}

/// `url.PathUnescape`, the key unchanged when it is malformed.
fn path_unescape(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' {
            let hex = b
                .get(i + 1..i + 3)
                .and_then(|h| std::str::from_utf8(h).ok())
                .and_then(|h| u8::from_str_radix(h, 16).ok());
            let Some(byte) = hex else {
                return s.to_owned();
            };
            out.push(byte);
            i += 3;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    String::from_utf8(out).unwrap_or_else(|_| s.to_owned())
}

/// `serviceaccount.SplitUsername`.
pub fn service_account_username(name: &str) -> Option<(&str, &str)> {
    let rest = name.strip_prefix("system:serviceaccount:")?;
    let mut parts = rest.split(':');
    let (ns, sa) = (parts.next()?, parts.next()?);
    (parts.next().is_none()
        && name_errors(ns, NameRule::Dns1123Label).is_empty()
        && name_errors(sa, NameRule::Dns1123Subdomain).is_empty())
    .then_some((ns, sa))
}

/// `isNodeUsername`: the node's name.
fn node_username(name: &str) -> Option<&str> {
    let node = name.strip_prefix("system:node:")?;
    name_errors(node, NameRule::Dns1123Subdomain)
        .is_empty()
        .then_some(node)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ModeKind {
    AssociatedNode,
    ArbitraryNode,
    ServiceAccount,
    UserInfo,
    Legacy,
}

impl ModeKind {
    fn name(self) -> &'static str {
        match self {
            Self::AssociatedNode => "associated-node",
            Self::ArbitraryNode => "arbitrary-node",
            Self::ServiceAccount => "serviceaccount",
            Self::UserInfo => "user-info",
            Self::Legacy => "",
        }
    }

    /// The mode's filter: whether it can impersonate `w` for `requestor`.
    fn applies(self, w: &Wanted, requestor: &User) -> bool {
        match self {
            Self::AssociatedNode => {
                w.only_username()
                    && node_username(&w.name).is_some_and(|node| {
                        service_account_username(&requestor.name).is_some()
                            && requestor.extra.get(NODE_NAME_KEY).map(Vec::as_slice)
                                == Some(&[node.to_owned()][..])
                    })
            }
            Self::ArbitraryNode => w.only_username() && node_username(&w.name).is_some(),
            Self::ServiceAccount => {
                w.only_username() && service_account_username(&w.name).is_some()
            }
            Self::UserInfo => {
                node_username(&w.name).is_none() && service_account_username(&w.name).is_none()
            }
            Self::Legacy => true,
        }
    }
}

const MODES: [ModeKind; 5] = [
    ModeKind::AssociatedNode,
    ModeKind::ArbitraryNode,
    ModeKind::ServiceAccount,
    ModeKind::UserInfo,
    ModeKind::Legacy,
];

/// `getImpersonatedUser`: who a request by `requestor` with `attrs` is,
/// impersonating `w`, or upstream's 403 of the first mode that failed.
pub fn impersonate(
    mode: Mode,
    cs: &ClusterStore<Obj>,
    requestor: &User,
    w: &Wanted,
    attrs: &Attributes,
) -> Result<User, ApiError> {
    let mut first_err = None;
    for kind in MODES {
        if !kind.applies(w, requestor) {
            continue;
        }
        let checker = Checker {
            mode,
            cs,
            requestor,
            kind,
        };
        match checker.check(w, attrs) {
            Ok(u) => return Ok(u),
            Err(e) => {
                first_err.get_or_insert(e);
            }
        }
    }
    // The legacy mode always applies.
    Err(first_err.expect("a mode applied"))
}

struct Checker<'a> {
    mode: Mode,
    cs: &'a ClusterStore<Obj>,
    requestor: &'a User,
    kind: ModeKind,
}

/// `manyAuthorizationChecksInLoop`.
const MANY: usize = 4;

impl Checker<'_> {
    fn constrained(&self) -> bool {
        self.kind != ModeKind::Legacy
    }

    /// `impersonate:<mode>`, or `impersonate` for the legacy mode.
    fn verb(&self) -> String {
        match self.kind {
            ModeKind::Legacy => "impersonate".to_owned(),
            k => format!("impersonate:{}", k.name()),
        }
    }

    /// `checkAuthorization` as the requestor. The associated-node mode
    /// authorizes its own verb for every node name (`"*"`), as its cache
    /// key ignores the name.
    fn check_authz(&self, mut attrs: Attributes) -> Result<(), ApiError> {
        if self.kind == ModeKind::AssociatedNode
            && attrs.verb == "impersonate:associated-node"
            && let Some(r) = &mut attrs.resource
        {
            "*".clone_into(&mut r.name);
        }
        let d = authz::authorize(self.mode, self.cs, self.requestor, &attrs);
        if d.allowed {
            Ok(())
        } else {
            Err(attrs.forbidden(&self.requestor.name, &d.reason))
        }
    }

    /// `impersonationAttributes`.
    fn attrs(&self, group: &str, resource: &str, name: &str) -> Attributes {
        Attributes {
            verb: self.verb(),
            resource: Some(ResourceAttributes {
                group: group.to_owned(),
                resource: resource.to_owned(),
                name: name.to_owned(),
                ..ResourceAttributes::default()
            }),
            path: String::new(),
        }
    }

    /// The group of `users`, `groups` and `serviceaccounts`: core for the
    /// legacy mode, `authentication.k8s.io` for constrained ones.
    fn user_group(&self) -> &'static str {
        if self.constrained() {
            AUTHENTICATION
        } else {
            ""
        }
    }

    fn forbid(&self, attrs: &Attributes, reason: &str) -> ApiError {
        attrs.forbidden(&self.requestor.name, reason)
    }

    fn check(&self, w: &Wanted, request: &Attributes) -> Result<User, ApiError> {
        if self.constrained() {
            // `impersonate-on:<mode>:<verb>` on the request itself.
            let mut on = request.clone();
            on.verb = format!("impersonate-on:{}:{}", self.kind.name(), request.verb);
            self.check_authz(on)?;
        }
        let mut actual = User {
            name: w.name.clone(),
            uid: w.uid.clone(),
            groups: w.groups.clone(),
            extra: w.extra.clone(),
        };

        // authorizeUsername
        let mut a = self.attrs(self.user_group(), "users", &w.name);
        let r = a.resource.as_mut().expect("resource attributes");
        if self.constrained()
            && let Some(node) = node_username(&w.name)
        {
            "nodes".clone_into(&mut r.resource);
            node.clone_into(&mut r.name);
            actual.groups = vec!["system:nodes".to_owned()];
        }
        if let Some((ns, sa)) = service_account_username(&w.name) {
            "serviceaccounts".clone_into(&mut r.resource);
            ns.clone_into(&mut r.namespace);
            sa.clone_into(&mut r.name);
            if w.groups.is_empty() {
                actual.groups = vec![
                    "system:serviceaccounts".to_owned(),
                    format!("system:serviceaccounts:{ns}"),
                ];
            }
        }
        self.check_authz(a)?;

        // authorizeUID
        if !w.uid.is_empty() {
            self.check_authz(self.attrs(AUTHENTICATION, "uids", &w.uid))?;
        }

        // authorizeGroups
        if !w.groups.is_empty() {
            let mut a = self.attrs(self.user_group(), "groups", "");
            if self.constrained() {
                if w.groups.iter().any(String::is_empty) {
                    return Err(
                        self.forbid(&a, "impersonating the empty string group is not allowed")
                    );
                }
                if w.groups.iter().any(|g| g == MASTERS) {
                    set_name(&mut a, MASTERS);
                    return Err(
                        self.forbid(&a, "impersonating the system:masters group is not allowed")
                    );
                }
            }
            let mut all = a.clone();
            set_name(&mut all, "*");
            if !(self.constrained() && w.groups.len() >= MANY && self.check_authz(all).is_ok()) {
                for g in &w.groups {
                    set_name(&mut a, g);
                    self.check_authz(a.clone())?;
                }
            }
        }

        // authorizeExtra
        if !w.extra.is_empty() {
            let mut a = self.attrs(AUTHENTICATION, "userextras", "");
            if self.constrained()
                && let Err(e) = validate_extra(&w.extra)
            {
                return Err(self.forbid(&a, &e));
            }
            let mut all = a.clone();
            set_name(&mut all, "*");
            all.resource.as_mut().expect("resource").subresource = "*".to_owned();
            if !(self.constrained() && large_extra(&w.extra) && self.check_authz(all).is_ok()) {
                for (key, values) in &w.extra {
                    a.resource.as_mut().expect("resource").subresource = key.clone();
                    for v in values {
                        set_name(&mut a, v);
                        self.check_authz(a.clone())?;
                    }
                }
            }
        }

        if actual.name == ANONYMOUS {
            ensure_group(&mut actual, UNAUTHENTICATED);
        } else if !actual.groups.iter().any(|g| g == UNAUTHENTICATED) {
            ensure_group(&mut actual, AUTHENTICATED);
        }
        Ok(actual)
    }
}

fn set_name(a: &mut Attributes, name: &str) {
    name.clone_into(&mut a.resource.as_mut().expect("resource attributes").name);
}

fn ensure_group(u: &mut User, g: &str) {
    if !u.groups.iter().any(|x| x == g) {
        u.groups.push(g.to_owned());
    }
}

/// `isLargeExtra`.
fn large_extra(extra: &BTreeMap<String, Vec<String>>) -> bool {
    extra.len() >= MANY || extra.values().map(Vec::len).sum::<usize>() >= MANY
}

/// `validateExtra`, keys in order (upstream's map order is random).
fn validate_extra(extra: &BTreeMap<String, Vec<String>>) -> Result<(), String> {
    for (key, values) in extra {
        if key.is_empty() {
            return Err("impersonating the empty string key in extra is not allowed".into());
        }
        let mut causes = Vec::new();
        kubemu_validation::networking::domain_prefixed_path(key, "extra.key", &mut causes);
        if !causes.is_empty() {
            let errs: Vec<String> = causes
                .iter()
                .map(|c| format!("{}: {}", c.field, c.message))
                .collect();
            return Err(format!(
                "impersonating an invalid key in extra is not allowed: {}",
                authz::aggregate(&errs)
            ));
        }
        if *key != key.to_lowercase() {
            return Err(format!(
                "impersonating a non-lowercase key in extra is not allowed: {key:?}"
            ));
        }
        if values.is_empty() {
            return Err("impersonating empty values in extra is not allowed".into());
        }
        if values.iter().any(String::is_empty) {
            return Err("impersonating the empty string value in extra is not allowed".into());
        }
    }
    Ok(())
}
