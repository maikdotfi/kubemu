//! Exercise the rule evaluator at a structural schema location. Check the
//! remaining budget as well as acceptance so cost drift is visible.
use crate::{CaseResult, Gen, Oracle};
use kubemu_api_types::SchemaView;
use kubemu_validation::crd_cel::Rule;
use serde_json::json;

const IP_INPUTS: &[&str] = &[
    "10.0.0.1",
    "10.0.0.1/8",
    "192.168.0.0/16",
    "010.0.0.1",
    "1.2.3",
    "::1",
    "fe80::1",
    "fe80::1%eth0",
    "::ffff:1.2.3.4",
    "::1.2.3.4",
    "2001:DB8::1",
    "2001:db8:0:0:1:0:0:1",
    "2001:db8::/32",
    "2001:db8::1/129",
    "10.0.0.0/08",
    "10.0.0.0/+8",
    "10.0.0.0/",
    "255.255.255.255",
    "224.0.0.1",
    "ff02::1",
    "169.254.1.1",
    "0.0.0.0",
    "::",
    "example.com",
    "",
];

const IP_RULES: &[&str] = &[
    "isIP(self)",
    "!isIP(self)",
    "isCIDR(self)",
    "!isIP(self) || ip.isCanonical(self)",
    "!isIP(self) || ip(self).family() == 4",
    "!isIP(self) || ip(self).isLoopback() || ip(self).isGlobalUnicast()",
    "!isIP(self) || ip(self).isLinkLocalUnicast() || ip(self).isLinkLocalMulticast() || ip(self).isUnspecified()",
    "!isIP(self) || string(ip(self)) == self",
    "!isIP(self) || cidr('10.0.0.0/8').containsIP(self)",
    "!isIP(self) || cidr('::/0').containsIP(ip(self))",
    "!isCIDR(self) || cidr(self).prefixLength() < 24",
    "!isCIDR(self) || cidr('10.0.0.0/8').containsCIDR(self)",
    "!isCIDR(self) || cidr(self).masked() == cidr(self)",
    "!isCIDR(self) || string(cidr(self).masked()) == self",
    "!isCIDR(self) || cidr(self).ip() == ip('10.0.0.0')",
    "!isCIDR(self) || cidr('2001:db8::/16').containsCIDR(cidr(self))",
    "ip(self).family() == 6",
    "cidr(self).prefixLength() > 0",
];

pub fn crd_cel_case(oracle: &mut Oracle, seed: u64) -> CaseResult {
    let mut g = Gen::new(seed);
    let len = g.below(8) as i64;
    let (schema, value, old, rule) = match g.below(7) {
        // The IP and CIDR library (ADR 0040; Gateway API's TLSRoute uses
        // isIP), on addresses and prefixes Go's netip parses differently
        // from what people expect.
        5 | 6 => (
            json!({"type":"string"}),
            json!(*g.pick(IP_INPUTS)),
            None,
            *g.pick(IP_RULES),
        ),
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
    let theirs = theirs.map(|t| normalize(&t));
    let ours = normalize(&ours);
    Ok(if theirs.as_ref() == Ok(&ours) {
        Ok(messages.is_empty())
    } else {
        Err(format!(
            "CRD CEL mismatch\n  request {payload}\n  kubemu {ours}\n  oracle {theirs:?}"
        ))
    })
}

/// Messages as the oracle reports them: an evaluation error names the
/// rule by its message (`ruleErrorString`; the structural validator does
/// the same), and Go's netip names what it could not parse where kubemu
/// gives no reason.
fn normalize(v: &serde_json::Value) -> serde_json::Value {
    let mut v = v.clone();
    for m in v["messages"].as_array_mut().into_iter().flatten() {
        let Some(text) = m.as_str() else { continue };
        let mut text = match text.find(" evaluating rule: ") {
            Some(i) => format!("{} evaluating rule: rule failed", &text[..i]),
            None => text.to_owned(),
        };
        for f in ["ParseAddr(\"", "ParsePrefix(\""] {
            if let Some(i) = text.find(f)
                && let Some(j) = text[i..].find("\"): ").map(|j| i + j + 3)
                && let Some(k) = text[j..].find(" evaluating rule:").map(|k| j + k)
            {
                text.replace_range(j..k, "<parse error>");
            }
        }
        *m = serde_json::Value::String(text);
    }
    v
}
