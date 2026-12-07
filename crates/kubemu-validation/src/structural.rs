//! Structural CRD schema nodes, compiled once when a definition is installed.
use std::collections::{BTreeMap, BTreeSet};

use kubemu_api_types::SchemaView;
use serde_json::Value;

use crate::{Cause, crd_cel::Rule, field};

#[derive(Debug)]
pub struct Structural {
    source: Value,
    properties: BTreeMap<String, Structural>,
    additional: Option<Box<Structural>>,
    items: Option<Box<Structural>>,
    pattern: Option<regex::Regex>,
    rules: Vec<ValidationRule>,
}

#[derive(Debug)]
struct ValidationRule {
    expression: Rule,
    message: String,
    message_expression: Option<Rule>,
    field_path: String,
    reason: &'static str,
    /// The rule's source, and what an evaluation error names it by
    /// (`ruleErrorString`: its message if it has one).
    source: String,
    error_name: String,
}

fn child(path: &str, name: &str) -> String {
    if path.is_empty() {
        name.to_owned()
    } else {
        format!("{path}.{name}")
    }
}

impl Structural {
    pub fn compile(s: &Value, path: &str) -> Result<Self, Cause> {
        Self::compile_node(s, path, Some(1), true, &mut 0)
    }

    fn compile_node(
        s: &Value,
        path: &str,
        cardinality: Option<u64>,
        correlatable: bool,
        total: &mut u64,
    ) -> Result<Self, Cause> {
        let view = SchemaView::Custom(s);
        let invalid = |msg: &str| field::invalid_json(path, s, msg);
        if !s.is_object()
            || !(matches!(
                s["type"].as_str(),
                Some("object" | "array" | "string" | "number" | "integer" | "boolean")
            ) || (s.get("type").is_none()
                && (view.preserve_unknown_fields() || s["x-kubernetes-int-or-string"] == true)))
        {
            return Err(invalid("must specify a structural type"));
        }
        let mut properties = BTreeMap::new();
        if let Some(props) = s["properties"].as_object() {
            for (name, prop) in props {
                properties.insert(
                    name.clone(),
                    Self::compile_node(
                        prop,
                        &format!("{path}.properties[{name}]"),
                        cardinality,
                        correlatable,
                        total,
                    )?,
                );
            }
        }
        let items = s
            .get("items")
            .map(|v| {
                Self::compile_node(
                    v,
                    &child(path, "items"),
                    cardinality
                        .zip(s["maxItems"].as_u64())
                        .map(|(a, b)| a.saturating_mul(b)),
                    correlatable && s["x-kubernetes-list-type"] == "map",
                    total,
                )
                .map(Box::new)
            })
            .transpose()?;
        if s["type"] == "array" && items.is_none() {
            return Err(field::required(&child(path, "items"), "must be specified"));
        }
        if let Some(list) = view.list_type() {
            if s["type"] != "array" || !matches!(list, "set" | "map" | "atomic") {
                return Err(invalid("invalid x-kubernetes-list-type"));
            }
            if list == "map"
                && (view.map_keys().next().is_none()
                    || view
                        .map_keys()
                        .any(|k| s["items"]["properties"].get(k).is_none()))
            {
                return Err(invalid("list map keys must name item properties"));
            }
        }
        if view.embedded_resource() && s["type"] != "object" {
            return Err(invalid("embedded resources must be objects"));
        }
        let additional = s
            .get("additionalProperties")
            .filter(|v| v.is_object())
            .map(|v| {
                Self::compile_node(
                    v,
                    &child(path, "additionalProperties"),
                    cardinality
                        .zip(s["maxProperties"].as_u64())
                        .map(|(a, b)| a.saturating_mul(b)),
                    correlatable,
                    total,
                )
                .map(Box::new)
            })
            .transpose()?;
        let pattern = s["pattern"]
            .as_str()
            .map(regex::Regex::new)
            .transpose()
            .map_err(|e| invalid(&e.to_string()))?;
        let mut rules = Vec::new();
        for (i, spec) in s["x-kubernetes-validations"]
            .as_array()
            .into_iter()
            .flatten()
            .enumerate()
        {
            let src = spec["rule"].as_str().unwrap_or("");
            let optional = spec["optionalOldSelf"] == true;
            let rule = Rule::compile_expression(view, src, optional, cel_core::CelType::Bool)
                .map_err(|e| {
                    field::invalid(
                        &format!("{path}.x-kubernetes-validations[{i}].rule"),
                        src,
                        &e,
                    )
                })?;
            if optional && !rule.transition {
                return Err(invalid(
                    "optionalOldSelf may only be set on transition rules",
                ));
            }
            let message_expression = spec["messageExpression"]
                .as_str()
                .filter(|s| !s.is_empty())
                .map(|source| {
                    Rule::compile_expression(view, source, optional, cel_core::CelType::String)
                })
                .transpose()
                .map_err(|e| invalid(&e))?;
            if !correlatable && rule.transition {
                return Err(invalid(
                    "oldSelf cannot be used on the uncorrelatable portion of the schema",
                ));
            }
            let multiplier = cardinality
                .unwrap_or_else(|| 3 * 1024 * 1024 / (crate::crd_cel::cost::min_size(s) + 1));
            for cost in std::iter::once(rule.cost).chain(message_expression.iter().map(|r| r.cost))
            {
                let estimated = cost.saturating_mul(multiplier);
                if estimated > 10_000_000 {
                    return Err(invalid(
                        "estimated rule cost exceeds budget (try simplifying the rule, or adding maxItems, maxProperties, and maxLength where arrays, maps, and strings are declared)",
                    ));
                }
                *total = total.saturating_add(estimated);
                if *total > 100_000_000 {
                    return Err(invalid(
                        "x-kubernetes-validations estimated rule cost total for entire OpenAPIv3 schema exceeds budget",
                    ));
                }
            }
            let reason = match spec["reason"].as_str() {
                None | Some("FieldValueInvalid") => "FieldValueInvalid",
                Some("FieldValueForbidden") => "FieldValueForbidden",
                Some("FieldValueRequired") => "FieldValueRequired",
                Some("FieldValueDuplicate") => "FieldValueDuplicate",
                _ => return Err(invalid("unsupported validation reason")),
            };
            rules.push(ValidationRule {
                expression: rule,
                message: spec["message"]
                    .as_str()
                    .filter(|m| !m.is_empty())
                    .map_or_else(|| format!("failed rule: {src}"), str::to_owned),
                message_expression,
                reason,
                field_path: spec["fieldPath"].as_str().unwrap_or("").into(),
                source: src.to_owned(),
                error_name: spec["message"]
                    .as_str()
                    .filter(|m| !m.is_empty())
                    .unwrap_or(src)
                    .trim()
                    .to_owned(),
            });
        }
        Ok(Self {
            source: s.clone(),
            properties,
            additional,
            items,
            pattern,
            rules,
        })
    }

    pub fn source(&self) -> &Value {
        &self.source
    }

    pub fn normalize(&self, obj: &mut Value, path: &str, root: bool, unknown: &mut Vec<String>) {
        if let Some(m) = obj.as_object_mut() {
            for (key, s) in &self.properties {
                if m.get(key).is_some_and(Value::is_null) && s.source["nullable"] != true {
                    m.remove(key);
                }
                if !m.contains_key(key)
                    && let Some(v) = s.source.get("default")
                {
                    m.insert(key.clone(), v.clone());
                }
            }
            m.retain(|key, value| {
                if (root || self.source["x-kubernetes-embedded-resource"] == true)
                    && matches!(key.as_str(), "metadata" | "apiVersion" | "kind")
                {
                    return true;
                }

                let p = child(path, key);
                if let Some(s) = self.properties.get(key).or(self.additional.as_deref()) {
                    s.normalize(value, &p, false, unknown);
                } else if !(self.source["x-kubernetes-preserve-unknown-fields"] == true
                    || self.source["additionalProperties"] == true
                    || (root || self.source["x-kubernetes-embedded-resource"] == true)
                        && matches!(key.as_str(), "metadata" | "apiVersion" | "kind"))
                {
                    unknown.push(p);
                    return false;
                }
                true
            });
        }
        if let (Some(items), Some(values)) = (&self.items, obj.as_array_mut()) {
            for (i, v) in values.iter_mut().enumerate() {
                items.normalize(v, &format!("{path}[{i}]"), false, unknown);
            }
        }
    }

    pub fn validate(
        &self,
        obj: &Value,
        old: Option<&Value>,
        path: &str,
        budget: &mut i64,
        errors: &mut Vec<Cause>,
    ) {
        let s = &self.source;
        if obj.is_null() && s["nullable"] == true {
            return;
        }
        let correct = if s["x-kubernetes-int-or-string"] == true {
            obj.is_i64() || obj.is_string()
        } else {
            match s["type"].as_str() {
                Some("array") => obj.is_array(),
                Some("object") => obj.is_object(),
                Some("integer") => obj.is_i64(),
                Some("number") => obj.is_number(),
                Some("string") => obj.is_string(),
                Some("boolean") => obj.is_boolean(),
                _ => true,
            }
        };
        if !correct {
            errors.push(field::invalid_json(
                path,
                obj,
                &format!(
                    "must be of type {}",
                    s["type"].as_str().unwrap_or("integer or string")
                ),
            ));
            return;
        }
        if let Some(allowed) = s["enum"].as_array()
            && !allowed.contains(obj)
        {
            errors.push(field::invalid_json(
                path,
                obj,
                "value is not in the enumeration",
            ));
        }
        if let Some(n) = obj.as_f64() {
            if s["minimum"]
                .as_f64()
                .is_some_and(|min| n < min || n == min && s["exclusiveMinimum"] == true)
            {
                errors.push(field::invalid_json(path, obj, "value is below the minimum"));
            }
            if s["maximum"]
                .as_f64()
                .is_some_and(|max| n > max || n == max && s["exclusiveMaximum"] == true)
            {
                errors.push(field::invalid_json(path, obj, "value exceeds the maximum"));
            }
        }
        if let Some(text) = obj.as_str() {
            self.size_limits(
                text.chars().count(),
                "minLength",
                "maxLength",
                path,
                obj,
                errors,
            );
            if self.pattern.as_ref().is_some_and(|p| !p.is_match(text)) {
                errors.push(field::invalid_json(
                    path,
                    obj,
                    "value does not match the pattern",
                ));
            }
        }
        if let Some(m) = obj.as_object() {
            self.size_limits(m.len(), "minProperties", "maxProperties", path, obj, errors);
            for name in s["required"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
            {
                if !m.contains_key(name) {
                    errors.push(field::required(&child(path, name), ""));
                }
            }
            for (k, v) in m {
                if let Some(schema) = self.properties.get(k).or(self.additional.as_deref()) {
                    schema.validate(
                        v,
                        old.and_then(|o| o.get(k)),
                        &child(path, k),
                        budget,
                        errors,
                    );
                }
            }
        }
        if let (Some(values), Some(items)) = (obj.as_array(), &self.items) {
            self.size_limits(values.len(), "minItems", "maxItems", path, obj, errors);
            let mut seen = BTreeSet::new();
            let keys = SchemaView::Custom(s).map_keys().collect::<Vec<_>>();
            let key = |v: &Value| {
                keys.iter()
                    .map(|k| v.get(k).map(Value::to_string))
                    .collect::<Vec<_>>()
            };
            let map = s["x-kubernetes-list-type"] == "map";
            let old_items: BTreeMap<_, _> = old
                .filter(|_| map)
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .map(|v| (key(v), v))
                .collect();
            for (i, v) in values.iter().enumerate() {
                let item_path = format!("{path}[{i}]");
                let k = key(v);
                let old = old_items.get(&k).copied();
                if (map || s["x-kubernetes-list-type"] == "set")
                    && !seen.insert(if map { k } else { vec![Some(v.to_string())] })
                {
                    errors.push(field::invalid_json(&item_path, v, "duplicate list entry"));
                }
                items.validate(v, old, &item_path, budget, errors);
            }
        }
        for rule in &self.rules {
            if *budget < 0 {
                break;
            }
            let field = format!("{path}{}", rule.field_path);
            match rule
                .expression
                .evaluate(SchemaView::Custom(s), obj, old, budget)
            {
                Ok(true) => {}
                Ok(false) => {
                    let mut msg = rule.message.clone();
                    if let Some(expr) = &rule.message_expression {
                        match expr.eval_value(SchemaView::Custom(s), obj, old, budget) {
                            Ok(cel_core::Value::String(text))
                                if !text.trim().is_empty()
                                    && !text.contains(['\n', '\r'])
                                    && text.len() <= 5120 =>
                            {
                                msg = text.to_string()
                            }
                            Err(e) if *budget < 0 => msg = e,
                            _ => {}
                        }
                    }
                    let mut cause = field::invalid(&field, s["type"].as_str().unwrap_or(""), &msg);
                    cause.reason = rule.reason;
                    errors.push(cause);
                }
                Err(e) => {
                    let suffix = format!(" evaluating rule: {}", rule.source);
                    let e = match e.strip_suffix(&suffix) {
                        Some(head) => format!("{head} evaluating rule: {}", rule.error_name),
                        None => e,
                    };
                    errors.push(field::invalid(path, s["type"].as_str().unwrap_or(""), &e))
                }
            }
        }
    }

    fn size_limits(
        &self,
        n: usize,
        min: &str,
        max: &str,
        path: &str,
        value: &Value,
        errors: &mut Vec<Cause>,
    ) {
        for (k, failed) in [
            (
                min,
                self.source[min].as_u64().is_some_and(|v| (n as u64) < v),
            ),
            (max, self.source[max].as_u64().is_some_and(|v| n as u64 > v)),
        ] {
            if failed {
                errors.push(field::invalid_json(
                    path,
                    value,
                    &format!("violates {k} {}", self.source[k]),
                ));
            }
        }
    }
}
