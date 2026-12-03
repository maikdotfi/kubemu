//! Schemas for server-side apply (ADR 0025): [`kubemu_ssa::Type`] over
//! the built-in arena, converted as kube-openapi's `schemaconv` converts
//! OpenAPI to structured-merge-diff's model, but lazily, one position at a
//! time. Custom resources add their own variant (ADR 0026).

use kubemu_api_types::{Schema, Ty};
use kubemu_ssa::{Atom, ListType, MapType, Relationship, Scalar};
use serde_json::Value;

const RAW_EXTENSION: &str = "io.k8s.apimachinery.pkg.runtime.RawExtension";

#[derive(Clone, Copy, Debug)]
pub enum SchemaType {
    Builtin(Schema),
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

fn map_rel(s: Schema) -> Relationship {
    match s.map_type() {
        Some("atomic") => Relationship::Atomic,
        _ => Relationship::Separable,
    }
}

fn is_raw_extension(s: Schema) -> bool {
    let raw = Schema::definition(RAW_EXTENSION).map(Schema::id);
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
            _ => None,
        }
    }

    fn field_default(&self, name: &str) -> Option<Value> {
        let Self::Builtin(s) = self else { return None };
        serde_json::from_str(s.field(name)?.default()?).ok()
    }

    fn has_fields(&self) -> bool {
        matches!(self, Self::Builtin(s) if s.fields().next().is_some())
    }

    fn is_deduced(&self) -> bool {
        matches!(self, Self::Deduced)
    }
}
