//! APIServices (ADR 0030): defaults from kube-aggregator v0.37.3's
//! `pkg/apis/apiregistration/v1/defaults.go` and validation from
//! `pkg/apis/apiregistration/validation`. The name is a path segment
//! (`object_meta`) that must also be `spec.version + "." + spec.group`.

use serde_json::{Map, Value, json};

use crate::field::{Cause, invalid, invalid_num, not_supported, required};
use crate::meta::{NameRule, name_errors};

type Obj = Map<String, Value>;

/// `SetDefaults_ServiceReference`: port 443.
pub(crate) fn default(m: &mut Obj) {
    if let Some(svc) = m
        .get_mut("spec")
        .and_then(|s| s.get_mut("service"))
        .and_then(Value::as_object_mut)
        && svc.get("port").is_none_or(Value::is_null)
    {
        svc.insert("port".into(), json!(443));
    }
}

pub(crate) fn validate(obj: &Value, status: bool, c: &mut Vec<Cause>) {
    if status {
        for (i, cond) in obj["status"]["conditions"]
            .as_array()
            .into_iter()
            .flatten()
            .enumerate()
        {
            let s = cond["status"].as_str().unwrap_or("");
            if !matches!(s, "True" | "False" | "Unknown") {
                c.push(not_supported(
                    &format!("status.conditions[{i}].status"),
                    s,
                    &["True", "False", "Unknown"],
                ));
            }
        }
        return;
    }
    let spec = &obj["spec"];
    let s = |k: &str| spec[k].as_str().unwrap_or("");
    let (group, version) = (s("group"), s("version"));
    let name = obj["metadata"]["name"].as_str().unwrap_or("");
    let wanted = format!("{version}.{group}");
    if !name.is_empty() && name_errors(name, NameRule::PathSegment).is_empty() && name != wanted {
        c.push(invalid(
            "metadata.name",
            name,
            &format!("must be `spec.version+\".\"+spec.group`: {wanted:?}"),
        ));
    }
    if group.is_empty() && version != "v1" {
        c.push(required(
            "spec.group",
            "only v1 may have an empty group and it better be legacy kube",
        ));
    }
    if !group.is_empty() {
        for e in name_errors(group, NameRule::Dns1123Subdomain) {
            c.push(invalid("spec.group", group, &e));
        }
    }
    for e in name_errors(version, NameRule::Dns1035Label) {
        c.push(invalid("spec.version", version, &e));
    }
    let int = |k: &str| spec[k].as_i64().unwrap_or(0);
    let gpm = int("groupPriorityMinimum");
    if gpm <= 0 || gpm > 20000 {
        c.push(invalid_num(
            "spec.groupPriorityMinimum",
            gpm,
            "must be positive and less than 20000",
        ));
    }
    let vp = int("versionPriority");
    if vp <= 0 || vp > 1000 {
        c.push(invalid_num(
            "spec.versionPriority",
            vp,
            "must be positive and less than 1000",
        ));
    }
    // caBundle is base64 on the wire; upstream counts decoded bytes.
    let ca_len = spec["caBundle"].as_str().map_or(0, |b| {
        use base64::Engine;
        base64::engine::general_purpose::STANDARD
            .decode(b)
            .map_or(0, |v| v.len())
    });
    let insecure = spec["insecureSkipTLSVerify"] == true;
    let svc = &spec["service"];
    if svc.is_null() {
        if ca_len != 0 {
            c.push(invalid(
                "spec.caBundle",
                &format!("{ca_len} bytes"),
                "local APIServices may not have a caBundle",
            ));
        }
        if insecure {
            c.push(invalid_num(
                "spec.insecureSkipTLSVerify",
                true,
                "local APIServices may not have insecureSkipTLSVerify",
            ));
        }
        return;
    }
    if svc["namespace"].as_str().unwrap_or("").is_empty() {
        c.push(required("spec.service.namespace", ""));
    }
    if svc["name"].as_str().unwrap_or("").is_empty() {
        c.push(required("spec.service.name", ""));
    }
    let port = svc["port"].as_i64().unwrap_or(0);
    if !(1..=65535).contains(&port) {
        c.push(invalid_num(
            "spec.service.port",
            port,
            "port is not valid: must be between 1 and 65535, inclusive",
        ));
    }
    if insecure && ca_len > 0 {
        c.push(invalid_num(
            "spec.insecureSkipTLSVerify",
            true,
            "may not be true if caBundle is present",
        ));
    }
}
