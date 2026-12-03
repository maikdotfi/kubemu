package main

// ssa: a sequence of server-side applies and updates run through the
// apiserver's field manager (managedfields.NewDefaultFieldManager, the
// chain every built-in resource's PATCH, PUT and POST go through), with the
// strategy's real reset fields. Types come from the vendored OpenAPI v3
// documents kubemu serves, converted as the apiserver converts its models
// (kube-openapi schemaconv).
//
// Objects stay unstructured and unconverted (no hub version, no
// defaulting), so the op checks field management and merging, not
// conversion or defaulting. Each step's answer is the object or the error
// text; managedFields times are blanked, as kubemu and Go read different
// clocks.

import (
	"encoding/json"
	"fmt"
	"os"
	"path/filepath"
	"strings"
	"sync"

	"k8s.io/apimachinery/pkg/apis/meta/v1/unstructured"
	"k8s.io/apimachinery/pkg/runtime"
	"k8s.io/apimachinery/pkg/runtime/schema"
	"k8s.io/apimachinery/pkg/util/managedfields"
	"k8s.io/client-go/kubernetes/scheme"
	"k8s.io/kube-openapi/pkg/validation/spec"
	"k8s.io/kubernetes/pkg/registry/apps/deployment"
	"k8s.io/kubernetes/pkg/registry/apps/statefulset"
	"k8s.io/kubernetes/pkg/registry/core/pod"
	"k8s.io/kubernetes/pkg/registry/core/service"
	"sigs.k8s.io/structured-merge-diff/v6/fieldpath"
)

type ssaStep struct {
	Op      string          `json:"op"` // apply or update
	Manager string          `json:"manager"`
	Force   bool            `json:"force,omitempty"`
	Object  json.RawMessage `json:"object"`
}

type ssaPayload struct {
	// OpenAPI is the directory of OpenAPI v3 documents to take types from.
	OpenAPI     string          `json:"openapi"`
	APIVersion  string          `json:"apiVersion"`
	Kind        string          `json:"kind"`
	Subresource string          `json:"subresource,omitempty"`
	Live        json.RawMessage `json:"live"`
	Steps       []ssaStep       `json:"steps"`
}

type ssaAnswer struct {
	Object json.RawMessage `json:"object,omitempty"`
	Error  string          `json:"error,omitempty"`
}

var (
	ssaMu         sync.Mutex
	ssaConverters = map[string]managedfields.TypeConverter{}
)

func ssaConverter(dir string) (managedfields.TypeConverter, error) {
	ssaMu.Lock()
	defer ssaMu.Unlock()
	if tc, ok := ssaConverters[dir]; ok {
		return tc, nil
	}
	files, err := filepath.Glob(filepath.Join(dir, "*.json"))
	if err != nil {
		return nil, err
	}
	if len(files) == 0 {
		return nil, fmt.Errorf("no OpenAPI v3 documents in %s", dir)
	}
	defs := map[string]*spec.Schema{}
	for _, f := range files {
		raw, err := os.ReadFile(f)
		if err != nil {
			return nil, err
		}
		var doc struct {
			Components struct {
				Schemas map[string]*spec.Schema `json:"schemas"`
			} `json:"components"`
		}
		if err := json.Unmarshal(raw, &doc); err != nil {
			return nil, fmt.Errorf("%s: %w", f, err)
		}
		for k, v := range doc.Components.Schemas {
			defs[k] = v
		}
	}
	tc, err := managedfields.NewTypeConverter(defs, false)
	if err != nil {
		return nil, err
	}
	ssaConverters[dir] = tc
	return tc, nil
}

type resetStrategy interface {
	GetResetFields() map[fieldpath.APIVersion]*fieldpath.Set
}

// ssaResetFields is what the apiserver's store passes the field manager:
// the strategy's reset fields as exclude filters.
func ssaResetFields(group, kind, sub string) map[fieldpath.APIVersion]fieldpath.Filter {
	type key struct{ group, kind, sub string }
	strategies := map[key]resetStrategy{
		{"apps", "Deployment", ""}:        deployment.Strategy,
		{"apps", "Deployment", "status"}:  deployment.StatusStrategy,
		{"apps", "StatefulSet", ""}:       statefulset.Strategy,
		{"apps", "StatefulSet", "status"}: statefulset.StatusStrategy,
		{"", "Pod", ""}:                   pod.Strategy,
		{"", "Pod", "status"}:             pod.StatusStrategy,
		{"", "Service", ""}:               service.Strategy,
		{"", "Service", "status"}:         service.StatusStrategy,
	}
	s, ok := strategies[key{group, kind, sub}]
	if !ok {
		return nil
	}
	return fieldpath.NewExcludeFilterSetMap(s.GetResetFields())
}

// schemeCreater makes the typed zero object, as the apiserver's scheme
// does: before-first-apply diffs the live object against it, and its
// non-pointer spec shows up there.
type schemeCreater struct{}

func (schemeCreater) New(gvk schema.GroupVersionKind) (runtime.Object, error) {
	obj, err := scheme.Scheme.New(gvk)
	if err != nil {
		return nil, err
	}
	obj.GetObjectKind().SetGroupVersionKind(gvk)
	return obj, nil
}

type fakeConvertor struct{}

func (fakeConvertor) Convert(in, out, context any) error { return nil }
func (fakeConvertor) ConvertToVersion(in runtime.Object, _ runtime.GroupVersioner) (runtime.Object, error) {
	return in, nil
}
func (fakeConvertor) ConvertFieldLabel(_ schema.GroupVersionKind, _, _ string) (string, string, error) {
	return "", "", fmt.Errorf("not implemented")
}

type fakeDefaulter struct{}

func (fakeDefaulter) Default(runtime.Object) {}

func ssaUnstructured(raw json.RawMessage) (*unstructured.Unstructured, error) {
	u := &unstructured.Unstructured{}
	if err := u.UnmarshalJSON(raw); err != nil {
		return nil, err
	}
	return u, nil
}

func ssaOp(raw json.RawMessage) ([]byte, error) {
	var p ssaPayload
	if err := json.Unmarshal(raw, &p); err != nil {
		return nil, err
	}
	tc, err := ssaConverter(p.OpenAPI)
	if err != nil {
		return nil, err
	}
	gv, err := schema.ParseGroupVersion(p.APIVersion)
	if err != nil {
		return nil, err
	}
	gvk := gv.WithKind(p.Kind)
	fm, err := managedfields.NewDefaultFieldManager(tc, fakeConvertor{}, fakeDefaulter{}, schemeCreater{},
		gvk, gv, p.Subresource, ssaResetFields(gv.Group, p.Kind, p.Subresource))
	if err != nil {
		return nil, err
	}
	live, err := ssaUnstructured(p.Live)
	if err != nil {
		return nil, err
	}
	answers := make([]ssaAnswer, 0, len(p.Steps))
	for _, st := range p.Steps {
		obj, err := ssaUnstructured(st.Object)
		if err != nil {
			return nil, err
		}
		var out runtime.Object
		switch st.Op {
		case "apply":
			out, err = fm.Apply(live, obj, st.Manager, st.Force)
		case "update":
			out = fm.UpdateNoErrors(live, obj, st.Manager)
		default:
			return nil, fmt.Errorf("unknown step op %q", st.Op)
		}
		if err != nil {
			answers = append(answers, ssaAnswer{Error: err.Error()})
			continue
		}
		live = out.(*unstructured.Unstructured)
		shown := live.DeepCopy()
		mf := shown.GetManagedFields()
		for i := range mf {
			mf[i].Time = nil
		}
		shown.SetManagedFields(mf)
		b, err := shown.MarshalJSON()
		if err != nil {
			return nil, err
		}
		answers = append(answers, ssaAnswer{Object: json.RawMessage(strings.TrimSpace(string(b)))})
	}
	return json.Marshal(answers)
}
