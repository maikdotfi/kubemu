//! Service cluster IPs against the oracle's `service`
//! op: a Service create or update through kubemu's API, and through
//! upstream's Service REST storage. Compared: the status code, the causes
//! of an `Invalid` error, and on success what allocation decides
//! (`clusterIP`, `clusterIPs`, `ipFamilies`, `ipFamilyPolicy`, each port's
//! `nodePort` and `healthCheckNodePort`).
//!
//! Which free IP or port gets picked is not compared (both pick at
//! random), only that it is free and in range, and which ports share one.
//! Requested IPv4 addresses stay inside the CIDR, where the oracle's
//! allocator words errors as 1.37's does. Node port choices come from a
//! second generator, so a seed's cluster IP case stays what it was before
//! node ports were fuzzed. Traffic policy, health check and load balancer
//! fields are set only where they are valid: kubemu does not validate them.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::net::Ipv4Addr;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use kubemu_api::{Api, Cidr, ClusterNetwork, ClusterState, HttpRequest};
use kubemu_env::{Env, Rng};
use serde_json::{Map, Value, json};

use crate::{CaseResult, Gen, Oracle};

const SVCS: &str = "/api/v1/namespaces/default/services";

fn pick<'a, T>(g: &mut Gen, xs: &'a [T]) -> &'a T {
    &xs[g.below(xs.len() as u64) as usize]
}

/// The node port a taken Service holds, when there is one.
const TAKEN_PORT: i64 = 30100;

/// A requested node port: free (above and in the static part of the
/// range), taken, out of range, or one a sibling port also asks for.
fn node_port(n: &mut Gen) -> i64 {
    match n.below(8) {
        0..=2 => 30086 + n.below(2000) as i64,
        3 => TAKEN_PORT,
        4 => 30000 + n.below(86) as i64,
        5 => *pick(n, &[80, 29999, 32768, 40000]),
        6 => 32767,
        _ => 30500,
    }
}

/// Ports with and without requested node ports, two ports sharing a port
/// number (and so a node port), and two asking for the same node port.
fn ports(n: &mut Gen) -> Value {
    let x = node_port(n);
    match n.below(6) {
        0 => json!([{"port": 80}]),
        1 => json!([{"port": 80, "nodePort": x}]),
        2 => json!([{"name": "a", "port": 80}, {"name": "b", "port": 81, "nodePort": x}]),
        3 => json!([{"name": "a", "port": 80}, {"name": "b", "port": 80, "protocol": "UDP"}]),
        4 => {
            json!([{"name": "a", "port": 80, "nodePort": x}, {"name": "b", "port": 81, "nodePort": x}])
        }
        _ => {
            json!([{"name": "a", "port": 80, "nodePort": x}, {"name": "b", "port": 80, "protocol": "UDP"}])
        }
    }
}

/// Node port fields for `spec`: other ports, and for NodePort and
/// LoadBalancer Services the traffic policy, the health check node port
/// and whether a load balancer gets node ports.
fn add_node_port_fields(n: &mut Gen, spec: &mut Map<String, Value>) {
    if spec.contains_key("ports") && n.chance(1, 2) {
        spec.insert("ports".into(), ports(n));
    }
    let ty = spec
        .get("type")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_owned();
    if ty == "LoadBalancer" && n.chance(1, 4) {
        spec.insert("allocateLoadBalancerNodePorts".into(), json!(false));
    }
    if matches!(ty.as_str(), "NodePort" | "LoadBalancer") && n.chance(1, 3) {
        spec.insert("externalTrafficPolicy".into(), json!("Local"));
        if ty == "LoadBalancer" && n.chance(1, 2) {
            spec.insert("healthCheckNodePort".into(), json!(node_port(n)));
        }
    }
}

/// Drops the fields `add_node_port_fields` sets where they would be invalid,
/// after an update changed the type.
fn keep_valid(spec: &mut Map<String, Value>) {
    let ty = spec
        .get("type")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_owned();
    if !matches!(ty.as_str(), "NodePort" | "LoadBalancer") {
        spec.remove("externalTrafficPolicy");
    }
    if ty != "LoadBalancer" {
        spec.remove("allocateLoadBalancerNodePorts");
    }
    if ty != "LoadBalancer" || spec.get("externalTrafficPolicy") != Some(&json!("Local")) {
        spec.remove("healthCheckNodePort");
    }
}

/// An IP or IP-like string for `clusterIP`/`clusterIPs`: free and taken
/// hosts, the network and broadcast addresses, `None`, malformed and IPv6.
fn ip(g: &mut Gen, cidr: Cidr, used: &[String]) -> String {
    let host = |n: u32| Ipv4Addr::from(u32::from(cidr.first_host()) + n).to_string();
    match g.below(12) {
        0..=3 => host(2 + g.below(5) as u32),
        4 => used.first().cloned().unwrap_or_else(|| host(0)),
        5 => cidr.network().to_string(),
        6 => cidr.broadcast().to_string(),
        7 | 11 => "None".into(),
        8 => (*pick(g, &["", "10.96.0.300", "010.96.0.5", "x"])).into(),
        9 => (*pick(g, &["fd00::10", "::ffff:10.96.0.5"])).into(),
        _ => host(3),
    }
}

fn service_spec(g: &mut Gen, cidr: Cidr, used: &[String]) -> Map<String, Value> {
    let mut spec = Map::new();
    let ty = *pick(
        g,
        &[
            "",
            "",
            "ClusterIP",
            "NodePort",
            "LoadBalancer",
            "ExternalName",
        ],
    );
    if !ty.is_empty() {
        spec.insert("type".into(), json!(ty));
    }
    if ty == "ExternalName" {
        spec.insert("externalName".into(), json!("db.example.com"));
    }
    if ty != "ExternalName" || g.chance(1, 4) {
        spec.insert("ports".into(), json!([{"port": 80}]));
    }
    if g.chance(1, 2) {
        spec.insert("selector".into(), json!({"app": "a"}));
    }
    let primary = ip(g, cidr, used);
    if g.chance(2, 3) {
        spec.insert("clusterIP".into(), json!(primary));
    }
    match g.below(10) {
        0 => {
            spec.insert("clusterIPs".into(), json!([primary]));
        }
        1 => {
            spec.insert("clusterIPs".into(), json!([primary, "fd00::1"]));
        }
        2 => {
            let other = ip(g, cidr, used);
            spec.insert("clusterIPs".into(), json!([other]));
        }
        3 => {
            spec.insert("clusterIPs".into(), json!([primary, "None"]));
        }
        _ => {}
    }
    if g.chance(1, 4) {
        let f = pick(
            g,
            &[
                json!(["IPv4"]),
                json!(["IPv6"]),
                json!(["IPv4", "IPv6"]),
                json!(["IPv6", "IPv4"]),
                json!(["IPv4", "IPv4"]),
                json!(["IPv5"]),
            ],
        )
        .clone();
        spec.insert("ipFamilies".into(), f);
    }
    if g.chance(1, 4) {
        let p = *pick(
            g,
            &[
                "SingleStack",
                "PreferDualStack",
                "RequireDualStack",
                "Bogus",
            ],
        );
        spec.insert("ipFamilyPolicy".into(), json!(p));
    }
    spec
}

/// A valid Service to update: allocated, requested, headless or
/// ExternalName; a NodePort one may instead (from `n`) be one with
/// requested node ports or a load balancer, with or without a health
/// check or node ports. Requested node ports are in the static part of the
/// range, so a random pick for another port of the same Service (made
/// first) cannot take them.
fn old_spec(g: &mut Gen, n: &mut Gen, cidr: Cidr) -> Value {
    let spec = old_ip_spec(g, cidr);
    if spec["type"] != "NodePort" || n.chance(1, 3) {
        return spec;
    }
    let ports = json!([{"port": 80}]);
    pick(
        n,
        &[
            json!({"type": "NodePort", "ports": [{"port": 80, "nodePort": 30080}]}),
            json!({"type": "NodePort", "ports": [{"name": "a", "port": 80}, {"name": "b", "port": 81, "nodePort": 30081}]}),
            json!({"type": "LoadBalancer", "ports": ports}),
            json!({"type": "LoadBalancer", "externalTrafficPolicy": "Local", "ports": ports}),
            json!({"type": "LoadBalancer", "externalTrafficPolicy": "Local", "healthCheckNodePort": 30082, "ports": ports}),
            json!({"type": "LoadBalancer", "allocateLoadBalancerNodePorts": false, "ports": [{"port": 80, "nodePort": 30083}]}),
        ],
    )
    .clone()
}

fn old_ip_spec(g: &mut Gen, cidr: Cidr) -> Value {
    let requested = Ipv4Addr::from(u32::from(cidr.first_host()) + 9).to_string();
    let ports = json!([{"port": 80}]);
    pick(
        g,
        &[
            json!({"selector": {"app": "a"}, "ports": ports}),
            json!({"clusterIP": requested, "ports": ports}),
            json!({"clusterIP": "None", "selector": {"app": "a"}, "ports": ports}),
            json!({"clusterIP": "None"}),
            json!({"ipFamilyPolicy": "PreferDualStack", "ports": ports}),
            json!({"type": "NodePort", "ports": ports}),
            json!({"type": "ExternalName", "externalName": "db.example.com"}),
        ],
    )
    .clone()
}

/// An update of `stored`: retyped, IPs dropped or moved, families and
/// policy changed; and from `n` node ports requested, dropped or added,
/// or a load balancer made of it.
fn mutate(g: &mut Gen, n: &mut Gen, stored: &Value, cidr: Cidr, used: &[String]) -> Value {
    let mut spec = stored["spec"].as_object().cloned().unwrap_or_default();
    for _ in 0..1 + g.below(3) {
        match g.below(8) {
            0 => {
                spec.insert("type".into(), json!("ExternalName"));
                spec.insert("externalName".into(), json!("db.example.com"));
            }
            1 => {
                spec.insert("type".into(), json!(*pick(g, &["ClusterIP", "NodePort"])));
                spec.insert("ports".into(), json!([{"port": 80}]));
            }
            2 => {
                spec.remove("clusterIP");
                spec.remove("clusterIPs");
            }
            3 => {
                let x = ip(g, cidr, used);
                spec.insert("clusterIP".into(), json!(x));
                if g.chance(1, 2) {
                    spec.insert("clusterIPs".into(), json!([x]));
                }
            }
            4 => {
                spec.remove("ipFamilies");
            }
            5 => {
                spec.remove("ipFamilyPolicy");
            }
            6 => {
                let p = *pick(g, &["SingleStack", "PreferDualStack", "RequireDualStack"]);
                spec.insert("ipFamilyPolicy".into(), json!(p));
            }
            _ => {
                let f = pick(
                    g,
                    &[json!(["IPv4"]), json!(["IPv4", "IPv6"]), json!(["IPv6"])],
                )
                .clone();
                spec.insert("ipFamilies".into(), f);
            }
        }
    }
    let had_health_check = spec.get("healthCheckNodePort").is_some();
    match n.below(8) {
        0 => {
            if let Some(Value::Array(ps)) = spec.get_mut("ports")
                && let Some(Value::Object(p)) = ps.first_mut()
            {
                p.insert("nodePort".into(), json!(node_port(n)));
            }
        }
        1 => {
            for p in spec
                .get_mut("ports")
                .and_then(Value::as_array_mut)
                .into_iter()
                .flatten()
            {
                if let Some(p) = p.as_object_mut() {
                    p.remove("nodePort");
                }
            }
        }
        2 => {
            spec.insert("ports".into(), ports(n));
        }
        3 => {
            spec.insert("type".into(), json!("LoadBalancer"));
            spec.insert("ports".into(), json!([{"port": 80}]));
            spec.remove("externalName");
            if n.chance(1, 2) {
                spec.insert("externalTrafficPolicy".into(), json!("Local"));
                // A health check node port may not change once set.
                if !had_health_check && n.chance(1, 2) {
                    spec.insert("healthCheckNodePort".into(), json!(node_port(n)));
                }
            }
        }
        4 => {
            spec.insert(
                "allocateLoadBalancerNodePorts".into(),
                json!(n.chance(1, 2)),
            );
        }
        _ => {}
    }
    keep_valid(&mut spec);
    json!({"apiVersion": "v1", "kind": "Service",
        "metadata": {"name": "s", "namespace": "default"}, "spec": spec})
}

/// Causes as a sorted list, with quoted IPv4 addresses nobody asked for
/// (picked at random, so they differ) replaced by `<allocated>`.
fn sorted_causes(v: &Value, asked: &[String]) -> Vec<(String, String, String)> {
    let mask = |m: &str| -> String {
        m.split('"')
            .enumerate()
            .map(|(i, part)| {
                let picked = i % 2 == 1
                    && part.parse::<Ipv4Addr>().is_ok()
                    && !asked.iter().any(|a| a == part);
                if picked { "<allocated>" } else { part }
            })
            .collect::<Vec<_>>()
            .join("\"")
    };
    let mut out: Vec<_> = v
        .as_array()
        .into_iter()
        .flatten()
        .map(|c| {
            let s = |k: &str| c[k].as_str().unwrap_or("").to_owned();
            (s("reason"), s("field"), mask(&s("message")))
        })
        .collect();
    out.sort();
    out
}

/// Each port's `nodePort` and the `healthCheckNodePort`, with ports
/// neither side asked for replaced by `<allocated N>`, numbered by first
/// appearance (after checking kubemu's are free and in range).
fn node_port_fields(
    obj: &Value,
    asked: &[i64],
    used: &[i64],
    check: bool,
) -> Result<Value, String> {
    let s = &obj["spec"];
    let mut picked: Vec<i64> = Vec::new();
    let mut label = |v: &Value| -> Result<Value, String> {
        let p = match v.as_i64() {
            None | Some(0) => return Ok(Value::Null),
            Some(p) if asked.contains(&p) => return Ok(json!(p)),
            Some(p) => p,
        };
        if check && (!(30000..=32767).contains(&p) || used.contains(&p)) {
            return Err(format!("allocated node port {p}, not free in 30000-32767"));
        }
        let i = picked.iter().position(|&q| q == p).unwrap_or_else(|| {
            picked.push(p);
            picked.len() - 1
        });
        Ok(json!(format!("<allocated {i}>")))
    };
    let mut ports = Vec::new();
    for p in s["ports"].as_array().into_iter().flatten() {
        ports.push(label(&p["nodePort"])?);
    }
    Ok(json!({"nodePorts": ports, "healthCheckNodePort": label(&s["healthCheckNodePort"])?}))
}

/// What allocation decided, with IPs neither side was asked for replaced
/// by `<allocated>` (after checking kubemu's is free and in the CIDR).
fn ip_fields(obj: &Value, asked: &[String], cidr: Cidr, used: &[String]) -> Result<Value, String> {
    let s = &obj["spec"];
    let mut ips: Vec<Value> = Vec::new();
    for x in s["clusterIPs"].as_array().into_iter().flatten() {
        let x = x.as_str().unwrap_or("");
        if asked.iter().any(|a| a == x) || x == "None" {
            ips.push(json!(x));
            continue;
        }
        let ok = x.parse::<Ipv4Addr>().is_ok_and(|a| {
            a >= cidr.first_host() && a <= cidr.last_host() && !used.iter().any(|u| u == x)
        });
        if !ok {
            return Err(format!("allocated {x}, not free in {cidr}"));
        }
        ips.push(json!("<allocated>"));
    }
    let primary = ips.first().cloned().unwrap_or(Value::Null);
    let clusterip = match s["clusterIP"].as_str() {
        None | Some("") => Value::Null,
        Some(_) => primary,
    };
    let list = |v: &Value| match v.as_array() {
        Some(a) if !a.is_empty() => v.clone(),
        _ => Value::Null,
    };
    Ok(json!({
        "clusterIP": clusterip,
        "clusterIPs": list(&json!(ips)),
        "ipFamilies": list(&s["ipFamilies"]),
        "ipFamilyPolicy": s["ipFamilyPolicy"],
    }))
}

/// A new cluster `c` on `cidr`, whose rng is where `add_cluster_with` on
/// `real_env(Some(seed))` would leave it. A new cluster costs ~20 ms (its
/// keys, bootstrap RBAC), most of a case, so one per CIDR is built once and
/// restored, in O(1), for each case; the draws its setup took (a fixed
/// count) are skipped, so cluster IPs and node ports are still those of
/// building the cluster for the case.
fn cluster(seed: u64, cidr: Cidr) -> Api {
    let (state, draws) = BASES.with_borrow_mut(|bases| {
        bases
            .entry(cidr.to_string())
            .or_insert_with(|| {
                let net = ClusterNetwork::new("10.64.0.0/16".parse().expect("valid"), cidr)
                    .expect("disjoint");
                let (env, _) = kubemu_env_real::real_env(Some(0));
                let counted = Arc::new(Counted(env.rng, AtomicU64::new(0)));
                let mut api = Api::new(Env::new(env.clock, counted.clone()));
                api.add_cluster_with("c", net);
                let state = api.capture("c").expect("added above");
                (state, counted.1.load(Ordering::Relaxed))
            })
            .clone()
    });
    let (env, _) = kubemu_env_real::real_env(Some(seed));
    for _ in 0..draws {
        env.rng.next_u64();
    }
    let mut api = Api::new(env);
    api.restore("c", &state, "base").expect("a new Api");
    api
}

thread_local! {
    /// Per CIDR, a pristine cluster and the rng draws building it took.
    static BASES: RefCell<BTreeMap<String, (ClusterState, u64)>> = const { RefCell::new(BTreeMap::new()) };
}

/// An rng that counts its draws.
#[derive(Debug)]
struct Counted(Arc<dyn Rng>, AtomicU64);

impl Rng for Counted {
    fn next_u64(&self) -> u64 {
        self.1.fetch_add(1, Ordering::Relaxed);
        self.0.next_u64()
    }
}

/// One case: a create, or an update of a Service kubemu stored.
pub fn service_case(oracle: &mut Oracle, seed: u64) -> CaseResult {
    let mut g = Gen::new(seed);
    let mut n = Gen::new(seed ^ 0x6e6f_6465_706f_7274);
    let cidr: Cidr = pick(&mut g, &["10.96.0.0/24", "10.96.0.0/28"])
        .parse()
        .expect("valid");
    let mut api = cluster(seed, cidr);
    let call = |api: &mut Api, method: &str, path: &str, body: &Value| {
        let r = api
            .handle("c", &HttpRequest::new(method, path).json(body))
            .response();
        (r.status, r.value().unwrap_or(Value::Null))
    };
    // The `kubernetes` Service holds the first host; maybe one more is taken.
    // A NodePort one holds TAKEN_PORT.
    let mut used = vec![cidr.first_host().to_string()];
    let mut used_ports: Vec<i64> = Vec::new();
    if g.chance(1, 2) {
        let taken = Ipv4Addr::from(u32::from(cidr.first_host()) + 2).to_string();
        let mut body = json!({"metadata": {"name": "taken"}, "spec": {"clusterIP": taken, "ports": [{"port": 80}]}});
        if n.chance(1, 2) {
            body["spec"]["type"] = json!("NodePort");
            body["spec"]["ports"][0]["nodePort"] = json!(TAKEN_PORT);
            used_ports.push(TAKEN_PORT);
        }
        let (s, v) = call(&mut api, "POST", SVCS, &body);
        if s != 201 {
            return Ok(Err(format!("setup: taken service refused: {v}")));
        }
        used.push(taken);
    }
    let (old, obj) = if g.chance(1, 3) {
        let body = json!({"metadata": {"name": "s"}, "spec": old_spec(&mut g, &mut n, cidr)});
        let (s, stored) = call(&mut api, "POST", SVCS, &body);
        if s != 201 {
            return Ok(Err(format!("setup: old service refused: {stored}")));
        }
        let new = mutate(&mut g, &mut n, &stored, cidr, &used);
        (Some(stored), new)
    } else {
        let mut spec = service_spec(&mut g, cidr, &used);
        add_node_port_fields(&mut n, &mut spec);
        let obj = json!({"apiVersion": "v1", "kind": "Service",
            "metadata": {"name": "s", "namespace": "default"}, "spec": spec});
        (None, obj)
    };
    let mut payload =
        json!({"object": obj, "cidr": cidr.to_string(), "used": used, "nodePorts": used_ports});
    if let Some(o) = &old {
        payload["old"] = o.clone();
    }
    let answer = oracle.call("service", payload)?;
    let (code, ours) = match &old {
        None => call(&mut api, "POST", SVCS, &obj),
        Some(_) => call(&mut api, "PUT", &format!("{SVCS}/s"), &obj),
    };
    let theirs = match answer {
        Ok(v) => v,
        // Upstream bug: an update making a Service headless and
        // selectorless under a dual-stack policy gets an IPv6 family on a
        // single-stack cluster; `updateClusterIPs` then allocates from the
        // missing IPv6 allocator and panics (the apiserver answers 500).
        // kubemu refuses it too: with validation's 422 (the IP may not
        // change), or with the 500 of the node port step that upstream runs
        // after the IP one (a duplicate or unavailable node port).
        Err(e)
            if e.starts_with("panic: runtime error: invalid memory address")
                && old.is_some()
                && obj["spec"]["clusterIP"] == "None"
                && (code == 422 || code == 500) =>
        {
            return Ok(Ok(false));
        }
        Err(e) => {
            return Ok(Err(format!(
                "service: oracle error {e}\n  object: {obj}\n  old: {old:?}\n  kubemu: {code} {ours}"
            )));
        }
    };
    let mut asked: Vec<String> = Vec::new();
    for v in [&obj, old.as_ref().unwrap_or(&Value::Null)] {
        asked.extend(v["spec"]["clusterIP"].as_str().map(str::to_owned));
        for x in v["spec"]["clusterIPs"].as_array().into_iter().flatten() {
            asked.extend(x.as_str().map(str::to_owned));
        }
    }
    let mut asked_ports: Vec<i64> = Vec::new();
    for v in [&obj, old.as_ref().unwrap_or(&Value::Null)] {
        asked_ports.extend(v["spec"]["healthCheckNodePort"].as_i64());
        for p in v["spec"]["ports"].as_array().into_iter().flatten() {
            asked_ports.extend(p["nodePort"].as_i64());
        }
    }
    // A requested node port that only one port asks for and nothing held
    // can still be "already allocated": a random pick for an earlier port
    // took it. Which side that happens to is chance.
    let mut held = used_ports.clone();
    if let Some(o) = &old {
        held.extend(o["spec"]["healthCheckNodePort"].as_i64());
        for p in o["spec"]["ports"].as_array().into_iter().flatten() {
            held.extend(p["nodePort"].as_i64());
        }
    }
    let mut requested: Vec<i64> = obj["spec"]["healthCheckNodePort"]
        .as_i64()
        .into_iter()
        .collect();
    for p in obj["spec"]["ports"].as_array().into_iter().flatten() {
        requested.extend(p["nodePort"].as_i64());
    }
    let collided = |v: &Value| {
        let messages: Vec<String> =
            match v["details"]["causes"].as_array().or(v["causes"].as_array()) {
                Some(cs) if !cs.is_empty() => cs
                    .iter()
                    .map(|c| c["message"].as_str().unwrap_or("").to_owned())
                    .collect(),
                _ => vec![v["message"].as_str().unwrap_or("").to_owned()],
            };
        messages.iter().any(|m| {
            m.contains("provided port is already allocated")
                && requested.iter().any(|&p| {
                    !held.contains(&p)
                        && requested.iter().filter(|&&q| q == p).count() == 1
                        && (m.contains(&format!(" {p}:")) || m.contains(&format!("Port {p}:")))
                })
        })
    };
    let their_code = theirs["code"].as_u64().unwrap_or(0) as u16;
    if collided(&ours) != collided(&theirs) {
        return Ok(Ok(false));
    }
    let mismatch = |what: String| {
        Ok(Err(format!(
            "service {what}\n  object: {obj}\n  old:    {}\n  kubemu: {code} {ours}\n  oracle: {theirs}",
            old.as_ref().map_or("-".into(), Value::to_string)
        )))
    };
    if code != their_code {
        return mismatch(format!("status {code} != {their_code}"));
    }
    if !(200..300).contains(&code) {
        let mine = sorted_causes(&ours["details"]["causes"], &asked);
        let other = sorted_causes(&theirs["causes"], &asked);
        return if mine == other {
            Ok(Ok(false))
        } else {
            mismatch("causes differ".into())
        };
    }
    let mine = match ip_fields(&ours, &asked, cidr, &used) {
        Ok(v) => v,
        Err(e) => return mismatch(e),
    };
    let other = ip_fields(&theirs["object"], &asked, cidr, &used).unwrap_or(Value::Null);
    if mine != other {
        return mismatch(format!("IP fields differ: kubemu {mine}, oracle {other}"));
    }
    let mine = match node_port_fields(&ours, &asked_ports, &used_ports, true) {
        Ok(v) => v,
        Err(e) => return mismatch(e),
    };
    let other = node_port_fields(&theirs["object"], &asked_ports, &used_ports, false)
        .unwrap_or(Value::Null);
    if mine == other {
        Ok(Ok(true))
    } else {
        mismatch(format!("node ports differ: kubemu {mine}, oracle {other}"))
    }
}
