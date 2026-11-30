use super::*;
use serde_json::json;

fn class(name: &str, controller: &str, default: bool, created: &str) -> Value {
    let mut c = json!({
        "metadata": {"name": name, "creationTimestamp": created},
        "spec": {"controller": controller},
    });
    if default {
        c["metadata"]["annotations"] = json!({DEFAULT_CLASS_ANNOTATION: "true"});
    }
    c
}

fn ing(ns: &str, name: &str, created: &str, spec: Value) -> Value {
    json!({
        "metadata": {"namespace": ns, "name": name, "creationTimestamp": created},
        "spec": spec,
    })
}

fn svc(ns: &str, name: &str, ports: Value) -> Value {
    json!({"metadata": {"namespace": ns, "name": name}, "spec": {"type": "ClusterIP", "ports": ports}})
}

fn slice(ns: &str, svc: &str, ports: Value, ips: &[&str]) -> Value {
    let eps: Vec<Value> = ips
        .iter()
        .map(|ip| json!({"addresses": [ip], "conditions": {"ready": true}}))
        .collect();
    json!({
        "metadata": {"namespace": ns, "name": format!("{svc}-x"),
                     "labels": {"kubernetes.io/service-name": svc}},
        "addressType": "IPv4", "ports": ports, "endpoints": eps,
    })
}

fn path(p: &str, t: &str, svc: &str, port: u16) -> Value {
    json!({"path": p, "pathType": t, "backend": {"service": {"name": svc, "port": {"number": port}}}})
}

fn rule(host: Option<&str>, paths: Vec<Value>) -> Value {
    let mut r = json!({"http": {"paths": paths}});
    if let Some(h) = host {
        r["host"] = json!(h);
    }
    r
}

/// The Service a request is routed to, or `None` for a 404.
fn to(t: &Table, host: &str, p: &str) -> Option<String> {
    t.route(&normalize_host(host), p)
        .map(|b| b.service().unwrap_or("unavailable").to_owned())
}

fn ours() -> Value {
    class("kubemu", CONTROLLER, true, "2026-01-01T00:00:00Z")
}

/// One Service per name with port 80, so routes are told apart by name.
fn table(ings: &[Value], names: &[&str]) -> Table {
    let c = ours();
    let svcs: Vec<Value> = names
        .iter()
        .map(|n| svc("d", n, json!([{"port": 80, "protocol": "TCP"}])))
        .collect();
    Table::build(&Objects {
        ingresses: ings.iter().collect(),
        classes: vec![&c],
        services: svcs.iter().collect(),
        ..Objects::default()
    })
}

#[test]
fn prefix_matches_whole_elements_and_longest_path_wins() {
    let i = ing(
        "d",
        "i",
        "2026-01-02T00:00:00Z",
        json!({"rules": [rule(None, vec![
            path("/", "Prefix", "root", 80),
            path("/foo/", "Prefix", "foo", 80),
            path("/foo/bar", "ImplementationSpecific", "bar", 80),
            path("/foo", "Exact", "exact", 80),
        ])]}),
    );
    let t = table(&[i], &["root", "foo", "bar", "exact"]);
    let r = |p| to(&t, "any.example", p).unwrap();
    // Exact beats the equally long Prefix `/foo/` (trailing slash dropped).
    assert_eq!(r("/foo"), "d/exact:80");
    assert_eq!(r("/foo/"), "d/foo:80");
    assert_eq!(r("/foo/baz"), "d/foo:80");
    // Element-wise: `/foobar` is not under `/foo`.
    assert_eq!(r("/foobar"), "d/root:80");
    assert_eq!(r("/foo/bar/x"), "d/bar:80");
    assert_eq!(r("/foo/barx"), "d/foo:80");
    assert_eq!(r(""), "d/root:80");
}

#[test]
fn hosts_exact_then_one_label_wildcard_then_hostless_without_fallback() {
    let i = ing(
        "d",
        "i",
        "2026-01-02T00:00:00Z",
        json!({
            "defaultBackend": {"service": {"name": "def", "port": {"number": 80}}},
            "rules": [
                rule(Some("a.example"), vec![path("/api", "Prefix", "exact", 80)]),
                rule(Some("*.example"), vec![path("/", "Prefix", "wild", 80)]),
                rule(None, vec![path("/", "Prefix", "any", 80)]),
            ],
        }),
    );
    let t = table(&[i], &["exact", "wild", "any", "def"]);
    assert_eq!(to(&t, "A.Example:8080", "/api/v1").unwrap(), "d/exact:80");
    // The host matched but its paths did not: the default backend, not
    // the wildcard or host-less rules.
    assert_eq!(to(&t, "a.example", "/other").unwrap(), "d/def:80");
    assert_eq!(to(&t, "b.example", "/").unwrap(), "d/wild:80");
    // A wildcard covers exactly one label.
    assert_eq!(to(&t, "x.b.example", "/").unwrap(), "d/any:80");
    assert_eq!(to(&t, "example", "/").unwrap(), "d/any:80");
}

#[test]
fn no_rule_and_no_default_backend_is_no_route() {
    let i = ing(
        "d",
        "i",
        "2026-01-02T00:00:00Z",
        json!({"rules": [rule(Some("a.example"), vec![path("/x", "Exact", "s", 80)])]}),
    );
    let t = table(&[i], &["s"]);
    assert_eq!(to(&t, "a.example", "/x").unwrap(), "d/s:80");
    assert_eq!(to(&t, "a.example", "/x/"), None);
    assert_eq!(to(&t, "b.example", "/x"), None);
}

#[test]
fn oldest_ingress_wins_conflicts_regardless_of_input_order() {
    let newer = ing(
        "a",
        "newer",
        "2026-01-03T00:00:00Z",
        json!({
            "defaultBackend": {"service": {"name": "new", "port": {"number": 80}}},
            "rules": [rule(Some("h"), vec![path("/p", "Prefix", "new", 80), path("/only-new", "Prefix", "new", 80)])],
        }),
    );
    let older = ing(
        "z",
        "older",
        "2026-01-02T00:00:00Z",
        json!({
            "defaultBackend": {"service": {"name": "old", "port": {"number": 80}}},
            "rules": [rule(Some("h"), vec![path("/p", "Prefix", "old", 80)])],
        }),
    );
    let c = ours();
    // Services in both namespaces.
    let svcs: Vec<Value> = [("a", "new"), ("z", "old")]
        .iter()
        .map(|(ns, n)| svc(ns, n, json!([{"port": 80}])))
        .collect();
    let t = Table::build(&Objects {
        ingresses: vec![&newer, &older],
        classes: vec![&c],
        services: svcs.iter().collect(),
        ..Objects::default()
    });
    assert_eq!(to(&t, "h", "/p/q").unwrap(), "z/old:80");
    assert_eq!(t.rule("h", "/p").unwrap().backend.ingress, "z/older");
    // Rules that do not conflict merge.
    assert_eq!(to(&t, "h", "/only-new").unwrap(), "a/new:80");
    assert_eq!(to(&t, "other", "/").unwrap(), "z/old:80");
}

#[test]
fn stands_aside_for_classes_it_does_not_own() {
    let nginx = class(
        "nginx",
        "k8s.io/ingress-nginx",
        false,
        "2026-01-01T00:00:00Z",
    );
    let spec = |c: Option<&str>| {
        let mut s = json!({"rules": [rule(Some("h"), vec![path("/", "Prefix", "s", 80)])]});
        if let Some(c) = c {
            s["ingressClassName"] = json!(c);
        }
        s
    };
    let named_ours = ing("d", "a", "t1", spec(Some("kubemu")));
    let named_nginx = ing("d", "b", "t1", spec(Some("nginx")));
    let classless = ing("d", "c", "t1", spec(None));
    let mut annotated = ing("d", "e", "t1", spec(None));
    annotated["metadata"]["annotations"] = json!({CLASS_ANNOTATION: "nginx"});
    let unknown = ing("d", "f", "t1", spec(Some("missing")));
    let all = [&named_ours, &named_nginx, &classless, &annotated, &unknown];
    let owned = |classes: &[&Value]| -> Vec<&str> {
        all.iter()
            .filter(|i| owns(i, classes))
            .map(|i| i["metadata"]["name"].as_str().unwrap())
            .collect()
    };
    let k = ours();
    assert_eq!(owned(&[&k, &nginx]), ["a", "c"]);
    // ingress-nginx made the default (newer, both marked): class-less goes to it.
    let nginx_default = class(
        "nginx",
        "k8s.io/ingress-nginx",
        true,
        "2026-02-01T00:00:00Z",
    );
    assert_eq!(owned(&[&k, &nginx_default]), ["a"]);
    // No default class at all.
    let plain = class("kubemu", CONTROLLER, false, "2026-01-01T00:00:00Z");
    assert_eq!(owned(&[&plain]), ["a"]);
    let t = Table::build(&Objects {
        ingresses: all.to_vec(),
        classes: vec![&k, &nginx],
        ..Objects::default()
    });
    let names: Vec<&str> = t.owned.iter().map(|(_, n)| n.as_str()).collect();
    assert_eq!(names, ["a", "c"]);
}

#[test]
fn backends_resolve_named_ports_to_ready_endpoints() {
    let i = ing(
        "d",
        "i",
        "t",
        json!({"rules": [rule(None, vec![
            json!({"path": "/named", "pathType": "Prefix",
                   "backend": {"service": {"name": "web", "port": {"name": "http"}}}}),
            path("/num", "Prefix", "web", 9090),
            path("/noport", "Prefix", "web", 81),
            path("/nosvc", "Prefix", "gone", 80),
            json!({"path": "/res", "pathType": "Prefix",
                   "backend": {"resource": {"kind": "Bucket", "name": "b"}}}),
        ])]}),
    );
    let web = svc(
        "d",
        "web",
        json!([{"name": "http", "port": 80, "protocol": "TCP"}, {"name": "metrics", "port": 9090}]),
    );
    let sl = slice(
        "d",
        "web",
        json!([{"name": "http", "port": 8080, "protocol": "TCP"}, {"name": "metrics", "port": 9091}]),
        &["10.64.0.7", "10.64.0.5"],
    );
    let c = ours();
    let t = Table::build(&Objects {
        ingresses: vec![&i],
        classes: vec![&c],
        services: vec![&web],
        slices: vec![&sl],
        ..Objects::default()
    });
    let target = |p: &str| t.route("h", p).unwrap().target.clone();
    let sa = |s: &str| s.parse::<SocketAddrV4>().unwrap();
    assert_eq!(
        target("/named"),
        Target::Service {
            service: "d/web:http".into(),
            endpoints: vec![sa("10.64.0.5:8080"), sa("10.64.0.7:8080")],
        }
    );
    assert_eq!(
        target("/num"),
        Target::Service {
            service: "d/web:metrics".into(),
            endpoints: vec![sa("10.64.0.5:9091"), sa("10.64.0.7:9091")],
        }
    );
    for p in ["/noport", "/nosvc", "/res"] {
        assert!(matches!(target(p), Target::Unavailable { .. }), "{p}");
    }
    assert_eq!(t.warnings.len(), 3, "{:?}", t.warnings);
}

fn b64(data: &[u8]) -> String {
    const A: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for c in data.chunks(3) {
        let n = (c[0] as u32) << 16
            | (*c.get(1).unwrap_or(&0) as u32) << 8
            | *c.get(2).unwrap_or(&0) as u32;
        for i in 0..4 {
            if i <= c.len() {
                out.push(A[(n >> (18 - 6 * i) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

fn tls_secret(name: &str, rv: &str, cert: &str) -> Value {
    json!({
        "metadata": {"namespace": "d", "name": name, "uid": format!("u-{name}"), "resourceVersion": rv},
        "type": "kubernetes.io/tls",
        "data": {
            "tls.crt": b64(format!("-----BEGIN CERTIFICATE-----\n{cert}\n").as_bytes()),
            "tls.key": b64(b"-----BEGIN PRIVATE KEY-----\nk\n"),
        },
    })
}

#[test]
fn certificates_by_exact_name_then_wildcard_then_default() {
    let i = ing(
        "d",
        "i",
        "t",
        json!({
            "rules": [rule(Some("a.example"), vec![path("/", "Prefix", "s", 80)])],
            "tls": [
                {"hosts": ["a.example"], "secretName": "exact"},
                {"hosts": ["*.example"], "secretName": "wild"},
                {"secretName": "default"},
                {"hosts": ["missing.other"], "secretName": "nope"},
                {"hosts": ["bad.example"], "secretName": "bad"},
            ],
        }),
    );
    let secrets = [
        tls_secret("exact", "1", "E"),
        tls_secret("wild", "2", "W"),
        tls_secret("default", "3", "D"),
        json!({"metadata": {"namespace": "d", "name": "bad"}, "data": {"tls.crt": "!!"}}),
    ];
    let c = ours();
    let t = Table::build(&Objects {
        ingresses: vec![&i],
        classes: vec![&c],
        secrets: secrets.iter().collect(),
        ..Objects::default()
    });
    let pick = |sni: Option<&str>| t.certificate(sni).map(|c| c.secret.as_str());
    assert_eq!(pick(Some("a.example")), Some("d/exact"));
    assert_eq!(pick(Some("b.example")), Some("d/wild"));
    assert_eq!(pick(Some("x.b.example")), Some("d/default"));
    assert_eq!(pick(Some("missing.other")), Some("d/default"));
    assert_eq!(pick(None), Some("d/default"));
    let c = t.certificate(Some("a.example")).unwrap();
    assert_eq!(c.version, "u-exact/1");
    assert_eq!(c.cert_pem, b"-----BEGIN CERTIFICATE-----\nE\n");
    let w: Vec<&String> = t.warnings.iter().filter(|w| w.contains("TLS")).collect();
    assert_eq!(w.len(), 2, "{w:?}");
}

#[test]
fn deleting_ingresses_and_services_route_nowhere() {
    let mut i = ing(
        "d",
        "i",
        "t",
        json!({"rules": [rule(None, vec![path("/", "Prefix", "s", 80)])]}),
    );
    let t = table(std::slice::from_ref(&i), &["s"]);
    assert_eq!(to(&t, "h", "/").unwrap(), "d/s:80");
    i["metadata"]["deletionTimestamp"] = json!("2026-01-01T00:00:00Z");
    let t = table(&[i], &["s"]);
    assert_eq!(to(&t, "h", "/"), None);
    assert!(t.owned.is_empty());
}

mod prop {
    use super::*;
    use proptest::prelude::*;
    use proptest::test_runner::RngSeed;

    proptest! {
        #![proptest_config(ProptestConfig {
            cases: 512,
            rng_seed: RngSeed::Fixed(0x0069_6e67_7265_7373),
            failure_persistence: None,
            ..ProptestConfig::default()
        })]

        #[test]
        fn base64_round_trips(data in proptest::collection::vec(any::<u8>(), 0..64)) {
            prop_assert_eq!(base64_decode(&b64(&data)), Some(data));
        }
    }
}
