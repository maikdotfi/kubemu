//! The `netpol` op: NetworkPolicy decisions (ADR 0037), kubemu's
//! `kubemu_net::policy` against kind's enforcer (kube-network-policies'
//! engine over the same pods, namespaces and policies). Random pods in a
//! few namespaces, some sharing an IP, finished or `hostNetwork`; random
//! policies over a small label space; one new connection between pod IPs
//! and outside addresses, sometimes to the node. kubemu's own rules
//! (connections the node opens, a pod to itself, DNS) are not upstream's
//! and are left out.

use std::net::Ipv4Addr;

use kubemu_net::policy::{Conn, Protocol, View};
use serde_json::{Value, json};

use crate::{CaseResult, Gen, Oracle};

const NODE: Ipv4Addr = Ipv4Addr::new(10, 64, 0, 1);
const NAMESPACES: &[&str] = &["default", "app", "kube-system"];
const OUTSIDE: &[&str] = &["192.168.1.5", "8.8.8.8"];

fn pod_ip(n: u64) -> String {
    format!("10.64.0.{}", 2 + n)
}

fn labels(g: &mut Gen) -> Value {
    let mut l = json!({});
    if g.chance(3, 4) {
        l["app"] = json!(*g.pick(&["web", "db", "api"]));
    }
    if g.chance(1, 2) {
        l["tier"] = json!(*g.pick(&["front", "back"]));
    }
    l
}

fn selector(g: &mut Gen) -> Value {
    match g.below(8) {
        0 | 1 => json!({}),
        2 => json!({"matchLabels": {"tier": *g.pick(&["front", "back"])}}),
        3 => json!({"matchExpressions": [{"key": "app", "operator": *g.pick(&["In", "NotIn"]),
                                          "values": [*g.pick(&["web", "db"])]}]}),
        4 => json!({"matchExpressions": [{"key": *g.pick(&["app", "tier"]),
                                          "operator": *g.pick(&["Exists", "DoesNotExist"])}]}),
        _ => json!({"matchLabels": {"app": *g.pick(&["web", "db", "api"])}}),
    }
}

fn ns_selector(g: &mut Gen) -> Value {
    match g.below(5) {
        0 => json!({}),
        1 => json!({"matchLabels": {"team": *g.pick(&["a", "b"])}}),
        _ => json!({"matchLabels": {"kubernetes.io/metadata.name": *g.pick(NAMESPACES)}}),
    }
}

fn pod(g: &mut Gen, i: u64) -> Value {
    let ns = *g.pick(NAMESPACES);
    let mut ports = vec![];
    if g.chance(2, 3) {
        ports.push(
            json!({"name": "http", "containerPort": *g.pick(&[8080, 80]), "protocol": "TCP"}),
        );
    }
    if g.chance(1, 3) {
        ports.push(
            json!({"name": "dns", "containerPort": 53, "protocol": *g.pick(&["UDP", "TCP"])}),
        );
    }
    let mut p = json!({
        "apiVersion": "v1", "kind": "Pod",
        "metadata": {"namespace": ns, "name": format!("p{i}"), "uid": format!("00000000-0000-4000-8000-00000000000{i}"),
                     "labels": labels(g)},
        "spec": {"nodeName": "kubemu", "containers": [{"name": "c", "image": "busybox", "ports": ports}]},
        "status": {"phase": *g.pick(&["Running", "Running", "Running", "Running", "Running", "Pending", "Succeeded", "Failed"]),
                   "podIPs": [{"ip": pod_ip(if i > 0 && g.chance(1, 6) { g.below(i) } else { i })}]},
    });
    if g.chance(1, 8) {
        p["metadata"]["deletionTimestamp"] = json!("1970-01-01T00:00:02Z");
    }
    if g.chance(1, 12) {
        p["spec"]["hostNetwork"] = json!(true);
    }
    p
}

fn port(g: &mut Gen) -> Value {
    let mut p = json!({});
    if g.chance(3, 4) {
        p["protocol"] = json!(*g.pick(&["TCP", "TCP", "UDP", "SCTP"]));
    }
    match g.below(6) {
        0 => {}
        1 => p["port"] = json!(*g.pick(&["http", "dns"])),
        2 => {
            p["port"] = json!(*g.pick(&[53, 8000, 80]));
            p["endPort"] = json!(*g.pick(&[8080, 8081, 53]));
        }
        _ => p["port"] = json!(*g.pick(&[8080, 53, 80])),
    }
    p
}

fn peer(g: &mut Gen) -> Value {
    match g.below(8) {
        0..=2 => json!({"podSelector": selector(g)}),
        3 | 4 => json!({"namespaceSelector": ns_selector(g)}),
        5 => json!({"podSelector": selector(g), "namespaceSelector": ns_selector(g)}),
        _ => {
            let mut b = json!({"cidr": *g.pick(&["10.64.0.2/32", "10.64.0.4/31", "10.64.0.0/29", "10.64.0.1/32", "192.168.0.0/16", "0.0.0.0/0"])});
            if g.chance(1, 3) {
                b["except"] = json!([*g.pick(&[
                    "10.64.0.2/32",
                    "10.64.0.4/31",
                    "10.64.0.6/32",
                    "192.168.1.0/24"
                ])]);
            }
            json!({"ipBlock": b})
        }
    }
}

fn rules(g: &mut Gen, peers: &str) -> Value {
    let n = 1 + g.below(2);
    json!(
        (0..n)
            .map(|_| {
                let mut r = json!({});
                if g.chance(5, 6) {
                    let k = 1 + g.below(2);
                    r[peers] = json!((0..k).map(|_| peer(g)).collect::<Vec<_>>());
                }
                if g.chance(1, 2) {
                    let k = 1 + g.below(2);
                    r["ports"] = json!((0..k).map(|_| port(g)).collect::<Vec<_>>());
                }
                r
            })
            .collect::<Vec<_>>()
    )
}

fn policy(g: &mut Gen, i: u64, ns: &str) -> Value {
    let mut spec = json!({"podSelector": selector(g)});
    if g.chance(1, 2) {
        spec["ingress"] = rules(g, "from");
    }
    if g.chance(1, 2) {
        spec["egress"] = rules(g, "to");
    }
    if g.chance(1, 2) {
        spec["policyTypes"] = json!(*g.pick(&[
            json!(["Ingress"]),
            json!(["Egress"]),
            json!(["Ingress", "Egress"])
        ]));
    }
    let mut np = json!({"apiVersion": "networking.k8s.io/v1", "kind": "NetworkPolicy",
        "metadata": {"namespace": ns, "name": format!("np{i}")}, "spec": spec});
    kubemu_validation::default("networking.k8s.io", "NetworkPolicy", &mut np);
    np
}

/// Whether two pods that hold IPs share one with the same rank: Go's
/// informer index lists them in map order, so which one owns the IP is
/// not defined.
fn ambiguous(pods: &[Value]) -> bool {
    let holds = |p: &Value| {
        p["spec"]["hostNetwork"] != true
            && !matches!(p["status"]["phase"].as_str(), Some("Succeeded" | "Failed"))
    };
    let rank = |p: &Value| {
        (
            p["metadata"]["deletionTimestamp"].is_null(),
            p["status"]["phase"] == "Running",
        )
    };
    let held: Vec<&Value> = pods.iter().filter(|p| holds(p)).collect();
    held.iter().enumerate().any(|(i, a)| {
        held[i + 1..]
            .iter()
            .any(|b| a["status"]["podIPs"] == b["status"]["podIPs"] && rank(a) == rank(b))
    })
}

pub fn netpol_case(oracle: &mut Oracle, seed: u64) -> CaseResult {
    let mut g = Gen::new(seed);
    let pods: Vec<Value> = (0..2 + g.below(5)).map(|i| pod(&mut g, i)).collect();
    if ambiguous(&pods) {
        return Ok(Ok(false));
    }
    let namespaces: Vec<Value> = NAMESPACES
        .iter()
        .map(|n| {
            let mut l = json!({"kubernetes.io/metadata.name": n});
            if g.chance(1, 2) {
                l["team"] = json!(*g.pick(&["a", "b"]));
            }
            json!({"apiVersion": "v1", "kind": "Namespace", "metadata": {"name": n, "labels": l}})
        })
        .collect();
    let n = pods.len() as u64;
    let end = |g: &mut Gen| {
        if g.chance(7, 8) {
            pod_ip(g.below(n))
        } else {
            (*g.pick(OUTSIDE)).to_owned()
        }
    };
    // To the node is egress to an address with no pod, as upstream's
    // engine sees it; from the node is always allowed (kubemu's rule).
    let src = end(&mut g);
    let dst = if g.chance(1, 10) {
        NODE.to_string()
    } else {
        end(&mut g)
    };
    // Mostly in the namespace of a pod at either end, so it is isolated.
    let near: Vec<&str> = pods
        .iter()
        .filter(|p| p["status"]["podIPs"][0]["ip"] == src || p["status"]["podIPs"][0]["ip"] == dst)
        .filter_map(|p| p["metadata"]["namespace"].as_str())
        .collect();
    let policies: Vec<Value> = (0..1 + g.below(3))
        .map(|i| {
            let ns = if !near.is_empty() && g.chance(3, 4) {
                *g.pick(&near)
            } else {
                *g.pick(NAMESPACES)
            };
            policy(&mut g, i, ns)
        })
        .collect();
    if src == dst {
        return Ok(Ok(false));
    }
    let protocol = *g.pick(&[Protocol::Tcp, Protocol::Tcp, Protocol::Udp, Protocol::Sctp]);
    let port = *g.pick(&[8080u16, 53, 80, 8081]);

    let theirs = match oracle.call(
        "netpol",
        json!({"pods": pods, "namespaces": namespaces, "policies": policies,
               "src": src, "dst": dst, "protocol": protocol.as_str(), "port": port}),
    )? {
        Ok(v) => v["allowed"].as_bool(),
        Err(e) => return Ok(Err(format!("netpol: oracle error {e}"))),
    };
    let (p, n, np): (Vec<&Value>, Vec<&Value>, Vec<&Value>) = (
        pods.iter().collect(),
        namespaces.iter().collect(),
        policies.iter().collect(),
    );
    let view = View::new(NODE, &p, &n, &np);
    let ours = view.decide(&Conn {
        src: src.parse().expect("ip"),
        dst: dst.parse().expect("ip"),
        protocol,
        port,
    });
    Ok(if theirs == Some(ours.allowed) {
        // Applied: some pod was isolated.
        Ok(ours.by != "not isolated")
    } else {
        Err(format!(
            "netpol mismatch: {src} -> {dst} {}/{port}: kubemu {ours}, oracle {theirs:?}\n  pods: {}\n  namespaces: {}\n  policies: {}",
            protocol.as_str(),
            json!(pods),
            json!(namespaces),
            json!(policies)
        ))
    })
}
