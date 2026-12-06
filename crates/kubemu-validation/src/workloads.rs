//! Validation of the `apps/v1` and `batch/v1` kinds (ADR 0013), the
//! ported part: upstream `pkg/apis/apps/validation` and
//! `pkg/apis/batch/validation`, through the registry strategies.
//!
//! Ported: label selectors (shape, empty, matching the template's labels,
//! immutable on update); the pod template (labels, annotations, the pod
//! spec rules of [`crate::validation`], restart policy, no
//! `activeDeadlineSeconds`, no ephemeral containers); replica counts and
//! the other non-negative fields; Deployment and DaemonSet rollout
//! strategies; StatefulSet pod management, update strategy, claim
//! retention, service name (immutable, as is pod management), and its
//! claim templates as volumes; Job completion modes, restart policy,
//! pod replacement policy and generated selectors; CronJob names, its
//! schedule (syntax and `TZ=` prefixes), the timeZone's form, concurrency
//! policy and its job template.
//!
//! Messages print Go values as `field.ErrorBody` does: JSON, with the
//! field names of the internal types where those have no JSON tags.

use serde_json::{Map, Value, json};

use crate::field::{
    Cause, forbidden, invalid, invalid_json, invalid_num, invalid_raw, not_supported, required,
};
use crate::meta::{self, label_value_errors, qualified_name_errors};
use crate::validation::{int_of, pod_spec, str_of};

type Obj = Map<String, Value>;

const NOT_NEGATIVE: &str = "must be greater than or equal to 0";

/// Validates the spec (and, for updates, what may not change) of a
/// workload kind; metadata is checked by the caller.
pub(crate) fn validate(kind: &str, obj: &Value, old: Option<&Value>, c: &mut Vec<Cause>) {
    let empty = Map::new();
    let spec = obj.get("spec").and_then(Value::as_object).unwrap_or(&empty);
    let old_spec = old.map(|o| o.get("spec").and_then(Value::as_object).unwrap_or(&empty));
    match kind {
        "Deployment" => deployment(spec, c),
        "ReplicaSet" => replica_set(spec, c),
        "StatefulSet" => {
            // An update tolerates a stored template that no longer passes.
            let skip_template = old_spec.is_some_and(|o| {
                let mut errs = Vec::new();
                stateful_set(o, false, true, &mut errs);
                !errs.is_empty()
            });
            stateful_set(spec, skip_template, old_spec.is_none(), c)
        }
        "DaemonSet" => daemon_set(spec, lenient_selector(old_spec), c),
        "Job" => {
            job_spec(spec, "spec", c);
            job_selector(obj, spec, lenient_selector(old_spec), old_spec.is_none(), c);
            indexed_pod_names(obj, spec, c);
        }
        "CronJob" => cron_job(obj, spec, old_spec, c),
        _ => return,
    }
    if let Some(old_spec) = old_spec {
        immutable(kind, spec, old_spec, c);
    }
}

/// `AllowInvalidLabelValueInSelector` of a DaemonSet or Job update: the
/// stored selector already has an invalid label value.
fn lenient_selector(old: Option<&Obj>) -> bool {
    let Some(sel) = old.and_then(|o| o.get("selector")) else {
        return false;
    };
    let labels = sel["matchLabels"]
        .as_object()
        .into_iter()
        .flatten()
        .filter_map(|(_, v)| v.as_str());
    let exprs = sel["matchExpressions"]
        .as_array()
        .into_iter()
        .flatten()
        .flat_map(|e| e["values"].as_array().into_iter().flatten())
        .filter_map(Value::as_str);
    labels
        .chain(exprs)
        .any(|v| !label_value_errors(v).is_empty())
}

/// `ValidateImmutableField`s of the update rules.
fn immutable(kind: &str, spec: &Obj, old: &Obj, c: &mut Vec<Cause>) {
    if matches!(
        kind,
        "Deployment" | "ReplicaSet" | "DaemonSet" | "StatefulSet" | "Job"
    ) && non_null(spec.get("selector")) != non_null(old.get("selector"))
    {
        c.push(invalid_raw(
            "spec.selector",
            &go_selector(spec.get("selector")),
            "field is immutable",
        ));
    }
    if kind == "StatefulSet" {
        for k in ["serviceName", "podManagementPolicy"] {
            if str_of(spec, k) != str_of(old, k) {
                c.push(invalid(
                    &format!("spec.{k}"),
                    str_of(spec, k),
                    "field is immutable",
                ));
            }
        }
    }
}

fn non_null(v: Option<&Value>) -> Option<&Value> {
    v.filter(|v| !v.is_null())
}

fn nonnegative(m: &Obj, key: &str, path: &str, c: &mut Vec<Cause>) {
    if let Some(n) = m.get(key).and_then(Value::as_i64)
        && n < 0
    {
        c.push(invalid_num(path, n, NOT_NEGATIVE));
    }
}

/// A `metav1.LabelSelector` as Go's JSON prints it: fields in declaration
/// order, empty ones omitted; `null` for none.
fn go_selector(sel: Option<&Value>) -> String {
    let Some(sel) = sel.filter(|v| v.is_object()) else {
        return "null".into();
    };
    let mut parts = Vec::new();
    if let Some(l) = sel["matchLabels"].as_object().filter(|l| !l.is_empty()) {
        parts.push(format!("\"matchLabels\":{}", Value::Object(l.clone())));
    }
    if let Some(es) = sel["matchExpressions"].as_array().filter(|e| !e.is_empty()) {
        let items: Vec<String> = es
            .iter()
            .map(|e| {
                let mut s = format!(
                    "{{\"key\":{},\"operator\":{}",
                    json!(e["key"].as_str().unwrap_or("")),
                    json!(e["operator"].as_str().unwrap_or(""))
                );
                if let Some(v) = e["values"].as_array().filter(|v| !v.is_empty()) {
                    s.push_str(&format!(",\"values\":{}", Value::Array(v.clone())));
                }
                s.push('}');
                s
            })
            .collect();
        parts.push(format!("\"matchExpressions\":[{}]", items.join(",")));
    }
    format!("{{{}}}", parts.join(","))
}

/// A selector as `metav1.LabelSelectorAsSelector` makes it.
pub(crate) enum Selector<'a> {
    /// No selector: matches nothing.
    Nothing,
    /// `{}`: matches everything.
    Everything,
    Reqs(&'a Value),
    /// The conversion failed (an invalid key, value or operator).
    Invalid,
}

impl Selector<'_> {
    fn matches(&self, labels: Option<&Obj>) -> bool {
        let empty = Map::new();
        let l = labels.unwrap_or(&empty);
        match self {
            Selector::Nothing | Selector::Invalid => false,
            Selector::Everything => true,
            Selector::Reqs(sel) => {
                let by_labels = sel["matchLabels"]
                    .as_object()
                    .into_iter()
                    .flatten()
                    .all(|(k, v)| l.get(k) == Some(v));
                let by_exprs = sel["matchExpressions"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .all(|e| {
                        let k = e["key"].as_str().unwrap_or("");
                        let has = |v: &Value| {
                            e["values"]
                                .as_array()
                                .is_some_and(|vs| vs.iter().any(|x| x == v))
                        };
                        match e["operator"].as_str().unwrap_or("") {
                            "In" => l.get(k).is_some_and(has),
                            "NotIn" => !l.get(k).is_some_and(has),
                            "Exists" => l.contains_key(k),
                            "DoesNotExist" => !l.contains_key(k),
                            _ => false,
                        }
                    });
                by_labels && by_exprs
            }
        }
    }
}

/// `ValidateLabelSelector` (strict label values), returning the selector
/// the conversion makes.
pub(crate) fn label_selector<'a>(
    sel: Option<&'a Value>,
    path: &str,
    c: &mut Vec<Cause>,
) -> Selector<'a> {
    label_selector_with(sel, path, false, c)
}

/// [`label_selector`]; `lenient` allows invalid label values.
pub(crate) fn label_selector_with<'a>(
    sel: Option<&'a Value>,
    path: &str,
    lenient: bool,
    c: &mut Vec<Cause>,
) -> Selector<'a> {
    let Some(sel) = sel.filter(|v| v.is_object()) else {
        return Selector::Nothing;
    };
    let before = c.len();
    let mut bad_value = false;
    if let Some(l) = sel["matchLabels"].as_object() {
        meta::validate_labels(l, &format!("{path}.matchLabels"), c);
    }
    for (i, e) in sel["matchExpressions"]
        .as_array()
        .into_iter()
        .flatten()
        .enumerate()
    {
        let p = format!("{path}.matchExpressions[{i}]");
        let values: Vec<&Value> = e["values"].as_array().into_iter().flatten().collect();
        match e["operator"].as_str().unwrap_or("") {
            "In" | "NotIn" => {
                if values.is_empty() {
                    c.push(required(
                        &format!("{p}.values"),
                        "must be specified when `operator` is 'In' or 'NotIn'",
                    ));
                }
            }
            "Exists" | "DoesNotExist" => {
                if !values.is_empty() {
                    c.push(forbidden(
                        &format!("{p}.values"),
                        "may not be specified when `operator` is 'Exists' or 'DoesNotExist'",
                    ));
                }
            }
            op => c.push(invalid(
                &format!("{p}.operator"),
                op,
                "not a valid selector operator",
            )),
        }
        let key = e["key"].as_str().unwrap_or("");
        for msg in qualified_name_errors(key) {
            c.push(invalid(&format!("{p}.key"), key, &msg));
        }
        for (j, v) in values.iter().enumerate() {
            let v = v.as_str().unwrap_or("");
            for msg in label_value_errors(v) {
                // The conversion fails on it even when validation allows it.
                bad_value = true;
                if !lenient {
                    c.push(invalid(&format!("{p}.values[{j}]"), v, &msg));
                }
            }
        }
    }
    let has_reqs = sel["matchLabels"]
        .as_object()
        .is_some_and(|l| !l.is_empty())
        || sel["matchExpressions"]
            .as_array()
            .is_some_and(|e| !e.is_empty());
    if c.len() > before || bad_value {
        Selector::Invalid
    } else if has_reqs {
        Selector::Reqs(sel)
    } else {
        Selector::Everything
    }
}

fn is_empty_selector(sel: Option<&Value>) -> bool {
    sel.is_some_and(|s| {
        s.is_object()
            && s["matchLabels"].as_object().is_none_or(Map::is_empty)
            && s["matchExpressions"].as_array().is_none_or(Vec::is_empty)
    })
}

fn template_labels(spec: &Obj) -> Option<&Obj> {
    spec.get("template")
        .and_then(|t| t.get("metadata"))
        .and_then(|m| m.get("labels"))
        .and_then(Value::as_object)
}

/// The template's labels as Go prints a `map[string]string`.
fn labels_json(spec: &Obj) -> Value {
    template_labels(spec).map_or(Value::Null, |l| Value::Object(l.clone()))
}

fn no_match(spec: &Obj, path: &str) -> Cause {
    invalid_json(
        &format!("{path}.template.metadata.labels"),
        &labels_json(spec),
        "`selector` does not match template `labels`",
    )
}

/// `ValidatePodTemplateSpec`, at `<path>.template`.
fn pod_template(spec: &Obj, path: &str, c: &mut Vec<Cause>) {
    let empty = Map::new();
    let t = spec
        .get("template")
        .and_then(Value::as_object)
        .unwrap_or(&empty);
    let md = t
        .get("metadata")
        .and_then(Value::as_object)
        .unwrap_or(&empty);
    let tp = format!("{path}.template");
    if let Some(l) = md.get("labels").and_then(Value::as_object) {
        meta::validate_labels(l, &format!("{tp}.labels"), c);
    }
    if let Some(a) = md.get("annotations").and_then(Value::as_object) {
        meta::validate_annotations_at(a, &format!("{tp}.annotations"), c);
    }
    let pod = t.get("spec").and_then(Value::as_object).unwrap_or(&empty);
    pod_spec(pod, &format!("{tp}.spec"), c);
    if pod
        .get("ephemeralContainers")
        .and_then(Value::as_array)
        .is_some_and(|e| !e.is_empty())
    {
        c.push(forbidden(
            &format!("{tp}.spec.ephemeralContainers"),
            "ephemeral containers not allowed in pod template",
        ));
    }
}

fn template_spec(spec: &Obj) -> Option<&Obj> {
    spec.get("template")
        .and_then(|t| t.get("spec"))
        .and_then(Value::as_object)
}

/// Restart policy `Always` and no `activeDeadlineSeconds`, as every
/// controller of long-running pods requires.
fn long_running(spec: &Obj, what: &str, c: &mut Vec<Cause>) {
    let empty = Map::new();
    let pod = template_spec(spec).unwrap_or(&empty);
    let rp = str_of(pod, "restartPolicy");
    if rp != "Always" {
        c.push(not_supported(
            "spec.template.spec.restartPolicy",
            rp,
            &["Always"],
        ));
    }
    if pod
        .get("activeDeadlineSeconds")
        .is_some_and(|v| !v.is_null())
    {
        c.push(forbidden(
            "spec.template.spec.activeDeadlineSeconds",
            &format!("activeDeadlineSeconds in {what} is not Supported"),
        ));
    }
}

/// The selector rules Deployments, ReplicaSets and StatefulSets share:
/// required, valid, not empty.
fn required_selector<'a>(spec: &'a Obj, what: &str, c: &mut Vec<Cause>) -> Selector<'a> {
    let sel = spec.get("selector").filter(|v| v.is_object());
    if sel.is_none() {
        c.push(required("spec.selector", ""));
    }
    let s = label_selector(sel, "spec.selector", c);
    if is_empty_selector(sel) {
        c.push(invalid_raw(
            "spec.selector",
            &go_selector(sel),
            &format!("empty selector is invalid for {what}"),
        ));
    }
    s
}

/// `ValidatePodTemplateSpecForReplicaSet`.
fn replica_set_template(spec: &Obj, sel: &Selector<'_>, what: &str, c: &mut Vec<Cause>) {
    if !matches!(sel, Selector::Everything) && !sel.matches(template_labels(spec)) {
        c.push(no_match(spec, "spec"));
    }
    pod_template(spec, "spec", c);
    long_running(spec, what, c);
}

fn replica_set(spec: &Obj, c: &mut Vec<Cause>) {
    nonnegative(spec, "replicas", "spec.replicas", c);
    nonnegative(spec, "minReadySeconds", "spec.minReadySeconds", c);
    let sel = required_selector(spec, "deployment", c);
    if matches!(sel, Selector::Invalid) {
        c.push(invalid_raw(
            "spec.selector",
            &go_selector(spec.get("selector")),
            "invalid label selector",
        ));
    } else {
        replica_set_template(spec, &sel, "ReplicaSet", c);
    }
}

fn deployment(spec: &Obj, c: &mut Vec<Cause>) {
    nonnegative(spec, "replicas", "spec.replicas", c);
    let sel = required_selector(spec, "deployment", c);
    if matches!(sel, Selector::Invalid) {
        c.push(invalid_raw(
            "spec.selector",
            &go_selector(spec.get("selector")),
            "invalid label selector",
        ));
    } else {
        replica_set_template(spec, &sel, "ReplicaSet", c);
    }
    deployment_strategy(spec, c);
    nonnegative(spec, "minReadySeconds", "spec.minReadySeconds", c);
    nonnegative(spec, "revisionHistoryLimit", "spec.revisionHistoryLimit", c);
    if let Some(p) = spec.get("progressDeadlineSeconds").and_then(Value::as_i64) {
        if p < 0 {
            c.push(invalid_num("spec.progressDeadlineSeconds", p, NOT_NEGATIVE));
        }
        if p <= int_of(spec, "minReadySeconds") {
            c.push(invalid_num(
                "spec.progressDeadlineSeconds",
                p,
                "must be greater than minReadySeconds",
            ));
        }
    }
}

/// An `intstr.IntOrString` as Go prints it.
fn int_or_string(v: Option<&Value>) -> Value {
    v.cloned().unwrap_or(json!(0))
}

/// `getPercentValue`: the number of a valid percent string.
fn percent(v: &Value) -> Option<i64> {
    let s = v.as_str()?;
    let digits = s.strip_suffix('%')?;
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    // Atoi of a huge number fails, giving 0.
    Some(digits.parse().unwrap_or(0))
}

/// `getIntOrPercentValue`: the percent, or `IntValue()` (a string that
/// is not a number is 0).
fn int_or_percent(v: &Value) -> i64 {
    percent(v).unwrap_or_else(|| match v {
        Value::String(s) => s.parse().unwrap_or(0),
        v => v.as_i64().unwrap_or(0),
    })
}

/// `ValidatePositiveIntOrPercent`.
pub(crate) fn positive_int_or_percent(v: &Value, path: &str, c: &mut Vec<Cause>) {
    match v {
        Value::String(_) if percent(v).is_none() => c.push(invalid_json(
            path,
            v,
            "a valid percent string must be a numeric string followed by an ending '%' (e.g. '1%',  or '93%', regex used for validation is '[0-9]+%')",
        )),
        Value::Number(n) if n.as_i64().is_some_and(|n| n < 0) => {
            c.push(invalid_num(path, n, NOT_NEGATIVE));
        }
        _ => {}
    }
}

/// `IsNotMoreThan100Percent`.
pub(crate) fn at_most_100_percent(v: &Value, path: &str, c: &mut Vec<Cause>) {
    if percent(v).is_some_and(|p| p > 100) {
        c.push(invalid_json(path, v, "must not be greater than 100%"));
    }
}

fn deployment_strategy(spec: &Obj, c: &mut Vec<Cause>) {
    let empty = Map::new();
    let s = spec
        .get("strategy")
        .and_then(Value::as_object)
        .unwrap_or(&empty);
    let ru = s.get("rollingUpdate").and_then(Value::as_object);
    let p = "spec.strategy.rollingUpdate";
    match str_of(s, "type") {
        "Recreate" => {
            if ru.is_some() {
                c.push(forbidden(
                    p,
                    "may not be specified when strategy `type` is 'Recreate'",
                ));
            }
        }
        "RollingUpdate" => match ru {
            None => c.push(required(p, "this should be defaulted and never be nil")),
            Some(ru) => {
                let mu = int_or_string(ru.get("maxUnavailable"));
                let ms = int_or_string(ru.get("maxSurge"));
                positive_int_or_percent(&mu, &format!("{p}.maxUnavailable"), c);
                positive_int_or_percent(&ms, &format!("{p}.maxSurge"), c);
                if int_or_percent(&mu) == 0 && int_or_percent(&ms) == 0 {
                    c.push(invalid_json(
                        &format!("{p}.maxUnavailable"),
                        &mu,
                        "may not be 0 when `maxSurge` is 0",
                    ));
                }
                at_most_100_percent(&mu, &format!("{p}.maxUnavailable"), c);
            }
        },
        ty => {
            let ru = ru.map_or("null".to_owned(), |ru| {
                format!(
                    "{{\"MaxUnavailable\":{},\"MaxSurge\":{}}}",
                    int_or_string(ru.get("maxUnavailable")),
                    int_or_string(ru.get("maxSurge"))
                )
            });
            c.push(not_supported_json(
                "spec.strategy",
                &format!("{{\"Type\":{},\"RollingUpdate\":{ru}}}", json!(ty)),
                &["Recreate", "RollingUpdate"],
            ));
        }
    }
}

/// `field.NotSupported` with a value Go prints as JSON.
fn not_supported_json(path: &str, value: &str, supported: &[&str]) -> Cause {
    let list: Vec<String> = supported.iter().map(|s| format!("{s:?}")).collect();
    Cause {
        reason: "FieldValueNotSupported",
        message: format!(
            "Unsupported value: {value}: supported values: {}",
            list.join(", ")
        ),
        field: path.to_owned(),
    }
}

fn daemon_set(spec: &Obj, lenient: bool, c: &mut Vec<Cause>) {
    let sel_v = spec.get("selector").filter(|v| v.is_object());
    let sel = label_selector_with(sel_v, "spec.selector", lenient, c);
    if !matches!(sel, Selector::Invalid) && !sel.matches(template_labels(spec)) {
        c.push(no_match(spec, "spec"));
    }
    if is_empty_selector(sel_v) {
        c.push(invalid_raw(
            "spec.selector",
            &go_selector(sel_v),
            "empty selector is invalid for daemonset",
        ));
    }
    pod_template(spec, "spec", c);
    long_running(spec, "DaemonSet", c);
    nonnegative(spec, "minReadySeconds", "spec.minReadySeconds", c);
    let empty = Map::new();
    let s = spec
        .get("updateStrategy")
        .and_then(Value::as_object)
        .unwrap_or(&empty);
    let p = "spec.updateStrategy.rollingUpdate";
    match str_of(s, "type") {
        "OnDelete" => {}
        "RollingUpdate" => match s.get("rollingUpdate").and_then(Value::as_object) {
            None => c.push(required(p, "")),
            Some(ru) => {
                let mu = int_or_string(ru.get("maxUnavailable"));
                let ms = int_or_string(ru.get("maxSurge"));
                positive_int_or_percent(&mu, &format!("{p}.maxUnavailable"), c);
                positive_int_or_percent(&ms, &format!("{p}.maxSurge"), c);
                at_most_100_percent(&mu, &format!("{p}.maxUnavailable"), c);
                at_most_100_percent(&ms, &format!("{p}.maxSurge"), c);
                match (int_or_percent(&mu) != 0, int_or_percent(&ms) != 0) {
                    (true, true) => c.push(invalid_json(
                        &format!("{p}.maxSurge"),
                        &ms,
                        "may not be set when maxUnavailable is non-zero",
                    )),
                    (false, false) => c.push(required(
                        &format!("{p}.maxUnavailable"),
                        "cannot be 0 when maxSurge is 0",
                    )),
                    _ => {}
                }
            }
        },
        ty => {
            let ru =
                s.get("rollingUpdate")
                    .and_then(Value::as_object)
                    .map_or("null".to_owned(), |ru| {
                        format!(
                            "{{\"MaxUnavailable\":{},\"MaxSurge\":{}}}",
                            int_or_string(ru.get("maxUnavailable")),
                            int_or_string(ru.get("maxSurge"))
                        )
                    });
            c.push(not_supported_json(
                "spec.updateStrategy",
                &format!("{{\"Type\":{},\"RollingUpdate\":{ru}}}", json!(ty)),
                &["RollingUpdate", "OnDelete"],
            ));
        }
    }
    nonnegative(spec, "revisionHistoryLimit", "spec.revisionHistoryLimit", c);
}

/// `skip_template`: `SkipValidatePodTemplateSpec`, for updates.
/// `check_service_name`: off for updates (`AllowInvalidServiceName`).
fn stateful_set(spec: &Obj, skip_template: bool, check_service_name: bool, c: &mut Vec<Cause>) {
    match str_of(spec, "podManagementPolicy") {
        "" => c.push(required("spec.podManagementPolicy", "")),
        "OrderedReady" | "Parallel" => {}
        other => c.push(invalid(
            "spec.podManagementPolicy",
            other,
            "must be 'OrderedReady' or 'Parallel'",
        )),
    }
    let empty = Map::new();
    let us = spec
        .get("updateStrategy")
        .and_then(Value::as_object)
        .unwrap_or(&empty);
    let ru = us.get("rollingUpdate").and_then(Value::as_object);
    let go_ru = |ru: &Obj| {
        format!(
            "{{\"Partition\":{},\"MaxUnavailable\":{}}}",
            int_of(ru, "partition"),
            ru.get("maxUnavailable").cloned().unwrap_or(Value::Null)
        )
    };
    match str_of(us, "type") {
        "" => c.push(required("spec.updateStrategy", "")),
        "OnDelete" => {
            if let Some(ru) = ru {
                c.push(invalid_raw(
                    "spec.updateStrategy.rollingUpdate",
                    &go_ru(ru),
                    "only allowed for updateStrategy 'RollingUpdate'",
                ));
            }
        }
        "RollingUpdate" => {
            if let Some(ru) = ru {
                let p = "spec.updateStrategy.rollingUpdate";
                nonnegative(ru, "partition", &format!("{p}.partition"), c);
                if let Some(mu) = ru.get("maxUnavailable").filter(|v| !v.is_null()) {
                    let pm = format!("{p}.maxUnavailable");
                    positive_int_or_percent(mu, &pm, c);
                    if int_or_percent(mu) == 0 {
                        c.push(invalid_json(&pm, mu, "cannot be 0"));
                    }
                    at_most_100_percent(mu, &pm, c);
                }
            }
        }
        ty => {
            let ru = ru.map_or("null".to_owned(), go_ru);
            c.push(invalid_raw(
                "spec.updateStrategy",
                &format!("{{\"Type\":{},\"RollingUpdate\":{ru}}}", json!(ty)),
                "must be 'RollingUpdate' or 'OnDelete'",
            ));
        }
    }
    if let Some(p) = spec
        .get("persistentVolumeClaimRetentionPolicy")
        .and_then(Value::as_object)
    {
        for k in ["whenDeleted", "whenScaled"] {
            let v = str_of(p, k);
            if !matches!(v, "Retain" | "Delete") {
                c.push(not_supported(
                    &format!("spec.persistentVolumeClaimRetentionPolicy.{k}"),
                    v,
                    &["Retain", "Delete"],
                ));
            }
        }
    }
    // Like the service name, claim templates are checked on create only
    // (`SkipValidateVolumeClaimTemplates` on update: they are immutable).
    for (i, t) in spec
        .get("volumeClaimTemplates")
        .filter(|_| check_service_name)
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .enumerate()
    {
        let empty = Map::new();
        let s = t.get("spec").and_then(Value::as_object).unwrap_or(&empty);
        crate::storage::claim_spec(s, &format!("spec.volumeClaimTemplates[{i}].spec"), c);
    }
    nonnegative(spec, "replicas", "spec.replicas", c);
    nonnegative(spec, "minReadySeconds", "spec.minReadySeconds", c);
    if let Some(o) = spec.get("ordinals").and_then(Value::as_object) {
        nonnegative(o, "start", "spec.ordinals.start", c);
    }
    let svc = str_of(spec, "serviceName");
    if check_service_name && !svc.is_empty() {
        for e in meta::name_errors(svc, meta::NameRule::Dns1123Label) {
            c.push(invalid("spec.serviceName", svc, &e));
        }
    }
    let sel = required_selector(spec, "statefulset", c);
    if matches!(sel, Selector::Invalid) {
        c.push(invalid_raw(
            "spec.selector",
            &go_selector(spec.get("selector")),
            "",
        ));
    } else {
        if !matches!(sel, Selector::Everything) && !sel.matches(template_labels(spec)) {
            c.push(no_match(spec, "spec"));
        }
        if !skip_template {
            pod_template(&as_controller_sees(spec), "spec", c);
        }
        // `ValidatePodTemplateSpecForStatefulSet` checks these again.
        let empty = Map::new();
        let md = spec
            .get("template")
            .and_then(|t| t.get("metadata"))
            .and_then(Value::as_object)
            .unwrap_or(&empty);
        // Declarative validation reports each once.
        let mut again = Vec::new();
        if let Some(l) = md.get("labels").and_then(Value::as_object) {
            meta::validate_labels(l, "spec.template.labels", &mut again);
        }
        if let Some(a) = md.get("annotations").and_then(Value::as_object) {
            meta::validate_annotations_at(a, "spec.template.annotations", &mut again);
        }
        for e in again {
            if !c.contains(&e) {
                c.push(e);
            }
        }
    }
    long_running(spec, "StatefulSet", c);
}

/// A StatefulSet's template as its pods get it: the controller sets
/// hostname and subdomain, and puts a volume per claim template first.
fn as_controller_sees(spec: &Obj) -> Obj {
    let claims: Vec<Value> = spec
        .get("volumeClaimTemplates")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .map(|t| {
            let n = t["metadata"]["name"].as_str().unwrap_or("");
            json!({"name": n, "persistentVolumeClaim": {"claimName": n}})
        })
        .collect();
    let mut s = spec.clone();
    if let Some(pod) = s
        .get_mut("template")
        .and_then(|t| t.get_mut("spec"))
        .and_then(Value::as_object_mut)
    {
        pod.remove("hostname");
        pod.remove("subdomain");
        if !claims.is_empty() {
            let names: Vec<&str> = claims.iter().filter_map(|v| v["name"].as_str()).collect();
            let mut vs = claims.clone();
            vs.extend(
                pod.get("volumes")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                    .filter(|v| !names.contains(&v["name"].as_str().unwrap_or("")))
                    .cloned(),
            );
            pod.insert("volumes".into(), Value::Array(vs));
        }
    }
    s
}

/// `validateNameAllowsCompletions`: an Indexed Job's last pod hostname,
/// `<name>-<completions-1>`, must be a DNS label.
fn indexed_pod_names(obj: &Value, spec: &Obj, c: &mut Vec<Cause>) {
    let completions = spec.get("completions").and_then(Value::as_i64).unwrap_or(0);
    if str_of(spec, "completionMode") != "Indexed" || completions <= 0 {
        return;
    }
    let name = obj["metadata"]["name"].as_str().unwrap_or("");
    let host = format!("{name}-{}", completions - 1);
    if !meta::name_errors(&host, meta::NameRule::Dns1123Label).is_empty() {
        c.push(invalid(
            "metadata.name",
            name,
            &format!("will not able to create pod with invalid DNS label: {host}"),
        ));
    }
}

/// `validateJobSpec`: what a Job and a CronJob's job template share.
/// `path` is `spec` or `spec.jobTemplate.spec`.
fn job_spec(spec: &Obj, path: &str, c: &mut Vec<Cause>) {
    for k in [
        "parallelism",
        "completions",
        "activeDeadlineSeconds",
        "backoffLimit",
        "ttlSecondsAfterFinished",
        "backoffLimitPerIndex",
        "maxFailedIndexes",
    ] {
        nonnegative(spec, k, &format!("{path}.{k}"), c);
    }
    let set = |k: &str| spec.get(k).is_some_and(|v| !v.is_null());
    if set("maxFailedIndexes") && !set("backoffLimitPerIndex") {
        c.push(required(
            &format!("{path}.backoffLimitPerIndex"),
            "when maxFailedIndexes is specified",
        ));
    }
    let mode = spec.get("completionMode").and_then(Value::as_str);
    match mode {
        None | Some("NonIndexed") => {
            for k in ["backoffLimitPerIndex", "maxFailedIndexes"] {
                if let Some(n) = spec.get(k).and_then(Value::as_i64) {
                    c.push(invalid_num(
                        &format!("{path}.{k}"),
                        n,
                        "requires indexed completion mode",
                    ));
                }
            }
        }
        Some("Indexed") => {
            if !set("completions") {
                c.push(required(
                    &format!("{path}.completions"),
                    "when completion mode is Indexed",
                ));
            }
        }
        Some(other) => c.push(not_supported(
            &format!("{path}.completionMode"),
            other,
            &["NonIndexed", "Indexed"],
        )),
    }
    let pfp = set("podFailurePolicy");
    if let Some(p) = spec.get("podReplacementPolicy").and_then(Value::as_str) {
        if pfp {
            if p != "Failed" {
                c.push(not_supported(
                    &format!("{path}.podReplacementPolicy"),
                    p,
                    &["Failed"],
                ));
            }
        } else if !matches!(p, "Failed" | "TerminatingOrFailed") {
            c.push(not_supported(
                &format!("{path}.podReplacementPolicy"),
                p,
                &["Failed", "TerminatingOrFailed"],
            ));
        }
    }
    pod_template(spec, path, c);
    let empty = Map::new();
    let pod = template_spec(spec).unwrap_or(&empty);
    let rp_path = format!("{path}.template.spec.restartPolicy");
    match str_of(pod, "restartPolicy") {
        "Always" | "" => c.push(required(&rp_path, "valid values: \"OnFailure\", \"Never\"")),
        "OnFailure" if pfp => c.push(invalid(
            &rp_path,
            "OnFailure",
            "only \"Never\" is supported when podFailurePolicy is specified",
        )),
        "OnFailure" | "Never" => {}
        other => c.push(not_supported(&rp_path, other, &["OnFailure", "Never"])),
    }
}

/// `ValidateJobSpec`'s selector rules, and on create
/// `validateGeneratedSelector`.
fn job_selector(obj: &Value, spec: &Obj, lenient: bool, create: bool, c: &mut Vec<Cause>) {
    let sel_v = spec.get("selector").filter(|v| v.is_object());
    let sel = match sel_v {
        None => {
            c.push(required("spec.selector", ""));
            Selector::Nothing
        }
        Some(_) => label_selector_with(sel_v, "spec.selector", lenient, c),
    };
    let labels = template_labels(spec);
    if !matches!(sel, Selector::Invalid) && !sel.matches(labels) {
        c.push(no_match(spec, "spec"));
    }
    if !create || spec.get("manualSelector") == Some(&json!(true)) || sel_v.is_none() {
        return;
    }
    let name = obj["metadata"]["name"].as_str().unwrap_or("");
    let uid = obj["metadata"]["uid"].as_str().unwrap_or("");
    if uid.is_empty() {
        c.push(required("metadata.uid", ""));
    }
    let mut expected = Map::new();
    for (k, want) in [
        ("controller-uid", uid),
        ("job-name", name),
        ("batch.kubernetes.io/controller-uid", uid),
        ("batch.kubernetes.io/job-name", name),
    ] {
        let p = format!("spec.template.metadata.labels[{k}]");
        match labels.and_then(|l| l.get(k)) {
            None => c.push(required(&p, &format!("must be '{want}'"))),
            Some(v) if v.as_str() != Some(want) => {
                c.push(invalid_json(
                    &p,
                    &labels_json(spec),
                    &format!("must be '{want}'"),
                ));
            }
            Some(_) => {}
        }
        expected.insert(k.to_owned(), json!(want));
    }
    if !matches!(sel, Selector::Invalid) && !sel.matches(Some(&expected)) {
        c.push(invalid_raw(
            "spec.selector",
            &go_selector(sel_v),
            "`selector` not auto-generated",
        ));
    }
}

fn cron_job(obj: &Value, spec: &Obj, old_spec: Option<&Obj>, c: &mut Vec<Cause>) {
    let time_zone = |s: &Obj| s.get("timeZone").filter(|v| !v.is_null()).cloned();
    let schedule = str_of(spec, "schedule");
    if schedule.is_empty() {
        c.push(required("spec.schedule", ""));
    } else {
        // `validateScheduleFormat`.
        let allow_tz = old_spec.is_some_and(|o| str_of(o, "schedule").contains("TZ"));
        if let Err(e) = crate::cron::parse_standard(schedule) {
            c.push(invalid("spec.schedule", schedule, &e));
        }
        if schedule.contains("TZ") {
            if !allow_tz {
                c.push(invalid(
                    "spec.schedule",
                    schedule,
                    "cannot use TZ or CRON_TZ in schedule, use timeZone field instead",
                ));
            } else if time_zone(spec).is_some() {
                c.push(invalid(
                    "spec.schedule",
                    schedule,
                    "cannot use both timeZone field and TZ or CRON_TZ in schedule",
                ));
            }
        }
    }
    nonnegative(
        spec,
        "startingDeadlineSeconds",
        "spec.startingDeadlineSeconds",
        c,
    );
    if old_spec.is_none_or(|o| time_zone(o) != time_zone(spec)) {
        validate_time_zone(spec.get("timeZone").and_then(Value::as_str), c);
    }
    match str_of(spec, "concurrencyPolicy") {
        "Allow" | "Forbid" | "Replace" => {}
        "" => c.push(required("spec.concurrencyPolicy", "")),
        other => c.push(not_supported(
            "spec.concurrencyPolicy",
            other,
            &["Allow", "Forbid", "Replace"],
        )),
    }
    let empty = Map::new();
    let jt = spec
        .get("jobTemplate")
        .and_then(|t| t.get("spec"))
        .and_then(Value::as_object)
        .unwrap_or(&empty);
    job_spec(jt, "spec.jobTemplate.spec", c);
    if let Some(sel) = jt.get("selector").filter(|v| !v.is_null()) {
        c.push(invalid_raw(
            "spec.jobTemplate.spec.selector",
            &go_selector(Some(sel)),
            "`selector` will be auto-generated",
        ));
    }
    if jt.get("manualSelector") == Some(&json!(true)) {
        c.push(not_supported_json(
            "spec.jobTemplate.spec.manualSelector",
            "true",
            &["nil", "false"],
        ));
    }
    nonnegative(
        spec,
        "successfulJobsHistoryLimit",
        "spec.successfulJobsHistoryLimit",
        c,
    );
    nonnegative(
        spec,
        "failedJobsHistoryLimit",
        "spec.failedJobsHistoryLimit",
        c,
    );
    let name = obj["metadata"]["name"].as_str().unwrap_or("");
    if name.len() > 52 {
        c.push(invalid(
            "metadata.name",
            name,
            "must be no more than 52 characters",
        ));
    }
}

/// `validateTimeZone`. Whether a well-formed name is a zone Go can load
/// is not checked: kubemu has no zone database (see [`crate::cron`]).
fn validate_time_zone(tz: Option<&str>, c: &mut Vec<Cause>) {
    let Some(tz) = tz else { return };
    let path = "spec.timeZone";
    if tz.is_empty() {
        c.push(invalid(
            path,
            tz,
            "timeZone must be nil or non-empty string",
        ));
        return;
    }
    let well_formed = |part: &str| {
        (1..=14).contains(&part.len())
            && part
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"._-+".contains(&b))
    };
    if tz
        .split('/')
        .any(|p| p == "." || p == ".." || p.starts_with('-') || !well_formed(p))
    {
        c.push(invalid(path, tz, &format!("unknown time zone {tz}")));
        return;
    }
    if tz.eq_ignore_ascii_case("Local") {
        c.push(invalid(
            path,
            tz,
            "timeZone must be an explicit time zone as defined in https://www.iana.org/time-zones",
        ));
    }
    if let Err(e) = crate::cron::load_location(tz)
        && !e.starts_with("unknown time zone")
    {
        c.push(invalid(path, tz, &e));
    }
}
