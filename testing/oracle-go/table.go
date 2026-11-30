package main

// Server-side Table output (`Accept: application/json;as=Table;...`), as
// the apiserver's TableConvertor makes it with the printers in
// k8s.io/kubernetes/pkg/printers/internalversion:
//
//	table         the Table of one object, or of a list of them, without
//	              the rows' embedded objects (asTable replaces those)
//
// `oracle-go tablecolumns` prints the column definitions per kind, which
// kubemu vendors (crates/kubemu-api/table-columns.json).

import (
	"context"
	"encoding/json"
	"fmt"
	"os"
	"sort"
	"time"

	"k8s.io/apimachinery/pkg/api/meta"
	metav1 "k8s.io/apimachinery/pkg/apis/meta/v1"
	"k8s.io/apimachinery/pkg/runtime"
	"k8s.io/apimachinery/pkg/runtime/schema"
	"k8s.io/kubernetes/pkg/api/legacyscheme"
	"k8s.io/kubernetes/pkg/printers"
	printersinternal "k8s.io/kubernetes/pkg/printers/internalversion"
	printerstorage "k8s.io/kubernetes/pkg/printers/storage"
)

var tableConvertor = printerstorage.TableConvertor{TableGenerator: printers.NewTableGenerator().With(printersinternal.AddHandlers)}

type tablePayload struct {
	APIVersion string `json:"apiVersion"`
	Kind       string `json:"kind"`
	// Items are versioned objects of one kind, not defaulted.
	Items []json.RawMessage `json:"items"`
	// List prints Items as a list (StorageClass marks its default only
	// then); otherwise Items has one object.
	List bool `json:"list,omitempty"`
}

// toInternal converts without defaulting: kubemu prints stored objects,
// which are defaulted already.
func toInternal(raw json.RawMessage) (runtime.Object, schema.GroupVersionKind, error) {
	obj, gvk, err := decodeTyped(raw)
	if err != nil {
		return nil, gvk, err
	}
	in, err := legacyscheme.Scheme.ConvertToVersion(obj, schema.GroupVersion{Group: gvk.Group, Version: runtime.APIVersionInternal})
	return in, gvk, err
}

func tableOp(raw json.RawMessage) ([]byte, error) {
	var p tablePayload
	if err := json.Unmarshal(raw, &p); err != nil {
		return nil, err
	}
	gv, err := schema.ParseGroupVersion(p.APIVersion)
	if err != nil {
		return nil, err
	}
	gvk := gv.WithKind(p.Kind)
	var objs []runtime.Object
	for _, it := range p.Items {
		o, _, err := toInternal(it)
		if err != nil {
			return nil, err
		}
		objs = append(objs, o)
	}
	var target runtime.Object
	if p.List {
		l, err := legacyscheme.Scheme.New(schema.GroupVersionKind{Group: gvk.Group, Version: runtime.APIVersionInternal, Kind: gvk.Kind + "List"})
		if err != nil {
			return nil, err
		}
		if err := meta.SetList(l, objs); err != nil {
			return nil, err
		}
		target = l
	} else if len(objs) == 1 {
		target = objs[0]
	} else {
		return nil, fmt.Errorf("want one item, got %d", len(objs))
	}
	// The printers read the wall clock; retry until the whole call fell
	// within one second, so kubemu can print with the same `now` (the
	// fuzz uses whole-second timestamps).
	for {
		t0 := time.Now()
		t, err := tableConvertor.ConvertToTable(context.Background(), target, &metav1.TableOptions{})
		if err != nil {
			return nil, err
		}
		if time.Now().Unix() != t0.Unix() {
			continue
		}
		for i := range t.Rows {
			t.Rows[i].Object = runtime.RawExtension{}
		}
		tj, err := json.Marshal(t)
		if err != nil {
			return nil, err
		}
		return json.Marshal(map[string]any{"now": t0.Unix(), "table": json.RawMessage(tj)})
	}
}

// printTableColumns writes the column definitions of every kind kubemu
// stores, keyed "group/Kind", from a Table of an empty object.
func printTableColumns() error {
	keys := make([]string, 0, len(strategies))
	for k := range strategies {
		keys = append(keys, k)
	}
	sort.Strings(keys)
	out := map[string][]metav1.TableColumnDefinition{}
	for _, k := range keys {
		var group, kind string
		for i := range k {
			if k[i] == '/' {
				group, kind = k[:i], k[i+1:]
			}
		}
		obj, err := legacyscheme.Scheme.New(schema.GroupVersionKind{Group: group, Version: runtime.APIVersionInternal, Kind: kind})
		if err != nil {
			return err
		}
		t, err := tableConvertor.ConvertToTable(context.Background(), obj, &metav1.TableOptions{})
		if err != nil {
			return fmt.Errorf("%s: %w", k, err)
		}
		out[k] = t.ColumnDefinitions
	}
	enc := json.NewEncoder(os.Stdout)
	enc.SetIndent("", "  ")
	return enc.Encode(out)
}
