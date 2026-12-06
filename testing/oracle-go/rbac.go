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

import (
	"context"
	"encoding/json"

	rbacv1 "k8s.io/api/rbac/v1"
	apierrors "k8s.io/apimachinery/pkg/api/errors"
	"k8s.io/apiserver/pkg/authentication/user"
	"k8s.io/apiserver/pkg/authorization/authorizer"
	"k8s.io/apiserver/pkg/authorization/authorizerfactory"
	"k8s.io/apiserver/pkg/authorization/union"
	genericapirequest "k8s.io/apiserver/pkg/endpoints/request"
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
	u := &user.DefaultInfo{Name: p.User.Name, Groups: p.User.Groups}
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
	return json.Marshal(map[string]any{
		"allowed":    decision == authorizer.DecisionAllow,
		"reason":     reason,
		"escalation": escalation,
	})
}
