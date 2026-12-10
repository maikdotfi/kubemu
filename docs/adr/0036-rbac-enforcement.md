# 0036: RBAC enforcement: upstream's authorizer ported into the core, on by default, impersonation and escalation checks included (amends 0027)

- Status: Accepted (signed off by the project owner, 2026-12-06)
- Date: 2026-12-06
- Amends: [0027](0027-in-cluster-api-access.md) (authorization stays allow-all)

## Context

M5 (PLAN.md §12) is T3, and its exit criterion is an "RBAC conformance subset". PLAN.md §5 lists for T3 "RBAC (Roles, ClusterRoles, Bindings, real authz on requests)", and principle 1.6 names unenforced RBAC as the emulation gap that M5 closes. Of T3's items, RBAC is the one the exit criterion names, the one every operator in the corpus depends on (cert-manager and CloudNativePG ship Roles, ClusterRoles and bindings), and the one whose absence hides real bugs: a chart missing a rule passes on kubemu and fails on kind. So M5 starts with it; NetworkPolicy, dynamic provisioning, HPA and Gateway API get their own ADRs.

What exists since ADR 0027:
- Authentication is real. `Api::authenticate` maps a request to a `token::User`: no credentials or the kubeconfig's `kubemu-admin` token is `kubernetes-admin` in `system:masters`; a ServiceAccount token is `system:serviceaccount:<ns>:<name>` with upstream's groups and extras; anything else is 401. The user is in `Ctx::user`.
- `Api::route` already resolves upstream's request attributes: verb (`get`, `list`, `watch`, `create`, `update`, `patch`, `delete`, `deletecollection`), API group, resource, subresource, namespace and name. Non-resource paths (`/api`, `/apis`, `/version`, `/healthz`, `/openapi/*`) go to `non_resource`.
- `rbac.authorization.k8s.io/v1` objects are stored and validated, the ClusterRole aggregation controller runs, and clusters start with upstream v1.37.3's bootstrap ClusterRoles and ClusterRoleBindings (`system:discovery`, `system:public-info-viewer`, `cluster-admin`, `admin`, `edit`, `view`, ...).
- `SubjectAccessReview`, `LocalSubjectAccessReview`, `SelfSubjectAccessReview` and `SelfSubjectRulesReview` always answer allowed (`reviews::ALLOW_ALL`); `kubemu up` prints a WARNING.
- Controllers, the kubelet, the scheduler and the API server's own writes call `Api::handle` without credentials, so they are the admin. Pods are the only clients that present ServiceAccount tokens.
- No impersonation: `Impersonate-*` headers are not carried in `HttpRequest`, so `kubectl --as` and `kubectl auth can-i --as` act as the admin.
- The Go oracle (`testing/oracle-go`) already builds against `k8s.io/kubernetes v1.37.3`, which exports the RBAC authorizer (`plugin/pkg/auth/authorizer/rbac`) and the escalation check (`pkg/registry/rbac/validation`).

Constraints: the decision must be in the synchronous core so DST covers it (ADR 0001, 0011); no `HashMap` or clock outside `Env`; requests without credentials must stay the admin, or every kubeconfig and every in-process controller breaks; a fork copies the store, so RBAC objects come along with no extra work (ADR 0033).

## Options

**A. Where the authorizer lives and how it reads bindings**

1. **A port of upstream's RBAC authorizer in `kubemu-api` (a new `authz` module), reading Roles and bindings from the cluster's store on every request.** Upstream's `RBACAuthorizer.Authorize` walks every ClusterRoleBinding, then the RoleBindings of the request's namespace, through informer listers, and stops at the first rule that allows. kubemu's store is the same thing as those listers, without the lag. Rule matching is upstream's `RuleAllows` (verbs, API groups, resources with `*` and `*/subresource`, `resourceNames`, `nonResourceURLs` with a trailing `*`). About 300 lines and no new dependency. A clean cluster has about 70 bootstrap ClusterRoleBindings, so a request does a few hundred string comparisons, small next to JSON decoding.
2. **The same port with a per-cluster index (subject → rules) rebuilt when an RBAC object's resourceVersion changes.** Faster on clusters with thousands of bindings, but a second copy of state that forks, snapshots and DST must keep consistent. Can come later behind the same function if a bench asks for it.
3. **A webhook authorizer to a real kube-apiserver binary or the Go oracle.** Exact fidelity, but a Go process per run, outside DST, and against README's single-binary design.

**B. Default**

1. **Enforced by default; `kubemu up --authorization allow-all` (and `authorization: allow-all` in `kubemu.yaml`) turns it off, with ADR 0027's WARNING printed and listed in reports.** Principle 1.6: fidelity is opt-out. Since requests without credentials and the kubeconfig token are `system:masters`, only pods (and impersonated requests) are ever denied, which is the point.
2. **Opt-in (`--authorization rbac`).** No surprise for existing users, but the silent gap stays the default, against principle 1.6, and suites would pass on kubemu and fail on a real cluster.

**C. Impersonation (`Impersonate-User`, `-Group`, `-Uid`, `-Extra-*`)**

1. **Supported, as upstream's `WithImpersonation` filter.** The shell copies the headers into `HttpRequest`; the core checks `impersonate` on `users`, `groups`, `serviceaccounts`, `uids` and `userextras/<key>` for the real user, then authorizes the request as the impersonated one (adding `system:authenticated`, and for a ServiceAccount its groups, as upstream). This is how users test RBAC from outside a pod (`kubectl get pods --as system:serviceaccount:app:web`, `kubectl auth can-i --as`), and it is part of the conformance subset below.
2. **Not supported.** RBAC could only be exercised from inside pods.

**D. Privilege escalation on RBAC writes**

1. **Upstream's checks.** Creating or updating a Role or ClusterRole needs every rule in it to be held by the requester (or the `escalate` verb on it); creating or updating a binding needs the referenced role's rules to be held (or `bind` on it). `system:masters` skips both, as upstream. Port of `ConfirmNoEscalation` and `BindingAuthorized`. Operators that create Roles for their workloads (CloudNativePG creates a Role and RoleBinding per Cluster) are then checked as on a real cluster.
2. **Skip them.** Simpler, but a ServiceAccount allowed to create RoleBindings could bind `cluster-admin`, and an operator chart missing `escalate`/`bind` or a rule it hands out passes on kubemu and fails on kind.

**E. What the exit criterion's "RBAC conformance subset" is**

1. **Upstream e2e conformance tests at the pin that cover authorization, run with the `e2e.test` binary of kubernetes v1.37.3 in a new CI job** (`mise run conformance-auth`): the `[sig-auth]` tests tagged `[Conformance]` (ServiceAccounts, SubjectReview, SelfSubjectReview, ...), with a skip list for tests that need what kubemu does not do (for example kubelet node identities), each skip with an issue. Plus kubemu's own checks below.
2. **Only kubemu's own tests.** Cheaper, but "conformance" would mean whatever we chose to test.

## Decision

**A1, B1, C1, D1, E1.**

### Authorizer (core, `kubemu-api::authz`)
- `authorize(cluster store, user, attributes) -> Decision { allowed, reason }`, attributes as upstream's `authorizer.Attributes`: resource requests (verb, group, version, resource, subresource, namespace, name) and non-resource requests (verb as the lowercased HTTP method mapped to `get`/`post`/`put`/`patch`/`delete`, path).
- `system:masters` is allowed before RBAC is consulted, as kube-apiserver's privileged-group authorizer.
- Then upstream's RBAC walk: ClusterRoleBindings in name order, then RoleBindings of the namespace in name order; subjects match by `User` name, `Group` name, or `ServiceAccount` namespace and name; the referenced role's rules are checked with `RuleAllows`. A binding to a missing role is skipped, as upstream (which logs it). The allow reason names the binding and role, as upstream's `RBAC: allowed by ClusterRoleBinding "x" of ClusterRole "y" to User "z"`.
- Denials are 403 with upstream's message: `pods is forbidden: User "system:serviceaccount:app:web" cannot list resource "pods" in API group "" in the namespace "app"` (and the non-resource form `forbidden: User "..." cannot get path "/metrics"`).

### Where it runs (`Api::route`)
- After authentication and path resolution, before the fault check (ADR 0034) and before admission: upstream authorizes in its filter chain before any handler, so a forbidden request is never faulted, admitted or webhooked. Non-resource paths are authorized too (the bootstrap `system:discovery` and `system:public-info-viewer` roles cover what clients need). `/healthz`, `/livez`, `/readyz` stay reachable for every authenticated user, as the bootstrap bindings make them.
- Watches are authorized once when they start; a later RBAC change does not close them, as upstream.
- The API server's own writes (eviction's delete, Scale's update of its parent, system objects) are not re-authorized, as upstream: the outer request was.
- Under `--authorization allow-all` every decision is allowed with ADR 0027's reason, and `kubemu up` keeps ADR 0027's WARNING. Under RBAC the WARNING goes; one line still says requests without credentials are cluster-admin.

### Reviews
- `SubjectAccessReview`, `LocalSubjectAccessReview` and `SelfSubjectAccessReview` answer the authorizer's decision for their spec's user and attributes (`allowed`, `denied: false`, `reason`), as upstream's RBAC authorizer answers them (it never sets `denied`).
- `SelfSubjectRulesReview` returns the user's rules in the namespace, as upstream's `RulesFor` (`incomplete: false`; `system:masters` gets the `*` rule).

### Impersonation (shell and core)
- `HttpRequest` gains the `Impersonate-*` headers; the shell fills them, the core checks and applies them in `authenticate`. Impersonating without the `impersonate` permission is 403 with upstream's message. `SelfSubjectReview` then reports the impersonated user, as upstream.

### Escalation checks
- On create and update of Roles, ClusterRoles, RoleBindings and ClusterRoleBindings, before admission webhooks. ClusterRoles with an `aggregationRule` are checked against their aggregated rules, as upstream. The aggregation controller is the admin, so it is not checked.

### Checks
- **Differential fuzz:** a new `rbac` op in `oracle-go` builds upstream's `RBACAuthorizer` over static listers from random Roles, ClusterRoles and bindings, and answers random attributes for random users; kubemu's `authorize` must agree on `allowed`. The same for `ConfirmNoEscalation`. Runs with the other fuzz ops in CI.
- **DST:** simulated clients get ServiceAccounts with random bindings; the invariant is that a request's status is 403 exactly when a reference decision from the store's RBAC objects at that resourceVersion denies it, and that no write by a non-`system:masters` client creates a Role or binding that grants more than it holds.
- **Corpus:** cert-manager, CloudNativePG and the reference app (M2, M3 corpus cases) pass unchanged under enforcement. A chart rule kubemu was hiding shows up here first; if one does, it is a finding, not a reason to loosen the authorizer.
- **Conformance subset (exit criterion):** E1 above, in a CI job with its pass count recorded in `testing/conformance`.
- **Smoke:** `kubectl auth can-i list pods --as system:serviceaccount:default:default` answers `no`, and `kubectl get pods --as` the same ServiceAccount gets 403, against `kubemu up`.

### Amendment during implementation (2026-12-06)

- `kubemu.yaml` does not exist yet, so the switch is the `kubemu up --authorization rbac|allow-all` flag only.
- Denial reasons carry kube-apiserver's union prefix: a binding to a missing role denies with `rbac: RBAC: clusterrole.rbac.authorization.k8s.io "x" not found` (`union.New` names the RBAC authorizer `rbac`).
- `pods/exec`, `pods/attach` and `pods/portforward` by GET also need `create` (`AuthorizePodWebsocketUpgradeCreatePermission`, on by default since 1.35).
- A list or watch narrowed by `fieldSelector=metadata.name=x` is authorized with that name, as upstream's request info, so `resourceNames` rules cover single-object informers.
- Escalation checks run where upstream's storage runs them: after mutating admission, before validation.
- Impersonation is v1.37's constrained impersonation (`ConstrainedImpersonation`, beta and on by default since 1.36), not only C1's legacy checks: `kubemu-api::impersonation` tries upstream's modes in order (associated node, arbitrary node, ServiceAccount, user info, then legacy `impersonate`). A constrained mode needs `impersonate-on:<mode>:<verb>` on the request itself and `impersonate:<mode>` on the user (in `authentication.k8s.io`), and it never grants `system:masters`. The first mode that succeeds decides the user; otherwise the first mode's error is returned. It runs after authentication and before authorization, so a resumed request (ADR 0028) is impersonated again. Upstream's caches only save authorizer calls and are left out, with one visible difference: upstream retries the mode that last succeeded for the same requestor and attributes first, so when that mode now fails, upstream reports its error and kubemu reports the error of the first mode in order. Extras are checked in key order, where Go's map order is random.
- A PUT or an apply that creates the object also needs `create` (upstream's `withAuthorization` in the update and patch handlers). As upstream, it is checked after mutating admission, the escalation check and validation, and before validating admission, so an invalid object is 422 before it is 403; the 403 is `NewForbidden`'s `<resource>.<group> "<name>" is forbidden: <reason>`, without the "User ... cannot" text of the request-level check.
- Not yet: the CEL `authorizer` library in CRD validation rules and admission match conditions still allows everything (`kubemu-validation`).
- E1 as built: `scripts/conformance-auth.sh` (since 2026-12-07 `scripts/conformance.sh auth`) (`mise run conformance-auth`, a step of CI's privileged job, not a job of its own, since it needs the real executor the job already sets up) runs e2e.test v1.37.3's 27 `[sig-auth] [Conformance]` tests; 9 pass and 18 are skipped in `testing/conformance/sig-auth.skip`, all for `certificates.k8s.io`, which kubemu does not serve (CSRs, PodCertificateRequests, ClusterTrustBundles; #36). Upstream's conformance set has no RBAC test beyond SubjectReview; the RBAC decisions themselves are covered by the `rbac` fuzz op. Passing OIDC issuer discovery needed `/.well-known/openid-configuration` and `/openid/v1/jwks`, now served from the core with the cluster's ES256 key. `jwks_uri` is under the issuer (`https://kubernetes.default.svc.cluster.local/openid/v1/jwks`), which pods resolve to the API server, where upstream defaults to the API server's external address.
- Checks as built: `oracle-go`'s `rbac` op (kube-apiserver's union of the privileged-group and RBAC authorizers, and `ConfirmNoEscalation`) against kubemu's SubjectAccessReview and escalation check over random worlds; the DST token client keeps a RoleBinding at random and expects 200 or 403 from it; the in-cluster client in `scripts/real-pod-check.sh` runs with a Role and gets 403 outside it; the smoke test checks a ServiceAccount token before and after a binding, and `kubectl --as`, `--as-group` and `auth can-i --as`. The `rbac` fuzz op also sends random `Impersonate-*` headers through k8s.io/apiserver's `WithConstrainedImpersonation` and compares the user it passes on, or the status it refuses with.

## Consequences

- **Amends ADR 0027:** authorization is RBAC by default; allow-all is a flag. Requests without credentials and the kubeconfig token remain `kubernetes-admin` in `system:masters`, so kubeconfigs, the CLI, controllers and existing tests behave as before. Pods are now denied what their ServiceAccount is not bound to, as on kind.
- Users whose charts relied on the gap see 403s in pod logs. That is the intended fidelity; `--authorization allow-all` is the escape hatch, and the report says when it is used.
- Every request does an RBAC walk. If the bench (`testing/bench`) shows it in the budgets, A2's index comes in behind the same function.
- `HttpRequest` grows the impersonation headers; the shell copies them.
- Not in this ADR: the Node authorizer (kubemu has no node identities; the kubelet is in-process), webhook and ABAC authorization modes, `--anonymous-auth` (requests without credentials stay the admin), field and label selector attributes in authorization (RBAC ignores them), revoking open watches, and NetworkPolicy, dynamic provisioning, HPA and Gateway API (later M5 ADRs).
