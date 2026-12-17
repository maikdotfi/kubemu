//! Managed fields (ADR 0025): a port of
//! `k8s.io/apimachinery/pkg/util/managedfields` (v0.37.3), the field
//! manager every write runs through, over `kubemu-ssa`.
//!
//! Upstream stacks managers, outermost first: version check,
//! last-applied updater, last-applied manager, skip-non-applied,
//! cap-managers, build-manager-info, managed-fields-updater, strip-meta,
//! structured merge. [`FieldManager::update`] and [`FieldManager::apply`]
//! run the same steps in the same order, inlined.

use std::collections::BTreeMap;

use kubemu_ssa::fieldpath::{ManagedFields, PathElement, Set, VersionedSet, path_string};
use kubemu_ssa::{Conflicts, Updater, typed, value};
use serde_json::{Map, Value, json};

use crate::ssa_schema::SchemaType;
use crate::status::{ApiError, ApiResult, Cause, Details};

pub const LAST_APPLIED: &str = "kubectl.kubernetes.io/last-applied-configuration";
const MAX_UPDATE_MANAGERS: usize = 10;
/// `FieldManagerMaxLength`.
pub const MAX_MANAGER_LEN: usize = 128;
const CURRENT_OPERATION: &str = "current-operation";

/// The managed fields of an object, decoded: sets and times by manager
/// identifier (the JSON of its entry without fields and time).
#[derive(Clone, Debug, Default)]
pub struct Managed {
    pub fields: ManagedFields,
    pub times: BTreeMap<String, Option<String>>,
}

/// The identity of an entry, as `BuildManagerIdentifier` encodes it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Entry {
    pub manager: String,
    pub operation: String,
    pub api_version: String,
    pub subresource: String,
}

impl Entry {
    /// `json.Marshal` of a `ManagedFieldsEntry` with only these fields:
    /// struct order, empty strings omitted, apiVersion dropped for apply.
    pub fn identifier(&self) -> String {
        let mut parts = Vec::new();
        let mut put = |k: &str, v: &str| {
            if !v.is_empty() {
                parts.push(format!("\"{k}\":{}", value::go_quote(v)));
            }
        };
        put("manager", &self.manager);
        put("operation", &self.operation);
        if self.operation != "Apply" {
            put("apiVersion", &self.api_version);
        }
        put("subresource", &self.subresource);
        format!("{{{}}}", parts.join(","))
    }

    pub fn parse(id: &str) -> Self {
        let v: Value = serde_json::from_str(id).unwrap_or_default();
        let s = |k: &str| v[k].as_str().unwrap_or("").to_owned();
        Self {
            manager: s("manager"),
            operation: s("operation"),
            api_version: s("apiVersion"),
            subresource: s("subresource"),
        }
    }
}

/// `printManager`, as conflicts name managers.
fn print_manager(id: &str) -> String {
    let Ok(v) = serde_json::from_str::<Value>(id) else {
        return value::go_quote(id);
    };
    let e = Entry::parse(id);
    let _ = v;
    let mut s = value::go_quote(&e.manager);
    if !e.subresource.is_empty() {
        s = format!("{s} with subresource {}", value::go_quote(&e.subresource));
    }
    if e.operation == "Update" {
        s = format!("{s} using {}", e.api_version);
    }
    s
}

/// `NewConflictError`.
pub fn conflict_error(c: &Conflicts) -> ApiError {
    let causes: Vec<Cause> =
        c.0.iter()
            .map(|c| Cause {
                reason: "FieldManagerConflict",
                message: format!("conflict with {}", print_manager(&c.manager)),
                field: path_string(&c.path),
            })
            .collect();
    let message = if let [one] = c.0.as_slice() {
        format!(
            "Apply failed with 1 conflict: conflict with {}: {}",
            print_manager(&one.manager),
            path_string(&one.path)
        )
    } else {
        let mut by: BTreeMap<&str, Vec<String>> = BTreeMap::new();
        for c in &c.0 {
            by.entry(&c.manager).or_default().push(path_string(&c.path));
        }
        let mut lines = Vec::new();
        for (m, paths) in by {
            lines.push(format!("conflicts with {}:", print_manager(m)));
            lines.extend(paths.into_iter().map(|p| format!("- {p}")));
        }
        format!(
            "Apply failed with {} conflicts: {}",
            c.0.len(),
            lines.join("\n")
        )
    };
    let mut e = ApiError::new(409, "Conflict", message);
    e.details = Some(Box::new(Details {
        causes,
        ..Details::default()
    }));
    e
}

/// `DecodeManagedFields`.
pub fn decode(entries: &Value) -> Result<Managed, String> {
    let mut m = Managed::default();
    let Some(list) = entries.as_array() else {
        return Ok(m);
    };
    for (i, e) in list.iter().enumerate() {
        let s = |k: &str| e[k].as_str().unwrap_or("").to_owned();
        let op = s("operation");
        if op != "Apply" && op != "Update" {
            return Err("operation must be `Apply` or `Update`".into());
        }
        if s("apiVersion").is_empty() {
            return Err("apiVersion must not be empty".into());
        }
        match s("fieldsType").as_str() {
            "FieldsV1" => {}
            "" => return Err(format!("missing fieldsType in managed fields entry {i}")),
            t => {
                return Err(format!(
                    "invalid fieldsType {t:?} in managed fields entry {i}"
                ));
            }
        }
        let id = Entry {
            manager: s("manager"),
            operation: op.clone(),
            api_version: s("apiVersion"),
            subresource: s("subresource"),
        }
        .identifier();
        let set = match e.get("fieldsV1") {
            Some(f) => Set::from_fields_v1(f).map_err(|e| format!("error decoding set: {e}"))?,
            None => Set::new(),
        };
        m.fields.insert(
            id.clone(),
            VersionedSet {
                set,
                api_version: s("apiVersion"),
                applied: op == "Apply",
            },
        );
        m.times
            .insert(id, e.get("time").and_then(Value::as_str).map(str::to_owned));
    }
    Ok(m)
}

/// `encodeManagedFields`, sorted as upstream sorts entries. `None` when
/// there are none.
pub fn encode(m: &Managed) -> Option<Value> {
    if m.fields.is_empty() {
        return None;
    }
    let mut entries: Vec<(Entry, Option<String>, Value)> = m
        .fields
        .iter()
        .map(|(id, vs)| {
            let mut e = Entry::parse(id);
            e.api_version = vs.api_version.clone();
            if vs.applied {
                e.operation = "Apply".into();
            }
            let t = m.times.get(id).cloned().flatten();
            (e, t, vs.set.to_fields_v1())
        })
        .collect();
    let secs = |t: &Option<String>| {
        t.as_deref()
            .and_then(crate::meta::parse_rfc3339)
            .unwrap_or(0)
    };
    entries.sort_by(|(p, pt, _), (q, qt, _)| {
        p.operation
            .cmp(&q.operation)
            .then_with(|| secs(pt).cmp(&secs(qt)))
            .then_with(|| p.manager.cmp(&q.manager))
            .then_with(|| p.api_version.cmp(&q.api_version))
            .then_with(|| p.subresource.cmp(&q.subresource))
    });
    Some(Value::Array(
        entries
            .into_iter()
            .map(|(e, t, f)| {
                let mut o = Map::new();
                if !e.manager.is_empty() {
                    o.insert("manager".into(), json!(e.manager));
                }
                o.insert("operation".into(), json!(e.operation));
                o.insert("apiVersion".into(), json!(e.api_version));
                if let Some(t) = t {
                    o.insert("time".into(), json!(t));
                }
                o.insert("fieldsType".into(), json!("FieldsV1"));
                o.insert("fieldsV1".into(), f);
                if !e.subresource.is_empty() {
                    o.insert("subresource".into(), json!(e.subresource));
                }
                Value::Object(o)
            })
            .collect(),
    ))
}

fn set_managed(obj: &mut Value, m: &Managed) {
    let meta = crate::object::meta_mut(obj);
    match encode(m) {
        Some(v) => meta.insert("managedFields".into(), v),
        None => meta.remove("managedFields"),
    };
}

fn take_managed(obj: &mut Value) -> Option<Value> {
    obj.get_mut("metadata")
        .and_then(Value::as_object_mut)
        .and_then(|m| m.remove("managedFields"))
}

/// `isResetManagedFields`: `[]` or `[{}]`.
fn is_reset(v: Option<&Value>) -> bool {
    match v.and_then(Value::as_array).map(Vec::as_slice) {
        Some([]) => true,
        Some([one]) => one.as_object().is_some_and(Map::is_empty),
        _ => false,
    }
}

/// `prefixFromUserAgent`.
pub fn manager_from_user_agent(ua: &str) -> String {
    let prefix = ua.split('/').next().unwrap_or("");
    let mut out = String::new();
    for c in prefix.chars() {
        if c.is_control() {
            continue;
        }
        if out.len() + c.len_utf8() > MAX_MANAGER_LEN {
            break;
        }
        out.push(c);
    }
    out
}

/// `stripMetaManager`'s set.
fn strip_set() -> Set {
    let f = PathElement::field;
    let mut s = Set::new();
    for p in ["apiVersion", "kind", "metadata"] {
        s.insert(&[f(p)]);
    }
    for p in [
        "name",
        "namespace",
        "creationTimestamp",
        "selfLink",
        "uid",
        "clusterName",
        "generation",
        "managedFields",
        "resourceVersion",
    ] {
        s.insert(&[f("metadata"), f(p)]);
    }
    s
}

/// Fields one strategy resets (`GetResetFields`) for the served kinds.
pub fn reset_fields(group: &str, kind: &str, sub: Option<&str>) -> Option<Set> {
    let f = PathElement::field;
    let mut s = Set::new();
    let has_status = matches!(
        (group, kind),
        (
            "",
            "Namespace" | "Node" | "PersistentVolume" | "PersistentVolumeClaim" | "Pod" | "Service"
        ) | (
            "apps",
            "DaemonSet" | "Deployment" | "ReplicaSet" | "StatefulSet"
        ) | ("batch", "CronJob" | "Job")
            | ("networking.k8s.io", "Ingress")
            | ("apiextensions.k8s.io", "CustomResourceDefinition")
    );
    if !has_status {
        return None;
    }
    match sub {
        None | Some("finalize") => s.insert(&[f("status")]),
        Some("status") => {
            s.insert(&[f("spec")]);
            match (group, kind) {
                ("apps", "Deployment") => s.insert(&[f("metadata"), f("labels")]),
                ("", "Pod") => {
                    s.insert(&[f("metadata"), f("deletionTimestamp")]);
                    s.insert(&[f("metadata"), f("ownerReferences")]);
                }
                _ => {}
            }
        }
        Some(_) => return None,
    }
    Some(s)
}

/// A custom resource's reset fields (`customResourceStrategy` and its
/// `statusStrategy`): only with a `/status` subresource.
pub fn custom_reset_fields(has_status: bool, sub: Option<&str>) -> Option<Set> {
    let f = PathElement::field;
    if !has_status {
        return None;
    }
    let mut s = Set::new();
    match sub {
        None => s.insert(&[f("status")]),
        Some("status") => {
            s.insert(&[f("metadata")]);
            s.insert(&[f("spec")]);
        }
        Some(_) => return None,
    }
    Some(s)
}

/// The empty object a create starts from and before-first-apply diffs
/// against: Go's zero value of the kind, as the scheme's `New` makes it.
/// Its non-pointer structs exist, such as a Deployment's `spec.template`
/// with its `metadata` and `spec`, so nobody owns them as added. Nil
/// fields without `omitempty`, such as a Pod's `spec.containers`, are
/// `null`, so a live `null` there is unchanged rather than added. They
/// come from `zero-objects.json`, generated from the protobuf wire table
/// (test `zero_objects_match_the_wire_table`) so that startup does not
/// parse the whole table. Kinds without a Go type get `spec` and
/// `status`.
pub fn zero_object(ty: &SchemaType, api_version: &str, kind: &str) -> Value {
    use kubemu_ssa::Type;
    static ZEROS: std::sync::OnceLock<BTreeMap<String, Value>> = std::sync::OnceLock::new();
    let zeros = ZEROS.get_or_init(|| {
        serde_json::from_str(include_str!("../zero-objects.json")).expect("zero-objects.json")
    });
    if let Some(z) = zeros.get(&format!("{api_version}/{kind}")) {
        return z.clone();
    }
    let mut z = json!({});
    for f in ["spec", "status"] {
        if ty.field(f).is_some() {
            z[f] = json!({});
        }
    }
    z
}

/// What Go's JSON round-trip of the typed object does to an apply's
/// result: an empty `map[string]T` is `omitempty` (every map field in the
/// API is), so it disappears. Without this, an apply that leaves `data:
/// {}` would change the object again on every identical re-apply. Lists
/// stay: some, such as `containers`, are not `omitempty`. So do empty
/// structs, such as a CRD's `subresources.status: {}`: Go keeps a non-nil
/// pointer to one.
pub fn drop_empty_maps(v: &mut Value, ty: &SchemaType) {
    use kubemu_ssa::Type;
    let is_go_map = |t: &SchemaType| matches!(t, SchemaType::Builtin(s) if matches!(s.ty(), kubemu_api_types::Ty::Map(_)));
    match v {
        Value::Object(m) if ty.has_fields() => {
            m.retain(|k, child| {
                let Some(ft) = ty.field(k) else { return true };
                drop_empty_maps(child, &ft);
                !(is_go_map(&ft) && child.as_object().is_some_and(Map::is_empty))
            });
        }
        Value::Object(m) => {
            if let Some(elem) = ty.atom().map.and_then(|m| m.elem) {
                m.values_mut().for_each(|c| drop_empty_maps(c, &elem));
            }
        }
        Value::Array(xs) => {
            if let Some(l) = ty.atom().list {
                xs.iter_mut().for_each(|x| drop_empty_maps(x, &l.elem));
            }
        }
        _ => {}
    }
}

/// One scope's field manager: a resource version and subresource.
pub struct FieldManager<'a> {
    pub ty: SchemaType,
    /// `apps/v1`.
    pub api_version: String,
    pub kind: &'a str,
    pub subresource: Option<&'a str>,
    pub reset: Option<Set>,
    /// `metav1.Time` of this request.
    pub now: String,
}

impl FieldManager<'_> {
    fn updater(&self) -> Updater<'_, SchemaType> {
        Updater {
            ty: &self.ty,
            version: &self.api_version,
            ignore: self.reset.as_ref(),
        }
    }

    fn identifier(&self, manager: &str, op: &str) -> String {
        Entry {
            manager: if manager.is_empty() {
                "unknown"
            } else {
                manager
            }
            .to_owned(),
            operation: op.to_owned(),
            api_version: self.api_version.clone(),
            subresource: self.subresource.unwrap_or("").to_owned(),
        }
        .identifier()
    }

    /// `FieldManager.UpdateNoErrors`: `new` gets its managed fields.
    pub fn update(&self, live: &Value, new: &mut Value, manager: &str) {
        let live_mf = live["metadata"].get("managedFields").cloned();
        let decode_live = || decode(live_mf.as_ref().unwrap_or(&Value::Null)).unwrap_or_default();
        // decodeLiveOrNew.
        let managed = if self.subresource.is_some() {
            decode_live()
        } else {
            let sent = new["metadata"].get("managedFields");
            if is_reset(sent) {
                Managed::default()
            } else {
                match sent.map(decode) {
                    Some(Ok(m)) if !m.fields.is_empty() => m,
                    _ => decode_live(),
                }
            }
        };
        let had_uid = crate::object::uid(live).is_some_and(|u| !u.is_empty());
        take_managed(new);
        // skipNonApplied: an existing object without managed fields stays
        // untracked.
        if managed.fields.is_empty() && had_uid {
            return;
        }
        match self.update_inner(live, new, managed, manager) {
            Ok(m) => set_managed(new, &m),
            Err(_) => {
                let meta = crate::object::meta_mut(new);
                match live_mf {
                    Some(v) => meta.insert("managedFields".into(), v),
                    None => meta.remove("managedFields"),
                };
            }
        }
    }

    /// cap-managers, build-manager-info, managed-fields-updater,
    /// strip-meta and structured merge, for an update.
    fn update_inner(
        &self,
        live: &Value,
        new: &Value,
        managed: Managed,
        manager: &str,
    ) -> Result<Managed, String> {
        let id = self.identifier(manager, "Update");
        let Managed { fields, mut times } = managed;
        typed::validate(live, &self.ty, true).map_err(|e| e.to_string())?;
        typed::validate(new, &self.ty, true).map_err(|e| e.to_string())?;
        let mut fields = self
            .updater()
            .update(live, new, fields, CURRENT_OPERATION)
            .map_err(|e| e.to_string())?;
        strip(&mut fields, CURRENT_OPERATION);
        if let Some(vs) = fields.remove(CURRENT_OPERATION) {
            let vs = match fields.get(&id) {
                Some(prev) => VersionedSet {
                    set: vs.set.union(&prev.set),
                    ..vs
                },
                None => vs,
            };
            fields.insert(id.clone(), vs);
            times.insert(id, Some(self.now.clone()));
        }
        let mut m = Managed { fields, times };
        cap_managers(&mut m);
        Ok(m)
    }

    /// `FieldManager.Apply`: the new object (`live` unchanged when the
    /// apply changes nothing) with its managed fields.
    pub fn apply(
        &self,
        live: &Value,
        patch: &Value,
        manager: &str,
        force: bool,
    ) -> ApiResult<Value> {
        let managed = decode(&live["metadata"]["managedFields"])
            .map_err(|e| ApiError::internal(format!("failed to decode managed fields: {e}")))?;
        // versionCheck.
        let pav = patch["apiVersion"].as_str().unwrap_or("");
        let pkind = patch["kind"].as_str().unwrap_or("");
        if (pav, pkind) != (self.api_version.as_str(), self.kind) {
            return Err(ApiError::bad_request(format!(
                "invalid object type: {}",
                gvk_string(pav, pkind)
            )));
        }
        let result = self.apply_last_applied(live, patch, managed.clone(), manager, force);
        let (mut obj, m) = match result {
            Ok(r) => r,
            Err(ApplyError::Conflicts(c)) => return Err(conflict_error(&c)),
            Err(ApplyError::Api(e)) => return Err(e),
        };
        // lastAppliedUpdater.
        if manager == "kubectl" && has_last_applied(&obj) {
            set_last_applied(&mut obj, build_last_applied(patch));
        }
        set_managed(&mut obj, &m);
        Ok(obj)
    }

    /// lastAppliedManager: kubectl may take over fields it set by
    /// client-side apply.
    fn apply_last_applied(
        &self,
        live: &Value,
        patch: &Value,
        managed: Managed,
        manager: &str,
        force: bool,
    ) -> Result<(Value, Managed), ApplyError> {
        let r = self.apply_skip(live, patch, managed.clone(), manager, force);
        if manager != "kubectl" {
            return r;
        }
        let Err(ApplyError::Conflicts(c)) = r else {
            return r;
        };
        let Some(allowed) = self.allowed_from_last_applied(live) else {
            return Err(ApplyError::Conflicts(c));
        };
        if !c.to_set().difference(&allowed).empty() {
            let left = c.0.into_iter().filter(|c| !allowed.has(&c.path)).collect();
            return Err(ApplyError::Conflicts(Conflicts(left)));
        }
        self.apply_skip(live, patch, managed, manager, true)
    }

    fn allowed_from_last_applied(&self, live: &Value) -> Option<Set> {
        let la = live["metadata"]["annotations"][LAST_APPLIED].as_str()?;
        if la.is_empty() {
            return None;
        }
        typed::validate(live, &self.ty, false).ok()?;
        let last: Value = serde_json::from_str(la).ok()?;
        if last["apiVersion"].as_str() != Some(self.api_version.as_str()) {
            return None;
        }
        typed::validate(&last, &self.ty, false).ok()?;
        let set = typed::to_field_set(&last, &self.ty).ok()?;
        let cmp = typed::compare(&last, live, &self.ty).ok()?;
        Some(
            set.difference(&cmp.modified)
                .difference(&cmp.added)
                .difference(&cmp.removed),
        )
    }

    /// skipNonApplied, then the apply itself.
    fn apply_skip(
        &self,
        live: &Value,
        patch: &Value,
        managed: Managed,
        manager: &str,
        force: bool,
    ) -> Result<(Value, Managed), ApplyError> {
        let mut managed = managed;
        if managed.fields.is_empty() {
            let mut cur = live.clone();
            take_managed(&mut cur);
            let empty = zero_object(&self.ty, &self.api_version, self.kind);
            managed = self
                .update_inner(&empty, &cur, managed, "before-first-apply")
                .map_err(|e| {
                    ApplyError::Api(ApiError::internal(format!(
                        "failed to create manager for existing fields: failed to update ManagedFields ({}): {e}",
                        object_gvknn(&cur, &self.api_version, self.kind)
                    )))
                })?;
        }
        self.apply_inner(live, patch, managed, manager, force)
    }

    /// build-manager-info, managed-fields-updater, strip-meta and
    /// structured merge, for an apply.
    fn apply_inner(
        &self,
        live: &Value,
        patch: &Value,
        managed: Managed,
        manager: &str,
        force: bool,
    ) -> Result<(Value, Managed), ApplyError> {
        let id = self.identifier(manager, "Apply");
        let pav = patch["apiVersion"].as_str().unwrap_or("");
        if pav != self.api_version {
            return Err(ApplyError::Api(ApiError::bad_request(format!(
                "Incorrect version specified in apply patch. Specified patch version: {pav}, expected: {}",
                self.api_version
            ))));
        }
        if !patch["metadata"]["managedFields"].is_null() {
            return Err(ApplyError::Api(ApiError::bad_request(
                "metadata.managedFields must be nil",
            )));
        }
        let internal = |what: &str, e: String| {
            ApplyError::Api(ApiError::internal(format!(
                "{what} ({}): {e}",
                object_gvknn(patch, pav, patch["kind"].as_str().unwrap_or(""))
            )))
        };
        typed::validate(patch, &self.ty, false)
            .map_err(|e| internal("failed to create typed patch object", e.to_string()))?;
        let mut cur = live.clone();
        take_managed(&mut cur);
        typed::validate(&cur, &self.ty, true)
            .map_err(|e| internal("failed to create typed live object", e.to_string()))?;
        let Managed { fields, mut times } = managed;
        let (out, mut fields) = self
            .updater()
            .apply(&cur, patch, fields, &id, force)
            .map_err(|e| match e {
                kubemu_ssa::Error::Conflicts(c) => ApplyError::Conflicts(c),
                kubemu_ssa::Error::Invalid(m) => ApplyError::Api(ApiError::internal(m)),
            })?;
        strip(&mut fields, &id);
        let obj = match out {
            Some(o) => {
                times.insert(id, Some(self.now.clone()));
                o
            }
            None => cur,
        };
        Ok((obj, Managed { fields, times }))
    }
}

enum ApplyError {
    Conflicts(Conflicts),
    Api(ApiError),
}

fn strip(fields: &mut ManagedFields, manager: &str) {
    if let Some(vs) = fields.get_mut(manager) {
        vs.set = vs.set.difference(&strip_set());
        if vs.set.empty() {
            fields.remove(manager);
        }
    }
}

/// `capUpdateManagers`: the oldest update managers beyond ten merge into
/// `ancient-changes`, per API version.
fn cap_managers(m: &mut Managed) {
    let mut updaters: Vec<String> = m
        .fields
        .iter()
        .filter(|(_, vs)| !vs.applied)
        .map(|(k, _)| k.clone())
        .collect();
    if updaters.len() <= MAX_UPDATE_MANAGERS {
        return;
    }
    let secs = |k: &String| {
        m.times
            .get(k)
            .cloned()
            .flatten()
            .and_then(|t| crate::meta::parse_rfc3339(&t))
            .unwrap_or(0)
    };
    updaters.sort_by(|a, b| secs(a).cmp(&secs(b)).then_with(|| a.cmp(b)));
    let mut first: BTreeMap<String, String> = BTreeMap::new();
    let mut length = updaters.len();
    for manager in updaters {
        if length <= MAX_UPDATE_MANAGERS {
            break;
        }
        let vs = m.fields[&manager].clone();
        let time = m.times.get(&manager).cloned().flatten();
        let bucket = Entry {
            manager: "ancient-changes".into(),
            operation: "Update".into(),
            api_version: vs.api_version.clone(),
            subresource: String::new(),
        }
        .identifier();
        if let Some(f) = first.get(&vs.api_version) {
            if !m.fields.contains_key(&bucket) {
                let s = m.fields.remove(f).expect("first manager is present");
                m.fields.insert(bucket.clone(), s);
            }
            let b = &m.fields[&bucket];
            let merged = VersionedSet {
                set: vs.set.union(&b.set),
                api_version: vs.api_version.clone(),
                applied: vs.applied,
            };
            m.fields.insert(bucket.clone(), merged);
            m.fields.remove(&manager);
            length -= 1;
            m.times.insert(bucket, time);
        } else {
            first.insert(vs.api_version.clone(), manager);
        }
    }
}

fn has_last_applied(obj: &Value) -> bool {
    obj["metadata"]["annotations"][LAST_APPLIED]
        .as_str()
        .is_some_and(|s| !s.is_empty())
}

/// `buildLastApplied`: the applied configuration without the annotation,
/// as `runtime.Encode` writes it (compact, newline-terminated).
fn build_last_applied(patch: &Value) -> String {
    let mut p = patch.clone();
    if let Some(a) = p["metadata"]
        .get_mut("annotations")
        .and_then(Value::as_object_mut)
    {
        a.remove(LAST_APPLIED);
    }
    format!("{}\n", serde_json::to_string(&p).unwrap_or_default())
}

/// `SetLastApplied`: dropped when annotations would exceed 256 KiB.
fn set_last_applied(obj: &mut Value, v: String) {
    let meta = crate::object::meta_mut(obj);
    let ann = meta.entry("annotations").or_insert_with(|| json!({}));
    if !ann.is_object() {
        *ann = json!({});
    }
    let a = ann.as_object_mut().expect("just made an object");
    a.insert(LAST_APPLIED.into(), json!(v));
    let size: usize = a
        .iter()
        .map(|(k, v)| k.len() + v.as_str().map_or(0, str::len))
        .sum();
    if size > 256 * 1024 {
        a.remove(LAST_APPLIED);
    }
}

/// `apps/v1, Kind=Deployment`, as `schema.GroupVersionKind` prints.
pub fn gvk_string(api_version: &str, kind: &str) -> String {
    let (g, v) = api_version.split_once('/').unwrap_or(("", api_version));
    format!("{g}/{v}, Kind={kind}")
}

/// `objectGVKNN`.
fn object_gvknn(obj: &Value, api_version: &str, kind: &str) -> String {
    let m = &obj["metadata"];
    format!(
        "{}/{}; {}",
        m["namespace"].as_str().unwrap_or(""),
        m["name"].as_str().unwrap_or(""),
        gvk_string(api_version, kind)
    )
}

/// `IgnoreManagedFieldsTimestampsTransformer`: an update that changes
/// nothing but managed-field times keeps the old times.
pub fn keep_times_if_unchanged(new: &mut Value, old: &Value) {
    let (Some(nm), Some(om)) = (
        new["metadata"]["managedFields"].as_array(),
        old["metadata"]["managedFields"].as_array(),
    ) else {
        return;
    };
    if nm.len() != om.len() {
        return;
    }
    let untimed = |v: &Value| {
        let mut v = v.clone();
        if let Some(o) = v.as_object_mut() {
            o.remove("time");
        }
        v
    };
    if nm.iter().zip(om).any(|(a, b)| untimed(a) != untimed(b)) {
        return;
    }
    // `new == old` apart from managed fields, compared in place: cloning
    // both objects cost more than the rest of a status write (issue #49).
    let eq_but = |a: &Value, b: &Value, skip: &str| {
        let (Some(a), Some(b)) = (a.as_object(), b.as_object()) else {
            return false;
        };
        let len = |m: &Map<String, Value>| m.len() - usize::from(m.contains_key(skip));
        len(a) == len(b) && a.iter().all(|(k, v)| k == skip || b.get(k) == Some(v))
    };
    if eq_but(new, old, "metadata") && eq_but(&new["metadata"], &old["metadata"], "managedFields") {
        crate::object::meta_mut(new).insert("managedFields".into(), Value::Array(om.clone()));
    }
}

/// The Scale's own replicas field.
fn scale_replicas() -> [PathElement; 2] {
    [PathElement::field("spec"), PathElement::field("replicas")]
}

fn parent_replicas(path: &[String]) -> Vec<PathElement> {
    path.iter().map(|k| PathElement::field(k)).collect()
}

/// `ScaleHandler.ToSubresource`: the parent's owners of its replicas
/// field (`spec.replicas`, or a custom resource's `specReplicasPath`), as
/// owners of the Scale's `spec.replicas`.
pub fn scale_to_subresource(
    parent: &Value,
    parent_version: &str,
    replicas_path: &[String],
) -> Value {
    let Ok(m) = decode(parent) else {
        return Value::Null;
    };
    let replicas = parent_replicas(replicas_path);
    let scale = scale_replicas();
    let mut out = Managed::default();
    for (id, vs) in &m.fields {
        if vs.api_version == parent_version && vs.set.has(&replicas) {
            out.fields.insert(
                id.clone(),
                VersionedSet {
                    set: Set::from_paths([&scale[..]]),
                    api_version: "autoscaling/v1".into(),
                    applied: vs.applied,
                },
            );
            out.times
                .insert(id.clone(), m.times.get(id).cloned().flatten());
        }
    }
    encode(&out).unwrap_or(Value::Null)
}

/// `ScaleHandler.ToParent`.
pub fn scale_to_parent(
    parent: &Value,
    scale: &Value,
    parent_version: &str,
    replicas_path: &[String],
) -> Value {
    let (Ok(p), Ok(s)) = (decode(parent), decode(scale)) else {
        return parent.clone();
    };
    let replicas = parent_replicas(replicas_path);
    let scale_path = scale_replicas();
    let mut scale_fields = s.fields;
    let mut out = Managed::default();
    for (id, vs) in &p.fields {
        if vs.api_version != parent_version {
            continue;
        }
        let t = p.times.get(id).cloned().flatten();
        if !vs.set.has(&replicas) {
            out.fields.insert(id.clone(), vs.clone());
            out.times.insert(id.clone(), t);
            continue;
        }
        if scale_fields.remove(id).is_some() {
            out.fields.insert(id.clone(), vs.clone());
            out.times.insert(id.clone(), t);
        } else {
            let set = vs.set.difference(&Set::from_paths([&replicas[..]]));
            if !set.empty() {
                out.fields
                    .insert(id.clone(), VersionedSet { set, ..vs.clone() });
                out.times.insert(id.clone(), t);
            }
        }
    }
    for (id, vs) in scale_fields {
        if !vs.set.has(&scale_path) {
            continue;
        }
        out.fields.insert(
            id.clone(),
            VersionedSet {
                set: Set::from_paths([&replicas[..]]),
                api_version: parent_version.to_owned(),
                applied: vs.applied,
            },
        );
        // Upstream takes the time from the parent's entries, which never
        // have this manager: no time.
        out.times
            .insert(id.clone(), p.times.get(&id).cloned().flatten());
    }
    encode(&out).unwrap_or(Value::Null)
}

/// `ValidateFieldManager`.
pub fn validate_manager(m: &str) -> Vec<Cause> {
    let mut causes = Vec::new();
    if m.len() > MAX_MANAGER_LEN {
        causes.push(Cause {
            reason: "FieldValueTooLong",
            message: format!("Too long: may not be more than {MAX_MANAGER_LEN} bytes"),
            field: "fieldManager".into(),
        });
    }
    for (i, c) in m.char_indices() {
        if c.is_control() {
            causes.push(Cause {
                reason: "FieldValueInvalid",
                message: format!(
                    "Invalid value: {}: invalid character U+{:04X} (at position {i})",
                    value::go_quote(m),
                    c as u32
                ),
                field: "fieldManager".into(),
            });
        }
    }
    causes
}

/// One step of [`field_manager_steps`].
#[derive(Clone, Debug)]
pub struct Step {
    pub apply: bool,
    pub manager: String,
    pub force: bool,
    pub object: Value,
}

/// Runs applies and updates through the field manager of one built-in
/// kind and scope, as the oracle's `ssa` op runs them through
/// `managedfields.NewDefaultFieldManager`: each step's object or error
/// text. For differential fuzzing (`kubemu-oracle-fuzz --op ssa`).
pub fn field_manager_steps(
    api_version: &str,
    kind: &str,
    subresource: Option<&str>,
    mut live: Value,
    steps: &[Step],
) -> Result<Vec<Result<Value, String>>, String> {
    let (group, version) = api_version.split_once('/').unwrap_or(("", api_version));
    let schema = kubemu_api_types::Schema::for_kind(group, version, kind)
        .ok_or_else(|| format!("no schema for {api_version} {kind}"))?;
    let fm = FieldManager {
        ty: SchemaType::Builtin(schema),
        api_version: api_version.to_owned(),
        kind,
        subresource,
        reset: reset_fields(group, kind, subresource),
        now: "2026-01-01T00:00:00Z".to_owned(),
    };
    let mut out = Vec::with_capacity(steps.len());
    for s in steps {
        let r = if s.apply {
            fm.apply(&live, &s.object, &s.manager, s.force)
                .map_err(|e| e.message)
        } else {
            let mut new = s.object.clone();
            fm.update(&live, &mut new, &s.manager);
            Ok(new)
        };
        if let Ok(v) = &r {
            live = v.clone();
        }
        out.push(r);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Go's zero value of every served kind, decoded from an empty
    /// protobuf message: what `zero-objects.json` holds.
    fn from_wire_table() -> BTreeMap<String, Value> {
        let mut out = BTreeMap::new();
        for r in kubemu_api_types::RESOURCES {
            let av = if r.group.is_empty() {
                r.version.to_owned()
            } else {
                format!("{}/{}", r.group, r.version)
            };
            let Ok(mut z) = kubemu_proto::decode(b"k8s\0", &av, r.kind) else {
                continue;
            };
            if let Value::Object(m) = &mut z {
                m.remove("apiVersion");
                m.remove("kind");
            }
            out.insert(format!("{av}/{}", r.kind), z);
        }
        out
    }

    /// Go's zero Pod has `spec.containers: null`, so a live null there is
    /// no change: an apply with no managed fields makes no
    /// before-first-apply entry (oracle fuzz seed ssa 20803177734, #67).
    #[test]
    fn before_first_apply_skips_a_null_that_go_zero_has() {
        let live = json!({
            "apiVersion": "v1", "kind": "Pod",
            "metadata": {"name": "obj", "namespace": "default"},
            "spec": {"containers": null},
        });
        let apply = json!({
            "apiVersion": "v1", "kind": "Pod",
            "metadata": {"name": "obj", "namespace": "default"},
            "spec": {"containers": [{"name": "app", "image": "nginx:1"}]},
        });
        let steps = [Step {
            apply: true,
            manager: "kcm".into(),
            force: true,
            object: apply,
        }];
        let out = field_manager_steps("v1", "Pod", None, live, &steps).expect("runs");
        let obj = out[0].as_ref().expect("applies");
        let managers: Vec<&str> = obj["metadata"]["managedFields"]
            .as_array()
            .expect("managed fields")
            .iter()
            .map(|e| e["manager"].as_str().expect("manager"))
            .collect();
        assert_eq!(managers, ["kcm"]);
    }

    #[test]
    fn zero_objects_match_the_wire_table() {
        let stored: BTreeMap<String, Value> =
            serde_json::from_str(include_str!("../zero-objects.json")).expect("valid");
        let want = from_wire_table();
        assert!(
            stored == want,
            "zero-objects.json is stale; replace it with:\n{}",
            serde_json::to_string_pretty(&want).expect("serializes")
        );
    }
}
