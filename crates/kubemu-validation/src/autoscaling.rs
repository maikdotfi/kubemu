//! Validation of `autoscaling/v2` HorizontalPodAutoscalers (ADR 0039),
//! from v1.37.3's `pkg/apis/autoscaling/validation` with the options its
//! registry strategy passes: `minReplicas` may be 0 (HPAScaleToZero is
//! beta and on in 1.37), `scaleTargetRef.apiVersion` needs a group but
//! for ReplicationControllers and is not checked again on an update that
//! keeps it and the kind, and an object metric's `describedObject` may
//! have an empty group. Metadata is checked by the caller.

use serde_json::{Map, Value};

use crate::field::{Cause, forbidden, invalid, invalid_num, not_supported, required};
use crate::meta::{NameRule, name_errors, qualified_name_errors};
use crate::quantity::Quantity;

type Obj = Map<String, Value>;

const MAX_PERIOD_SECONDS: i64 = 1800;
const MAX_STABILIZATION_WINDOW_SECONDS: i64 = 3600;
const METRIC_SOURCE_TYPES: [&str; 5] = [
    "ContainerResource",
    "External",
    "Object",
    "Pods",
    "Resource",
];

fn get<'a>(o: &'a Obj, k: &str) -> Option<&'a Value> {
    o.get(k).filter(|v| !v.is_null())
}

fn obj_at<'a>(o: &'a Obj, k: &str) -> Option<&'a Obj> {
    get(o, k).and_then(Value::as_object)
}

fn str_at<'a>(o: &'a Obj, k: &str) -> &'a str {
    o.get(k).and_then(Value::as_str).unwrap_or("")
}

fn int_at(o: &Obj, k: &str) -> Option<i64> {
    get(o, k).and_then(Value::as_i64)
}

fn spec(obj: &Value) -> &Obj {
    static EMPTY: std::sync::LazyLock<Obj> = std::sync::LazyLock::new(Map::new);
    obj.get("spec").and_then(Value::as_object).unwrap_or(&EMPTY)
}

/// The options `validationOptionsForHorizontalPodAutoscaler` derives.
struct RefOpts {
    allow_empty_group: bool,
    allow_invalid_api_version: bool,
}

pub(crate) fn validate(obj: &Value, old: Option<&Value>, status: bool, c: &mut Vec<Cause>) {
    if status {
        return validate_status(obj, c);
    }
    let old_spec = old.map(spec);
    let spec = spec(obj);
    let target = obj_at(spec, "scaleTargetRef");
    let target_field = |k: &str| target.map_or("", |t| str_at(t, k));
    let old_target = old_spec.and_then(|s| obj_at(s, "scaleTargetRef"));
    let old_field = |k: &str| old_target.map_or("", |t| str_at(t, k));
    let target_opts = RefOpts {
        allow_empty_group: target_field("kind") == "ReplicationController",
        allow_invalid_api_version: old.is_some()
            && old_field("apiVersion") == target_field("apiVersion")
            && old_field("kind") == target_field("kind"),
    };
    // An update whose old object already has an object metric with an
    // invalid apiVersion does not check them again.
    let old_metrics_invalid = old_spec.is_some_and(|s| {
        metrics(s).any(|m| {
            str_at(m, "type") == "Object"
                && obj_at(m, "object").is_some_and(|o| {
                    let d = obj_at(o, "describedObject");
                    api_version_error(d.map_or("", |d| str_at(d, "apiVersion")), true).is_some()
                })
        })
    });
    let metric_opts = RefOpts {
        allow_empty_group: true,
        allow_invalid_api_version: old_metrics_invalid,
    };

    let min = int_at(spec, "minReplicas");
    if let Some(m) = min
        && m < 0
    {
        c.push(invalid_num(
            "spec.minReplicas",
            m,
            "must be greater than or equal to 0",
        ));
    }
    let max = int_at(spec, "maxReplicas").unwrap_or(0);
    if max == 0 {
        // Declarative validation's message replaces the hand-written one,
        // unless an update keeps the field (declarative ratcheting).
        let kept = old_spec.is_some_and(|s| int_at(s, "maxReplicas").unwrap_or(0) == 0);
        let detail = if kept {
            "must be set and greater than 0"
        } else {
            ""
        };
        c.push(required("spec.maxReplicas", detail));
    } else if max < 0 {
        c.push(invalid_num(
            "spec.maxReplicas",
            max,
            "must be greater than or equal to 1",
        ));
    }
    if let Some(m) = min
        && max < m
    {
        c.push(invalid_num(
            "spec.maxReplicas",
            max,
            "must be greater than or equal to `minReplicas`",
        ));
    }
    let empty = Map::new();
    cross_version_ref(
        target.unwrap_or(&empty),
        "spec.scaleTargetRef",
        &target_opts,
        c,
    );
    let mut object_or_external = false;
    for (i, m) in metrics(spec).enumerate() {
        metric_spec(m, &format!("spec.metrics[{i}]"), &metric_opts, c);
        object_or_external |= matches!(str_at(m, "type"), "Object" | "External");
    }
    if min == Some(0) && !object_or_external {
        c.push(forbidden(
            "spec.metrics",
            "must specify at least one Object or External metric to support scaling to zero replicas",
        ));
    }
    if let Some(b) = obj_at(spec, "behavior") {
        for (k, path) in [
            ("scaleUp", "spec.behavior.scaleUp"),
            ("scaleDown", "spec.behavior.scaleDown"),
        ] {
            if let Some(r) = obj_at(b, k) {
                scaling_rules(r, path, c);
            }
        }
    }
}

fn metrics(spec: &Obj) -> impl Iterator<Item = &Obj> {
    spec.get("metrics")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_object)
}

/// `ValidateHorizontalPodAutoscalerStatusUpdate`, after metadata.
fn validate_status(obj: &Value, c: &mut Vec<Cause>) {
    let status = obj.get("status").and_then(Value::as_object);
    let empty = Map::new();
    let status = status.unwrap_or(&empty);
    let conditions = status.get("conditions").and_then(Value::as_array);
    for (i, cond) in conditions.into_iter().flatten().enumerate() {
        if let Some(g) = cond.get("observedGeneration").and_then(Value::as_i64)
            && g < 0
        {
            c.push(invalid_num(
                &format!("status.conditions[{i}].observedGeneration"),
                g,
                "must be greater than or equal to 0",
            ));
        }
    }
    for k in ["currentReplicas", "desiredReplicas"] {
        let n = int_at(status, k).unwrap_or(0);
        if n < 0 {
            c.push(invalid_num(
                &format!("status.{k}"),
                n,
                "must be greater than or equal to 0",
            ));
        }
    }
}

/// `schema.ParseGroupVersion`, then the group check of `ValidateAPIVersion`.
fn api_version_error(api_version: &str, allow_empty_group: bool) -> Option<String> {
    let group = match api_version.matches('/').count() {
        _ if api_version.is_empty() || api_version == "/" => "",
        0 => "",
        1 => api_version.split_once('/').map_or("", |(g, _)| g),
        _ => return Some(format!("unexpected GroupVersion string: {api_version}")),
    };
    (!allow_empty_group && group.is_empty()).then(|| "apiVersion must specify API group".into())
}

/// `ValidateCrossVersionObjectReference`.
fn cross_version_ref(r: &Obj, path: &str, opts: &RefOpts, c: &mut Vec<Cause>) {
    for k in ["kind", "name"] {
        let v = str_at(r, k);
        if v.is_empty() {
            c.push(required(&format!("{path}.{k}"), ""));
        } else {
            for msg in name_errors(v, NameRule::PathSegment) {
                c.push(invalid(&format!("{path}.{k}"), v, &msg));
            }
        }
    }
    if !opts.allow_invalid_api_version {
        let v = str_at(r, "apiVersion");
        if let Some(e) = api_version_error(v, opts.allow_empty_group) {
            c.push(invalid(&format!("{path}.apiVersion"), v, &e));
        }
    }
}

/// `validateScalingRules`.
fn scaling_rules(r: &Obj, path: &str, c: &mut Vec<Cause>) {
    if let Some(w) = int_at(r, "stabilizationWindowSeconds") {
        let f = format!("{path}.stabilizationWindowSeconds");
        if w < 0 {
            c.push(invalid_num(&f, w, "must be greater than or equal to zero"));
        }
        if w > MAX_STABILIZATION_WINDOW_SECONDS {
            c.push(invalid_num(
                &f,
                w,
                &format!("must be less than or equal to {MAX_STABILIZATION_WINDOW_SECONDS}"),
            ));
        }
    }
    if let Some(p) = get(r, "selectPolicy").and_then(Value::as_str)
        && !matches!(p, "Max" | "Min" | "Disabled")
    {
        c.push(not_supported(
            &format!("{path}.selectPolicy"),
            p,
            &["Disabled", "Max", "Min"],
        ));
    }
    let policies = r.get("policies").and_then(Value::as_array);
    if policies.is_none_or(Vec::is_empty) {
        c.push(required(
            &format!("{path}.policies"),
            "must specify at least one Policy",
        ));
    }
    for (i, p) in policies.into_iter().flatten().enumerate() {
        let empty = Map::new();
        let p = p.as_object().unwrap_or(&empty);
        let at = |k: &str| format!("{path}.policies[{i}].{k}");
        let t = str_at(p, "type");
        if !matches!(t, "Pods" | "Percent") {
            c.push(not_supported(&at("type"), t, &["Percent", "Pods"]));
        }
        let value = int_at(p, "value").unwrap_or(0);
        if value <= 0 {
            c.push(invalid_num(
                &at("value"),
                value,
                "must be greater than zero",
            ));
        }
        let period = int_at(p, "periodSeconds").unwrap_or(0);
        if period <= 0 {
            c.push(invalid_num(
                &at("periodSeconds"),
                period,
                "must be greater than zero",
            ));
        }
        if period > MAX_PERIOD_SECONDS {
            c.push(invalid_num(
                &at("periodSeconds"),
                period,
                &format!("must be less than or equal to {MAX_PERIOD_SECONDS}"),
            ));
        }
    }
    if let Some(t) = get(r, "tolerance").and_then(Value::as_str)
        && Quantity::parse(t).is_ok_and(|q| q.is_negative())
    {
        c.push(invalid(
            &format!("{path}.tolerance"),
            t,
            "must be greater than or equal to 0",
        ));
    }
}

/// `validateMetricSpec`.
fn metric_spec(m: &Obj, path: &str, opts: &RefOpts, c: &mut Vec<Cause>) {
    let t = str_at(m, "type");
    if t.is_empty() {
        c.push(required(
            &format!("{path}.type"),
            "must specify a metric source type",
        ));
    }
    if !METRIC_SOURCE_TYPES.contains(&t) {
        c.push(not_supported(
            &format!("{path}.type"),
            t,
            &METRIC_SOURCE_TYPES,
        ));
    }
    // Only the first source present (in upstream's order) is validated.
    let order = [
        "object",
        "external",
        "pods",
        "resource",
        "containerResource",
    ];
    let present: Vec<&str> = order
        .into_iter()
        .filter(|k| obj_at(m, k).is_some())
        .collect();
    if let Some(&first) = present.first() {
        let src = obj_at(m, first).expect("present");
        let p = format!("{path}.{first}");
        match first {
            "object" => object_source(src, &p, opts, c),
            "external" => external_source(src, &p, c),
            "pods" => pods_source(src, &p, c),
            "resource" => resource_source(src, &p, None, c),
            _ => resource_source(src, &p, Some(str_at(src, "container")), c),
        }
    }
    let expected = match t {
        "Object" => "object",
        "Pods" => "pods",
        "Resource" => "resource",
        "External" => "external",
        "ContainerResource" => "containerResource",
        _ => "",
    };
    if expected.is_empty() {
        c.push(not_supported(
            &format!("{path}.type"),
            t,
            &METRIC_SOURCE_TYPES,
        ));
    } else if obj_at(m, expected).is_none() {
        c.push(required(
            &format!("{path}.{expected}"),
            "must populate information for the given metric source",
        ));
    }
    if present.len() != 1 {
        for k in present.into_iter().filter(|k| *k != expected) {
            c.push(forbidden(
                &format!("{path}.{k}"),
                "must populate the given metric source only",
            ));
        }
    }
}

fn target(src: &Obj) -> &Obj {
    static EMPTY: std::sync::LazyLock<Obj> = std::sync::LazyLock::new(Map::new);
    obj_at(src, "target").unwrap_or(&EMPTY)
}

fn object_source(src: &Obj, path: &str, opts: &RefOpts, c: &mut Vec<Cause>) {
    let empty = Map::new();
    cross_version_ref(
        obj_at(src, "describedObject").unwrap_or(&empty),
        &format!("{path}.describedObject"),
        opts,
        c,
    );
    metric_identifier(src, path, c);
    let t = target(src);
    metric_target(t, path, c);
    if get(t, "value").is_none() && get(t, "averageValue").is_none() {
        c.push(required(
            &format!("{path}.target.averageValue"),
            "must set either a target value or averageValue",
        ));
    }
}

fn external_source(src: &Obj, path: &str, c: &mut Vec<Cause>) {
    metric_identifier(src, path, c);
    let t = target(src);
    metric_target(t, path, c);
    let (value, average) = (get(t, "value").is_some(), get(t, "averageValue").is_some());
    if !value && !average {
        c.push(required(
            &format!("{path}.target.averageValue"),
            "must set either a target value for metric or a per-pod target",
        ));
    }
    if value && average {
        c.push(forbidden(
            &format!("{path}.target.value"),
            "may not set both a target value for metric and a per-pod target",
        ));
    }
}

fn pods_source(src: &Obj, path: &str, c: &mut Vec<Cause>) {
    metric_identifier(src, path, c);
    let t = target(src);
    metric_target(t, path, c);
    if get(t, "averageValue").is_none() {
        c.push(required(
            &format!("{path}.target.averageValue"),
            "must specify a positive target averageValue",
        ));
    }
}

/// `validateResourceSource`, or `validateContainerResourceSource` with
/// the container's name.
fn resource_source(src: &Obj, path: &str, container: Option<&str>, c: &mut Vec<Cause>) {
    let name = str_at(src, "name");
    if name.is_empty() {
        c.push(required(
            &format!("{path}.name"),
            "must specify a resource name",
        ));
    } else if container.is_some() {
        container_resource_name(name, &format!("{path}.name"), c);
    }
    if let Some(ctr) = container {
        let f = format!("{path}.container");
        if ctr.is_empty() {
            c.push(required(&f, "must specify a container"));
        } else {
            for msg in name_errors(ctr, NameRule::Dns1123Label) {
                c.push(invalid(&f, ctr, &msg));
            }
        }
    }
    let t = target(src);
    metric_target(t, path, c);
    let (util, average) = (
        get(t, "averageUtilization").is_some(),
        get(t, "averageValue").is_some(),
    );
    if !util && !average {
        c.push(required(
            &format!("{path}.target.averageUtilization"),
            "must set either a target raw value or a target utilization",
        ));
    }
    if util && average {
        c.push(forbidden(
            &format!("{path}.target.averageValue"),
            "may not set both a target raw value and a target utilization",
        ));
    }
}

/// `ValidateContainerResourceName`: `validateResourceName`'s errors, then
/// the container rule, which applies even after them.
fn container_resource_name(name: &str, path: &str, c: &mut Vec<Cause>) {
    let errs = qualified_name_errors(name);
    let qualified = errs.is_empty();
    for e in errs {
        c.push(invalid(path, name, &e));
    }
    let hugepages = name.starts_with("hugepages-");
    if !name.contains('/') {
        let standard = matches!(
            name,
            "cpu"
                | "memory"
                | "ephemeral-storage"
                | "requests.cpu"
                | "requests.memory"
                | "requests.ephemeral-storage"
                | "limits.cpu"
                | "limits.memory"
                | "limits.ephemeral-storage"
                | "pods"
                | "resourcequotas"
                | "services"
                | "replicationcontrollers"
                | "secrets"
                | "configmaps"
                | "persistentvolumeclaims"
                | "storage"
                | "requests.storage"
                | "services.nodeports"
                | "services.loadbalancers"
        ) || hugepages
            || name.starts_with("requests.hugepages-");
        if qualified && !standard {
            c.push(invalid(
                path,
                name,
                "must be a standard resource type or fully qualified",
            ));
        }
        if !matches!(name, "cpu" | "memory" | "ephemeral-storage") && !hugepages {
            c.push(invalid(
                path,
                name,
                "must be a standard resource for containers",
            ));
        }
    } else if !name.contains("kubernetes.io/")
        && (name.starts_with("requests.")
            || !qualified_name_errors(&format!("requests.{name}")).is_empty())
    {
        c.push(invalid(
            path,
            name,
            "doesn't follow extended resource name standard",
        ));
    }
}

/// `validateMetricIdentifier` of a source's `metric`.
fn metric_identifier(src: &Obj, path: &str, c: &mut Vec<Cause>) {
    let name = obj_at(src, "metric").map_or("", |m| str_at(m, "name"));
    let f = format!("{path}.metric.name");
    if name.is_empty() {
        c.push(required(&f, "must specify a metric name"));
    } else {
        for msg in name_errors(name, NameRule::PathSegment) {
            c.push(invalid(&f, name, &msg));
        }
    }
}

/// `validateMetricTarget`.
fn metric_target(t: &Obj, path: &str, c: &mut Vec<Cause>) {
    let path = format!("{path}.target");
    let ty = str_at(t, "type");
    if ty.is_empty() {
        c.push(required(
            &format!("{path}.type"),
            "must specify a metric target type",
        ));
    }
    if !matches!(ty, "Utilization" | "Value" | "AverageValue") {
        c.push(invalid(
            &format!("{path}.type"),
            ty,
            "must be either Utilization, Value, or AverageValue",
        ));
    }
    for k in ["value", "averageValue"] {
        if let Some(q) = get(t, k).and_then(Value::as_str)
            && Quantity::parse(q).is_ok_and(|v| v.is_negative() || is_zero(&v))
        {
            c.push(invalid(&format!("{path}.{k}"), q, "must be positive"));
        }
    }
    if let Some(u) = int_at(t, "averageUtilization")
        && u < 1
    {
        c.push(invalid_num(
            &format!("{path}.averageUtilization"),
            u,
            "must be greater than 0",
        ));
    }
}

/// `Sign() == 0`.
fn is_zero(q: &Quantity) -> bool {
    q.cmp_value(&Quantity::parse("0").expect("zero")).is_eq()
}
