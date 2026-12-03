//! Per-cluster schema lookup for built-in resources and installed CRD versions.
use std::collections::BTreeMap;
use std::sync::Arc;

use serde_json::Value;

use crate::{Schema, Ty, resource, resource_for_kind};

/// A served version from an admitted CRD. The source schema also backs OpenAPI publication.
#[derive(Clone, Debug)]
pub struct CustomVersion {
    pub version: String,
    pub schema: Value,
}

/// Cloning a registry shares its immutable generation with the parent cluster.
#[derive(Clone, Debug, Default)]
pub struct SchemaRegistry {
    groups: Arc<BTreeMap<String, BTreeMap<String, Definition>>>,
}

#[derive(Clone, Debug)]
struct Definition {
    kind: String,
    versions: BTreeMap<String, Arc<Value>>,
}

impl SchemaRegistry {
    /// Replace all served versions together. Call after CRD name acceptance and schema validation.
    pub fn register(
        &mut self,
        group: &str,
        plural: &str,
        kind: &str,
        versions: Vec<CustomVersion>,
    ) {
        let versions = versions
            .into_iter()
            .map(|v| (v.version, Arc::new(v.schema)))
            .collect();
        Arc::make_mut(&mut self.groups)
            .entry(group.into())
            .or_default()
            .insert(
                plural.into(),
                Definition {
                    kind: kind.into(),
                    versions,
                },
            );
    }

    pub fn remove(&mut self, group: &str, plural: &str) {
        let groups = Arc::make_mut(&mut self.groups);
        if let Some(definitions) = groups.get_mut(group) {
            definitions.remove(plural);
            if definitions.is_empty() {
                groups.remove(group);
            }
        }
    }

    pub fn for_resource(&self, group: &str, version: &str, plural: &str) -> Option<SchemaView<'_>> {
        if let Some(r) = resource(group, version, plural) {
            return Some(SchemaView::Builtin(r.schema()));
        }
        let definition = self.groups.get(group)?.get(plural)?;
        Some(SchemaView::Custom(definition.versions.get(version)?))
    }

    pub fn for_kind(&self, group: &str, version: &str, kind: &str) -> Option<SchemaView<'_>> {
        if let Some(r) = resource_for_kind(group, version, kind) {
            return Some(SchemaView::Builtin(r.schema()));
        }
        let definition = self.groups.get(group)?.values().find(|d| d.kind == kind)?;
        Some(SchemaView::Custom(definition.versions.get(version)?))
    }
}

/// A structural schema position. Named properties and additionalProperties can coexist.
#[derive(Clone, Copy, Debug)]
pub enum SchemaView<'a> {
    Builtin(Schema),
    Custom(&'a Value),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SchemaType {
    Object,
    Array,
    String,
    Integer,
    Number,
    Boolean,
    IntOrString,
    Quantity,
    Any,
}

impl<'a> SchemaView<'a> {
    pub fn ty(self) -> SchemaType {
        use SchemaType as T;
        match self {
            Self::Builtin(s) => match s.ty() {
                Ty::Object { .. } | Ty::Map(_) => T::Object,
                Ty::Array(_) => T::Array,
                Ty::String => T::String,
                Ty::Integer => T::Integer,
                Ty::Number => T::Number,
                Ty::Boolean => T::Boolean,
                Ty::IntOrString => T::IntOrString,
                Ty::Quantity => T::Quantity,
                Ty::Any => T::Any,
                Ty::Ref(_) => unreachable!("Schema::ty resolves references"),
            },
            Self::Custom(s) if s["x-kubernetes-int-or-string"] == true => T::IntOrString,
            Self::Custom(s) => match s["type"].as_str() {
                Some("object") => T::Object,
                Some("array") => T::Array,
                Some("string") => T::String,
                Some("integer") => T::Integer,
                Some("number") => T::Number,
                Some("boolean") => T::Boolean,
                _ => T::Any,
            },
        }
    }

    pub fn field(self, name: &str) -> Option<Self> {
        match self {
            Self::Builtin(s) => s.field(name).map(Self::Builtin),
            Self::Custom(s) => s.get("properties")?.get(name).map(Self::Custom),
        }
    }

    pub fn items(self) -> Option<Self> {
        match self {
            Self::Builtin(s) => s.items().map(Self::Builtin),
            Self::Custom(s) => s.get("items").map(Self::Custom),
        }
    }

    pub fn values(self) -> Option<Self> {
        match self {
            Self::Builtin(s) => s.values().map(Self::Builtin),
            Self::Custom(s) => s
                .get("additionalProperties")
                .filter(|v| v.is_object() || **v == true)
                .map(Self::Custom),
        }
    }

    pub fn list_type(self) -> Option<&'a str> {
        match self {
            Self::Builtin(s) => s.list_type(),
            Self::Custom(s) => s["x-kubernetes-list-type"].as_str(),
        }
    }

    pub fn map_keys(self) -> impl Iterator<Item = &'a str> {
        let (builtin, custom) = match self {
            Self::Builtin(s) => (s.map_keys(), None),
            Self::Custom(s) => (&[][..], s["x-kubernetes-list-map-keys"].as_array()),
        };
        builtin
            .iter()
            .copied()
            .chain(custom.into_iter().flatten().filter_map(Value::as_str))
    }

    pub fn map_type(self) -> Option<&'a str> {
        match self {
            Self::Builtin(s) => s.map_type(),
            Self::Custom(s) => s["x-kubernetes-map-type"].as_str(),
        }
    }

    pub fn preserve_unknown_fields(self) -> bool {
        match self {
            Self::Builtin(s) => s.preserve_unknown_fields(),
            Self::Custom(s) => *s == true || s["x-kubernetes-preserve-unknown-fields"] == true,
        }
    }

    pub fn embedded_resource(self) -> bool {
        match self {
            Self::Builtin(s) => s.chain().any(|n| n.ext.embedded_resource),
            Self::Custom(s) => s["x-kubernetes-embedded-resource"] == true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn replacing_served_versions_preserves_fork_and_static_lookup() {
        let mut schemas = SchemaRegistry::default();
        let version = |version: &str| CustomVersion {
            version: version.into(),
            schema: json!({"type":"object","properties":{"spec":{"type":"array",
                "x-kubernetes-list-type":"map","x-kubernetes-list-map-keys":["id"],
                "items":{"type":"object","x-kubernetes-embedded-resource":true,
                "x-kubernetes-preserve-unknown-fields":true,"properties":{"id":{"x-kubernetes-int-or-string":true}}}}}}),
        };
        schemas.register("example.org", "things", "Thing", vec![version("v1")]);
        let fork = schemas.clone();
        schemas.register("example.org", "things", "Thing", vec![version("v2")]);
        let list = fork
            .for_kind("example.org", "v1", "Thing")
            .unwrap()
            .field("spec")
            .unwrap();
        assert_eq!(list.list_type(), Some("map"));
        assert_eq!(list.map_keys().collect::<Vec<_>>(), ["id"]);
        let item = list.items().unwrap();
        assert!(item.embedded_resource() && item.preserve_unknown_fields());
        assert_eq!(item.field("id").unwrap().ty(), SchemaType::IntOrString);
        assert!(
            schemas
                .for_resource("example.org", "v1", "things")
                .is_none()
        );
        assert!(
            schemas
                .for_resource("example.org", "v2", "things")
                .is_some()
        );
        schemas.remove("example.org", "things");
        assert!(schemas.for_kind("example.org", "v2", "Thing").is_none());
        let containers = schemas
            .for_resource("", "v1", "pods")
            .unwrap()
            .field("spec")
            .unwrap()
            .field("containers")
            .unwrap();
        assert_eq!(containers.list_type(), Some("map"));
        assert_eq!(containers.map_keys().collect::<Vec<_>>(), ["name"]);
    }
}
