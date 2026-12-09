//! Declarations for the CEL type checker. Runtime objects use the engine's map
//! representation so CEL field selection, indexing and presence share one value.
use cel_core::{
    CelType, EvalError, MessageValue, ProtoRegistry, ProtoTypeResolver, ResolvedProtoType,
    StructFieldValue, Value,
};
use kubemu_api_types::{SchemaType, SchemaView};
use std::{any::Any, collections::BTreeMap};

#[derive(Debug, Default)]
pub(super) struct Types(BTreeMap<String, BTreeMap<String, CelType>>);

pub(super) fn escape(key: &str) -> Option<String> {
    if key.is_empty()
        || key.as_bytes()[0].is_ascii_digit()
        || !key
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_.-/".contains(&b))
    {
        return None;
    }
    if matches!(
        key,
        "true"
            | "false"
            | "null"
            | "in"
            | "as"
            | "break"
            | "const"
            | "continue"
            | "else"
            | "for"
            | "function"
            | "if"
            | "import"
            | "let"
            | "loop"
            | "package"
            | "namespace"
            | "return"
            | "var"
            | "void"
            | "while"
    ) {
        return Some(format!("__{key}__"));
    }
    Some(
        key.replace("__", "__underscores__")
            .replace('.', "__dot__")
            .replace('-', "__dash__")
            .replace('/', "__slash__"),
    )
}

/// A CRD schema's `format`; built-in schemas carry no CEL rules.
pub(super) fn format<'a>(s: SchemaView<'a>) -> Option<&'a str> {
    match s {
        SchemaView::Custom(doc) => doc["format"].as_str(),
        _ => None,
    }
}

impl Types {
    pub(super) fn declare(&mut self, s: SchemaView<'_>) -> CelType {
        match s.ty() {
            // Upstream's SchemaDeclType: these formats are CEL types of their own.
            SchemaType::String => match format(s) {
                Some("duration") => CelType::Duration,
                Some("date-time") => CelType::Timestamp,
                _ => CelType::String,
            },
            SchemaType::Integer => CelType::Int,
            SchemaType::Boolean => CelType::Bool,
            SchemaType::Number => CelType::Double,
            SchemaType::Array => {
                CelType::list(s.items().map_or(CelType::Dyn, |items| self.declare(items)))
            }
            SchemaType::Object if s.values().is_some() => {
                CelType::map(CelType::String, self.declare(s.values().unwrap()))
            }
            SchemaType::Object => {
                let mut fields = BTreeMap::new();
                if let SchemaView::Custom(doc) = s
                    && let Some(props) = doc["properties"].as_object()
                {
                    for (key, child) in props {
                        if let Some(key) = escape(key) {
                            fields.insert(key, self.declare(SchemaView::Custom(child)));
                        }
                    }
                }
                let name = format!("kubemu.crd.Object{}", self.0.len());
                self.0.insert(name.clone(), fields);
                CelType::message(&name)
            }
            _ => CelType::Dyn,
        }
    }
}

impl ProtoTypeResolver for Types {
    fn get_field_type(&self, message: &str, field: &str) -> Option<CelType> {
        self.0.get(message)?.get(field).cloned()
    }
    fn has_message(&self, name: &str) -> bool {
        self.0.contains_key(name)
    }
    fn message_field_names(&self, name: &str) -> Option<Vec<String>> {
        Some(self.0.get(name)?.keys().cloned().collect())
    }
    fn is_extension(&self, _: &str, _: &str) -> bool {
        false
    }
    fn get_enum_value(&self, _: &str, _: &str) -> Option<i32> {
        None
    }
    fn resolve_qualified(&self, _: &[&str], _: &str) -> Option<ResolvedProtoType> {
        None
    }
    fn resolve_message_name(&self, name: &str, _: &str) -> Option<String> {
        self.has_message(name).then(|| name.into())
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
}

impl ProtoRegistry for Types {
    fn construct_message(&self, name: &str, _: &[StructFieldValue], _: bool) -> Value {
        Value::error(EvalError::invalid_argument(format!(
            "cannot construct {name}"
        )))
    }
    fn message_field_access(&self, _: &dyn MessageValue, field: &str, _: bool, _: bool) -> Value {
        Value::error(EvalError::field_not_found(field))
    }
    fn message_has_field(&self, _: &dyn MessageValue, _: &str) -> Value {
        Value::Bool(false)
    }
    fn get_extension_value(
        &self,
        _: &dyn MessageValue,
        _: &str,
        _: bool,
        _: bool,
    ) -> Option<Value> {
        None
    }
    fn has_extension(&self, _: &dyn MessageValue, _: &str) -> Option<bool> {
        None
    }
}
