//! CRD admission and the served versions derived from accepted definitions.
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use crate::{ApiError, ApiResult, object};
use kubemu_api_types::{CustomVersion, ResourceDescriptor, SchemaRegistry, Subresource};
use kubemu_validation::{
    field,
    meta::{NameRule, name_errors},
    structural::Structural,
};
use serde_json::{Value, json};

pub const GROUP: &str = "apiextensions.k8s.io";
pub const PLURAL: &str = "customresourcedefinitions";

#[derive(Debug)]
pub struct Version {
    pub group: String,
    pub version: String,
    pub plural: String,
    pub singular: String,
    pub kind: String,
    pub list_kind: String,
    pub namespaced: bool,
    pub storage: String,
    pub names: Value,
    pub scale: Value,
    pub columns: Vec<(serde_json_path::JsonPath, Value)>,
    pub subs: Vec<Subresource>,
    pub schema: Structural,
    /// The version's `openAPIV3Schema`, for server-side apply's type.
    pub source: Arc<Value>,
}

impl Version {
    pub fn descriptor(&self) -> ResourceDescriptor<'_> {
        ResourceDescriptor {
            group: &self.group,
            version: &self.version,
            kind: &self.kind,
            plural: &self.plural,
            singular: &self.singular,
            namespaced: self.namespaced,
            short_names: &[],
            categories: &[],
            verbs: &[
                "create",
                "delete",
                "deletecollection",
                "get",
                "list",
                "patch",
                "update",
                "watch",
            ],
            subresources: &self.subs,
        }
    }
    pub fn convert(&self, mut obj: Value) -> Value {
        self.schema.normalize(&mut obj, "", true, &mut Vec::new());
        obj["apiVersion"] = json!(format!("{}/{}", self.group, self.version));
        obj
    }
}

#[derive(Clone, Debug, Default)]
pub struct Catalog {
    definitions: Arc<BTreeMap<String, Vec<Arc<Version>>>>,
    pub schemas: SchemaRegistry,
}

impl Catalog {
    pub fn versions(&self) -> impl Iterator<Item = &Arc<Version>> {
        self.definitions.values().flatten()
    }
    pub fn lookup(&self, group: &str, version: &str, plural: &str) -> Option<Arc<Version>> {
        self.definitions
            .get(&format!("{plural}.{group}"))?
            .iter()
            .find(|v| v.version == version)
            .cloned()
    }
    pub fn publish(&mut self, versions: Vec<Arc<Version>>) {
        if let Some(first) = versions.first() {
            self.schemas.register(
                &first.group,
                &first.plural,
                &first.kind,
                versions
                    .iter()
                    .map(|v| CustomVersion {
                        version: v.version.clone(),
                        schema: v.schema.source().clone(),
                    })
                    .collect(),
            );
            Arc::make_mut(&mut self.definitions)
                .insert(format!("{}.{}", first.plural, first.group), versions);
        }
    }
    pub fn remove(&mut self, name: &str) {
        if let Some((plural, group)) = name.split_once('.') {
            self.schemas.remove(group, plural);
        }
        Arc::make_mut(&mut self.definitions).remove(name);
    }
}

pub fn compile(obj: &Value) -> ApiResult<Vec<Arc<Version>>> {
    let name = object::name(obj);
    let spec = &obj["spec"];
    let names = &spec["names"];
    let text = |v: &Value, k: &str| v[k].as_str().unwrap_or("").to_owned();
    let group = text(spec, "group");
    let plural = text(names, "plural");
    let kind = text(names, "kind");
    let invalid = |cause| ApiError::invalid("CustomResourceDefinition", GROUP, name, vec![cause]);
    for (field, v) in [
        ("spec.group", &group),
        ("spec.names.plural", &plural),
        ("spec.names.kind", &kind),
    ] {
        if v.is_empty() {
            return Err(invalid(field::required(field, "")));
        }
    }
    if name != format!("{plural}.{group}") {
        return Err(invalid(field::invalid(
            "metadata.name",
            name,
            "must be spec.names.plural+\".\"+spec.group",
        )));
    }
    let check_name = |path: &str, value: &str, normalized: &str, rule| {
        let errors = name_errors(normalized, rule);
        if errors.is_empty() {
            Ok(())
        } else {
            Err(invalid(field::invalid(path, value, &errors.join(","))))
        }
    };
    check_name("spec.group", &group, &group, NameRule::Dns1123Subdomain)?;
    if !group.contains('.') {
        return Err(invalid(field::invalid(
            "spec.group",
            &group,
            "should be a domain with at least one dot",
        )));
    }
    for key in ["plural", "singular", "kind", "listKind"] {
        let value = text(names, key);
        let normalized = if matches!(key, "kind" | "listKind") {
            value.to_ascii_lowercase()
        } else {
            value.clone()
        };
        check_name(
            &format!("spec.names.{key}"),
            &value,
            &normalized,
            NameRule::Dns1035Label,
        )?;
    }
    if names["kind"] == names["listKind"] {
        return Err(invalid(field::invalid_json(
            "spec.names.listKind",
            &names["listKind"],
            "kind and listKind may not be the same",
        )));
    }
    for key in ["shortNames", "categories"] {
        for (i, entry) in names[key].as_array().into_iter().flatten().enumerate() {
            let value = entry.as_str().unwrap_or("");
            check_name(
                &format!("spec.names.{key}[{i}]"),
                value,
                value,
                NameRule::Dns1035Label,
            )?;
        }
    }
    if spec["preserveUnknownFields"] == true {
        return Err(invalid(field::invalid_json(
            "spec.preserveUnknownFields",
            &spec["preserveUnknownFields"],
            "must be false in order to use defaults and pruning",
        )));
    }
    let namespaced = match spec["scope"].as_str() {
        Some("Namespaced") => true,
        Some("Cluster") => false,
        _ => {
            return Err(invalid(field::not_supported(
                "spec.scope",
                &text(spec, "scope"),
                &["Cluster", "Namespaced"],
            )));
        }
    };
    if spec["conversion"]["strategy"]
        .as_str()
        .is_some_and(|s| s != "None")
    {
        return Err(invalid(field::not_supported(
            "spec.conversion.strategy",
            &text(&spec["conversion"], "strategy"),
            &["None"],
        )));
    }
    let entries = spec["versions"]
        .as_array()
        .ok_or_else(|| invalid(field::required("spec.versions", "")))?;
    let storage = entries
        .iter()
        .filter(|v| v["storage"] == true)
        .collect::<Vec<_>>();
    if storage.len() != 1 {
        return Err(invalid(field::invalid_json(
            "spec.versions",
            &spec["versions"],
            "must have exactly one version marked as storage version",
        )));
    }
    let storage = text(storage[0], "name");
    let mut result = Vec::new();
    let mut seen = BTreeSet::new();
    for (i, v) in entries.iter().enumerate() {
        let version = text(v, "name");
        check_name(
            &format!("spec.versions[{i}].name"),
            &version,
            &version,
            NameRule::Dns1035Label,
        )?;
        if version.is_empty() || !seen.insert(version.clone()) {
            return Err(invalid(field::invalid(
                &format!("spec.versions[{i}].name"),
                &version,
                "must be a unique version name",
            )));
        }
        let path = format!("spec.versions[{i}].schema.openAPIV3Schema");
        let s = &v["schema"]["openAPIV3Schema"];
        if s["type"] != "object" {
            return Err(invalid(field::invalid_json(
                &path,
                s,
                "root schema must be an object",
            )));
        }
        let schema = Structural::compile(s, &path).map_err(invalid)?;
        if v["served"] != true {
            continue;
        }
        let mut subs = Vec::new();
        for sub in ["scale", "status"] {
            if v["subresources"][sub].is_object() {
                subs.push(Subresource {
                    name: sub,
                    verbs: &["get", "patch", "update"],
                });
            }
        }
        let mut columns = Vec::new();
        let fallback = json!([{"name":"Age","type":"date","description":"CreationTimestamp is a timestamp representing the server time when this object was created.","jsonPath":".metadata.creationTimestamp"}]);
        let source = v["additionalPrinterColumns"]
            .as_array()
            .filter(|v| !v.is_empty())
            .unwrap_or_else(|| fallback.as_array().unwrap());
        for (index, column) in source.iter().enumerate() {
            let prefix = format!("spec.versions[{i}].additionalPrinterColumns[{index}]");
            if text(column, "name").is_empty() {
                return Err(invalid(field::required(&format!("{prefix}.name"), "")));
            }
            if !matches!(
                column["type"].as_str(),
                Some("integer" | "number" | "string" | "boolean" | "date")
            ) {
                return Err(invalid(field::invalid_json(
                    &format!("{prefix}.type"),
                    &column["type"],
                    "must be one of boolean,date,integer,number,string",
                )));
            }
            let path = column["jsonPath"].as_str().unwrap_or("");
            if !path.starts_with('.') {
                return Err(invalid(field::invalid(
                    &format!("{prefix}.jsonPath"),
                    path,
                    "must be a simple json path starting with .",
                )));
            }
            let parsed = serde_json_path::JsonPath::parse(&format!("${path}")).map_err(|e| {
                invalid(field::invalid(
                    &format!("spec.versions[{i}].additionalPrinterColumns[{index}].jsonPath"),
                    path,
                    &e.to_string(),
                ))
            })?;
            let mut def = column.clone();
            def.as_object_mut()
                .expect("column decoded as object")
                .remove("jsonPath");
            for k in ["description", "format"] {
                if def.get(k).is_none() {
                    def[k] = json!("");
                }
            }
            if def.get("priority").is_none() {
                def["priority"] = json!(0);
            }
            columns.push((parsed, def));
        }
        result.push(Arc::new(Version {
            group: group.clone(),
            version,
            kind: kind.clone(),
            plural: plural.clone(),
            singular: text(names, "singular"),
            list_kind: text(names, "listKind"),
            namespaced,
            storage: storage.clone(),
            names: names.clone(),
            scale: v["subresources"]["scale"].clone(),
            columns,
            subs,
            schema,
            source: Arc::new(s.clone()),
        }));
    }
    Ok(result)
}

pub fn served(obj: &Value) -> ApiResult<Vec<Arc<Version>>> {
    if !established(obj) {
        return Ok(Vec::new());
    }
    if obj["spec"]["names"] == obj["status"]["acceptedNames"] {
        return compile(obj);
    }
    let mut accepted = obj.clone();
    accepted["spec"]["names"] = obj["status"]["acceptedNames"].clone();
    compile(&accepted)
}

pub fn default_definition(obj: &mut Value) {
    let kind = obj["spec"]["names"]["kind"]
        .as_str()
        .unwrap_or("")
        .to_owned();
    if let Some(names) = obj["spec"]["names"].as_object_mut() {
        if names
            .get("singular")
            .and_then(Value::as_str)
            .unwrap_or("")
            .is_empty()
        {
            names.insert("singular".into(), json!(kind.to_lowercase()));
        }
        if names
            .get("listKind")
            .and_then(Value::as_str)
            .unwrap_or("")
            .is_empty()
        {
            names.insert("listKind".into(), json!(format!("{kind}List")));
        }
    }
    if obj["spec"].is_object() && obj["spec"].get("conversion").is_none() {
        obj["spec"]["conversion"] = json!({"strategy":"None"});
    }
}

pub fn established(obj: &Value) -> bool {
    obj["status"]["conditions"]
        .as_array()
        .into_iter()
        .flatten()
        .any(|c| c["type"] == "Established" && c["status"] == "True")
}

pub fn establish(obj: &mut Value, catalog: &Catalog, now: &str) {
    let storage = obj["spec"]["versions"]
        .as_array()
        .and_then(|vs| vs.iter().find(|v| v["storage"] == true))
        .map(|v| v["name"].clone());
    let mut stored = obj["status"]["storedVersions"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    if let Some(version) = storage
        && !stored.contains(&version)
    {
        stored.push(version);
    }
    let spec = &obj["spec"];
    let requested = &spec["names"];
    let group = spec["group"].as_str().unwrap_or("");
    let mut resources = BTreeSet::new();
    let mut kinds = BTreeSet::new();
    for other in catalog
        .versions()
        .filter(|v| v.group == group && requested["plural"] != v.plural)
    {
        resources.extend([other.plural.clone(), other.singular.clone()]);
        resources.extend(
            other.names["shortNames"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .map(str::to_owned),
        );
        kinds.extend([other.kind.clone(), other.list_kind.clone()]);
    }
    for builtin in kubemu_api_types::RESOURCES
        .iter()
        .filter(|r| r.group == group)
    {
        resources.extend([builtin.plural.to_owned(), builtin.singular.to_owned()]);
        resources.extend(builtin.short_names.iter().map(|n| (*n).to_owned()));
        kinds.extend([builtin.kind.to_owned(), format!("{}List", builtin.kind)]);
    }
    let mut accepted = requested.clone();
    let mut conflict = None;
    for (field, reason, occupied) in [
        ("plural", "PluralConflict", &resources),
        ("singular", "SingularConflict", &resources),
        ("shortNames", "ShortNamesConflict", &resources),
        ("kind", "KindConflict", &kinds),
        ("listKind", "ListKindConflict", &kinds),
    ] {
        let v = &requested[field];
        if let Some(name) = v
            .as_str()
            .into_iter()
            .chain(v.as_array().into_iter().flatten().filter_map(Value::as_str))
            .find(|n| occupied.contains(*n))
        {
            conflict = Some((reason, format!("{name:?} is already in use")));
            if let Some(old) = obj["status"]["acceptedNames"].get(field) {
                accepted[field] = old.clone();
            } else {
                accepted.as_object_mut().unwrap().remove(field);
            }
        }
    }
    let previously_established = established(obj);
    let conditions = [
        ("NamesAccepted", conflict.is_none(), conflict.as_ref().map_or("NoConflicts", |c| c.0), conflict.as_ref().map_or("no conflicts found", |c| c.1.as_str())),
        if previously_established || conflict.is_none() {
            ("Established",true,"InitialNamesAccepted","the initial names have been accepted")
        } else {
            ("Established",false,"NotAccepted","not all names are accepted")
        }
    ].map(|(ty,yes,reason,message)| {
        let status = if yes { "True" } else { "False" };
        let time = obj["status"]["conditions"].as_array().into_iter().flatten()
            .find(|c| c["type"] == ty && c["status"] == status)
            .and_then(|c| c["lastTransitionTime"].as_str()).unwrap_or(now);
        json!({"type":ty,"status":status,"reason":reason,"message":message,"lastTransitionTime":time})
    });
    obj["status"] =
        json!({"acceptedNames":accepted,"conditions":conditions,"storedVersions":stored});
}
