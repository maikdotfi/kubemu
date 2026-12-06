//! Validation of Ingresses, IngressClasses and NetworkPolicies against
//! the oracle's `validate` op: creates, updates and Ingress `/status`
//! updates, valid unless the dice say otherwise, with the mistakes people
//! make writing them (hosts, wildcards, paths, path types, backends, class
//! controllers; selectors, peers, ports, CIDRs and policy types).

use serde_json::{Value, json};

use crate::validation::{mostly, sorted_causes};
use crate::{CaseResult, Gen, Oracle};

const UID: &str = "00000000-0000-4000-8000-000000000000";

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

const HOSTS: &[&str] = &[
    "web.example.com",
    "",
    "*.example.com",
    "Web.Example.com",
    "10.0.0.1",
    "010.0.0.1",
    "::1",
    "foo.*.com",
    "*",
    "*.",
    "a_b.example.com",
    "example.com.",
    "web.example.com:8080",
];

fn backend(g: &mut Gen) -> Value {
    match g.below(12) {
        0 => json!({}),
        1 => json!({"resource": {"apiGroup": *mostly(g, &["k8s.example.com", "Bad_Group"]),
                                  "kind": *mostly(g, &["StorageBucket", "", "a/b", ".."]),
                                  "name": *mostly(g, &["static", "", "a%b", "."])}}),
        2 => json!({"resource": {"kind": "X", "name": "y"},
                    "service": {"name": "web", "port": {"number": 80}}}),
        _ => {
            let mut port = json!({});
            match g.below(8) {
                0 => {}
                1 => port = json!({"name": "http", "number": 80}),
                2 | 3 => {
                    port["name"] =
                        json!(*g.pick(&["http", "HTTP", "a--b", "-x", "toolongportname1", "8080"]))
                }
                _ => port["number"] = json!(*mostly(g, &[80, 0, 70000, -1, 8080])),
            }
            let mut s = json!({"port": port});
            let name = *mostly(g, &["web", "", "1web", "Web", "a.b", "web_1"]);
            if !name.is_empty() || g.chance(1, 2) {
                s["name"] = json!(name);
            }
            json!({"service": s})
        }
    }
}

fn http_path(g: &mut Gen) -> Value {
    let mut p = json!({"backend": backend(g)});
    let path = *mostly(
        g,
        &[
            "/", "", "api", "/a//b", "/a/./b", "/a/../b", "/a%2fb", "/a%2Fb", "/a/..", "/a/.",
            "/api/v1", "/*",
        ],
    );
    if !path.is_empty() || g.chance(1, 2) {
        p["path"] = json!(path);
    }
    if !g.chance(1, 8) {
        p["pathType"] = json!(*mostly(
            g,
            &[
                "Prefix",
                "Exact",
                "ImplementationSpecific",
                "",
                "prefix",
                "Regex"
            ]
        ));
    }
    p
}

fn ingress(g: &mut Gen) -> Value {
    let mut spec = json!({});
    let rules = if g.chance(1, 10) { 0 } else { 1 + g.below(2) };
    let mut list = Vec::new();
    for _ in 0..rules {
        let mut r = json!({});
        let host = *mostly(g, HOSTS);
        if !host.is_empty() || g.chance(1, 2) {
            r["host"] = json!(host);
        }
        match g.below(10) {
            0 => {}
            1 => r["http"] = json!({}),
            2 => r["http"] = json!({"paths": []}),
            _ => {
                let n = 1 + g.below(2);
                r["http"] = json!({"paths": (0..n).map(|_| http_path(g)).collect::<Vec<_>>()});
            }
        }
        list.push(r);
    }
    if !list.is_empty() || g.chance(1, 3) {
        spec["rules"] = Value::Array(list);
    }
    if g.chance(1, 4) {
        spec["defaultBackend"] = backend(g);
    }
    if g.chance(1, 4) {
        let hosts: Vec<&str> = (0..g.below(3)).map(|_| *mostly(g, HOSTS)).collect();
        let mut tls = json!({"hosts": hosts});
        let secret = *mostly(g, &["web-tls", "", "Web_TLS", "a.b"]);
        if !secret.is_empty() || g.chance(1, 2) {
            tls["secretName"] = json!(secret);
        }
        spec["tls"] = json!([tls]);
    }
    maybe(
        g,
        &mut spec,
        "ingressClassName",
        &[
            json!("kubemu"),
            json!("nginx"),
            json!("Bad_Class"),
            json!(""),
        ],
    );
    let mut meta =
        json!({"name": *mostly(g, &["web", "Web", "a.b", "a_b"]), "namespace": "default"});
    if g.chance(1, 6) {
        meta["annotations"] =
            json!({"kubernetes.io/ingress.class": *g.pick(&["kubemu", "nginx", ""])});
    }
    json!({"apiVersion": "networking.k8s.io/v1", "kind": "Ingress", "metadata": meta, "spec": spec})
}

fn ingress_class(g: &mut Gen) -> Value {
    let long = format!("example.com/{}", "a".repeat(240));
    let controllers = [
        "kubemu.dev/ingress",
        "",
        "kubemu",
        "/ingress",
        "kubemu.dev/",
        "Kubemu.dev/ingress",
        "kubemu.dev/a b",
        "kubemu.dev/a/b",
        "kubemu.dev/ä",
        long.as_str(),
    ];
    let mut spec = json!({"controller": *mostly(g, &controllers)});
    if g.chance(1, 3) {
        let mut p = json!({});
        maybe(
            &mut *g,
            &mut p,
            "apiGroup",
            &[json!("k8s.example.com"), json!("Bad_Group"), json!("")],
        );
        let kind = *mostly(g, &["IngressParameters", "", "a/b", ".."]);
        if !kind.is_empty() || g.chance(1, 2) {
            p["kind"] = json!(kind);
        }
        let name = *mostly(g, &["params", "", "a%b", "."]);
        if !name.is_empty() || g.chance(1, 2) {
            p["name"] = json!(name);
        }
        maybe(
            &mut *g,
            &mut p,
            "scope",
            &[
                json!("Cluster"),
                json!("Namespace"),
                json!("Bogus"),
                json!(""),
            ],
        );
        maybe(
            &mut *g,
            &mut p,
            "namespace",
            &[json!("default"), json!("Bad_NS"), json!(""), json!("a.b")],
        );
        spec["parameters"] = p;
    }
    let mut meta = json!({"name": *mostly(g, &["kubemu", "Nginx", "a.b"])});
    if g.chance(1, 6) {
        meta["annotations"] = json!({"ingressclass.kubernetes.io/is-default-class": "true"});
    }
    json!({"apiVersion": "networking.k8s.io/v1", "kind": "IngressClass", "metadata": meta, "spec": spec})
}

const CIDRS: &[&str] = &[
    "10.0.0.0/8",
    "10.1.0.0/16",
    "10.1.2.0/24",
    "10.1.2.3/32",
    "10.1.2.3/8",
    "010.0.0.0/8",
    "10.0.0.0/08",
    "10.0.0.0/33",
    "::ffff:10.0.0.0/104",
    "fd00::/8",
    "fd00:1::/32",
    "0.0.0.0/0",
    "10.0.0.0",
    "bogus/8",
    "",
];

fn np_selector(g: &mut Gen) -> Value {
    match g.below(10) {
        0 => json!({}),
        1 => json!({"matchLabels": {"bad key!": "x"}}),
        2 => json!({"matchLabels": {"app": "-bad"}}),
        3 => json!({"matchExpressions": [{"key": "app", "operator": "In", "values": []}]}),
        4 => {
            json!({"matchExpressions": [{"key": "app", "operator": *g.pick(&["Exists", "Bogus"]), "values": *g.pick(&[json!([]), json!(["x"])])}]})
        }
        5 => {
            json!({"matchExpressions": [{"key": "app", "operator": "NotIn", "values": [*g.pick(&["web", "bad value!"])]}]})
        }
        6 => json!({"matchLabels": {"kubernetes.io/metadata.name": "kube-system"}}),
        _ => json!({"matchLabels": {"app": *g.pick(&["web", "db"])}}),
    }
}

fn np_peer(g: &mut Gen) -> Value {
    let mut p = json!({});
    match g.below(8) {
        0 => {}
        1 => p["namespaceSelector"] = np_selector(g),
        2 => {
            p["namespaceSelector"] = np_selector(g);
            p["podSelector"] = np_selector(g);
        }
        3 | 4 => {
            let mut b = json!({});
            let cidr = *mostly(g, CIDRS);
            if !cidr.is_empty() || g.chance(1, 2) {
                b["cidr"] = json!(cidr);
            }
            if g.chance(1, 2) {
                let n = 1 + g.below(2);
                b["except"] = json!((0..n).map(|_| *g.pick(CIDRS)).collect::<Vec<_>>());
            }
            p["ipBlock"] = b;
            if g.chance(1, 6) {
                p["podSelector"] = np_selector(g);
            }
        }
        _ => p["podSelector"] = np_selector(g),
    }
    p
}

fn np_port(g: &mut Gen) -> Value {
    let mut p = json!({});
    maybe(
        g,
        &mut p,
        "protocol",
        &[
            json!("TCP"),
            json!("UDP"),
            json!("SCTP"),
            json!("ICMP"),
            json!("tcp"),
        ],
    );
    match g.below(6) {
        0 => {}
        1 => p["port"] = json!(*g.pick(&["http", "HTTP", "a--b", "toolongportname1", "8080"])),
        _ => p["port"] = json!(*mostly(g, &[80, 0, 70000, -1, 32000])),
    }
    if g.chance(1, 4) {
        p["endPort"] = json!(*g.pick(&[32768, 79, 70000, 0]));
    }
    p
}

fn np_rules(g: &mut Gen, peers: &str) -> Value {
    let n = g.below(3);
    let rules: Vec<Value> = (0..n)
        .map(|_| {
            let mut r = json!({});
            if g.chance(2, 3) {
                let k = g.below(3);
                r[peers] = json!((0..k).map(|_| np_peer(g)).collect::<Vec<_>>());
            }
            if g.chance(1, 2) {
                let k = g.below(3);
                r["ports"] = json!((0..k).map(|_| np_port(g)).collect::<Vec<_>>());
            }
            r
        })
        .collect();
    json!(rules)
}

fn network_policy(g: &mut Gen) -> Value {
    let mut spec = json!({});
    if !g.chance(1, 8) {
        spec["podSelector"] = np_selector(g);
    }
    if g.chance(2, 3) {
        spec["ingress"] = np_rules(g, "from");
    }
    if g.chance(1, 2) {
        spec["egress"] = np_rules(g, "to");
    }
    maybe(
        g,
        &mut spec,
        "policyTypes",
        &[
            json!(["Ingress"]),
            json!(["Egress"]),
            json!(["Ingress", "Egress"]),
            json!(["ingress"]),
            json!(["Ingress", "Egress", "Ingress"]),
            json!([]),
        ],
    );
    let meta =
        json!({"name": *mostly(g, &["allow-web", "Allow", "a_b", "a.b"]), "namespace": "default"});
    json!({"apiVersion": "networking.k8s.io/v1", "kind": "NetworkPolicy", "metadata": meta, "spec": spec})
}

fn lb_ingress(g: &mut Gen) -> Value {
    let mut i = json!({});
    if g.chance(2, 3) {
        i["ip"] = json!(*mostly(
            g,
            &[
                "10.0.0.9",
                "010.0.0.9",
                "::ffff:10.0.0.9",
                "fd00::9",
                "bogus",
                "10.0.0.256"
            ]
        ));
    }
    if g.chance(1, 3) {
        i["hostname"] = json!(*mostly(
            g,
            &[
                "lb.example.com",
                "10.0.0.9",
                "LB.example.com",
                "*.example.com"
            ]
        ));
    }
    if g.chance(1, 6) {
        i["ports"] = json!([{"port": 80, "protocol": "TCP"}]);
    }
    i
}

/// The stored object kubemu would have made of `obj`, maybe with a
/// status an ingress controller wrote.
fn stored(r: &kubemu_api_types::ResourceInfo, obj: &Value, g: &mut Gen) -> Value {
    let mut o = obj.clone();
    kubemu_validation::default(r.group, r.kind, &mut o);
    o["metadata"]["uid"] = json!(UID);
    o["metadata"]["creationTimestamp"] = json!("1970-01-01T00:00:01Z");
    o["metadata"]["resourceVersion"] = json!("1");
    kubemu_api::strategy::prepare_for_create(r, &mut o);
    if r.kind == "Ingress" && g.chance(1, 2) {
        o["status"] = json!({"loadBalancer": {"ingress": [lb_ingress(g)]}});
    }
    o
}

/// A client's update of `old`: of the spec, or of `/status`.
fn mutate(g: &mut Gen, kind: &str, old: &Value, status: bool) -> Value {
    let mut new = old.clone();
    if status {
        let n = g.below(3);
        let list: Vec<Value> = (0..n).map(|_| lb_ingress(g)).collect();
        new["status"] = json!({"loadBalancer": {"ingress": list}});
        if g.chance(1, 4) {
            new["spec"]["ingressClassName"] = json!("other");
        }
        return new;
    }
    for _ in 0..1 + g.below(2) {
        if kind == "Ingress" {
            match g.below(7) {
                0 => {
                    new["spec"]["rules"] =
                        json!([{"host": *g.pick(HOSTS), "http": {"paths": [http_path(g)]}}])
                }
                1 => new["spec"]["defaultBackend"] = backend(g),
                2 => new["spec"]["ingressClassName"] = json!(*g.pick(&["nginx", "Bad_Class"])),
                3 => {
                    new["spec"]["tls"] = json!([{"hosts": [*g.pick(HOSTS)], "secretName": *g.pick(&["web-tls", "Web_TLS"])}])
                }
                4 => {
                    new["metadata"]["annotations"] =
                        json!({"kubernetes.io/ingress.class": *g.pick(&["kubemu", "nginx"])})
                }
                5 => new["metadata"]["labels"] = json!({"app": "web"}),
                _ => {
                    if let Some(s) = new["spec"].as_object_mut() {
                        s.remove("tls");
                    }
                }
            }
        } else if kind == "NetworkPolicy" {
            let fresh = network_policy(g);
            match g.below(5) {
                0 => new["spec"]["ingress"] = fresh["spec"]["ingress"].clone(),
                1 => new["spec"]["egress"] = fresh["spec"]["egress"].clone(),
                2 => new["spec"]["podSelector"] = np_selector(g),
                // A stored CIDR that strict validation refuses stays.
                3 => {
                    new["spec"]["ingress"] =
                        json!([{"from": [{"ipBlock": {"cidr": "010.0.0.0/8"}}]}]);
                }
                _ => new["metadata"]["labels"] = json!({"app": "web"}),
            }
        } else {
            match g.below(4) {
                0 => {
                    new["spec"]["controller"] =
                        json!(*g.pick(&["example.com/other", "kubemu.dev/ingress", "bad"]))
                }
                1 => {
                    new["spec"]["parameters"] = json!(*g.pick(&[
                    json!({"kind": "P", "name": "p", "scope": "Namespace", "namespace": "default"}),
                    json!({"kind": "P", "name": "p", "scope": "Cluster", "namespace": "default"}),
                    json!({"kind": "", "name": "p", "scope": "Cluster"}),
                ]))
                }
                2 => {
                    new["metadata"]["annotations"] =
                        json!({"ingressclass.kubernetes.io/is-default-class": "false"})
                }
                _ => new["metadata"]["labels"] = json!({"app": "web"}),
            }
        }
    }
    new
}

/// One case: a create, an update, or an Ingress `/status` update.
pub fn networking_case(oracle: &mut Oracle, seed: u64) -> CaseResult {
    let mut g = Gen::new(seed);
    let plural = *g.pick(&[
        "ingresses",
        "ingresses",
        "ingressclasses",
        "networkpolicies",
        "networkpolicies",
    ]);
    let r = kubemu_api_types::resource("networking.k8s.io", "v1", plural).expect("served");
    let obj = match r.kind {
        "Ingress" => ingress(&mut g),
        "NetworkPolicy" => network_policy(&mut g),
        _ => ingress_class(&mut g),
    };
    let update = g.chance(1, 2);
    let status = update && r.kind == "Ingress" && g.chance(1, 2);
    let (sent, old, theirs, ours) = if update {
        let old = stored(r, &obj, &mut g);
        let new = mutate(&mut g, r.kind, &old, status);
        let mut payload = json!({"object": new, "old": old});
        if status {
            payload["subresource"] = json!("status");
        }
        let theirs = match oracle.call("validate", payload)? {
            Ok(v) => sorted_causes(&v),
            Err(e) => {
                return Ok(Err(format!(
                    "validate update: oracle error {e}\n  object: {new}\n  old: {old}"
                )));
            }
        };
        let mut ours = new.clone();
        kubemu_validation::default(r.group, r.kind, &mut ours);
        let sub = status.then_some("status");
        kubemu_api::strategy::prepare_for_update(r, &mut ours, &old, sub);
        let causes = if status {
            kubemu_validation::validate_status_update(r, &ours, &old)
        } else {
            kubemu_validation::validate_update(r, &ours, &old)
        };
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
    let mut ours: Vec<(String, String, String)> = ours
        .into_iter()
        .map(|c| (c.reason.to_owned(), c.field, c.message))
        .collect();
    ours.sort();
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
            "validate {}{} mismatch\n  object: {sent}{}\n  only kubemu:{}\n  only oracle:{}",
            r.kind,
            if status {
                " status"
            } else if update {
                " update"
            } else {
                ""
            },
            old.map(|o| format!("\n  old: {o}")).unwrap_or_default(),
            only(&ours, &theirs),
            only(&theirs, &ours)
        ))
    })
}
