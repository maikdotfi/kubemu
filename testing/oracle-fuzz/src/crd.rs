//! Exercise the rule evaluator at a structural schema location. Check the
//! remaining budget as well as acceptance so cost drift is visible.
use crate::{CaseResult, Gen, Oracle};
use kubemu_api_types::SchemaView;
use kubemu_validation::crd_cel::Rule;
use serde_json::json;

pub fn crd_cel_case(oracle: &mut Oracle, seed: u64) -> CaseResult {
    let mut g = Gen::new(seed);
    let len = g.below(8) as i64;
    let (schema, value, old, rule) = match g.below(5) {
        0 => (
            json!({"type":"string"}),
            json!("a".repeat(g.below(100) as usize)),
            None,
            "self.matches('^a+$')",
        ),
        1 => (
            json!({"type":"integer"}),
            json!(len),
            Some(json!(g.below(8))),
            "self >= oldSelf",
        ),
        n => {
            let value = json!((0..len).collect::<Vec<_>>());
            let schema =
                json!({"type":"array","x-kubernetes-list-type":"set","items":{"type":"integer"}});
            let rule = match n {
                2 => "self.all(x,self.all(y,x+y>=0))",
                3 => "self == [2,1]",
                _ => "(self + [1,2]).size() > 1",
            };
            (schema, value, None, rule)
        }
    };
    let mut schema = schema;
    schema["x-kubernetes-validations"] = json!([{"rule":rule,"message":"rule failed"}]);
    let budget = 1 + g.below(200) as i64;
    let view = SchemaView::Custom(&schema);
    let mut remaining = budget;
    let compiled = Rule::compile(view, rule).unwrap();
    let messages = match compiled.evaluate(view, &value, old.as_ref(), &mut remaining) {
        Ok(true) => vec![],
        Ok(false) => vec![String::from("rule failed")],
        Err(error) => vec![error],
    };
    let ours = json!({"messages":messages,"remaining":remaining});
    let payload = json!({"schema":schema,"object":value,"old":old,"budget":budget});
    let theirs = oracle.call("crd-cel", payload.clone())?;
    Ok(if theirs.as_ref() == Ok(&ours) {
        Ok(messages.is_empty())
    } else {
        Err(format!(
            "CRD CEL mismatch\n  request {payload}\n  kubemu {ours}\n  oracle {theirs:?}"
        ))
    })
}
