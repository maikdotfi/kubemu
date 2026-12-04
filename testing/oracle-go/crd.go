package main

import (
	"context"
	"encoding/json"

	crdapi "k8s.io/apiextensions-apiserver/pkg/apis/apiextensions"
	v1 "k8s.io/apiextensions-apiserver/pkg/apis/apiextensions/v1"
	"k8s.io/apiextensions-apiserver/pkg/apiserver/schema"
	"k8s.io/apiextensions-apiserver/pkg/apiserver/schema/cel"
	"k8s.io/apiextensions-apiserver/pkg/registry/customresourcedefinition"
	"k8s.io/apimachinery/pkg/runtime"
	"k8s.io/apimachinery/pkg/util/validation/field"
	celconfig "k8s.io/apiserver/pkg/apis/cel"
	"k8s.io/client-go/kubernetes/scheme"
	apiregistrationv1 "k8s.io/kube-aggregator/pkg/apis/apiregistration/v1"
	"k8s.io/kubernetes/pkg/api/legacyscheme"
	kjson "sigs.k8s.io/json"
)

// smpScheme is client-go's scheme plus CustomResourceDefinitions and
// APIServices, which kubemu serves as built-in kinds. A copy, so
// client-go's own scheme is left alone.
var smpScheme = func() *runtime.Scheme {
	s := runtime.NewScheme()
	if err := scheme.AddToScheme(s); err != nil {
		panic(err)
	}
	if err := v1.AddToScheme(s); err != nil {
		panic(err)
	}
	if err := apiregistrationv1.AddToScheme(s); err != nil {
		panic(err)
	}
	return s
}()

func init() {
	strategies[v1.SchemeGroupVersion.Group+"/CustomResourceDefinition"] = struct {
		plural string
		s      strategy
	}{"customresourcedefinitions", customresourcedefinition.NewStrategy(legacyscheme.Scheme)}
}

// crdCEL uses the same schema conversion, compilation and cost tracking as the CRD handler.
func crdCEL(payload json.RawMessage) ([]byte, error) {
	var p struct {
		Schema       v1.JSONSchemaProps `json:"schema"`
		Object       any                `json:"object"`
		Old          any                `json:"old"`
		Budget       int64              `json:"budget"`
		ResourceRoot bool               `json:"resourceRoot"`
	}
	if err := kjson.UnmarshalCaseSensitivePreserveInts(payload, &p); err != nil {
		return nil, err
	}
	var props crdapi.JSONSchemaProps
	if err := v1.Convert_v1_JSONSchemaProps_To_apiextensions_JSONSchemaProps(&p.Schema, &props, nil); err != nil {
		return nil, err
	}
	s, err := schema.NewStructural(&props)
	if err != nil {
		return nil, err
	}
	validator := cel.NewValidator(s, p.ResourceRoot, celconfig.PerCallLimit)
	errors, remaining := validator.Validate(context.Background(), field.NewPath("spec"), s, p.Object, p.Old, p.Budget)
	messages := make([]string, len(errors))
	for i, e := range errors {
		messages[i] = e.Detail
	}
	return json.Marshal(map[string]any{"remaining": remaining, "messages": messages})
}
