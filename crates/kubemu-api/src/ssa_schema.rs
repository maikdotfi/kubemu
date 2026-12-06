//! Schemas for server-side apply (ADR 0025): [`kubemu_ssa::Type`] over
//! the built-in arena, converted as kube-openapi's `schemaconv` converts
//! OpenAPI to structured-merge-diff's model, but lazily, one position at a
//! time. Custom resources add their own variant (ADR 0026).

use std::sync::Arc;

use kubemu_api_types::{Schema, Ty};
use kubemu_ssa::{Atom, ListType, MapType, Relationship, Scalar};
use serde_json::{Value, json};

const RAW_EXTENSION: &str = "io.k8s.apimachinery.pkg.runtime.RawExtension";

#[derive(Clone, Debug)]
pub enum SchemaType {
    Builtin(Schema),
    /// A position in a CRD version's structural schema.
    Custom(CustomNode),
    /// `__untyped_deduced_`: anything, maps granular.
    Deduced,
    /// `__untyped_atomic_`: anything, owned whole.
    UntypedAtomic,
}

impl SchemaType {
    fn untyped(map_elem: SchemaType, map_rel: Relationship) -> Atom<Self> {
        Atom {
            scalar: Some(Scalar::Untyped),
            list: Some(ListType {
                elem: SchemaType::UntypedAtomic,
                rel: Relationship::Atomic,
                keys: Vec::new(),
            }),
            map: Some(MapType {
                elem: Some(map_elem),
                rel: map_rel,
            }),
        }
    }
}

/// A node of a custom resource's schema, as the apiserver publishes it for
/// apply (`buildKubeNative`): the root and every
/// `x-kubernetes-embedded-resource` get `apiVersion`, `kind` and an
/// `ObjectMeta` `metadata`.
#[derive(Clone, Debug)]
pub struct CustomNode {
    root: Arc<Value>,
    /// JSON pointer into `root`.
    pointer: String,
    kube_native: bool,
}

impl CustomNode {
    /// The type of a custom resource with this `openAPIV3Schema`.
    pub fn root(schema: Arc<Value>) -> Self {
        Self {
            root: schema,
            pointer: String::new(),
            kube_native: true,
        }
    }

    fn node(&self) -> &Value {
        self.root.pointer(&self.pointer).unwrap_or(&Value::Null)
    }

    fn child(&self, path: &[&str]) -> Option<Self> {
        let mut pointer = self.pointer.clone();
        for p in path {
            pointer.push('/');
            pointer.push_str(&p.replace('~', "~0").replace('/', "~1"));
        }
        let v = self.root.pointer(&pointer)?;
        Some(Self {
            kube_native: v["x-kubernetes-embedded-resource"] == true,
            root: self.root.clone(),
            pointer,
        })
    }

    fn string() -> Self {
        Self {
            root: Arc::new(json!({"type": "string"})),
            pointer: String::new(),
            kube_native: false,
        }
    }

    fn atom(&self) -> Atom<SchemaType> {
        let s = self.node();
        let custom = |n: Self| SchemaType::Custom(n);
        if s["x-kubernetes-int-or-string"] == true {
            return scalar(Scalar::Untyped);
        }
        let map_rel = match s["x-kubernetes-map-type"].as_str() {
            Some("atomic") => Relationship::Atomic,
            _ => Relationship::Separable,
        };
        match s["type"].as_str() {
            Some("object") => {
                let elem = match self.child(&["additionalProperties"]) {
                    Some(v) if v.node().is_object() => Some(custom(v)),
                    _ => (s["x-kubernetes-preserve-unknown-fields"] == true || !self.has_fields())
                        .then_some(SchemaType::Deduced),
                };
                Atom {
                    scalar: None,
                    list: None,
                    map: Some(MapType { elem, rel: map_rel }),
                }
            }
            Some("array") => {
                let (rel, keys) = match s["x-kubernetes-list-type"].as_str() {
                    Some("set") => (Relationship::Associative, Vec::new()),
                    Some("map") => (
                        Relationship::Associative,
                        s["x-kubernetes-list-map-keys"]
                            .as_array()
                            .into_iter()
                            .flatten()
                            .filter_map(Value::as_str)
                            .map(str::to_owned)
                            .collect(),
                    ),
                    _ => (Relationship::Atomic, Vec::new()),
                };
                let elem = self.child(&["items"]).map_or(SchemaType::Deduced, custom);
                Atom {
                    scalar: None,
                    list: Some(ListType { elem, rel, keys }),
                    map: None,
                }
            }
            Some("string") => match s["format"].as_str() {
                None | Some("") | Some("byte") => scalar(Scalar::String),
                _ => scalar(Scalar::Untyped),
            },
            Some("integer" | "number") => scalar(Scalar::Numeric),
            Some("boolean") => scalar(Scalar::Boolean),
            _ => SchemaType::untyped(SchemaType::Deduced, map_rel),
        }
    }

    fn field(&self, name: &str) -> Option<SchemaType> {
        if self.kube_native {
            match name {
                "metadata" => {
                    return Schema::definition("io.k8s.apimachinery.pkg.apis.meta.v1.ObjectMeta")
                        .map(SchemaType::Builtin);
                }
                "apiVersion" | "kind" => return Some(SchemaType::Custom(Self::string())),
                _ => {}
            }
        }
        self.child(&["properties", name]).map(SchemaType::Custom)
    }

    fn has_fields(&self) -> bool {
        self.kube_native
            || self.node()["properties"]
                .as_object()
                .is_some_and(|p| !p.is_empty())
    }
}

fn map_rel(s: Schema) -> Relationship {
    match s.map_type() {
        Some("atomic") => Relationship::Atomic,
        _ => Relationship::Separable,
    }
}

fn is_raw_extension(s: Schema) -> bool {
    // Looked up once: every typed node visit asks (issue #49).
    static RAW: std::sync::OnceLock<Option<kubemu_api_types::SchemaId>> =
        std::sync::OnceLock::new();
    let raw = *RAW.get_or_init(|| Schema::definition(RAW_EXTENSION).map(Schema::id));
    let mut id = s.id();
    loop {
        if Some(id) == raw {
            return true;
        }
        match kubemu_api_types::node(id).ty {
            Ty::Ref(next) => id = next,
            _ => return false,
        }
    }
}

fn scalar(s: Scalar) -> Atom<SchemaType> {
    Atom {
        scalar: Some(s),
        list: None,
        map: None,
    }
}

impl kubemu_ssa::Type for SchemaType {
    fn atom(&self) -> Atom<Self> {
        let s = match self {
            Self::Deduced => return Self::untyped(Self::Deduced, Relationship::Separable),
            Self::UntypedAtomic => return Self::untyped(Self::UntypedAtomic, Relationship::Atomic),
            Self::Custom(c) => return c.atom(),
            Self::Builtin(s) => *s,
        };
        if is_raw_extension(s) {
            return Self::untyped(Self::UntypedAtomic, Relationship::Atomic);
        }
        match s.ty() {
            Ty::Ref(_) => unreachable!("ty() resolves references"),
            Ty::Object { fields, .. } => Atom {
                scalar: None,
                list: None,
                map: Some(MapType {
                    elem: (s.preserve_unknown_fields() || fields.is_empty())
                        .then_some(Self::Deduced),
                    rel: map_rel(s),
                }),
            },
            Ty::Map(v) => Atom {
                scalar: None,
                list: None,
                map: Some(MapType {
                    elem: Some(Self::Builtin(Schema::from_id(*v))),
                    rel: map_rel(s),
                }),
            },
            // No `type` at all: a scalar, list or map, as schemaconv makes it.
            Ty::Any if s.untyped() => Self::untyped(Self::Deduced, map_rel(s)),
            Ty::Any => Atom {
                scalar: None,
                list: None,
                map: Some(MapType {
                    elem: Some(Self::Deduced),
                    rel: map_rel(s),
                }),
            },
            Ty::Array(items) => {
                let (rel, keys) = match (s.list_type(), s.patch_strategy()) {
                    (Some("set"), _) => (Relationship::Associative, Vec::new()),
                    (Some("map"), _) => (
                        Relationship::Associative,
                        s.map_keys().iter().map(|k| (*k).to_owned()).collect(),
                    ),
                    (Some(_), _) => (Relationship::Atomic, Vec::new()),
                    (None, Some("merge" | "merge,retainKeys")) => (
                        Relationship::Associative,
                        s.merge_key()
                            .map(|k| vec![k.to_owned()])
                            .unwrap_or_default(),
                    ),
                    _ => (Relationship::Atomic, Vec::new()),
                };
                Atom {
                    scalar: None,
                    list: Some(ListType {
                        elem: Self::Builtin(Schema::from_id(*items)),
                        rel,
                        keys,
                    }),
                    map: None,
                }
            }
            Ty::String => match s.format() {
                None | Some("") | Some("byte") => scalar(Scalar::String),
                _ => scalar(Scalar::Untyped),
            },
            Ty::Integer | Ty::Number => scalar(Scalar::Numeric),
            Ty::Boolean => scalar(Scalar::Boolean),
            Ty::IntOrString | Ty::Quantity => scalar(Scalar::Untyped),
        }
    }

    fn field(&self, name: &str) -> Option<Self> {
        match self {
            Self::Builtin(s) if !is_raw_extension(*s) => s.field(name).map(Self::Builtin),
            Self::Custom(c) => c.field(name),
            _ => None,
        }
    }

    fn field_default(&self, name: &str) -> Option<Value> {
        match self {
            Self::Builtin(s) => serde_json::from_str(s.field(name)?.default()?).ok(),
            Self::Custom(c) => {
                let d = &c.node()["properties"][name]["default"];
                (!d.is_null()).then(|| d.clone())
            }
            _ => None,
        }
    }

    fn has_fields(&self) -> bool {
        match self {
            Self::Builtin(s) => s.fields().next().is_some(),
            Self::Custom(c) => c.has_fields(),
            _ => false,
        }
    }

    fn is_deduced(&self) -> bool {
        matches!(self, Self::Deduced)
    }
}
