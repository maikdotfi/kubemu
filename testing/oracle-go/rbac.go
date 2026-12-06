package main

// rbac: authorization decisions and escalation checks (ADR 0036), from
// kube-apiserver's authorizer as it wires RBAC: a union of the
// system:masters privileged-group authorizer and
// plugin/pkg/auth/authorizer/rbac named "rbac", over static listers that
// list in the given order. The escalation check is
// pkg/registry/rbac/validation's ConfirmNoEscalation for the user in
// escalationNamespace.
//
// Answers {"allowed": bool, "reason": string, "escalation": string}, where
// escalation is ConfirmNoEscalation's error text ("" when covered).
//
// With impersonate (header name and value pairs), the request also goes
// through k8s.io/apiserver's WithConstrainedImpersonation filter as the
// user (with requestorExtra), and "impersonation" answers the user the
// filter passes on ({"user": UserInfo}) or the status it refuses with
// ({"code": int, "message": string}).

import (
	"context"
	"encoding/json"
	"net/http"
	"net/http/httptest"

	rbacv1 "k8s.io/api/rbac/v1"
	apierrors "k8s.io/apimachinery/pkg/api/errors"
	"k8s.io/apiserver/pkg/authentication/user"
	"k8s.io/apiserver/pkg/authorization/authorizer"
	"k8s.io/apiserver/pkg/authorization/authorizerfactory"
	"k8s.io/apiserver/pkg/authorization/union"
	"k8s.io/apiserver/pkg/endpoints/filters/impersonation"
	genericapirequest "k8s.io/apiserver/pkg/endpoints/request"
	"k8s.io/client-go/kubernetes/scheme"
	rbacregistryvalidation "k8s.io/kubernetes/pkg/registry/rbac/validation"
	rbacauthorizer "k8s.io/kubernetes/plugin/pkg/auth/authorizer/rbac"
)

type rbacPayload struct {
	Roles               []*rbacv1.Role               `json:"roles"`
	RoleBindings        []*rbacv1.RoleBinding        `json:"roleBindings"`
	ClusterRoles        []*rbacv1.ClusterRole        `json:"clusterRoles"`
	ClusterRoleBindings []*rbacv1.ClusterRoleBinding `json:"clusterRoleBindings"`
	User                struct {
		Name   string   `json:"name"`
		Groups []string `json:"groups"`
	} `json:"user"`
	Verb        string `json:"verb"`
	Resource    bool   `json:"resourceRequest"`
	Namespace   string `json:"namespace"`
	Group       string `json:"group"`
	Res         string `json:"resource"`
	Subresource string `json:"subresource"`
	Name        string `json:"name"`
	Path        string `json:"path"`
	// Rules are checked by ConfirmNoEscalation in EscalationNamespace.
	Rules               []rbacv1.PolicyRule `json:"rules"`
	EscalationNamespace string              `json:"escalationNamespace"`
	Impersonate         [][2]string         `json:"impersonate"`
	RequestorExtra      map[string][]string `json:"requestorExtra"`
}

// listers are the test resolver's static roles with kube-apiserver's
// informer listers' NotFound errors.
type listers struct {
	*rbacregistryvalidation.StaticRoles
}

func (l listers) GetRole(ctx context.Context, namespace, name string) (*rbacv1.Role, error) {
	r, err := l.StaticRoles.GetRole(ctx, namespace, name)
	if err != nil {
		return nil, apierrors.NewNotFound(rbacv1.Resource("role"), name)
	}
	return r, nil
}

func (l listers) GetClusterRole(ctx context.Context, name string) (*rbacv1.ClusterRole, error) {
	r, err := l.StaticRoles.GetClusterRole(ctx, name)
	if err != nil {
		return nil, apierrors.NewNotFound(rbacv1.Resource("clusterrole"), name)
	}
	return r, nil
}

func rbacOp(raw json.RawMessage) ([]byte, error) {
	var p rbacPayload
	if err := json.Unmarshal(raw, &p); err != nil {
		return nil, err
	}
	_, static := rbacregistryvalidation.NewTestRuleResolver(p.Roles, p.RoleBindings, p.ClusterRoles, p.ClusterRoleBindings)
	l := listers{static}
	resolver := rbacregistryvalidation.NewDefaultRuleResolver(l, l, l, l)
	authz, err := union.New(
		union.NamedAuthorizer{AuthorizerName: "kubernetes.io/system-privileged-group", Authorizer: authorizerfactory.NewPrivilegedGroups(user.SystemPrivilegedGroup)},
		union.NamedAuthorizer{AuthorizerName: "rbac", Authorizer: rbacauthorizer.New(l, l, l, l)},
	)
	if err != nil {
		return nil, err
	}
	u := &user.DefaultInfo{Name: p.User.Name, Groups: p.User.Groups, Extra: p.RequestorExtra}
	attrs := authorizer.AttributesRecord{
		User:            u,
		Verb:            p.Verb,
		Namespace:       p.Namespace,
		APIGroup:        p.Group,
		APIVersion:      "v1",
		Resource:        p.Res,
		Subresource:     p.Subresource,
		Name:            p.Name,
		ResourceRequest: p.Resource,
		Path:            p.Path,
	}
	ctx := context.Background()
	decision, reason, _ := authz.Authorize(ctx, attrs)
	escalation := ""
	ectx := genericapirequest.WithNamespace(genericapirequest.WithUser(ctx, u), p.EscalationNamespace)
	if err := rbacregistryvalidation.ConfirmNoEscalation(ectx, resolver, p.Rules); err != nil {
		escalation = err.Error()
	}
	out := map[string]any{
		"allowed":    decision == authorizer.DecisionAllow,
		"reason":     reason,
		"escalation": escalation,
	}
	if p.Impersonate != nil {
		out["impersonation"] = impersonate(authz, u, attrs, p.Impersonate)
	}
	return json.Marshal(out)
}

func impersonate(authz authorizer.Authorizer, u user.Info, attrs authorizer.AttributesRecord, headers [][2]string) map[string]any {
	var got user.Info
	inner := http.HandlerFunc(func(_ http.ResponseWriter, r *http.Request) {
		got, _ = genericapirequest.UserFrom(r.Context())
	})
	h := impersonation.WithConstrainedImpersonation(inner, authz, scheme.Codecs.WithoutConversion())
	req := httptest.NewRequest("GET", "/", nil)
	for _, kv := range headers {
		req.Header.Add(kv[0], kv[1])
	}
	ctx := genericapirequest.WithUser(req.Context(), u)
	info := &genericapirequest.RequestInfo{
		IsResourceRequest: attrs.ResourceRequest,
		Path:              attrs.Path,
		Verb:              attrs.Verb,
	}
	// A non-resource request's RequestInfo has no resource fields.
	if attrs.ResourceRequest {
		info.APIGroup, info.APIVersion, info.Namespace = attrs.APIGroup, attrs.APIVersion, attrs.Namespace
		info.Resource, info.Subresource, info.Name = attrs.Resource, attrs.Subresource, attrs.Name
	}
	ctx = genericapirequest.WithRequestInfo(ctx, info)
	w := httptest.NewRecorder()
	h.ServeHTTP(w, req.WithContext(ctx))
	if got != nil {
		info := map[string]any{"username": got.GetName(), "groups": got.GetGroups()}
		if got.GetUID() != "" {
			info["uid"] = got.GetUID()
		}
		if len(got.GetExtra()) > 0 {
			info["extra"] = got.GetExtra()
		}
		return map[string]any{"user": info}
	}
	var status struct {
		Message string `json:"message"`
	}
	_ = json.Unmarshal(w.Body.Bytes(), &status)
	return map[string]any{"code": w.Code, "message": status.Message}
}
