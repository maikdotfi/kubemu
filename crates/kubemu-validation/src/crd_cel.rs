//! CEL bindings for structural CRD schemas (ADR 0026).
pub(super) mod cost;
mod library;
mod types;
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::sync::Arc;

use cel_core::{
    BinaryOp, CelType, EvalError, EvaluationMeter, Expr, ListOperations, MapActivation, MapKey,
    Program, SpannedExpr, Value, ValueList,
};
use kubemu_api_types::{SchemaType, SchemaView};
use serde_json::Value as Json;

#[derive(Clone, Debug)]
enum ListKind {
    Set,
    Map(Vec<MapKey>),
}

impl ListKind {
    fn same_key(&self, left: &Value, right: &Value) -> bool {
        match self {
            Self::Set => left == right,
            Self::Map(keys) => match (left, right) {
                (Value::Map(a), Value::Map(b)) => keys.iter().all(|k| a.get(k) == b.get(k)),
                _ => false,
            },
        }
    }
}

impl ListOperations for ListKind {
    fn equal(&self, left: &[Value], right: &[Value]) -> bool {
        if left.len() != right.len() {
            return false;
        }
        let mut matched = vec![false; left.len()];
        for item in right {
            let Some(i) = left.iter().position(|v| self.same_key(v, item)) else {
                return false;
            };
            if matched[i] || left[i] != *item {
                return false;
            }
            matched[i] = true;
        }
        true
    }

    fn add(&self, left: &[Value], right: &[Value]) -> Value {
        let mut merged = left.to_vec();
        for v in right {
            match self {
                Self::Set if merged.contains(v) => continue,
                Self::Map(_) => {
                    if let Some(i) = left.iter().position(|item| self.same_key(item, v)) {
                        merged[i] = v.clone();
                        continue;
                    }
                }
                Self::Set => {}
            }
            merged.push(v.clone());
        }
        Value::List(ValueList::with_operations(merged, Arc::new(self.clone())))
    }
}

fn binding(schema: Option<SchemaView<'_>>, value: &Json) -> Value {
    match value {
        Json::Null => Value::Null,
        Json::Bool(v) => Value::Bool(*v),
        Json::Number(v) => {
            if schema.is_some_and(|s| s.ty() == SchemaType::Number) {
                Value::Double(v.as_f64().unwrap())
            } else if let Some(i) = v.as_i64() {
                Value::Int(i)
            } else {
                Value::Double(v.as_f64().unwrap())
            }
        }
        // As upstream's UnstructuredToVal: a value that does not parse is
        // an error the rule reports, not a string.
        Json::String(v) => match schema.and_then(types::format) {
            Some("duration") => cel_core::time::parse_duration(v).map_or_else(
                |e| {
                    Value::error(EvalError::invalid_argument(format!(
                        "Invalid duration {v}: {e}"
                    )))
                },
                Value::Duration,
            ),
            Some("date-time") => cel_core::time::parse_timestamp(v).map_or_else(
                |e| {
                    Value::error(EvalError::invalid_argument(format!(
                        "Invalid datetime {v}: {e}"
                    )))
                },
                Value::Timestamp,
            ),
            _ => Value::from(v.as_str()),
        },
        Json::Object(m) => Value::map(m.iter().filter_map(|(key, value)| {
            let child = schema.and_then(|s| s.field(key).or_else(|| s.values()));
            let key =
                if schema.is_some_and(|s| s.ty() == SchemaType::Object && s.values().is_none()) {
                    if child.is_none() || value.is_null() {
                        return None;
                    }
                    types::escape(key)?
                } else {
                    key.clone()
                };
            Some((key, binding(child, value)))
        })),
        Json::Array(items) => {
            let child = schema.and_then(SchemaView::items);
            let elements = items.iter().map(|v| binding(child, v)).collect::<Vec<_>>();
            let ops = match schema.and_then(SchemaView::list_type) {
                Some("set") => ListKind::Set,
                Some("map") => ListKind::Map(
                    schema
                        .into_iter()
                        .flat_map(SchemaView::map_keys)
                        .map(|k| {
                            MapKey::String(types::escape(k).unwrap_or_else(|| k.into()).into())
                        })
                        .collect(),
                ),
                _ => return Value::list(elements),
            };
            Value::List(ValueList::with_operations(elements, Arc::new(ops)))
        }
    }
}

/// A checked validation expression at one location in the structural schema.
#[derive(Clone, Debug)]
pub struct Rule {
    program: Program,
    pub(super) transition: bool,
    pub(super) cost: u64,
    optional: bool,
}

impl Rule {
    pub fn compile(schema: SchemaView<'_>, source: &str) -> Result<Self, String> {
        Self::compile_expression(schema, source, false, CelType::Bool)
    }
    pub(super) fn compile_expression(
        schema: SchemaView<'_>,
        source: &str,
        optional: bool,
        result_type: CelType,
    ) -> Result<Self, String> {
        let mut declarations = types::Types::default();
        let ty = declarations.declare(schema);
        let env = library::environment()
            .with_proto_registry(Arc::new(declarations))
            .with_variable("self", ty.clone())
            .with_variable("oldSelf", if optional { CelType::optional(ty) } else { ty });
        let ast = env.compile(source).map_err(|e| e.to_string())?;
        if ast.result_type() != Some(&result_type) {
            return Err(format!("expression must evaluate to {result_type}"));
        }
        let transition = ast
            .type_info()
            .is_some_and(|info| info.reference_map.values().any(|r| r.name == "oldSelf"));
        let cost = match schema {
            SchemaView::Custom(doc) => cost::rule_cost(doc, ast.expr()),
            _ => 0,
        };
        Ok(Self {
            cost,
            program: env.program(&ast).map_err(|e| e.to_string())?,
            transition,
            optional,
        })
    }

    pub fn evaluate(
        &self,
        schema: SchemaView<'_>,
        value: &Json,
        old: Option<&Json>,
        budget: &mut i64,
    ) -> Result<bool, String> {
        if self.transition && old.is_none() && !self.optional {
            return Ok(true);
        }
        match self.eval_value(schema, value, old, budget)? {
            Value::Bool(valid) => Ok(valid),
            other => Err(format!("validation rule returned {other}")),
        }
    }

    pub(super) fn eval_value(
        &self,
        schema: SchemaView<'_>,
        value: &Json,
        old: Option<&Json>,
        budget: &mut i64,
    ) -> Result<Value, String> {
        let mut activation = MapActivation::new();
        activation.insert("self", binding(Some(schema), value));
        if self.optional {
            activation.insert(
                "oldSelf",
                old.map_or_else(Value::optional_none, |v| {
                    Value::optional_some(binding(Some(schema), v))
                }),
            );
        } else if let Some(old) = old {
            activation.insert("oldSelf", binding(Some(schema), old));
        }
        let meter = Meter {
            remaining: Cell::new((*budget).min(1_000_000)),
            sizes: RefCell::default(),
            strings: RefCell::default(),
        };
        let result = self.program.eval_metered(&activation, &meter);
        if meter.remaining.get() < 0 && *budget > 1_000_000 {
            *budget = -1;
            return Err(format!(
                "'operation cancelled: actual cost limit exceeded': no further validation rules will be run due to call cost exceeds limit for rule: {}",
                self.program.ast().source()
            ));
        }
        let cost = (*budget).min(1_000_000) - meter.remaining.get();
        *budget = (*budget - cost).max(-1);
        match result {
            Value::Error(e) if *budget < 0 => Err(e.message.clone()),
            Value::Error(e) => Err(format!(
                "{} evaluating rule: {}",
                e.message.replace("key not found: ", "no such key: "),
                self.program.ast().source()
            )),
            other => Ok(other),
        }
    }
}

/// A webhook's `matchConditions` expression (ADR 0028), checked in
/// upstream's admission environment: `object`, `oldObject`, `request` and
/// `namespaceObject`, all dynamically typed, and `authorizer` and
/// `authorizer.requestResource`, whose checks always allow: authorization
/// is allow-all (ADR 0027), which the compatibility report says.
#[derive(Clone, Debug)]
pub struct Condition {
    program: Program,
}

/// `celconfig.RuntimeCELCostBudgetMatchConditions`.
const MATCH_CONDITIONS_BUDGET: i64 = 10_000_000;

impl Condition {
    pub fn compile(source: &str) -> Result<Self, String> {
        let env = ["object", "oldObject", "request", "namespaceObject"]
            .into_iter()
            .fold(library::environment(), |env, name| {
                env.with_variable(name, CelType::Dyn)
            })
            .with_variable("authorizer", library::authorizer_type())
            .with_variable("authorizer.requestResource", library::resource_check_type());
        let ast = env
            .compile(source)
            .map_err(|e| format!("compilation failed: {e}"))?;
        if !matches!(ast.result_type(), Some(CelType::Bool | CelType::Dyn) | None) {
            return Err("must evaluate to bool".into());
        }
        Ok(Self {
            program: env.program(&ast).map_err(|e| e.to_string())?,
        })
    }

    /// Evaluates against `(name, value)` bindings: `Ok(matched)`, or the
    /// evaluation error.
    pub fn evaluate(&self, vars: &[(&str, &Json)]) -> Result<bool, String> {
        let mut activation = MapActivation::new();
        for (name, value) in vars {
            activation.insert(*name, binding(None, value));
        }
        activation.insert("authorizer", library::authorizer());
        activation.insert("authorizer.requestResource", library::request_resource());
        let meter = Meter {
            remaining: Cell::new(MATCH_CONDITIONS_BUDGET),
            sizes: RefCell::default(),
            strings: RefCell::default(),
        };
        match self.program.eval_metered(&activation, &meter) {
            Value::Bool(b) => Ok(b),
            Value::Error(e) => Err(e.message.replace("key not found: ", "no such key: ")),
            other => Err(format!("expected bool, got {other}")),
        }
    }
}

struct Meter {
    remaining: Cell<i64>,
    sizes: RefCell<BTreeMap<i64, i64>>,
    /// Expressions whose value was a string.
    strings: RefCell<std::collections::BTreeSet<i64>>,
}

fn size(v: &Value) -> i64 {
    match v {
        Value::String(s) => s.chars().count() as i64,
        Value::Bytes(b) => b.len() as i64,
        Value::List(l) => l.len() as i64,
        Value::Map(m) => m.len() as i64,
        v => library::size(v).unwrap_or(1),
    }
}

fn literal(expr: &SpannedExpr) -> bool {
    match &expr.node {
        Expr::Null
        | Expr::Bool(_)
        | Expr::String(_)
        | Expr::UInt(_)
        | Expr::Float(_)
        | Expr::Int(_)
        | Expr::Bytes(_) => true,
        Expr::List(l) => l.iter().all(|v| literal(&v.expr)),
        Expr::Map(m) => m.iter().all(|v| literal(&v.key) && literal(&v.value)),
        _ => false,
    }
}

impl EvaluationMeter for Meter {
    fn comprehension_guard(&self, condition: &SpannedExpr) {
        // cel-go wraps all/exists conditions in @not_strictly_false.
        if !matches!(condition.node, Expr::Bool(true)) {
            self.remaining.set((self.remaining.get() - 1).max(-1));
        }
    }

    fn observe(&self, expr: &SpannedExpr, result: &Value) {
        if self.remaining.get() < 0 {
            return;
        }
        let mut sizes = self.sizes.borrow_mut();
        let operand = |v: &SpannedExpr| sizes.get(&v.id).copied().unwrap_or(1);
        let traversal = |n: i64| n.div_euclid(10) + i64::from(n % 10 != 0);
        let cost = match &expr.node {
            _ if literal(expr) => 0,
            Expr::Comprehension(_) | Expr::Ternary { .. } | Expr::Bind { .. } => 0,
            Expr::List(_) => 10,
            Expr::Map(_) => 30,
            Expr::Struct { .. } => 40,
            Expr::MemberTestOnly { .. } => 0,
            Expr::Binary { op, left, right } => match op {
                BinaryOp::And | BinaryOp::Or => 0,
                BinaryOp::Eq | BinaryOp::Ne => traversal(operand(left).min(operand(right))),
                BinaryOp::In => operand(right),
                BinaryOp::Add if matches!(result, Value::String(_) | Value::Bytes(_)) => {
                    traversal(size(result))
                }
                _ => 1,
            },
            Expr::Call { expr, args } => match (&expr.node, args.as_slice()) {
                // The IP and CIDR library's costs (`library/cost.go`).
                (Expr::Ident(name), [arg])
                    if matches!(name.as_str(), "ip" | "isIP" | "cidr" | "isCIDR") =>
                {
                    traversal(operand(arg))
                }
                (Expr::Member { expr, field, .. }, [arg])
                    if field == "isCanonical"
                        && matches!(&expr.node, Expr::Ident(i) if i == "ip") =>
                {
                    traversal(2 * operand(arg))
                }
                (Expr::Member { expr, field, .. }, [arg])
                    if matches!(field.as_str(), "containsIP" | "containsCIDR") =>
                {
                    let cidr = operand(expr);
                    // A string argument is parsed first.
                    let parse = if self.strings.borrow().contains(&arg.id) {
                        traversal(operand(arg))
                    } else {
                        0
                    };
                    let mask = if field == "containsCIDR" {
                        traversal(cidr) + 1
                    } else {
                        0
                    };
                    traversal(2 * cidr) + mask + parse
                }
                (Expr::Member { expr, field, .. }, [arg]) => match field.as_str() {
                    "matches" => traversal(operand(expr) + 1) * ((operand(arg) + 3) / 4),
                    "contains" => traversal(operand(expr)) * traversal(operand(arg)),
                    "startsWith" | "endsWith" => traversal(operand(arg)),
                    _ => 1,
                },
                _ => 1,
            },
            _ => 1,
        };
        sizes.insert(expr.id, size(result));
        if matches!(result, Value::String(_)) {
            self.strings.borrow_mut().insert(expr.id);
        }
        self.remaining.set((self.remaining.get() - cost).max(-1));
    }

    fn error(&self) -> Option<EvalError> {
        (self.remaining.get()<0).then(|| EvalError::invalid_argument("validation failed due to running out of cost budget, no further validation rules will be run"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn pinned_apiextensions_probe() {
        let doc = json!({"type":"array","x-kubernetes-list-type":"set","items":{"type":"integer"}});
        let s = SchemaView::Custom(&doc);
        let object = json!([1, 2]);
        for (src, cost) in [
            ("self.all(x,self.all(y,x+y>0))", 40),
            ("'abcdef'.matches('a.*f')", 1),
            ("self == [2,1]", 2),
            ("(self + [2,3]) == [1,2,3]", 3),
        ] {
            let rule = Rule::compile(s, src).unwrap();
            let mut remaining = 100;
            assert_eq!(
                rule.evaluate(s, &object, None, &mut remaining),
                Ok(true),
                "{src}"
            );
            assert_eq!(100 - remaining, cost, "{src}");
            assert!(rule.evaluate(s, &object, None, &mut (cost - 1)).is_err());
        }
        let rule = Rule::compile(s, "!has({'a':{'c':1}}.b.c)").unwrap();
        assert!(rule.evaluate(s, &object, None, &mut 100).is_err());
        let rule = Rule::compile(s, "oldSelf == self").unwrap();
        assert_eq!(rule.evaluate(s, &object, None, &mut 100), Ok(true));
        assert_eq!(
            rule.evaluate(s, &object, Some(&json!([3])), &mut 100),
            Ok(false)
        );
    }

    /// Kubernetes' IP and CIDR library (ADR 0040), on the cases where
    /// Go's netip and a naive parser disagree.
    #[test]
    fn ip_and_cidr_library() {
        let doc = json!({"type": "string"});
        let s = SchemaView::Custom(&doc);
        let eval = |src: &str, v: &str| {
            Rule::compile(s, src)
                .unwrap_or_else(|e| panic!("{src}: {e}"))
                .evaluate(s, &json!(v), None, &mut 1000)
        };
        for (v, ip) in [
            ("10.0.0.1", true),
            ("010.0.0.1", false),
            ("::ffff:1.2.3.4", false),
            ("fe80::1%eth0", false),
            ("10.0.0.1/8", false),
        ] {
            assert_eq!(eval("isIP(self)", v), Ok(ip), "{v}");
        }
        assert_eq!(eval("ip.isCanonical(self)", "2001:DB8::1"), Ok(false));
        assert_eq!(eval("ip.isCanonical(self)", "2001:db8::1"), Ok(true));
        assert_eq!(
            eval("string(ip(self)) == '::102:304'", "::1.2.3.4"),
            Ok(true)
        );
        assert_eq!(
            eval(
                "string(ip(self)) == '2001:db8::1:0:0:1'",
                "2001:db8:0:0:1:0:0:1"
            ),
            Ok(true)
        );
        assert_eq!(
            eval("ip(self).isGlobalUnicast()", "255.255.255.255"),
            Ok(false)
        );
        assert_eq!(eval("ip(self).isLinkLocalMulticast()", "ff02::1"), Ok(true));
        for (v, cidr) in [
            ("10.0.0.0/8", true),
            ("10.0.0.0/08", false),
            ("10.0.0.0/33", false),
            ("::/0", true),
        ] {
            assert_eq!(eval("isCIDR(self)", v), Ok(cidr), "{v}");
        }
        assert_eq!(
            eval("string(cidr(self).masked()) == '10.0.0.0/8'", "10.1.2.3/8"),
            Ok(true)
        );
        assert_eq!(
            eval("cidr('10.0.0.0/8').containsCIDR(self)", "10.1.0.0/16"),
            Ok(true)
        );
        // A shorter prefix is not contained, though it overlaps.
        assert_eq!(
            eval("cidr('10.0.0.0/8').containsCIDR(self)", "10.0.0.0/7"),
            Ok(false)
        );
        assert_eq!(
            eval("cidr('10.0.0.0/8').containsIP(self)", "11.0.0.1"),
            Ok(false)
        );
        assert_eq!(eval("cidr('::/0').containsIP(self)", "10.0.0.1"), Ok(false));
    }

    /// Strings with `format: duration` or `date-time` are CEL durations and
    /// timestamps, as upstream types them (Traefik's CRDs rely on it).
    #[test]
    fn duration_and_date_time_formats() {
        let doc = json!({"type": "string", "format": "duration"});
        let s = SchemaView::Custom(&doc);
        let rule = Rule::compile(s, "self >= duration('1s') && self <= duration('9999h')")
            .unwrap_or_else(|e| panic!("{e}"));
        for (v, want) in [
            ("999ms", false),
            ("1s", true),
            ("1h30m", true),
            ("10000h", false),
        ] {
            assert_eq!(
                rule.evaluate(s, &json!(v), None, &mut 1000),
                Ok(want),
                "{v}"
            );
        }
        assert!(rule.evaluate(s, &json!("soon"), None, &mut 1000).is_err());
        let doc = json!({"type": "string", "format": "date-time"});
        let s = SchemaView::Custom(&doc);
        let rule = Rule::compile(s, "self < timestamp('2030-01-01T00:00:00Z')").unwrap();
        assert_eq!(
            rule.evaluate(s, &json!("2029-12-31T23:59:59+00:00"), None, &mut 1000),
            Ok(true)
        );
        assert_eq!(
            rule.evaluate(s, &json!("2030-01-01T01:00:00+02:00"), None, &mut 1000),
            Ok(true),
            "an offset is honored"
        );
        assert_eq!(
            rule.evaluate(s, &json!("2030-01-01T00:00:00Z"), None, &mut 1000),
            Ok(false)
        );
        // Without a format the value stays a string.
        let doc = json!({"type": "string"});
        assert!(Rule::compile(SchemaView::Custom(&doc), "self >= duration('1s')").is_err());
    }

    #[test]
    fn match_condition_authorizer_always_allows() {
        let vars: [(&str, &Json); 0] = [];
        for (src, want) in [
            // Upstream's break-glass example: never matches under allow-all.
            (
                "!authorizer.group('admissionregistration.k8s.io').resource('validatingwebhookconfigurations').name('w').check('breakglass').allowed()",
                false,
            ),
            ("authorizer.requestResource.check('create').allowed()", true),
            (
                "authorizer.path('/healthz').check('get').reason() == ''",
                true,
            ),
            (
                "authorizer.serviceAccount('ns', 'sa').group('').resource('pods').namespace('ns').subresource('log').check('get').errored()",
                false,
            ),
        ] {
            let c = Condition::compile(src).unwrap_or_else(|e| panic!("{src}: {e}"));
            assert_eq!(c.evaluate(&vars), Ok(want), "{src}");
        }
        assert!(Condition::compile("authorizer.check('get')").is_err());
    }
}
