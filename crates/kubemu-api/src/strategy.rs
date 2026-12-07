//! Per-resource write behaviour, as upstream registry strategies define it
//! (`pkg/registry/core/*/strategy.go`): what create resets, what an update
//! of the main resource or of `/status` may change, and how deletion goes.
//!
//! Field defaulting and per-resource validation are ADR 0013 work and live
//! elsewhere; this is only what shapes the write itself.

use kubemu_api_types::ResourceDescriptor;
use serde_json::{Value, json};

use crate::object::meta_mut;

/// Namespaces the apiserver creates and refuses to delete.
pub const SYSTEM_NAMESPACES: [&str; 4] =
    ["default", "kube-system", "kube-public", "kube-node-lease"];
pub const UNDELETABLE_NAMESPACES: [&str; 3] = ["default", "kube-system", "kube-public"];

fn is(r: &ResourceDescriptor<'_>, group: &str, plural: &str) -> bool {
    r.group == group && r.plural == plural
}

pub fn has_status(r: &ResourceDescriptor<'_>) -> bool {
    r.subresource("status").is_some()
}

/// `AllowCreateOnUpdate`: PUT to a missing object creates it. Checked
/// against the registry strategies by the oracle (`strategy` op).
pub fn allow_create_on_update(r: &ResourceDescriptor<'_>) -> bool {
    matches!(
        (r.group, r.plural),
        ("", "endpoints" | "events" | "services")
            | ("coordination.k8s.io", "leases")
            | ("rbac.authorization.k8s.io", _)
    )
}

/// `AllowUnconditionalUpdate`: PUT without a resourceVersion updates the
/// latest object. CRDs and custom resources refuse it upstream. Checked
/// against the registry strategies by the oracle (`strategy` op).
pub fn allow_unconditional_update(r: &ResourceDescriptor<'_>, custom: bool) -> bool {
    !custom
        && !is(r, crate::crd::GROUP, crate::crd::PLURAL)
        && !is(r, "coordination.k8s.io", "leases")
        && !is(r, "policy", "poddisruptionbudgets")
        && r.group != "admissionregistration.k8s.io"
        && !is(r, "apiregistration.k8s.io", "apiservices")
}

/// Whether DELETE answers with the deleted object rather than a `Status`.
pub fn returns_deleted_object(r: &ResourceDescriptor<'_>) -> bool {
    is(r, "", "pods")
}

/// Whether `metadata.generation` is maintained: set to 1 on create, bumped
/// when [`generation_changes`] says so.
pub fn tracks_generation(r: &ResourceDescriptor<'_>) -> bool {
    is(r, "", "pods")
        || is(r, "discovery.k8s.io", "endpointslices")
        || r.group == "networking.k8s.io"
        || r.group == "autoscaling"
        || is_admission_policy(r)
        || is(r, "policy", "poddisruptionbudgets")
        || is_workload(r)
}

/// ValidatingAdmissionPolicies and their bindings (ADR 0040: stored,
/// never enforced).
fn is_admission_policy(r: &ResourceDescriptor<'_>) -> bool {
    is(
        r,
        "admissionregistration.k8s.io",
        "validatingadmissionpolicies",
    ) || is(
        r,
        "admissionregistration.k8s.io",
        "validatingadmissionpolicybindings",
    )
}

/// The `apps/v1` and `batch/v1` kinds with a spec and a status.
pub fn is_workload(r: &ResourceDescriptor<'_>) -> bool {
    matches!(r.group, "apps" | "batch") && r.plural != "controllerrevisions"
}

/// `DefaultGarbageCollectionPolicy`: a DELETE without a propagation policy
/// orphans a Job's pods (batch/v1 kept the old default); everything else
/// deletes dependents in the background.
pub fn orphans_by_default(r: &ResourceDescriptor<'_>) -> bool {
    is(r, "batch", "jobs")
}

/// Where `apps/v1` keeps a DaemonSet's internal `spec.templateGeneration`.
pub const DAEMONSET_TEMPLATE_GENERATION: &str = "deprecated.daemonset.template.generation";

/// Whether an update bumps `metadata.generation`: the spec of a pod, a
/// workload, an Ingress, an IngressClass, a PodDisruptionBudget, an
/// HorizontalPodAutoscaler or a validating admission policy or binding changed (or a Deployment's annotations, which it copies to its
/// ReplicaSets); an endpoint slice changed anywhere outside metadata, or
/// in its labels.
fn generation_changes(r: &ResourceDescriptor<'_>, new: &Value, old: &Value) -> bool {
    if is(r, "apps", "deployments")
        && new["metadata"].get("annotations") != old["metadata"].get("annotations")
    {
        return true;
    }
    if is(r, "", "pods")
        || is_workload(r)
        || r.group == "networking.k8s.io"
        || r.group == "autoscaling"
        || is_admission_policy(r)
        || is(r, "policy", "poddisruptionbudgets")
    {
        return new.get("spec") != old.get("spec");
    }
    let strip = |v: &Value| {
        let mut v = v.clone();
        if let Some(m) = v.as_object_mut() {
            m.remove("metadata");
        }
        v
    };
    strip(new) != strip(old) || new["metadata"].get("labels") != old["metadata"].get("labels")
}

/// Where the ServiceAccount admission mounts the API credentials.
pub const SERVICE_ACCOUNT_MOUNT: &str = "/var/run/secrets/kubernetes.io/serviceaccount";

/// The ServiceAccount admission's `mountServiceAccountToken`: a
/// `kube-api-access-<suffix>` projected volume (token, `kube-root-ca.crt`,
/// namespace), mounted read-only in every init and app container that has
/// nothing at [`SERVICE_ACCOUNT_MOUNT`]. A pod that already has a
/// `kube-api-access-*` volume keeps it.
pub fn mount_service_account_token(pod: &mut Value, suffix: &str) {
    let existing = pod["spec"]["volumes"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|v| v["name"].as_str())
        .find(|n| n.starts_with("kube-api-access-"))
        .map(str::to_owned);
    let has_volume = existing.is_some();
    let name = existing.unwrap_or_else(|| format!("kube-api-access-{suffix}"));
    let mut needs_volume = false;
    for key in ["initContainers", "containers"] {
        let cs = pod["spec"].get_mut(key).and_then(Value::as_array_mut);
        for c in cs.into_iter().flatten() {
            let mounted = c["volumeMounts"]
                .as_array()
                .into_iter()
                .flatten()
                .any(|m| m["mountPath"] == SERVICE_ACCOUNT_MOUNT);
            if !mounted {
                if !c["volumeMounts"].is_array() {
                    c["volumeMounts"] = json!([]);
                }
                if let Some(ms) = c["volumeMounts"].as_array_mut() {
                    ms.push(
                        json!({"name": name, "readOnly": true, "mountPath": SERVICE_ACCOUNT_MOUNT}),
                    );
                }
                needs_volume = true;
            }
        }
    }
    if has_volume || !needs_volume {
        return;
    }
    if !pod["spec"]["volumes"].is_array() {
        pod["spec"]["volumes"] = json!([]);
    }
    if let Some(vs) = pod["spec"]["volumes"].as_array_mut() {
        vs.push(json!({"name": name, "projected": {
            "defaultMode": 420,
            "sources": [
                {"serviceAccountToken": {"path": "token", "expirationSeconds": crate::token::WARN_ONLY_EXPIRATION}},
                {"configMap": {"name": "kube-root-ca.crt", "items": [{"key": "ca.crt", "path": "ca.crt"}]}},
                {"downwardAPI": {"items": [{"path": "namespace",
                    "fieldRef": {"apiVersion": "v1", "fieldPath": "metadata.namespace"}}]}},
            ],
        }}));
    }
}

/// `PrepareForCreate`: the parts of a new object the client does not set.
pub fn prepare_for_create(r: &ResourceDescriptor<'_>, obj: &mut Value) {
    if tracks_generation(r) {
        meta_mut(obj).insert("generation".into(), json!(1));
    }
    if has_status(r) && !is(r, "", "nodes") {
        // Status is the system's to set; nodes are the exception (the
        // kubelet registers with status).
        if let Some(m) = obj.as_object_mut() {
            m.remove("status");
        }
    }
    match (r.group, r.plural) {
        ("", "pods") => {
            obj["status"] = json!({"phase": "Pending"});
            // ServiceAccount admission.
            let spec = &mut obj["spec"];
            if spec.is_object() {
                let sa = spec
                    .get("serviceAccountName")
                    .or_else(|| spec.get("serviceAccount"))
                    .and_then(Value::as_str)
                    .filter(|s| !s.is_empty())
                    .unwrap_or("default")
                    .to_owned();
                spec["serviceAccountName"] = json!(sa);
                spec["serviceAccount"] = json!(sa);
            }
        }
        ("", "namespaces") => {
            obj["spec"] = json!({"finalizers": ["kubernetes"]});
            obj["status"] = json!({"phase": "Active"});
        }
        ("", "services") | ("networking.k8s.io", "ingresses") => {
            obj["status"] = json!({"loadBalancer": {}});
        }
        // Upstream stores an empty status; its storage decoder defaults
        // the phase on every read, so it is stored here instead.
        ("", "persistentvolumeclaims" | "persistentvolumes") => {
            obj["status"] = json!({"phase": "Pending"});
        }
        ("batch", "jobs") => generate_job_selector(obj),
        // CoordinatedLeaderElection is off (alpha/beta, off by default).
        ("coordination.k8s.io", "leases") => drop_lease_strategy(obj, None),
        ("apps", "daemonsets") => {
            let g = template_generation(obj).max(1);
            set_template_generation(obj, g);
        }
        _ => {}
    }
    if is_workload(r) {
        obj["status"] = json!({});
    }
}

/// The internal `spec.templateGeneration` of a DaemonSet, from its
/// annotation (0 when absent or not a number).
fn template_generation(obj: &Value) -> i64 {
    obj["metadata"]["annotations"][DAEMONSET_TEMPLATE_GENERATION]
        .as_str()
        .and_then(|s| s.parse().ok())
        .unwrap_or(0)
}

fn set_template_generation(obj: &mut Value, g: i64) {
    let m = meta_mut(obj);
    let a = m.entry("annotations").or_insert_with(|| json!({}));
    if !a.is_object() {
        *a = json!({});
    }
    a[DAEMONSET_TEMPLATE_GENERATION] = json!(g.to_string());
}

/// A PersistentVolume's `status.lastPhaseTransitionTime`: set on create,
/// and by a `/status` update that changes the phase without moving it.
pub fn stamp_phase_transition(
    r: &ResourceDescriptor<'_>,
    obj: &mut Value,
    old: Option<&Value>,
    now: &str,
) {
    if !is(r, "", "persistentvolumes") || !obj["status"].is_object() {
        return;
    }
    let t = "lastPhaseTransitionTime";
    let Some(old) = old else {
        obj["status"][t] = json!(now);
        return;
    };
    let new_t = obj["status"].get(t).filter(|v| !v.is_null()).cloned();
    let old_t = old["status"].get(t).filter(|v| !v.is_null()).cloned();
    if obj["status"]["phase"] == old["status"]["phase"] {
        if new_t.is_none()
            && let Some(o) = old_t
        {
            obj["status"][t] = o;
        }
    } else if new_t.is_none() || new_t == old_t {
        obj["status"][t] = json!(now);
    }
}

/// An APIService without a Service is `Local`: the strategy's
/// `PrepareForCreate` marks it available (ADR 0030).
pub fn mark_local_api_service(
    r: &ResourceDescriptor<'_>,
    obj: &mut Value,
    now: impl FnOnce() -> String,
) {
    if !is(r, "apiregistration.k8s.io", "apiservices") || !obj["spec"]["service"].is_null() {
        return;
    }
    obj["status"] = json!({"conditions": [{
        "type": "Available",
        "status": "True",
        "lastTransitionTime": now(),
        "reason": "Local",
        "message": "Local APIServices are always available",
    }]});
}

/// `generateSelectorIfNeeded`: unless `spec.manualSelector`, a Job's pods
/// are labelled with its name and UID, and it selects them by UID. Labels
/// the user set are kept (validation then refuses a mismatch).
fn generate_job_selector(obj: &mut Value) {
    if obj["spec"]["manualSelector"] == json!(true) || !obj["spec"].is_object() {
        return;
    }
    let name = crate::object::name(obj).to_owned();
    let uid = crate::object::uid(obj).unwrap_or_default().to_owned();
    let tmpl = &mut obj["spec"]["template"];
    if !tmpl.is_object() {
        *tmpl = json!({});
    }
    if !tmpl["metadata"].is_object() {
        tmpl["metadata"] = json!({});
    }
    let labels = &mut tmpl["metadata"]["labels"];
    if !labels.is_object() {
        *labels = json!({});
    }
    let l = labels.as_object_mut().expect("set above");
    for (k, v) in [
        ("job-name", &name),
        ("batch.kubernetes.io/job-name", &name),
        ("controller-uid", &uid),
        ("batch.kubernetes.io/controller-uid", &uid),
    ] {
        l.entry(k).or_insert_with(|| json!(v));
    }
    let sel = &mut obj["spec"]["selector"];
    if !sel.is_object() {
        *sel = json!({});
    }
    if !sel["matchLabels"].is_object() {
        sel["matchLabels"] = json!({});
    }
    sel["matchLabels"]
        .as_object_mut()
        .expect("set above")
        .entry("batch.kubernetes.io/controller-uid")
        .or_insert_with(|| json!(uid));
}

/// `Canonicalize`, after validation: a namespace's name label, which
/// defaulting could not set while a `generateName` was still pending; and
/// what the Service store's read decorator (`defaultOnRead`) does to every
/// Service it returns, stored here so reads need nothing.
pub fn canonicalize(r: &ResourceDescriptor<'_>, obj: &mut Value) {
    if is(r, "", "services")
        && let Some(spec) = obj.get_mut("spec").and_then(Value::as_object_mut)
    {
        let ip = spec
            .get("clusterIP")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_owned();
        let no_ips = spec
            .get("clusterIPs")
            .and_then(Value::as_array)
            .is_none_or(Vec::is_empty);
        if !ip.is_empty() && no_ips {
            spec.insert("clusterIPs".into(), json!([ip]));
        }
        if spec.get("type").and_then(Value::as_str) == Some("ExternalName") {
            spec.remove("internalTrafficPolicy");
        }
    }
    if is(r, "", "namespaces") {
        let name = crate::object::name(obj).to_owned();
        let m = meta_mut(obj);
        let labels = m.entry("labels").or_insert_with(|| json!({}));
        if !labels.is_object() {
            *labels = json!({});
        }
        labels["kubernetes.io/metadata.name"] = json!(name);
    }
}

/// Whether nothing holds a deleting object back any more: no finalizers,
/// and for namespaces no `spec.finalizers` either.
pub fn finalized(r: &ResourceDescriptor<'_>, obj: &Value) -> bool {
    crate::object::finalizers(obj).is_empty()
        && !(is(r, "", "namespaces")
            && obj["spec"]["finalizers"]
                .as_array()
                .is_some_and(|f| !f.is_empty()))
}

/// `PrepareForUpdate`: `new` becomes what is stored. The main resource
/// cannot change status; `/status` changes nothing but status; a
/// namespace's `/finalize` changes nothing but `spec.finalizers`.
pub fn prepare_for_update(
    r: &ResourceDescriptor<'_>,
    new: &mut Value,
    old: &Value,
    sub: Option<&str>,
) {
    // Managed fields are the field manager's, never the strategy's.
    let fields = new["metadata"].get("managedFields").cloned();
    reset_for_update(r, new, old, sub);
    let m = meta_mut(new);
    match fields {
        Some(f) => m.insert("managedFields".into(), f),
        None => m.remove("managedFields"),
    };
}

/// The Lease strategy's `dropDisabledFields`: with CoordinatedLeaderElection
/// off, `strategy` and `preferredHolder` are dropped unless already set.
fn drop_lease_strategy(obj: &mut Value, old: Option<&Value>) {
    let Some(spec) = obj.get_mut("spec").and_then(Value::as_object_mut) else {
        return;
    };
    for k in ["strategy", "preferredHolder"] {
        if old.is_none_or(|o| o["spec"][k].is_null()) {
            spec.remove(k);
        }
    }
}

fn reset_for_update(r: &ResourceDescriptor<'_>, new: &mut Value, old: &Value, sub: Option<&str>) {
    if sub == Some("finalize") {
        let f = new["spec"].get("finalizers").cloned();
        *new = old.clone();
        match f {
            Some(f) => new["spec"]["finalizers"] = f,
            None => {
                if let Some(s) = new["spec"].as_object_mut() {
                    s.remove("finalizers");
                }
            }
        }
        return;
    }
    if sub == Some("status") {
        let s = new.get("status").cloned();
        // A Deployment's status strategy keeps the request's annotations
        // (its controller records the revision there without bumping
        // the generation).
        let annotations = is(r, "apps", "deployments")
            .then(|| new["metadata"].get("annotations").cloned())
            .flatten();
        *new = old.clone();
        if let Some(a) = annotations {
            meta_mut(new).insert("annotations".into(), a);
        }
        match s {
            Some(s) => new["status"] = s,
            None => {
                if let Some(m) = new.as_object_mut() {
                    m.remove("status");
                }
            }
        }
        return;
    }
    if has_status(r) {
        match old.get("status") {
            Some(s) => new["status"] = s.clone(),
            None => {
                if let Some(m) = new.as_object_mut() {
                    m.remove("status");
                }
            }
        }
    }
    if is(r, "", "services") {
        drop_type_dependent_fields(new, old);
    }
    if is(r, "coordination.k8s.io", "leases") {
        drop_lease_strategy(new, Some(old));
    }
    if is(r, "", "namespaces") {
        // spec.finalizers changes only through /finalize.
        new["spec"] = old.get("spec").cloned().unwrap_or(json!({}));
    }
    if is(r, "apps", "daemonsets") {
        // templateGeneration is the system's; a template change bumps it.
        let g = template_generation(old);
        let bump = new["spec"].get("template") != old["spec"].get("template");
        set_template_generation(new, if bump { g + 1 } else { g });
    }
    if tracks_generation(r) {
        let g = old["metadata"]["generation"].as_i64().unwrap_or(1);
        let bump = generation_changes(r, new, old);
        meta_mut(new).insert("generation".into(), json!(if bump { g + 1 } else { g }));
    }
}

/// `dropTypeDependentFields`, the allocated parts: a Service turning
/// ExternalName loses the cluster IPs, families and policy it had, and
/// one turning a type without node ports (or without a health check)
/// loses those, unless the update changed them too (validation then
/// refuses it). Storing the update frees what it lost.
fn drop_type_dependent_fields(new: &mut Value, old: &Value) {
    let ty = |v: &Value| v["spec"]["type"].as_str().unwrap_or("").to_owned();
    let list = |v: &Value, k: &str| v["spec"][k].as_array().cloned().unwrap_or_default();
    let needs_ip = |v: &Value| ty(v) != "ExternalName";
    // The strategy's `sameClusterIPs` compares both fields.
    let same_ips = new["spec"]["clusterIP"].as_str() == old["spec"]["clusterIP"].as_str()
        && list(new, "clusterIPs") == list(old, "clusterIPs");
    let same_families = list(new, "ipFamilies") == list(old, "ipFamilies");
    let same_policy =
        new["spec"]["ipFamilyPolicy"].as_str() == old["spec"]["ipFamilyPolicy"].as_str();
    let wipe_ips = needs_ip(old) && !needs_ip(new);
    let needs_np = |v: &Value| matches!(ty(v).as_str(), "NodePort" | "LoadBalancer");
    let nps = |v: &Value| -> std::collections::BTreeSet<i64> {
        list(v, "ports")
            .iter()
            .filter_map(|p| p["nodePort"].as_i64())
            .filter(|&n| n != 0)
            .collect()
    };
    // `sameNodePorts`: the update adds no node port.
    let wipe_nps = needs_np(old) && !needs_np(new) && nps(old).is_superset(&nps(new));
    let needs_hc =
        |v: &Value| ty(v) == "LoadBalancer" && v["spec"]["externalTrafficPolicy"] == "Local";
    let hc = |v: &Value| v["spec"]["healthCheckNodePort"].as_i64().unwrap_or(0);
    let wipe_hc = needs_hc(old) && !needs_hc(new) && hc(old) == hc(new);
    let Some(spec) = new.get_mut("spec").and_then(Value::as_object_mut) else {
        return;
    };
    if wipe_ips {
        if same_ips {
            spec.remove("clusterIP");
            spec.remove("clusterIPs");
        }
        if same_families {
            spec.remove("ipFamilies");
        }
        if same_policy {
            spec.remove("ipFamilyPolicy");
        }
    }
    if wipe_nps && let Some(ports) = spec.get_mut("ports").and_then(Value::as_array_mut) {
        for p in ports.iter_mut().filter_map(Value::as_object_mut) {
            p.remove("nodePort");
        }
    }
    if wipe_hc {
        spec.remove("healthCheckNodePort");
    }
}

/// How long a pod's deletion waits for its kubelet, or `None` to delete
/// at once.
pub fn pod_grace_period(pod: &Value, requested: Option<i64>) -> Option<i64> {
    let phase = pod["status"]["phase"].as_str().unwrap_or("");
    let scheduled = pod["spec"]["nodeName"]
        .as_str()
        .is_some_and(|n| !n.is_empty());
    if !scheduled || matches!(phase, "Succeeded" | "Failed") {
        return None;
    }
    // gracePeriodSeconds=0 is a forced deletion (kubectl sends it for
    // --force; without --force it turns 0 into 1 itself).
    let grace = requested
        .or_else(|| pod["spec"]["terminationGracePeriodSeconds"].as_i64())
        .unwrap_or(30);
    (grace > 0).then_some(grace)
}
