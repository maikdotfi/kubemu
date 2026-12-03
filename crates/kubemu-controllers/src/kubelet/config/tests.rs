use super::*;
use kubemu_api::{Api, HttpRequest};
use kubemu_env_sim::SimEnv;

/// A cluster with a ConfigMap `cfg` (data `a`, `b`, binaryData `bin`) and
/// a Secret `sec` (`password`) in `default`.
fn api() -> Api {
    let sim = SimEnv::new(1);
    let mut api = Api::new(sim.env.clone());
    api.add_cluster("c");
    for (path, body) in [
        (
            "/api/v1/namespaces/default/configmaps",
            json!({"metadata": {"name": "cfg"}, "data": {"a": "1", "b": "two"},
                   "binaryData": {"bin": "AAE="}}),
        ),
        (
            "/api/v1/namespaces/default/secrets",
            json!({"metadata": {"name": "sec"}, "stringData": {"password": "hunter2"}}),
        ),
    ] {
        let s = api
            .handle("c", &HttpRequest::new("POST", path).json(&body))
            .status();
        assert_eq!(s, 201, "{path}");
    }
    api
}

fn pod(spec: Value) -> Value {
    json!({"metadata": {"name": "p", "namespace": "default", "uid": "u-1",
            "labels": {"app": "web", "tier": "a\"b"}},
           "spec": spec})
}

fn with_cx<R>(api: &Api, pod: &Value, f: impl FnOnce(&PodContext<'_>) -> R) -> R {
    let alloc = json!({"cpu": "8", "memory": "16Gi", "ephemeral-storage": "100Gi"});
    let cs = api.store().cluster("c").unwrap();
    let cx = PodContext {
        view: View::new(cs),
        pod,
        pod_ip: Some("10.64.0.5".into()),
        host_ip: Some("10.64.0.1".into()),
        allocatable: &alloc,
    };
    f(&cx)
}

fn env(api: &Api, c: Value) -> Result<Vec<(String, String)>, String> {
    let p = pod(json!({"nodeName": "n1", "serviceAccountName": "sa", "containers": [c.clone()]}));
    with_cx(api, &p, |cx| container_env(cx, &c))
}

#[test]
fn expansion_follows_upstream() {
    let vars = |n: &str| (n == "A").then(|| "x".to_owned());
    for (input, want) in [
        ("$(A)", "x"),
        ("$$(A)", "$(A)"),
        ("$(B)", "$(B)"),
        ("a$(A", "a$(A"),
        ("$A", "$A"),
        ("tail$", "tail$"),
        ("$(A)$(A)-$$", "xx-$"),
        ("é$(A)ü", "éxü"),
    ] {
        assert_eq!(expand(input, &vars), want, "{input}");
    }
}

#[test]
fn env_resolves_refs_in_upstream_order() {
    let api = api();
    let c = json!({"name": "c", "image": "i",
    "resources": {"limits": {"memory": "64Mi"}, "requests": {"cpu": "250m"}},
    "envFrom": [{"configMapRef": {"name": "cfg"}, "prefix": "CM_"},
                {"secretRef": {"name": "sec"}}],
    "env": [
        {"name": "CM_a", "value": "override-$(CM_b)"},
        {"name": "LATER", "value": "$(EARLIER)"},
        {"name": "EARLIER", "value": "e"},
        {"name": "KEY", "valueFrom": {"configMapKeyRef": {"name": "cfg", "key": "b"}}},
        {"name": "PW", "valueFrom": {"secretKeyRef": {"name": "sec", "key": "password"}}},
        {"name": "NOEXPAND", "valueFrom": {"configMapKeyRef": {"name": "cfg", "key": "a"}}},
        {"name": "NAME", "valueFrom": {"fieldRef": {"fieldPath": "metadata.name"}}},
        {"name": "IP", "valueFrom": {"fieldRef": {"fieldPath": "status.podIP"}}},
        {"name": "NODE", "valueFrom": {"fieldRef": {"fieldPath": "spec.nodeName"}}},
        {"name": "SA", "valueFrom": {"fieldRef": {"fieldPath": "spec.serviceAccountName"}}},
        {"name": "LABELS", "valueFrom": {"fieldRef": {"fieldPath": "metadata.labels"}}},
        {"name": "APP", "valueFrom": {"fieldRef": {"fieldPath": "metadata.labels['app']"}}},
        {"name": "MEM", "valueFrom": {"resourceFieldRef": {"resource": "limits.memory", "divisor": "1Mi"}}},
        {"name": "CPU_REQ", "valueFrom": {"resourceFieldRef": {"resource": "requests.cpu"}}},
        {"name": "CPU_LIM", "valueFrom": {"resourceFieldRef": {"resource": "limits.cpu", "divisor": "1m"}}},
        {"name": "OPT", "valueFrom": {"configMapKeyRef": {"name": "nope", "key": "k", "optional": true}}},
        {"name": "OPTKEY", "valueFrom": {"secretKeyRef": {"name": "sec", "key": "k", "optional": true}}},
        // The kubernetes Service's variables expand, and the container's own win.
        {"name": "API", "value": "https://$(KUBERNETES_SERVICE_HOST):$(KUBERNETES_SERVICE_PORT_HTTPS)"},
        {"name": "KUBERNETES_SERVICE_PORT", "value": "8443"},
    ]});
    let got: BTreeMap<String, String> = env(&api, c).unwrap().into_iter().collect();
    let want = [
        ("CM_a", "override-two"),
        ("CM_b", "two"),
        // A ConfigMap's binaryData is not env.
        ("password", "hunter2"),
        // Only earlier entries expand.
        ("LATER", "$(EARLIER)"),
        ("EARLIER", "e"),
        ("KEY", "two"),
        ("PW", "hunter2"),
        ("NOEXPAND", "1"),
        ("NAME", "p"),
        ("IP", "10.64.0.5"),
        ("NODE", "n1"),
        ("SA", "sa"),
        ("LABELS", "app=\"web\"\ntier=\"a\\\"b\""),
        ("APP", "web"),
        ("MEM", "64"),
        // 250m rounds up to 1 CPU; the cpu limit defaults to allocatable.
        ("CPU_REQ", "1"),
        ("CPU_LIM", "8000"),
        ("API", "https://10.128.0.1:443"),
        // As upstream's envvars.FromServices, whatever enableServiceLinks says.
        ("KUBERNETES_SERVICE_HOST", "10.128.0.1"),
        ("KUBERNETES_SERVICE_PORT", "8443"),
        ("KUBERNETES_SERVICE_PORT_HTTPS", "443"),
        ("KUBERNETES_PORT", "tcp://10.128.0.1:443"),
        ("KUBERNETES_PORT_443_TCP", "tcp://10.128.0.1:443"),
        ("KUBERNETES_PORT_443_TCP_PROTO", "tcp"),
        ("KUBERNETES_PORT_443_TCP_PORT", "443"),
        ("KUBERNETES_PORT_443_TCP_ADDR", "10.128.0.1"),
    ];
    let want: BTreeMap<String, String> = want
        .iter()
        .map(|(k, v)| ((*k).into(), (*v).into()))
        .collect();
    assert_eq!(got, want);
}

#[test]
fn missing_refs_give_upstreams_errors() {
    let api = api();
    let one = |e: Value| env(&api, json!({"name": "c", "env": [e]})).unwrap_err();
    assert_eq!(
        one(json!({"name": "X", "valueFrom": {"configMapKeyRef": {"name": "nope", "key": "k"}}})),
        "configmap \"nope\" not found"
    );
    assert_eq!(
        one(json!({"name": "X", "valueFrom": {"secretKeyRef": {"name": "nope", "key": "k"}}})),
        "secret \"nope\" not found"
    );
    assert_eq!(
        one(json!({"name": "X", "valueFrom": {"configMapKeyRef": {"name": "cfg", "key": "k"}}})),
        "couldn't find key k in ConfigMap default/cfg"
    );
    // binaryData does not satisfy a key ref.
    assert_eq!(
        one(json!({"name": "X", "valueFrom": {"configMapKeyRef": {"name": "cfg", "key": "bin"}}})),
        "couldn't find key bin in ConfigMap default/cfg"
    );
    assert_eq!(
        one(json!({"name": "X", "valueFrom": {"secretKeyRef": {"name": "sec", "key": "k"}}})),
        "couldn't find key k in Secret default/sec"
    );
    assert_eq!(
        one(json!({"name": "X", "valueFrom": {"fieldRef": {"fieldPath": "spec.hostname"}}})),
        "unsupported fieldPath: spec.hostname"
    );
    let e = env(
        &api,
        json!({"name": "c", "envFrom": [{"secretRef": {"name": "gone"}}]}),
    );
    assert_eq!(e.unwrap_err(), "secret \"gone\" not found");
}

#[test]
fn resolved_containers_are_literal() {
    let api = api();
    let c = json!({"name": "c", "command": ["sh", "-c", "echo $(KEY) $$(KEY) $(NONE)"],
        "args": ["$(KEY)"],
        "envFrom": [{"configMapRef": {"name": "cfg"}}],
        "env": [{"name": "KEY", "valueFrom": {"configMapKeyRef": {"name": "cfg", "key": "a"}}}]});
    let p = pod(json!({"containers": [c.clone()]}));
    let r = with_cx(&api, &p, |cx| resolve_container(cx, &c)).unwrap();
    assert!(r.get("envFrom").is_none());
    let mut r = r;
    r["env"] = json!(
        r["env"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|e| { !e["name"].as_str().unwrap().starts_with("KUBERNETES_") })
            .collect::<Vec<_>>()
    );
    assert_eq!(
        r["env"],
        json!([{"name": "KEY", "value": "1"}, {"name": "a", "value": "1"}, {"name": "b", "value": "two"}])
    );
    assert_eq!(r["command"], json!(["sh", "-c", "echo 1 $(KEY) $(NONE)"]));
    assert_eq!(r["args"], json!(["1"]));
}

fn files(api: &Api, p: &Value, v: &Value) -> Result<VolumeFiles, String> {
    with_cx(api, p, |cx| {
        volume_files(cx, v, &mut |(aud, exp)| Ok(format!("tok:{aud}:{exp}")))
    })
}

fn listing(f: &VolumeFiles) -> Vec<(String, Vec<u8>, u32)> {
    f.files
        .iter()
        .map(|(k, v)| (k.clone(), v.data.clone(), v.mode))
        .collect()
}

#[test]
fn volumes_follow_items_and_modes() {
    let api = api();
    let p = pod(json!({"containers": []}));
    // Every key, binaryData included, with the default mode.
    let v = json!({"name": "v", "configMap": {"name": "cfg"}});
    assert_eq!(
        listing(&files(&api, &p, &v).unwrap()),
        [
            ("a".into(), b"1".to_vec(), 0o644),
            ("b".into(), b"two".to_vec(), 0o644),
            ("bin".into(), vec![0, 1], 0o644),
        ]
    );
    // Items pick and rename keys; per-item mode beats defaultMode.
    let v = json!({"name": "v", "secret": {"secretName": "sec", "defaultMode": 0o400,
        "items": [{"key": "password", "path": "db/pw", "mode": 0o440}]}});
    assert_eq!(
        listing(&files(&api, &p, &v).unwrap()),
        [("db/pw".into(), b"hunter2".to_vec(), 0o440)]
    );
    let v =
        json!({"name": "v", "secret": {"secretName": "sec", "items": [{"key": "k", "path": "k"}]}});
    assert_eq!(
        files(&api, &p, &v).unwrap_err(),
        "MountVolume.SetUp failed for volume \"v\" : references non-existent secret key: k"
    );
    let v = json!({"name": "v", "configMap": {"name": "nope", "optional": true}});
    assert!(files(&api, &p, &v).unwrap().files.is_empty());
    let v = json!({"name": "v", "configMap": {"name": "nope"}});
    assert_eq!(
        files(&api, &p, &v).unwrap_err(),
        "MountVolume.SetUp failed for volume \"v\" : configmap \"nope\" not found"
    );
    let v =
        json!({"name": "v", "configMap": {"name": "cfg", "items": [{"key": "a", "path": "../x"}]}});
    assert!(
        files(&api, &p, &v)
            .unwrap_err()
            .contains("must not contain '..'")
    );
}

#[test]
fn projected_volumes_merge_sources() {
    let api = api();
    let mut p = pod(json!({"containers": []}));
    let v = json!({"name": "kube-api-access-x", "projected": {"defaultMode": 0o644, "sources": [
        {"serviceAccountToken": {"path": "token", "expirationSeconds": 3607}},
        {"configMap": {"name": "cfg", "items": [{"key": "a", "path": "ca.crt"}]}},
        {"downwardAPI": {"items": [{"path": "namespace",
            "fieldRef": {"apiVersion": "v1", "fieldPath": "metadata.namespace"}}]}},
    ]}});
    assert_eq!(
        listing(&files(&api, &p, &v).unwrap()),
        [
            ("ca.crt".into(), b"1".to_vec(), 0o644),
            ("namespace".into(), b"default".to_vec(), 0o644),
            ("token".into(), b"tok::3607".to_vec(), 0o644),
        ]
    );
    // An fsGroup makes the token 0600, then group-readable like the rest.
    p["spec"]["securityContext"] = json!({"fsGroup": 2000});
    let f = files(&api, &p, &v).unwrap();
    assert_eq!(f.fs_group, Some(2000));
    assert_eq!(f.files["token"].mode, 0o640);
    assert_eq!(f.files["namespace"].mode, 0o644);
    // Errors of all sources are reported together.
    let v = json!({"name": "v", "projected": {"sources": [
        {"secret": {"name": "a"}}, {"configMap": {"name": "b"}},
    ]}});
    assert_eq!(
        files(&api, &p, &v).unwrap_err(),
        "MountVolume.SetUp failed for volume \"v\" : [secret \"a\" not found, configmap \"b\" not found]"
    );
}

#[test]
fn downward_api_volume_fields() {
    let api = api();
    let p =
        pod(json!({"containers": [{"name": "c", "resources": {"requests": {"memory": "1Gi"}}}]}));
    let v = json!({"name": "v", "downwardAPI": {"items": [
        {"path": "labels", "fieldRef": {"fieldPath": "metadata.labels"}},
        {"path": "mem", "resourceFieldRef": {"containerName": "c", "resource": "requests.memory", "divisor": "1Mi"}},
        {"path": "memlim", "resourceFieldRef": {"containerName": "c", "resource": "limits.memory", "divisor": "1Gi"}},
    ]}});
    let f = files(&api, &p, &v).unwrap();
    assert_eq!(f.files["labels"].data, b"app=\"web\"\ntier=\"a\\\"b\"");
    assert_eq!(f.files["mem"].data, b"1024");
    assert_eq!(f.files["memlim"].data, b"16");
}
