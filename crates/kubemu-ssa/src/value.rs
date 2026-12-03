//! `structured-merge-diff/value` over `serde_json::Value`: upstream's
//! ordering and equality (ints and floats compare numerically), and the
//! `%v` text paths and errors are printed with.

use std::cmp::Ordering;

use serde_json::{Map, Value};

/// A JSON number as Go's unstructured values hold it: `int64` when it
/// fits, else `float64`.
#[derive(Clone, Copy)]
enum Num {
    Int(i64),
    Float(f64),
}

fn num(v: &Value) -> Option<Num> {
    let n = v.as_number()?;
    Some(match n.as_i64() {
        Some(i) => Num::Int(i),
        None => Num::Float(n.as_f64().unwrap_or(f64::NAN)),
    })
}

fn is_float(v: &Value) -> bool {
    matches!(num(v), Some(Num::Float(_)))
}

fn is_int(v: &Value) -> bool {
    matches!(num(v), Some(Num::Int(_)))
}

fn as_f64(v: &Value) -> f64 {
    match num(v) {
        Some(Num::Int(i)) => i as f64,
        Some(Num::Float(f)) => f,
        None => 0.0,
    }
}

fn float_cmp(a: f64, b: f64) -> Ordering {
    if a > b {
        Ordering::Greater
    } else if a < b {
        Ordering::Less
    } else {
        Ordering::Equal
    }
}

/// `value.Compare`: floats, ints, strings, bools, lists, maps, null, in
/// that order; ints and floats compare numerically.
pub fn compare(lhs: &Value, rhs: &Value) -> Ordering {
    use Ordering::*;
    if is_float(lhs) {
        if !is_float(rhs) {
            if is_int(rhs) {
                return float_cmp(as_f64(lhs), as_f64(rhs));
            }
            return Less;
        }
        return float_cmp(as_f64(lhs), as_f64(rhs));
    } else if is_float(rhs) {
        if is_int(lhs) {
            return float_cmp(as_f64(lhs), as_f64(rhs));
        }
        return Greater;
    }
    if let Some(Num::Int(l)) = num(lhs) {
        return match num(rhs) {
            Some(Num::Int(r)) => l.cmp(&r),
            _ => Less,
        };
    } else if is_int(rhs) {
        return Greater;
    }
    match (lhs, rhs) {
        (Value::String(l), Value::String(r)) => return l.cmp(r),
        (Value::String(_), _) => return Less,
        (_, Value::String(_)) => return Greater,
        _ => {}
    }
    match (lhs, rhs) {
        (Value::Bool(l), Value::Bool(r)) => return l.cmp(r),
        (Value::Bool(_), _) => return Less,
        (_, Value::Bool(_)) => return Greater,
        _ => {}
    }
    match (lhs, rhs) {
        (Value::Array(l), Value::Array(r)) => return list_compare(l, r),
        (Value::Array(_), _) => return Less,
        (_, Value::Array(_)) => return Greater,
        _ => {}
    }
    match (lhs, rhs) {
        (Value::Object(l), Value::Object(r)) => return map_compare(l, r),
        (Value::Object(_), _) => return Less,
        (_, Value::Object(_)) => return Greater,
        _ => {}
    }
    Equal
}

fn list_compare(l: &[Value], r: &[Value]) -> Ordering {
    for (a, b) in l.iter().zip(r) {
        let c = compare(a, b);
        if c != Ordering::Equal {
            return c;
        }
    }
    l.len().cmp(&r.len())
}

/// `MapCompareUsing`: walks the union of keys in lexical order.
fn map_compare(l: &Map<String, Value>, r: &Map<String, Value>) -> Ordering {
    let (ll, rl) = (l.len(), r.len());
    if ll == 0 && rl == 0 {
        return Ordering::Equal;
    }
    let mut keys: Vec<&String> = l.keys().chain(r.keys()).collect();
    keys.sort();
    keys.dedup();
    for (i, k) in keys.into_iter().enumerate() {
        let c = if i == ll {
            Ordering::Less
        } else if i == rl {
            Ordering::Greater
        } else {
            match (l.get(k), r.get(k)) {
                (None, _) => Ordering::Greater,
                (_, None) => Ordering::Less,
                (Some(a), Some(b)) => compare(a, b),
            }
        };
        if c != Ordering::Equal {
            return c;
        }
    }
    Ordering::Equal
}

/// `value.Equals`: ints and floats are equal when numerically equal.
pub fn equals(lhs: &Value, rhs: &Value) -> bool {
    if is_float(lhs) || is_float(rhs) {
        return lhs.is_number() && rhs.is_number() && as_f64(lhs) == as_f64(rhs);
    }
    match (lhs, rhs) {
        (Value::Number(_), Value::Number(_)) => num_i(lhs) == num_i(rhs),
        (Value::String(l), Value::String(r)) => l == r,
        (Value::Bool(l), Value::Bool(r)) => l == r,
        (Value::Array(l), Value::Array(r)) => {
            l.len() == r.len() && l.iter().zip(r).all(|(a, b)| equals(a, b))
        }
        (Value::Object(l), Value::Object(r)) => {
            l.len() == r.len()
                && l.iter()
                    .all(|(k, a)| r.get(k).is_some_and(|b| equals(a, b)))
        }
        (Value::Null, Value::Null) => true,
        _ => false,
    }
}

fn num_i(v: &Value) -> Option<i64> {
    v.as_i64()
}

/// Go's `%v` of a `float64`: shortest digits, exponent form when the
/// decimal exponent is below -4 or at least 6.
pub fn go_float(f: f64) -> String {
    if f.is_nan() {
        return "NaN".into();
    }
    if f.is_infinite() {
        return if f > 0.0 { "+Inf" } else { "-Inf" }.into();
    }
    if f == 0.0 {
        return if f.is_sign_negative() { "-0" } else { "0" }.into();
    }
    let e = format!("{f:e}");
    let (mant, exp) = e.split_once('e').unwrap_or((&e, "0"));
    let exp: i32 = exp.parse().unwrap_or(0);
    if !(-4..6).contains(&exp) {
        let sign = if exp < 0 { '-' } else { '+' };
        format!("{mant}e{sign}{:02}", exp.abs())
    } else {
        format!("{f}")
    }
}

/// `value.ToString`, used in path strings (`[name="a"]`).
pub fn to_string(v: &Value) -> String {
    match v {
        Value::Null => "null".into(),
        Value::Number(_) if is_float(v) => go_float(as_f64(v)),
        Value::Number(n) => n.to_string(),
        Value::String(s) => go_quote(s),
        Value::Bool(b) => b.to_string(),
        Value::Array(items) => {
            let s: Vec<String> = items.iter().map(to_string).collect();
            format!("[{}]", s.join(","))
        }
        Value::Object(m) => m
            .iter()
            .map(|(k, v)| format!("{k}={}", to_string(v)))
            .collect(),
    }
}

/// Go's `%q`, close enough for keys and messages: JSON string escaping.
pub fn go_quote(s: &str) -> String {
    serde_json::to_string(s).unwrap_or_default()
}

/// Go's `%v` of the `interface{}` an unstructured value holds.
pub fn go_v(v: &Value) -> String {
    match v {
        Value::Null => "<nil>".into(),
        Value::Number(_) if is_float(v) => go_float(as_f64(v)),
        Value::Number(n) => n.to_string(),
        Value::String(s) => s.clone(),
        Value::Bool(b) => b.to_string(),
        Value::Array(items) => {
            let s: Vec<String> = items.iter().map(go_v).collect();
            format!("[{}]", s.join(" "))
        }
        Value::Object(m) => {
            let s: Vec<String> = m.iter().map(|(k, v)| format!("{k}:{}", go_v(v))).collect();
            format!("map[{}]", s.join(" "))
        }
    }
}

/// Go's `%T` of the same.
pub fn go_type(v: &Value) -> &'static str {
    match v {
        Value::Null => "<nil>",
        Value::Number(_) if is_float(v) => "float64",
        Value::Number(_) => "int64",
        Value::String(_) => "string",
        Value::Bool(_) => "bool",
        Value::Array(_) => "[]interface {}",
        Value::Object(_) => "map[string]interface {}",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn ordering_and_equality() {
        assert!(equals(&json!(1), &json!(1.0)));
        assert_eq!(compare(&json!(1), &json!(1.5)), Ordering::Less);
        assert_eq!(compare(&json!(2.5), &json!("a")), Ordering::Less);
        assert_eq!(compare(&json!("a"), &json!(true)), Ordering::Less);
        assert_eq!(compare(&json!([1]), &json!({})), Ordering::Less);
        assert_eq!(compare(&json!({"a": 1}), &json!({"b": 1})), Ordering::Less);
        assert_eq!(
            compare(&json!({"a": 1}), &json!({"a": 1, "b": 1})),
            Ordering::Less
        );
        assert!(!equals(&json!(null), &json!(0)));
        assert_eq!(go_float(1e6), "1e+06");
        assert_eq!(go_float(123456.0), "123456");
        assert_eq!(go_float(0.5), "0.5");
        assert_eq!(to_string(&json!("x")), "\"x\"");
    }
}
