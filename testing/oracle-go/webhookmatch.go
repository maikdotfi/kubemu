package main

// webhook-match: whether the apiserver calls a webhook for a request
// (ADR 0028), from k8s.io/apiserver's generic webhook plugin:
// (*generic.Webhook).ShouldCallHook with its namespace and object
// selector matchers, rule matcher and matchConditions, as kube-apiserver
// wires it (an allow-all authorizer, as kubemu's ADR 0027). The stored
// namespaces are what its namespace lister sees.
//
// Answers {"call": true|false} or {"code": N} for a request the matcher
// refuses (a matchCondition that fails to evaluate under Fail is 403, a
// missing namespace 404 or 500).

import (
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"sync"

	admissionregistrationv1 "k8s.io/api/admissionregistration/v1"
	corev1 "k8s.io/api/core/v1"
	apierrors "k8s.io/apimachinery/pkg/api/errors"
	"k8s.io/apimachinery/pkg/apis/meta/v1/unstructured"
	"k8s.io/apimachinery/pkg/runtime"
	"k8s.io/apimachinery/pkg/runtime/schema"
	"k8s.io/apimachinery/pkg/util/sets"
	"k8s.io/apiserver/pkg/admission"
	"k8s.io/apiserver/pkg/admission/plugin/webhook"
	"k8s.io/apiserver/pkg/admission/plugin/webhook/generic"
	"k8s.io/apiserver/pkg/authentication/user"
	"k8s.io/apiserver/pkg/authorization/authorizerfactory"
	webhookutil "k8s.io/apiserver/pkg/util/webhook"
	"k8s.io/client-go/informers"
	"k8s.io/client-go/kubernetes/fake"
	"k8s.io/client-go/tools/cache"
	"k8s.io/kubernetes/pkg/api/legacyscheme"
)

type webhookMatchPayload struct {
	// Webhook is a MutatingWebhook as stored (defaulted).
	Webhook     json.RawMessage `json:"webhook"`
	Operation   string          `json:"operation"`
	Group       string          `json:"group"`
	Version     string          `json:"version"`
	Kind        string          `json:"kind"`
	Resource    string          `json:"resource"`
	Subresource string          `json:"subresource"`
	// Namespace is the request's: a namespace's own name for requests to
	// namespaces, as the apiserver's RequestInfo makes it.
	Namespace string          `json:"namespace"`
	Name      string          `json:"name"`
	Object    json.RawMessage `json:"object"`
	OldObject json.RawMessage `json:"oldObject"`
	// Namespaces are the stored namespaces.
	Namespaces []corev1.Namespace `json:"namespaces"`
}

type versioned struct {
	attr *admission.VersionedAttributes
}

func (v versioned) VersionedAttribute(schema.GroupVersionKind) (*admission.VersionedAttributes, error) {
	return v.attr, nil
}

func unstructuredOrNil(raw json.RawMessage) (runtime.Object, error) {
	if len(raw) == 0 || string(raw) == "null" {
		return nil, nil
	}
	u := &unstructured.Unstructured{}
	if err := u.UnmarshalJSON(raw); err != nil {
		return nil, err
	}
	return u, nil
}

var (
	matchOnce    sync.Once
	matchPlugin  *generic.Webhook
	matchIndexer cache.Indexer
	matchErr     error
)

// matchWebhook is the plugin, made once: its namespace lister reads an
// informer's indexer each call fills (the informer never runs), and its
// client, asked when the lister misses, knows no namespaces.
func matchWebhook() (*generic.Webhook, cache.Indexer, error) {
	matchOnce.Do(func() {
		w, err := generic.NewWebhook(admission.NewHandler(admission.Create), nil,
			func(informers.SharedInformerFactory, sets.Set[schema.GroupResource]) generic.Source { return nil },
			func(*webhookutil.ClientManager) generic.Dispatcher { return nil })
		if err != nil {
			matchErr = err
			return
		}
		client := fake.NewSimpleClientset()
		f := informers.NewSharedInformerFactory(client, 0)
		w.SetExternalKubeClientSet(client)
		w.SetExternalKubeInformerFactory(f)
		w.SetUnconditionalAuthorizer(authorizerfactory.NewAlwaysAllowAuthorizer())
		matchPlugin, matchIndexer = w, f.Core().V1().Namespaces().Informer().GetIndexer()
	})
	return matchPlugin, matchIndexer, matchErr
}

func webhookMatch(raw json.RawMessage) ([]byte, error) {
	var p webhookMatchPayload
	if err := json.Unmarshal(raw, &p); err != nil {
		return nil, err
	}
	var h admissionregistrationv1.MutatingWebhook
	if err := json.Unmarshal(p.Webhook, &h); err != nil {
		return nil, err
	}
	obj, err := unstructuredOrNil(p.Object)
	if err != nil {
		return nil, fmt.Errorf("object: %w", err)
	}
	old, err := unstructuredOrNil(p.OldObject)
	if err != nil {
		return nil, fmt.Errorf("oldObject: %w", err)
	}
	w, indexer, err := matchWebhook()
	if err != nil {
		return nil, err
	}
	var objs []any
	for i := range p.Namespaces {
		objs = append(objs, &p.Namespaces[i])
	}
	if err := indexer.Replace(objs, ""); err != nil {
		return nil, err
	}

	gvk := schema.GroupVersionKind{Group: p.Group, Version: p.Version, Kind: p.Kind}
	gvr := schema.GroupVersionResource{Group: p.Group, Version: p.Version, Resource: p.Resource}
	userInfo := &user.DefaultInfo{Name: "kubemu-admin", Groups: []string{"system:masters", "system:authenticated"}}
	attr := admission.NewAttributesRecord(obj, old, gvk, p.Namespace, p.Name, gvr, p.Subresource,
		admission.Operation(p.Operation), nil, false, userInfo)
	va := &admission.VersionedAttributes{Attributes: attr, VersionedKind: gvk, VersionedObject: admission.NewLazyObject(obj), VersionedOldObject: admission.NewLazyObject(old)}
	// One served version per kind (README §12.1): no equivalent resources.
	o := admission.NewObjectInterfacesFromScheme(legacyscheme.Scheme)
	accessor := webhook.NewMutatingWebhookAccessor("0", "config", &h)
	inv, serr := w.ShouldCallHook(context.Background(), accessor, attr, o, versioned{va})
	if serr != nil {
		var se apierrors.APIStatus
		if errors.As(serr, &se) {
			return json.Marshal(map[string]any{"code": se.Status().Code, "message": se.Status().Message})
		}
		return nil, serr
	}
	return json.Marshal(map[string]any{"call": inv != nil})
}
