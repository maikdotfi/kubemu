//! Validation of PersistentVolumeClaims, PersistentVolumes and
//! StorageClasses against the oracle's `validate` op (ADR 0018): creates
//! and updates, valid unless the dice say otherwise, with mistakes only in
//! rules kubemu ports.

use serde_json::{Value, json};

use crate::validation::{mostly, sorted_causes};
use crate::{CaseResult, Gen, Oracle};

const UID: &str = "00000000-0000-4000-8000-000000000000";

fn access_modes(g: &mut Gen) -> Value {
    json!(*mostly(
        g,
        &[
            json!(["ReadWriteOnce"]),
            json!([]),
            json!(["ReadWriteOncePod", "ReadWriteOnce"]),
            json!(["ReadWriteOncePod"]),
            json!(["Bogus"]),
            json!(["ReadWriteMany", "ReadOnlyMany"]),
        ]
    ))
}

fn maybe(g: &mut Gen, v: &mut Value, key: &str, choices: &[Value]) {
    if g.chance(1, 4) {
        let c = g.pick(choices).clone();
        if c.is_null() {
            if let Some(m) = v.as_object_mut() {
                m.remove(key);
            }
        } else {
            v[key] = c;
        }
    }
}

fn claim(g: &mut Gen) -> Value {
    let mut spec = json!({
        "accessModes": access_modes(g),
        "resources": {"requests": {"storage": *mostly(g, &["1Gi", "0", "-1Gi", "500m", "2Gi"])}},
    });
    if g.chance(1, 10) {
        spec["resources"] = json!({"limits": {"storage": "1Gi"}});
    }
    maybe(
        g,
        &mut spec,
        "storageClassName",
        &[
            json!("standard"),
            json!(""),
            json!("Bad_Class"),
            Value::Null,
        ],
    );
    maybe(
        g,
        &mut spec,
        "volumeMode",
        &[json!("Block"), json!("Filesystem"), json!("Bogus")],
    );
    if g.chance(1, 8) {
        spec["selector"] = json!(*g.pick(&[
            json!({"matchLabels": {"app": "db"}}),
            json!({"matchLabels": {"bad key!": "x"}}),
            json!({"matchExpressions": [{"key": "app", "operator": "In", "values": []}]}),
        ]));
    }
    if g.chance(1, 8) {
        spec["volumeName"] = json!("pv-1");
    }
    let mut meta = json!({"name": *mostly(g, &["data", "Data", "a.b"]), "namespace": "default"});
    if g.chance(1, 8) {
        meta["annotations"] =
            json!({"volume.beta.kubernetes.io/storage-class": *g.pick(&["standard", "fast"])});
    }
    json!({"apiVersion": "v1", "kind": "PersistentVolumeClaim", "metadata": meta, "spec": spec})
}

const AFFINITY: &str = r#"{"required": {"nodeSelectorTerms": [{"matchExpressions": [{"key": "kubernetes.io/hostname", "operator": "In", "values": ["n1"]}]}]}}"#;

fn source(g: &mut Gen) -> (&'static str, Value) {
    match g.below(8) {
        0..=2 => {
            let mut h =
                json!({"path": *mostly(g, &["/var/lib/kubemu/pvc-1", "", "/a/../b", "/", "rel"])});
            maybe(
                g,
                &mut h,
                "type",
                &[json!("DirectoryOrCreate"), json!(""), json!("Bogus")],
            );
            ("hostPath", h)
        }
        3 | 4 => (
            "local",
            json!({"path": *mostly(g, &["/mnt/disk", "", "/x/.."])}),
        ),
        5 => (
            "nfs",
            json!({"server": *mostly(g, &["nfs.local", ""]), "path": *mostly(g, &["/exports", "", "rel"])}),
        ),
        6 => ("flexVolume", json!({"driver": "x/y"})),
        _ => (
            "csi",
            json!({"driver": "csi.example.com", "volumeHandle": "h"}),
        ),
    }
}

fn volume(g: &mut Gen) -> Value {
    let mut spec = json!({
        "accessModes": access_modes(g),
        "capacity": *mostly(g, &[
            json!({"storage": "1Gi"}),
            json!({}),
            json!({"storage": "1Gi", "cpu": "1"}),
            json!({"storage": "0"}),
            json!({"storage": "-1Gi"}),
            json!({"cpu": "1"}),
        ]),
    });
    let n = *mostly(g, &[1, 0, 2]);
    for _ in 0..n {
        let (k, v) = source(g);
        spec[k] = v;
    }
    if spec.get("local").is_some() && g.chance(3, 4) || g.chance(1, 10) {
        spec["nodeAffinity"] = serde_json::from_str(AFFINITY).expect("valid");
    }
    maybe(
        g,
        &mut spec,
        "persistentVolumeReclaimPolicy",
        &[
            json!("Delete"),
            json!("Retain"),
            json!("Recycle"),
            json!("Bogus"),
        ],
    );
    maybe(
        g,
        &mut spec,
        "storageClassName",
        &[json!("standard"), json!("Bad_Class")],
    );
    maybe(
        g,
        &mut spec,
        "volumeMode",
        &[json!("Block"), json!("Bogus")],
    );
    if g.chance(1, 8) {
        spec["claimRef"] = json!({"namespace": "default", "name": "data"});
    }
    let mut meta =
        json!({"name": *mostly(g, &["pv-1", "PV", "pvc-00000000-0000-4000-8000-000000000000"])});
    if g.chance(1, 10) {
        meta["annotations"] = json!({"volume.beta.kubernetes.io/mount-options": "ro"});
    }
    json!({"apiVersion": "v1", "kind": "PersistentVolume", "metadata": meta, "spec": spec})
}

fn storage_class(g: &mut Gen) -> Value {
    let mut sc = json!({
        "apiVersion": "storage.k8s.io/v1", "kind": "StorageClass",
        "metadata": {"name": *mostly(g, &["standard", "Fast", "a.b"])},
        "provisioner": *mostly(g, &["kubemu.dev/dir", "", "Bad Provisioner!", "kubernetes.io/no-provisioner", "Example.COM/x", "a/b/c"]),
    });
    maybe(
        g,
        &mut sc,
        "parameters",
        &[json!({}), json!({"root": "/x"}), json!({"": "x"})],
    );
    maybe(
        g,
        &mut sc,
        "reclaimPolicy",
        &[
            json!("Delete"),
            json!("Retain"),
            json!("Recycle"),
            json!("Bogus"),
        ],
    );
    maybe(
        g,
        &mut sc,
        "volumeBindingMode",
        &[
            json!("Immediate"),
            json!("WaitForFirstConsumer"),
            json!("Bogus"),
        ],
    );
    if g.chance(1, 6) {
        sc["allowVolumeExpansion"] = json!(true);
    }
    if g.chance(1, 6) {
        sc["mountOptions"] = json!(["ro"]);
    }
    sc
}

/// The stored object kubemu would have made of `obj`, maybe as the
/// volume controller left it (bound).
fn stored(r: &kubemu_api_types::ResourceInfo, obj: &Value, g: &mut Gen) -> Value {
    let mut o = obj.clone();
    kubemu_validation::default(r.group, r.kind, &mut o);
    o["metadata"]["uid"] = json!(UID);
    o["metadata"]["creationTimestamp"] = json!("1970-01-01T00:00:01Z");
    o["metadata"]["resourceVersion"] = json!("1");
    kubemu_api::strategy::prepare_for_create(r, &mut o);
    if r.kind != "StorageClass" && g.chance(1, 2) {
        o["status"]["phase"] = json!("Bound");
        if r.kind == "PersistentVolumeClaim" && g.chance(2, 3) {
            o["status"]["capacity"] = json!({"storage": *g.pick(&["1Gi", "2Gi", "500Mi"])});
        }
    }
    o
}

/// A client's update of `old`.
fn mutate(g: &mut Gen, kind: &str, old: &Value) -> Value {
    let mut new = old.clone();
    let rounds = 1 + g.below(2);
    for _ in 0..rounds {
        match kind {
            "PersistentVolumeClaim" => match g.below(8) {
                0 => {
                    new["spec"]["resources"]["requests"]["storage"] =
                        json!(*g.pick(&["2Gi", "500Mi", "1Gi", "100Mi", "3Gi"]))
                }
                1 => new["spec"]["volumeName"] = json!(*g.pick(&["pv-1", "pv-2"])),
                2 => new["spec"]["storageClassName"] = json!(*g.pick(&["standard", "fast", ""])),
                3 => new["spec"]["accessModes"] = json!(["ReadWriteMany"]),
                4 => new["spec"]["volumeMode"] = json!(*g.pick(&["Block", "Filesystem"])),
                5 => {
                    new["metadata"]["annotations"] = json!({"volume.beta.kubernetes.io/storage-class": *g.pick(&["standard", "fast"])})
                }
                6 => new["metadata"]["labels"] = json!({"app": "db"}),
                _ => {
                    if let Some(s) = new["spec"].as_object_mut() {
                        s.remove("storageClassName");
                    }
                }
            },
            "PersistentVolume" => match g.below(7) {
                0 => {
                    if new["spec"]["hostPath"].is_object() {
                        new["spec"]["hostPath"]["path"] = json!("/elsewhere");
                    } else {
                        new["spec"]["nfs"] = json!({"server": "s", "path": "/p"});
                    }
                }
                1 => new["spec"]["volumeMode"] = json!(*g.pick(&["Block", "Filesystem"])),
                2 => {
                    new["spec"]["persistentVolumeReclaimPolicy"] =
                        json!(*g.pick(&["Delete", "Retain"]))
                }
                3 => new["spec"]["capacity"] = json!({"storage": "5Gi"}),
                4 => {
                    new["spec"]["claimRef"] =
                        json!({"namespace": "default", "name": "data", "uid": UID})
                }
                5 => new["spec"]["storageClassName"] = json!("other"),
                _ => new["metadata"]["labels"] = json!({"app": "db"}),
            },
            _ => match g.below(6) {
                0 => new["provisioner"] = json!(*g.pick(&["other.io/x", "kubemu.dev/dir"])),
                1 => new["parameters"] = json!(*g.pick(&[json!({"a": "b"}), json!({})])),
                2 => new["reclaimPolicy"] = json!(*g.pick(&["Retain", "Delete"])),
                3 => {
                    new["volumeBindingMode"] =
                        json!(*g.pick(&["WaitForFirstConsumer", "Immediate"]))
                }
                4 => new["allowVolumeExpansion"] = json!(true),
                _ => new["metadata"]["labels"] = json!({"app": "db"}),
            },
        }
    }
    new
}

/// Upstream appends a Go struct diff to its immutable-spec messages;
/// only the line before it is compared.
fn first_line(causes: Vec<(String, String, String)>) -> Vec<(String, String, String)> {
    let mut v: Vec<_> = causes
        .into_iter()
        .map(|(r, f, m)| {
            let m = m.split('\n').next().unwrap_or("").to_owned();
            (r, f, m)
        })
        .collect();
    v.sort();
    v
}

/// One case: a create, or an update of a stored object.
pub fn storage_case(oracle: &mut Oracle, seed: u64) -> CaseResult {
    let mut g = Gen::new(seed);
    let (group, plural) = *g.pick(&[
        ("", "persistentvolumeclaims"),
        ("", "persistentvolumes"),
        ("storage.k8s.io", "storageclasses"),
    ]);
    let r = kubemu_api_types::resource(group, "v1", plural).expect("served");
    let obj = match r.kind {
        "PersistentVolumeClaim" => claim(&mut g),
        "PersistentVolume" => volume(&mut g),
        _ => storage_class(&mut g),
    };
    let update = g.chance(1, 2);
    let (sent, old, theirs, ours) = if update {
        let old = stored(r, &obj, &mut g);
        let new = mutate(&mut g, r.kind, &old);
        let theirs = match oracle.call("validate", json!({"object": new, "old": old}))? {
            Ok(v) => sorted_causes(&v),
            Err(e) => {
                return Ok(Err(format!(
                    "validate update: oracle error {e}\n  object: {new}\n  old: {old}"
                )));
            }
        };
        let mut ours = new.clone();
        kubemu_validation::default(r.group, r.kind, &mut ours);
        kubemu_api::strategy::prepare_for_update(r, &mut ours, &old, None);
        let causes = kubemu_validation::validate_update(r, &ours, &old);
        (new, Some(old), theirs, causes)
    } else {
        let theirs = match oracle.call("validate", json!({"object": obj}))? {
            Ok(v) => sorted_causes(&v),
            Err(e) => return Ok(Err(format!("validate: oracle error {e}\n  object: {obj}"))),
        };
        let mut o = obj.clone();
        kubemu_validation::default(r.group, r.kind, &mut o);
        o["metadata"]["uid"] = json!(UID);
        kubemu_api::strategy::prepare_for_create(r, &mut o);
        let causes = kubemu_validation::validate(r, &o);
        (obj, None, theirs, causes)
    };
    let theirs = first_line(theirs);
    let ours = first_line(
        ours.into_iter()
            .map(|c| (c.reason.to_owned(), c.field, c.message))
            .collect(),
    );
    Ok(if ours == theirs {
        Ok(!ours.is_empty())
    } else {
        let only = |a: &[(String, String, String)], b: &[(String, String, String)]| {
            a.iter()
                .filter(|x| !b.contains(x))
                .map(|x| format!("\n      {x:?}"))
                .collect::<String>()
        };
        Err(format!(
            "validate {}{} mismatch\n  object: {sent}{}\n  only kubemu:{}\n  only oracle:{}\n  kubemu: {ours:?}\n  oracle: {theirs:?}",
            r.kind,
            if update { " update" } else { "" },
            old.map(|o| format!("\n  old: {o}")).unwrap_or_default(),
            only(&ours, &theirs),
            only(&theirs, &ours)
        ))
    })
}
