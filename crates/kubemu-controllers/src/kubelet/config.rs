//! What a pod's containers see from the API (ADR 0020): env from
//! `valueFrom` and `envFrom`, and the files of Secret, ConfigMap, downward
//! API and projected volumes, resolved from a [`View`] as upstream's
//! kubelet does at v1.37.3 (`makeEnvironmentVariables`,
//! `pkg/volume/{secret,configmap,downwardapi,projected}`, `pkg/fieldpath`,
//! `pkg/api/v1/resource`). Errors carry upstream's messages.
//!
//! Not resolved: `fileKeyRef` (reads a file the pod wrote; refused),
//! `clusterTrustBundle` and `podCertificate` projections (refused), and
//! Service environment variables other than the `kubernetes` Service's
//! (`enableServiceLinks`; upstream sets the `kubernetes` Service's in every
//! container, ADR 0027).

use std::collections::BTreeMap;

use kubemu_api::object;
use kubemu_validation::quantity::Quantity;
use serde_json::{Value, json};

use super::executor::{VolumeFile, VolumeFiles};
use crate::{View, res};

/// What the kubelet knows besides the view: the pod's and its node's IPs
/// and its node's allocatable resources.
#[derive(Clone, Debug)]
pub struct PodContext<'a> {
    pub view: View<'a>,
    pub pod: &'a Value,
    pub pod_ip: Option<String>,
    pub host_ip: Option<String>,
    pub allocatable: &'a Value,
}

/// A projected token the kubelet should supply: `(audience, expirationSeconds)`.
pub type TokenSource<'a> = (&'a str, u64);

/// Whether the kubelet resolves this volume's files.
pub fn is_resolved_volume(v: &Value) -> bool {
    ["secret", "configMap", "downwardAPI", "projected"]
        .iter()
        .any(|k| v[*k].is_object())
}

/// `$(VAR)` references expanded as upstream's `expansion.Expand`: `$$`
/// escapes, unknown or unterminated references stay as they are.
pub fn expand(s: &str, lookup: &dyn Fn(&str) -> Option<String>) -> String {
    let mut out = String::new();
    let mut rest = s;
    while let Some(i) = rest.find('$') {
        let after = &rest[i + 1..];
        let Some(c) = after.chars().next() else {
            break;
        };
        out.push_str(&rest[..i]);
        match c {
            '$' => {
                out.push('$');
                rest = &after[1..];
            }
            '(' => match after[1..].find(')') {
                Some(end) => {
                    let name = &after[1..1 + end];
                    match lookup(name) {
                        Some(v) => out.push_str(&v),
                        None => out.push_str(&format!("$({name})")),
                    }
                    rest = &after[2 + end..];
                }
                None => {
                    out.push_str("$(");
                    rest = &after[1..];
                }
            },
            c => {
                out.push('$');
                out.push(c);
                rest = &after[c.len_utf8()..];
            }
        }
    }
    out.push_str(rest);
    out
}

/// A Secret's or ConfigMap's data by key.
type Data = BTreeMap<String, Vec<u8>>;

/// A Secret's or ConfigMap's data as bytes; `None` when it does not exist.
/// With `binary`, a ConfigMap's `binaryData` too (volumes; env reads only
/// `data`).
fn source(cx: &PodContext<'_>, plural: &str, name: &str, binary: bool) -> Option<Data> {
    let obj = cx
        .view
        .get(res("", plural), object::namespace(cx.pod), name)?;
    let mut out = BTreeMap::new();
    if plural == "secrets" {
        for (k, v) in obj["data"].as_object().into_iter().flatten() {
            let bytes = v.as_str().and_then(kubemu_api::base64::decode);
            out.insert(k.clone(), bytes.unwrap_or_default());
        }
    } else {
        let bin = obj["binaryData"].as_object().filter(|_| binary);
        for (k, v) in bin.into_iter().flatten() {
            let bytes = v.as_str().and_then(kubemu_api::base64::decode);
            out.insert(k.clone(), bytes.unwrap_or_default());
        }
        for (k, v) in obj["data"].as_object().into_iter().flatten() {
            out.insert(k.clone(), v.as_str().unwrap_or("").as_bytes().to_vec());
        }
    }
    Some(out)
}

/// The Docker configs of the pod's `imagePullSecrets`, in order, as
/// upstream's `getPullSecretsForPod` and `MakeDockerKeyring`: a Secret
/// that does not exist is skipped (upstream logs a warning and pulls
/// without it), and one counts only with its type's key
/// (`kubernetes.io/dockerconfigjson` and `.dockerconfigjson`,
/// `kubernetes.io/dockercfg` and `.dockercfg`). The ServiceAccount's
/// secrets reach `imagePullSecrets` at admission, as upstream.
pub fn pull_secrets(cx: &PodContext<'_>) -> Vec<Vec<u8>> {
    let refs = cx.pod["spec"]["imagePullSecrets"].as_array();
    refs.into_iter()
        .flatten()
        .filter_map(|r| r["name"].as_str().filter(|n| !n.is_empty()))
        .filter_map(|name| {
            let obj = cx
                .view
                .get(res("", "secrets"), object::namespace(cx.pod), name)?;
            let key = match obj["type"].as_str()? {
                "kubernetes.io/dockerconfigjson" => ".dockerconfigjson",
                "kubernetes.io/dockercfg" => ".dockercfg",
                _ => return None,
            };
            obj["data"][key]
                .as_str()
                .and_then(kubemu_api::base64::decode)
        })
        .collect()
}

/// `configmap "x" not found` / `secret "x" not found`, as the kubelet's
/// object managers say it.
fn not_found(plural: &str, name: &str) -> String {
    let singular = if plural == "secrets" {
        "secret"
    } else {
        "configmap"
    };
    format!("{singular} {name:?} not found")
}

/// Go's `strconv.Quote` for the strings labels and annotations hold.
fn go_quote(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\u{7}' => out.push_str("\\a"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{b}' => out.push_str("\\v"),
            c if (c as u32) < 0x20 || c == '\u{7f}' => {
                out.push_str(&format!("\\x{:02x}", c as u32));
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// `fieldpath.FormatMap`: `key="value"` lines, sorted by key.
fn format_map(m: &Value) -> String {
    let mut kv: Vec<(&String, &str)> = m
        .as_object()
        .into_iter()
        .flatten()
        .map(|(k, v)| (k, v.as_str().unwrap_or("")))
        .collect();
    kv.sort();
    kv.iter()
        .map(|(k, v)| format!("{k}={}", go_quote(v)))
        .collect::<Vec<_>>()
        .join("\n")
}

/// `fieldpath.ExtractFieldPathAsString` on the pod's metadata.
fn metadata_field(pod: &Value, path: &str) -> Result<String, String> {
    let m = &pod["metadata"];
    if let Some(s) = path.strip_suffix("']")
        && let Some((p, key)) = s.split_once("['")
        && !p.is_empty()
    {
        return match p {
            "metadata.annotations" => Ok(m["annotations"][key].as_str().unwrap_or("").into()),
            "metadata.labels" => Ok(m["labels"][key].as_str().unwrap_or("").into()),
            _ => Err(format!("fieldPath {path:?} does not support subscript")),
        };
    }
    Ok(match path {
        "metadata.annotations" => format_map(&m["annotations"]),
        "metadata.labels" => format_map(&m["labels"]),
        "metadata.name" | "metadata.namespace" | "metadata.uid" => {
            m[&path["metadata.".len()..]].as_str().unwrap_or("").into()
        }
        _ => return Err(format!("unsupported fieldPath: {path}")),
    })
}

/// `podFieldSelectorRuntimeValue`: an env `fieldRef`.
fn pod_field(cx: &PodContext<'_>, path: &str) -> Result<String, String> {
    let spec = &cx.pod["spec"];
    Ok(match path {
        "spec.nodeName" | "spec.serviceAccountName" => {
            spec[&path["spec.".len()..]].as_str().unwrap_or("").into()
        }
        "status.hostIP" | "status.hostIPs" => cx.host_ip.clone().unwrap_or_default(),
        "status.podIP" | "status.podIPs" => cx.pod_ip.clone().unwrap_or_default(),
        _ => metadata_field(cx.pod, path)?,
    })
}

fn quantity(v: &Value) -> Option<Quantity> {
    match v {
        Value::String(s) => Quantity::parse(s).ok(),
        Value::Number(n) => Quantity::parse(&n.to_string()).ok(),
        _ => None,
    }
}

/// `ExtractContainerResourceValue` for container `c`, whose missing or
/// zero cpu, memory and ephemeral-storage limits default to the node's
/// allocatable (`MergeContainerResourceLimits`) when `allocatable` is given.
fn resource_field(sel: &Value, c: &Value, allocatable: Option<&Value>) -> Result<String, String> {
    let res = sel["resource"].as_str().unwrap_or("");
    let one = Quantity::parse("1").expect("valid");
    let divisor = quantity(&sel["divisor"])
        .filter(|d| d.milli_value() != 0)
        .unwrap_or(one);
    let (kind, name) = res.split_once('.').unwrap_or(("", res));
    let get = |kind: &str| -> Option<Quantity> {
        let v = &c["resources"][kind][name];
        let q = quantity(v).filter(|q| q.milli_value() != 0);
        match (kind, q, allocatable) {
            ("limits", None, Some(a)) if matches!(name, "cpu" | "memory" | "ephemeral-storage") => {
                quantity(&a[name])
            }
            (_, q, _) => q,
        }
    };
    let supported =
        matches!(name, "cpu" | "memory" | "ephemeral-storage") || name.starts_with("hugepages-");
    if !matches!(kind, "limits" | "requests") || !supported {
        return Err(format!("unsupported container resource : {res}"));
    }
    let zero = Quantity::parse("0").expect("valid");
    let q = get(kind).unwrap_or(zero);
    let v = if name == "cpu" {
        (q.milli_value() as f64 / divisor.milli_value() as f64).ceil()
    } else {
        (q.int_value() as f64 / divisor.int_value() as f64).ceil()
    };
    Ok((v as i64).to_string())
}

fn find_container<'a>(pod: &'a Value, name: &str) -> Result<&'a Value, String> {
    ["containers", "initContainers"]
        .iter()
        .flat_map(|k| pod["spec"][*k].as_array().into_iter().flatten())
        .find(|c| c["name"] == name)
        .ok_or_else(|| format!("container {name} not found"))
}

/// Upstream `envvars.FromServices` for one Service: `<NAME>_SERVICE_HOST`,
/// `_SERVICE_PORT`, one `_SERVICE_PORT_<PORT NAME>` per named port, and the
/// Docker-link `<NAME>_PORT*` variables. None for a headless Service.
pub fn service_env(svc: &Value) -> Vec<(String, String)> {
    let ip = svc["spec"]["clusterIP"].as_str().unwrap_or("");
    if ip.is_empty() || ip == "None" {
        return Vec::new();
    }
    let prefix = object::name(svc).to_ascii_uppercase().replace('-', "_");
    let host = if ip.contains(':') {
        format!("[{ip}]")
    } else {
        ip.to_owned()
    };
    let ports: Vec<&Value> = svc["spec"]["ports"]
        .as_array()
        .into_iter()
        .flatten()
        .collect();
    let mut out = vec![(format!("{prefix}_SERVICE_HOST"), ip.to_owned())];
    for (i, p) in ports.iter().enumerate() {
        let port = p["port"].as_i64().unwrap_or(0);
        if i == 0 {
            out.push((format!("{prefix}_SERVICE_PORT"), port.to_string()));
        }
        if let Some(n) = p["name"].as_str().filter(|n| !n.is_empty()) {
            let n = n.to_ascii_uppercase().replace('-', "_");
            out.push((format!("{prefix}_SERVICE_PORT_{n}"), port.to_string()));
        }
    }
    for (i, p) in ports.iter().enumerate() {
        let port = p["port"].as_i64().unwrap_or(0);
        let proto = p["protocol"].as_str().unwrap_or("TCP");
        let url = format!("{}://{host}:{port}", proto.to_ascii_lowercase());
        if i == 0 {
            out.push((format!("{prefix}_PORT"), url.clone()));
        }
        let base = format!("{prefix}_PORT_{port}_{}", proto.to_ascii_uppercase());
        out.push((format!("{base}_PROTO"), proto.to_ascii_lowercase()));
        out.push((format!("{base}_PORT"), port.to_string()));
        out.push((format!("{base}_ADDR"), ip.to_owned()));
        out.push((base, url));
    }
    out
}

/// Upstream `makeEnvironmentVariables`, with the `kubernetes` Service's
/// variables as the only Service ones: the container's environment, sorted
/// by name, or the error that becomes its `CreateContainerConfigError`.
pub fn container_env(cx: &PodContext<'_>, c: &Value) -> Result<Vec<(String, String)>, String> {
    let ns = object::namespace(cx.pod);
    let service: BTreeMap<String, String> = cx
        .view
        .get(res("", "services"), "default", "kubernetes")
        .map(service_env)
        .unwrap_or_default()
        .into_iter()
        .collect();
    let mut cache: BTreeMap<(&str, String), Option<Data>> = BTreeMap::new();
    let mut get = |plural: &'static str, name: &str| {
        cache
            .entry((plural, name.to_owned()))
            .or_insert_with(|| source(cx, plural, name, false))
            .clone()
    };
    let mut env: BTreeMap<String, String> = BTreeMap::new();
    for ef in c["envFrom"].as_array().into_iter().flatten() {
        let (plural, r) = if ef["configMapRef"].is_object() {
            ("configmaps", &ef["configMapRef"])
        } else if ef["secretRef"].is_object() {
            ("secrets", &ef["secretRef"])
        } else {
            continue;
        };
        let name = r["name"].as_str().unwrap_or("");
        let Some(data) = get(plural, name) else {
            if r["optional"] == true {
                continue;
            }
            return Err(not_found(plural, name));
        };
        let prefix = ef["prefix"].as_str().unwrap_or("");
        for (k, v) in data {
            env.insert(
                format!("{prefix}{k}"),
                String::from_utf8_lossy(&v).into_owned(),
            );
        }
    }
    for e in c["env"].as_array().into_iter().flatten() {
        let name = e["name"].as_str().unwrap_or("").to_owned();
        let value = e["value"].as_str().unwrap_or("");
        let vf = &e["valueFrom"];
        let v = if !value.is_empty() {
            let lookup = |n: &str| env.get(n).or_else(|| service.get(n)).cloned();
            expand(value, &lookup)
        } else if vf.is_object() {
            if let Some(path) = vf["fieldRef"]["fieldPath"].as_str() {
                pod_field(cx, path)?
            } else if vf["resourceFieldRef"].is_object() {
                let sel = &vf["resourceFieldRef"];
                let target = match sel["containerName"].as_str().filter(|n| !n.is_empty()) {
                    Some(n) => find_container(cx.pod, n)?,
                    None => c,
                };
                resource_field(sel, target, Some(cx.allocatable))?
            } else if vf["configMapKeyRef"].is_object() || vf["secretKeyRef"].is_object() {
                let (plural, r, what) = if vf["configMapKeyRef"].is_object() {
                    ("configmaps", &vf["configMapKeyRef"], "ConfigMap")
                } else {
                    ("secrets", &vf["secretKeyRef"], "Secret")
                };
                let src = r["name"].as_str().unwrap_or("");
                let key = r["key"].as_str().unwrap_or("");
                let optional = r["optional"] == true;
                let Some(data) = get(plural, src) else {
                    if optional {
                        continue;
                    }
                    return Err(not_found(plural, src));
                };
                match data
                    .get(key)
                    .map(|v| String::from_utf8_lossy(v).into_owned())
                {
                    Some(v) => v,
                    None if optional => continue,
                    None => {
                        return Err(format!("couldn't find key {key} in {what} {ns}/{src}"));
                    }
                }
            } else if vf["fileKeyRef"].is_object() {
                return Err(format!(
                    "env {name}: fileKeyRef is not supported by kubemu yet"
                ));
            } else {
                String::new()
            }
        } else {
            String::new()
        };
        env.insert(name, v);
    }
    for (k, v) in service {
        env.entry(k).or_insert(v);
    }
    Ok(env.into_iter().collect())
}

/// The container as the executor gets it: `env` literal, `envFrom` gone,
/// `command` and `args` expanded with the env, as upstream's
/// `ExpandContainerCommandAndArgs`.
pub fn resolve_container(cx: &PodContext<'_>, c: &Value) -> Result<Value, String> {
    let env = container_env(cx, c)?;
    let vars: BTreeMap<&str, &str> = env.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
    let lookup = |n: &str| vars.get(n).map(|v| (*v).to_owned());
    let mut out = c.clone();
    if let Some(m) = out.as_object_mut() {
        m.remove("envFrom");
    }
    out["env"] = env
        .iter()
        .map(|(k, v)| json!({"name": k, "value": v}))
        .collect();
    for key in ["command", "args"] {
        if let Some(a) = c[key].as_array() {
            out[key] = a
                .iter()
                .map(|s| json!(expand(s.as_str().unwrap_or(""), &lookup)))
                .collect();
        }
    }
    Ok(out)
}

/// `KeyToPath` items over `data` (`MakePayload`).
fn payload(
    data: &BTreeMap<String, Vec<u8>>,
    items: &Value,
    default_mode: u32,
    optional: bool,
    missing: &dyn Fn(&str) -> String,
    out: &mut BTreeMap<String, VolumeFile>,
) -> Result<(), String> {
    match items.as_array().filter(|a| !a.is_empty()) {
        None => {
            for (k, v) in data {
                let f = VolumeFile {
                    data: v.clone(),
                    mode: default_mode,
                };
                out.insert(k.clone(), f);
            }
        }
        Some(items) => {
            for it in items {
                let key = it["key"].as_str().unwrap_or("");
                let Some(v) = data.get(key) else {
                    if optional {
                        continue;
                    }
                    return Err(missing(key));
                };
                let mode = it["mode"].as_u64().map_or(default_mode, |m| m as u32);
                let path = it["path"].as_str().unwrap_or(key);
                out.insert(
                    path.to_owned(),
                    VolumeFile {
                        data: v.clone(),
                        mode,
                    },
                );
            }
        }
    }
    Ok(())
}

/// A Secret or ConfigMap source (`MakePayload`); a missing optional one is
/// empty.
fn object_payload(
    cx: &PodContext<'_>,
    plural: &str,
    src: &Value,
    default_mode: u32,
    out: &mut BTreeMap<String, VolumeFile>,
) -> Result<(), String> {
    let name_key = if plural == "secrets" && src.get("secretName").is_some() {
        "secretName"
    } else {
        "name"
    };
    let name = src[name_key].as_str().unwrap_or("");
    let optional = src["optional"] == true;
    let data = match source(cx, plural, name, true) {
        Some(d) => d,
        None if optional => BTreeMap::new(),
        None => return Err(not_found(plural, name)),
    };
    let missing = |k: &str| {
        if plural == "secrets" {
            format!("references non-existent secret key: {k}")
        } else {
            format!("configmap references non-existent config key: {k}")
        }
    };
    payload(&data, &src["items"], default_mode, optional, &missing, out)
}

/// Downward API items (`CollectData`).
fn downward_payload(
    cx: &PodContext<'_>,
    items: &Value,
    default_mode: u32,
    out: &mut BTreeMap<String, VolumeFile>,
) -> Result<(), String> {
    let mut errs = Vec::new();
    for it in items.as_array().into_iter().flatten() {
        let path = it["path"].as_str().unwrap_or("");
        let path = path.trim_end_matches('/').to_owned();
        let mode = it["mode"].as_u64().map_or(default_mode, |m| m as u32);
        let data = if let Some(fp) = it["fieldRef"]["fieldPath"].as_str() {
            metadata_field(cx.pod, fp)
        } else if it["resourceFieldRef"].is_object() {
            let sel = &it["resourceFieldRef"];
            find_container(cx.pod, sel["containerName"].as_str().unwrap_or(""))
                .and_then(|c| resource_field(sel, c, Some(cx.allocatable)))
        } else {
            Ok(String::new())
        };
        match data {
            Ok(d) => {
                let f = VolumeFile {
                    data: d.into_bytes(),
                    mode,
                };
                out.insert(path, f);
            }
            Err(e) => errs.push(e),
        }
    }
    aggregate(errs)
}

/// `utilerrors.NewAggregate`'s message.
fn aggregate(errs: Vec<String>) -> Result<(), String> {
    match errs.as_slice() {
        [] => Ok(()),
        [one] => Err(one.clone()),
        many => Err(format!("[{}]", many.join(", "))),
    }
}

/// Upstream's `validatePath` for an atomic-writer payload path.
fn check_path(p: &str) -> Result<(), String> {
    if p.is_empty() {
        return Err(format!("invalid path: must not be empty: {p:?}"));
    }
    if p.starts_with('/') {
        return Err(format!("invalid path: must be relative path: {p}"));
    }
    let items: Vec<&str> = p.split('/').collect();
    if items.contains(&"..") {
        return Err(format!("invalid path: must not contain '..': {p}"));
    }
    if items[0].starts_with("..") && items[0].len() > 2 {
        return Err(format!("invalid path: must not start with '..': {p}"));
    }
    Ok(())
}

/// The files of a Secret, ConfigMap, downward API or projected volume, or
/// the reason it cannot be set up (`MountVolume.SetUp failed ...`).
/// `token` supplies projected ServiceAccount tokens.
pub fn volume_files(
    cx: &PodContext<'_>,
    v: &Value,
    token: &mut dyn FnMut(TokenSource<'_>) -> Result<String, String>,
) -> Result<VolumeFiles, String> {
    let fs_group = cx.pod["spec"]["securityContext"]["fsGroup"]
        .as_u64()
        .map(|g| g as u32);
    let mode_of = |src: &Value| src["defaultMode"].as_u64().map_or(0o644, |m| m as u32);
    let mut files = BTreeMap::new();
    let r = if v["secret"].is_object() {
        object_payload(
            cx,
            "secrets",
            &v["secret"],
            mode_of(&v["secret"]),
            &mut files,
        )
    } else if v["configMap"].is_object() {
        object_payload(
            cx,
            "configmaps",
            &v["configMap"],
            mode_of(&v["configMap"]),
            &mut files,
        )
    } else if v["downwardAPI"].is_object() {
        let d = &v["downwardAPI"];
        downward_payload(cx, &d["items"], mode_of(d), &mut files)
    } else {
        let p = &v["projected"];
        let default_mode = mode_of(p);
        let mut errs = Vec::new();
        for s in p["sources"].as_array().into_iter().flatten() {
            let mut part = BTreeMap::new();
            let r = if s["secret"].is_object() {
                object_payload(cx, "secrets", &s["secret"], default_mode, &mut part)
            } else if s["configMap"].is_object() {
                object_payload(cx, "configmaps", &s["configMap"], default_mode, &mut part)
            } else if s["downwardAPI"].is_object() {
                downward_payload(cx, &s["downwardAPI"]["items"], default_mode, &mut part)
            } else if s["serviceAccountToken"].is_object() {
                let t = &s["serviceAccountToken"];
                // With an fsGroup the token is 0600, then group-readable.
                let mode = if fs_group.is_some() {
                    0o600
                } else {
                    default_mode
                };
                let aud = t["audience"].as_str().unwrap_or("");
                let exp = t["expirationSeconds"].as_u64().unwrap_or(3600);
                token((aud, exp)).map(|jwt| {
                    let path = t["path"].as_str().unwrap_or("token").to_owned();
                    part.insert(
                        path,
                        VolumeFile {
                            data: jwt.into_bytes(),
                            mode,
                        },
                    );
                })
            } else {
                let kind = s
                    .as_object()
                    .and_then(|o| o.keys().next())
                    .map_or("unknown", String::as_str);
                Err(format!(
                    "{kind} projections are not supported by kubemu yet"
                ))
            };
            match r {
                Ok(()) => files.extend(part),
                Err(e) => errs.push(e),
            }
        }
        aggregate(errs)
    };
    let name = v["name"].as_str().unwrap_or("");
    let setup = |e: String| format!("MountVolume.SetUp failed for volume {name:?} : {e}");
    r.map_err(setup)?;
    for p in files.keys() {
        check_path(p).map_err(setup)?;
    }
    if fs_group.is_some() {
        // SetVolumeOwnership on a read-only volume: group-readable.
        for f in files.values_mut() {
            f.mode |= 0o440;
        }
    }
    Ok(VolumeFiles { files, fs_group })
}

#[cfg(test)]
mod tests;
