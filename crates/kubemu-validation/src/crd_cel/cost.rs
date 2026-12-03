//! Schema-based bounds for CEL expressions over structural fields.
use cel_core::{BinaryOp, Expr, SpannedExpr};
use serde_json::Value;
use std::collections::BTreeMap;

const REQUEST: u64 = 3 * 1024 * 1024;
const MAX: u64 = 100_000_001;

pub(crate) fn min_size(s: &Value) -> u64 {
    match s["type"].as_str() {
        Some("object") => s["required"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .filter(|k| s["properties"][k].get("default").is_none())
            .fold(2u64, |size, key| {
                size.saturating_add(key.len() as u64 + 4 + min_size(&s["properties"][key]))
            }),
        Some("array" | "string") => 2,
        Some("boolean") => 4,
        _ => 1,
    }
}

fn bound(s: &Value) -> u64 {
    match s["type"].as_str() {
        Some("array") => s["maxItems"]
            .as_u64()
            .unwrap_or_else(|| (REQUEST - 2) / (min_size(&s["items"]) + 1)),
        Some("object") => s["maxProperties"]
            .as_u64()
            .unwrap_or_else(|| (REQUEST - 2) / (min_size(&s["additionalProperties"]) + 6)),
        Some("string") => s["maxLength"]
            .as_u64()
            .map(|n| n.saturating_mul(4))
            .unwrap_or(REQUEST - 2),
        _ => 1,
    }
    .min(MAX)
}

#[derive(Clone, Copy, Default)]
struct Estimate<'a> {
    cost: u64,
    size: u64,
    schema: Option<&'a Value>,
}
impl<'a> Estimate<'a> {
    fn field(cost: u64, schema: Option<&'a Value>) -> Self {
        Self {
            cost,
            size: schema.map_or(1, bound),
            schema,
        }
    }
    fn scalar(cost: u64) -> Self {
        Self {
            cost,
            size: 1,
            schema: None,
        }
    }
}

fn estimate<'a>(e: &SpannedExpr, vars: &mut BTreeMap<String, Estimate<'a>>) -> Estimate<'a> {
    let cost = match &e.node {
        Expr::Null | Expr::Bool(_) | Expr::Int(_) | Expr::UInt(_) | Expr::Float(_) => 0,
        Expr::String(s) => {
            return Estimate {
                size: s.len() as u64,
                ..Default::default()
            };
        }
        Expr::Bytes(s) => {
            return Estimate {
                size: s.len() as u64,
                ..Default::default()
            };
        }
        Expr::Ident(n) | Expr::RootIdent(n) => {
            return Estimate {
                cost: 1,
                ..vars.get(n).copied().unwrap_or_default()
            };
        }
        Expr::Member { expr, field, .. } => {
            let owner = estimate(expr, vars);
            return Estimate::field(
                owner.cost + 1,
                owner
                    .schema
                    .and_then(|s| s["properties"].get(field).or(s.get("additionalProperties"))),
            );
        }
        Expr::MemberTestOnly { expr, .. } => estimate(expr, vars).cost,
        Expr::Unary { expr, .. } => estimate(expr, vars).cost + 1,
        Expr::Binary { op, left, right } => {
            let a = estimate(left, vars);
            let b = estimate(right, vars);
            let work = match op {
                BinaryOp::And | BinaryOp::Or => 0,
                BinaryOp::In => b.size,
                BinaryOp::Eq | BinaryOp::Ne => a.size.min(b.size).div_ceil(10),
                _ => 1,
            };
            a.cost + b.cost + work
        }
        Expr::List(l) => {
            return Estimate {
                cost: l.iter().map(|i| estimate(&i.expr, vars).cost).sum::<u64>() + 10,
                size: l.len() as u64,
                schema: None,
            };
        }
        Expr::Map(m) => {
            return Estimate {
                cost: m
                    .iter()
                    .map(|i| estimate(&i.key, vars).cost + estimate(&i.value, vars).cost)
                    .sum::<u64>()
                    + 30,
                size: m.len() as u64,
                schema: None,
            };
        }
        Expr::Index { expr, index, .. } => {
            let base = estimate(expr, vars);
            return Estimate::field(
                base.cost + estimate(index, vars).cost + 1,
                base.schema
                    .and_then(|s| s.get("items").or(s.get("additionalProperties"))),
            );
        }
        Expr::Ternary {
            cond,
            then_expr,
            else_expr,
        } => {
            estimate(cond, vars).cost
                + estimate(then_expr, vars)
                    .cost
                    .max(estimate(else_expr, vars).cost)
        }
        Expr::Comprehension(c) => {
            let range = estimate(&c.iter_range, vars);
            let init = estimate(&c.accu_init, vars);
            let mut scope = vars.clone();
            scope.insert(
                c.iter_var.clone(),
                Estimate::field(1, range.schema.and_then(|s| s.get("items"))),
            );
            scope.insert(c.accu_var.clone(), init);
            let iteration = estimate(&c.loop_condition, &mut scope).cost
                + estimate(&c.loop_step, &mut scope).cost;
            return Estimate {
                cost: (range.cost
                    + init.cost
                    + range.size.saturating_mul(iteration)
                    + estimate(&c.result, &mut scope).cost)
                    .min(MAX),
                size: range.size,
                schema: None,
            };
        }
        Expr::Call { expr, args } => {
            let args = args.iter().map(|e| estimate(e, vars)).collect::<Vec<_>>();
            let (name, recv) = match &expr.node {
                Expr::Member { expr, field, .. } => (field.as_str(), estimate(expr, vars)),
                Expr::Ident(n) => (n.as_str(), Estimate::default()),
                _ => ("", Estimate::default()),
            };
            let arg = args.first().copied().unwrap_or_default();
            let work = match name {
                "matches" | "find" | "findAll" => (1 + recv.size)
                    .div_ceil(10)
                    .saturating_mul(arg.size.div_ceil(4)),
                "contains" => recv.size.div_ceil(10).saturating_mul(arg.size.div_ceil(10)),
                "startsWith" | "endsWith" => arg.size.div_ceil(10),
                _ => 1,
            };
            recv.cost + work + args.iter().map(|a| a.cost).sum::<u64>()
        }
        Expr::Bind {
            init,
            body,
            var_name,
        } => {
            let val = estimate(init, vars);
            let mut local = vars.clone();
            local.insert(var_name.clone(), val);
            val.cost + estimate(body, &mut local).cost
        }
        Expr::Struct { fields, .. } => {
            40 + fields
                .iter()
                .map(|f| estimate(&f.value, vars).cost)
                .sum::<u64>()
        }
        Expr::Error => 0,
    };
    Estimate::scalar(cost.min(MAX))
}

pub(super) fn rule_cost(schema: &Value, expr: &SpannedExpr) -> u64 {
    let root = Estimate::field(1, Some(schema));
    estimate(
        expr,
        &mut BTreeMap::from([("self".into(), root), ("oldSelf".into(), root)]),
    )
    .cost
}
