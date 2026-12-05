//! The garbage collector: ownerReferences across every stored resource.
//!
//! - **Background**: an object none of whose owners exist any more is
//!   deleted. References to missing owners are dropped while another
//!   owner remains.
//! - **Foreground** (`foregroundDeletion` finalizer on a deleting owner):
//!   its dependents are deleted (in the foreground too); once none
//!   remain, the finalizer is removed and the owner goes.
//! - **Orphan** (`orphan` finalizer): references to the owner are removed
//!   from its dependents, then the finalizer.
//!
//! An owner is identified by UID, as upstream does; a namesake with
//! another UID is not the owner. Custom resources own and are owned as
//! built-in objects are.

use std::collections::{BTreeMap, BTreeSet};

use kubemu_api::object::{self, owner_refs};
use kubemu_api_types::ResourceDescriptor;
use kubemu_env::MonoTime;
use kubemu_store::{EventKind, ObjectKey};
use serde_json::{Value, json};

use crate::{Action, Controller, View, res, stored};

pub const FOREGROUND: &str = "foregroundDeletion";
pub const ORPHAN: &str = "orphan";

/// Which objects take part in collection (those with ownerReferences or
/// being deleted) and, once needed, which UIDs exist. Kept up to date from
/// the store's log, so a round costs the writes since the last one plus the
/// tracked objects, not every object in the cluster (a fork's first settle,
/// or a cluster with thousands of ConfigMaps).
#[derive(Debug, Default)]
pub struct GarbageCollector {
    index: Option<Index>,
}

#[derive(Debug)]
struct Index {
    /// The store's resourceVersion the index reflects.
    rv: u64,
    tracked: BTreeSet<ObjectKey>,
    /// Every object's UID, built the first time an ownerReference does not
    /// lead to its owner by kind, namespace and name.
    uids: Option<BTreeSet<String>>,
}

fn is_tracked(v: &Value) -> bool {
    !owner_refs(v).is_empty() || object::is_deleting(v)
}

fn all_uids(view: View<'_>) -> BTreeSet<String> {
    view.objects()
        .filter_map(|(_, v)| object::uid(v).map(str::to_owned))
        .collect()
}

impl Index {
    fn build(view: View<'_>) -> Self {
        Self {
            rv: view.resource_version(),
            tracked: view
                .objects()
                .filter(|(_, v)| is_tracked(v))
                .map(|(k, _)| k.clone())
                .collect(),
            uids: None,
        }
    }

    /// Brought up to the view's resourceVersion; `false` when the log no
    /// longer reaches back to the index's.
    fn advance(&mut self, view: View<'_>) -> bool {
        let Some(events) = view.events_since(self.rv) else {
            return false;
        };
        for e in events {
            let uid = object::uid(&e.value);
            if e.kind == EventKind::Deleted {
                if let (Some(uids), Some(u)) = (&mut self.uids, uid) {
                    uids.remove(u);
                }
                self.tracked.remove(&e.key);
                continue;
            }
            if let (Some(uids), Some(u)) = (&mut self.uids, uid) {
                uids.insert(u.to_owned());
            }
            if is_tracked(&e.value) {
                self.tracked.insert(e.key);
            } else {
                self.tracked.remove(&e.key);
            }
        }
        self.rv = view.resource_version();
        true
    }
}

fn ref_uid(r: &Value) -> &str {
    r["uid"].as_str().unwrap_or("")
}

fn without_finalizer(obj: &Value, f: &str) -> Value {
    let mut o = obj.clone();
    let fins: Vec<String> = object::finalizers(obj)
        .into_iter()
        .filter(|x| x != f)
        .collect();
    o["metadata"]["finalizers"] = json!(fins);
    o
}

fn with_owner_refs(obj: &Value, refs: Vec<Value>) -> Value {
    let mut o = obj.clone();
    let m = object::meta_mut(&mut o);
    if refs.is_empty() {
        m.remove("ownerReferences");
    } else {
        m.insert("ownerReferences".into(), Value::Array(refs));
    }
    o
}

impl Controller for GarbageCollector {
    fn name(&self) -> &'static str {
        "garbage-collector"
    }

    fn reconcile(&mut self, view: View<'_>, _now: MonoTime) -> Vec<Action> {
        let mut ix = match self.index.take() {
            Some(mut ix) => {
                if ix.advance(view) {
                    ix
                } else {
                    Index::build(view)
                }
            }
            None => Index::build(view),
        };
        fn text(v: &Value) -> &str {
            v.as_str().unwrap_or("")
        }
        // Store resource -> how requests name it: built-in resources, then
        // custom ones by their CRD.
        let mut kinds: BTreeMap<String, ResourceDescriptor<'_>> = BTreeMap::new();
        for r in stored() {
            kinds
                .entry(object::storage_resource(&r.descriptor))
                .or_insert(r.descriptor);
        }
        let crds: Vec<&Value> = view.list(
            res("apiextensions.k8s.io", "customresourcedefinitions"),
            None,
        );
        for crd in crds {
            let s = &crd["spec"];
            let (group, plural) = (text(&s["group"]), text(&s["names"]["plural"]));
            kinds
                .entry(format!("{plural}.{group}"))
                .or_insert(ResourceDescriptor {
                    group,
                    version: "",
                    kind: text(&s["names"]["kind"]),
                    plural,
                    singular: text(&s["names"]["singular"]),
                    namespaced: s["scope"] == "Namespaced",
                    short_names: &[],
                    categories: &[],
                    verbs: &[],
                    subresources: &[],
                });
        }
        let all: Vec<(ResourceDescriptor<'_>, &Value)> = ix
            .tracked
            .iter()
            .filter_map(|k| {
                let v = view.get_key(k)?;
                let mut d = *kinds.get(&k.resource)?;
                if d.version.is_empty() {
                    // A custom resource's stored version: requests name the
                    // version they send.
                    d.version = text(&v["apiVersion"]).rsplit('/').next().unwrap_or("");
                }
                Some((d, v))
            })
            .collect();
        // (group, kind) -> store resource, to find an owner by its key.
        let mut by_kind: BTreeMap<(&str, &str), &str> = BTreeMap::new();
        for (r, d) in &kinds {
            by_kind.entry((d.group, d.kind)).or_insert(r);
        }
        let uids = &mut ix.uids;
        // Whether the owner `o` of `dep` exists: the object its kind,
        // namespace (or none) and name lead to has its UID; failing that,
        // any object has.
        let mut exists = |dep: &Value, o: &Value| {
            let group = text(&o["apiVersion"])
                .rsplit_once('/')
                .map_or("", |(g, _)| g);
            if let Some(r) = by_kind.get(&(group, text(&o["kind"]))) {
                for ns in [object::namespace(dep), ""] {
                    let k = ObjectKey::new(*r, ns, text(&o["name"]));
                    if view.get_key(&k).and_then(object::uid) == Some(ref_uid(o)) {
                        return true;
                    }
                }
            }
            uids.get_or_insert_with(|| all_uids(view))
                .contains(ref_uid(o))
        };
        let actions = collect(&all, &mut exists);
        self.index = Some(ix);
        actions
    }
}

/// What to do about `all`, the objects with ownerReferences or being
/// deleted, given whether an owner reference's object exists.
fn collect(
    all: &[(ResourceDescriptor<'_>, &Value)],
    exists: &mut dyn FnMut(&Value, &Value) -> bool,
) -> Vec<Action> {
    // owner UID -> dependents
    let mut dependents: BTreeMap<&str, Vec<(ResourceDescriptor<'_>, &Value)>> = BTreeMap::new();
    for (r, v) in all {
        for o in owner_refs(v) {
            dependents.entry(ref_uid(o)).or_default().push((*r, v));
        }
    }

    let mut actions = Vec::new();
    let mut touched: BTreeSet<&str> = BTreeSet::new();

    // Owners being deleted with foreground or orphan propagation.
    for (r, owner) in all {
        if !object::is_deleting(owner) {
            continue;
        }
        let fins = object::finalizers(owner);
        let uid = object::uid(owner).unwrap_or("");
        let deps = dependents.get(uid).map_or(&[][..], Vec::as_slice);
        if fins.iter().any(|f| f == ORPHAN) {
            for (dr, d) in deps {
                let keep: Vec<Value> = owner_refs(d)
                    .iter()
                    .filter(|o| ref_uid(o) != uid)
                    .cloned()
                    .collect();
                actions.push(Action::update(dr, &with_owner_refs(d, keep), None));
                touched.extend(object::uid(d));
            }
            if deps.is_empty() {
                actions.push(Action::update(r, &without_finalizer(owner, ORPHAN), None));
            }
        } else if fins.iter().any(|f| f == FOREGROUND) {
            for (dr, d) in deps {
                if !object::is_deleting(d) {
                    actions.push(Action::delete(dr, d, "Foreground", None));
                }
                touched.extend(object::uid(d));
            }
            if deps.is_empty() {
                actions.push(Action::update(
                    r,
                    &without_finalizer(owner, FOREGROUND),
                    None,
                ));
            }
        }
    }

    // Dependents whose owners are gone.
    for (r, v) in all {
        let refs = owner_refs(v);
        if refs.is_empty() || object::uid(v).is_some_and(|u| touched.contains(u)) {
            continue;
        }
        let live: Vec<Value> = refs.iter().filter(|o| exists(v, o)).cloned().collect();
        if live.is_empty() {
            if !object::is_deleting(v) {
                actions.push(Action::delete(r, v, "Background", None));
            }
        } else if live.len() < refs.len() {
            actions.push(Action::update(r, &with_owner_refs(v, live), None));
        }
    }
    actions
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Manager, res};
    use kubemu_api::{Api, HttpRequest};
    use kubemu_env_sim::SimEnv;

    const CMS: &str = "/api/v1/namespaces/default/configmaps";

    fn setup() -> (Api, Manager) {
        let mut api = Api::new(SimEnv::new(1).env);
        api.add_cluster("c");
        (
            api,
            Manager::new(vec![Box::new(GarbageCollector::default())]),
        )
    }

    fn create(api: &mut Api, name: &str, owners: &[&Value]) -> Value {
        let refs: Vec<Value> = owners
            .iter()
            .map(|o| json!({"apiVersion": "v1", "kind": "ConfigMap", "name": object::name(o), "uid": object::uid(o)}))
            .collect();
        let body = json!({"metadata": {"name": name, "ownerReferences": refs}});
        let r = api
            .handle("c", &HttpRequest::new("POST", CMS).json(&body))
            .response();
        assert_eq!(r.status, 201);
        r.value().unwrap()
    }

    fn exists(api: &mut Api, name: &str) -> bool {
        api.handle("c", &HttpRequest::new("GET", &format!("{CMS}/{name}")))
            .status()
            == 200
    }

    fn delete(api: &mut Api, name: &str, policy: &str) {
        let req = HttpRequest::new("DELETE", &format!("{CMS}/{name}"))
            .json(&json!({"propagationPolicy": policy}));
        assert_eq!(api.handle("c", &req).status(), 200);
    }

    #[test]
    fn background() {
        let (mut api, mut m) = setup();
        let a = create(&mut api, "a", &[]);
        let b = create(&mut api, "b", &[]);
        create(&mut api, "child", &[&a]);
        create(&mut api, "shared", &[&a, &b]);
        let mid = create(&mut api, "mid", &[&a]);
        create(&mut api, "grandchild", &[&mid]);
        delete(&mut api, "a", "Background");
        m.settle(&mut api, "c", 10);
        assert!(
            !exists(&mut api, "child")
                && !exists(&mut api, "mid")
                && !exists(&mut api, "grandchild")
        );
        assert!(exists(&mut api, "shared"), "another owner remains");
        let shared = api
            .store()
            .cluster("c")
            .unwrap()
            .get(&object::key(res("", "configmaps"), "default", "shared"))
            .unwrap()
            .value
            .clone();
        assert_eq!(
            owner_refs(&shared).len(),
            1,
            "the dangling reference is dropped"
        );
    }

    #[test]
    fn later_writes_reach_an_existing_index() {
        // The collector indexes the cluster on its first round and then
        // follows the store's log: an owner deleted afterwards, and an
        // ownerReference added by an update, are seen. `late`'s reference
        // names no object, so only its UID leads to the owner.
        let (mut api, mut m) = setup();
        let a = create(&mut api, "a", &[]);
        create(&mut api, "child", &[&a]);
        let late = create(&mut api, "late", &[]);
        m.settle(&mut api, "c", 10);
        assert!(exists(&mut api, "child") && exists(&mut api, "late"));
        let mut late = late;
        late["metadata"]["ownerReferences"] = json!([{"apiVersion": "v1", "kind": "ConfigMap",
            "name": "elsewhere", "uid": object::uid(&a)}]);
        let put = HttpRequest::new("PUT", &format!("{CMS}/late")).json(&late);
        assert_eq!(api.handle("c", &put).status(), 200);
        m.settle(&mut api, "c", 10);
        assert!(exists(&mut api, "late"), "its owner exists");
        delete(&mut api, "a", "Background");
        m.settle(&mut api, "c", 10);
        assert!(!exists(&mut api, "child") && !exists(&mut api, "late"));
    }

    #[test]
    fn custom_resources_own_and_are_owned() {
        // cert-manager's Certificates own their key Secrets and
        // CertificateRequests: a live custom owner keeps them.
        let (mut api, mut m) = setup();
        let crd = json!({"metadata": {"name": "widgets.example.com"}, "spec": {"group": "example.com",
            "names": {"kind": "Widget", "plural": "widgets"}, "scope": "Namespaced",
            "versions": [{"name": "v1", "served": true, "storage": true,
                "schema": {"openAPIV3Schema": {"type": "object", "x-kubernetes-preserve-unknown-fields": true}}}]}});
        let post = |api: &mut Api, path: &str, body: Value| {
            let r = api
                .handle("c", &HttpRequest::new("POST", path).json(&body))
                .response();
            assert_eq!(r.status, 201, "{:?}", r.value());
            r.value().unwrap()
        };
        post(
            &mut api,
            "/apis/apiextensions.k8s.io/v1/customresourcedefinitions",
            crd,
        );
        let widgets = "/apis/example.com/v1/namespaces/default/widgets";
        let w = post(&mut api, widgets, json!({"metadata": {"name": "w"}}));
        let owned_by = |o: &Value, kind: &str| {
            json!([{"apiVersion": o["apiVersion"], "kind": kind,
            "name": object::name(o), "uid": object::uid(o)}])
        };
        post(
            &mut api,
            CMS,
            json!({"metadata": {"name": "key", "ownerReferences": owned_by(&w, "Widget")}}),
        );
        let a = create(&mut api, "a", &[]);
        post(
            &mut api,
            widgets,
            json!({"metadata": {"name": "child", "ownerReferences": owned_by(&a, "ConfigMap")}}),
        );
        m.settle(&mut api, "c", 10);
        assert!(exists(&mut api, "key"), "its custom owner exists");
        let widget = |api: &mut Api, name: &str| {
            api.handle("c", &HttpRequest::new("GET", &format!("{widgets}/{name}")))
                .status()
                == 200
        };
        assert!(widget(&mut api, "child"));
        delete(&mut api, "a", "Background");
        assert_eq!(
            api.handle("c", &HttpRequest::new("DELETE", &format!("{widgets}/w")))
                .status(),
            200
        );
        m.settle(&mut api, "c", 10);
        assert!(
            !widget(&mut api, "child"),
            "a custom dependent goes with its owner"
        );
        assert!(
            !exists(&mut api, "key"),
            "so does a custom owner's dependent"
        );
    }

    #[test]
    fn foreground_waits_for_dependents() {
        let (mut api, mut m) = setup();
        let a = create(&mut api, "a", &[]);
        let c = create(&mut api, "child", &[&a]);
        let mut held = create(&mut api, "held", &[&c]);
        held["metadata"]["finalizers"] = json!(["x.io/hold"]);
        api.handle(
            "c",
            &HttpRequest::new("PUT", &format!("{CMS}/held")).json(&held),
        );
        delete(&mut api, "a", "Foreground");
        m.settle(&mut api, "c", 10);
        assert!(
            exists(&mut api, "a") && exists(&mut api, "child"),
            "blocked by held"
        );
        let mut held = api
            .handle("c", &HttpRequest::new("GET", &format!("{CMS}/held")))
            .response()
            .value()
            .unwrap();
        held["metadata"]["finalizers"] = json!([]);
        api.handle(
            "c",
            &HttpRequest::new("PUT", &format!("{CMS}/held")).json(&held),
        );
        m.settle(&mut api, "c", 10);
        assert!(!exists(&mut api, "a") && !exists(&mut api, "child") && !exists(&mut api, "held"));
    }

    #[test]
    fn orphan_keeps_dependents() {
        let (mut api, mut m) = setup();
        let a = create(&mut api, "a", &[]);
        create(&mut api, "child", &[&a]);
        delete(&mut api, "a", "Orphan");
        m.settle(&mut api, "c", 10);
        assert!(!exists(&mut api, "a"));
        assert!(exists(&mut api, "child"));
    }
}
