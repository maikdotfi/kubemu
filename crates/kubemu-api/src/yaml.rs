//! YAML apply bodies as JSON (ADR 0025), as `sigs.k8s.io/yaml.ToJSON`
//! makes them: the first document, keys as strings, integers kept as
//! integers. Parsed by `saphyr` with the YAML 1.2 core schema, so YAML 1.1
//! booleans (`yes`, `on`) stay strings, unlike Go's `yaml.v2`.

use saphyr::{LoadableYamlNode, Scalar, Yaml};
use serde_json::{Map, Number, Value};

pub fn to_json(body: &[u8]) -> Result<Value, String> {
    let text = std::str::from_utf8(body).map_err(|e| e.to_string())?;
    let docs = Yaml::load_from_str(text).map_err(|e| e.to_string())?;
    match docs.first() {
        None => Ok(Value::Null),
        Some(d) => convert(d),
    }
}

fn scalar(s: &Scalar<'_>) -> Result<Value, String> {
    Ok(match s {
        Scalar::Null => Value::Null,
        Scalar::Boolean(b) => Value::Bool(*b),
        Scalar::Integer(i) => Value::Number((*i).into()),
        Scalar::FloatingPoint(f) => Number::from_f64(f.into_inner())
            .map(Value::Number)
            .ok_or_else(|| format!("unsupported float {f}"))?,
        Scalar::String(s) => Value::String(s.to_string()),
    })
}

fn key(k: &Yaml<'_>) -> Result<String, String> {
    match convert(k)? {
        Value::String(s) => Ok(s),
        Value::Null => Ok("null".into()),
        Value::Bool(b) => Ok(b.to_string()),
        Value::Number(n) => Ok(n.to_string()),
        other => Err(format!("unsupported map key {other}")),
    }
}

fn convert(y: &Yaml<'_>) -> Result<Value, String> {
    Ok(match y {
        Yaml::Value(s) => scalar(s)?,
        Yaml::Representation(text, ..) => scalar(&Scalar::parse_from_cow(text.clone()))?,
        Yaml::Sequence(items) => Value::Array(items.iter().map(convert).collect::<Result<_, _>>()?),
        Yaml::Mapping(m) => {
            let mut out = Map::new();
            for (k, v) in m {
                out.insert(key(k)?, convert(v)?);
            }
            Value::Object(out)
        }
        Yaml::Tagged(_, inner) => convert(inner)?,
        Yaml::Alias(_) => return Err("YAML aliases are not supported".into()),
        Yaml::BadValue => return Err("invalid YAML value".into()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn yaml_bodies() {
        let v = to_json(b"apiVersion: v1\nkind: ConfigMap\nmetadata:\n  name: a\ndata:\n  n: \"1\"\n  x: [1, 2.5, true, null]\n").unwrap();
        assert_eq!(
            v,
            json!({"apiVersion": "v1", "kind": "ConfigMap", "metadata": {"name": "a"}, "data": {"n": "1", "x": [1, 2.5, true, null]}})
        );
        assert!(to_json(b"a: [").is_err());
    }
}
