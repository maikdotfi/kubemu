//! What the userspace Service proxy serves (ADR 0003), decided from the
//! stored Services and EndpointSlices; the shell only binds the
//! listeners and copies bytes.
//!
//! - Every `clusterIP` (not `None`) becomes an address on the cluster
//!   bridge, so pods reach it through their default route.
//! - Each TCP Service port gets a listener on `clusterIP:port`, and on the
//!   host's `0.0.0.0:nodePort` when the Service is `NodePort` or
//!   `LoadBalancer` and has one. Headless and `ExternalName` Services get
//!   DNS records only (`crate::dns`).
//! - Backends are the ready endpoints of the Service's EndpointSlices
//!   (`kubernetes.io/service-name`), on the slice port with the Service
//!   port's name and protocol. An endpoint without `ready` counts as
//!   ready, as in kube-proxy. No ready endpoint: connections are closed.
//! - UDP and SCTP ports are not proxied yet.

use std::collections::{BTreeMap, BTreeSet};
use std::net::{Ipv4Addr, SocketAddrV4};

use kubemu_env::Rng;
use serde_json::Value;

/// Where the proxy listens: a cluster IP, or every host address (`None`,
/// for a NodePort).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Listener {
    pub ip: Option<Ipv4Addr>,
    pub port: u16,
}

/// One Service port's backends.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Route {
    /// `<namespace>/<name>:<port name or number>`, for logs.
    pub service: String,
    /// `<namespace>/<name>` and the Service port: the fault point's
    /// target (ADR 0034).
    pub name: String,
    pub port: u16,
    /// Sorted, without duplicates.
    pub backends: Vec<SocketAddrV4>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Plan {
    /// Addresses the cluster bridge carries for the Services.
    pub service_ips: BTreeSet<Ipv4Addr>,
    pub listeners: BTreeMap<Listener, Route>,
}

pub const SERVICE_NAME_LABEL: &str = "kubernetes.io/service-name";

fn str_of<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or("")
}

fn port_u16(v: &Value) -> Option<u16> {
    v.as_u64()
        .and_then(|p| u16::try_from(p).ok())
        .filter(|&p| p > 0)
}

/// The cluster IPs of a Service: `clusterIPs`, else `clusterIP`; never
/// `None` or an unparsable value.
pub fn cluster_ips(svc: &Value) -> Vec<Ipv4Addr> {
    let spec = &svc["spec"];
    let mut ips: Vec<&Value> = spec["clusterIPs"]
        .as_array()
        .into_iter()
        .flatten()
        .collect();
    if ips.is_empty() {
        ips.push(&spec["clusterIP"]);
    }
    ips.into_iter()
        .filter_map(|v| v.as_str()?.parse().ok())
        .collect()
}

/// Ready addresses of the Service's slices for `port_name`/`protocol`
/// (also the ingress's backends, `kubemu-ingress`).
pub fn backends(
    svc: &Value,
    slices: &[&Value],
    port_name: &str,
    protocol: &str,
) -> Vec<SocketAddrV4> {
    let ns = str_of(&svc["metadata"], "namespace");
    let name = str_of(&svc["metadata"], "name");
    let mut out = BTreeSet::new();
    for s in slices {
        let m = &s["metadata"];
        if str_of(m, "namespace") != ns
            || m["labels"][SERVICE_NAME_LABEL].as_str() != Some(name)
            || s["addressType"] != "IPv4"
        {
            continue;
        }
        let Some(port) = s["ports"].as_array().into_iter().flatten().find_map(|p| {
            let pname = p["name"].as_str().unwrap_or("");
            let proto = p["protocol"].as_str().unwrap_or("TCP");
            (pname == port_name && proto == protocol)
                .then(|| port_u16(&p["port"]))
                .flatten()
        }) else {
            continue;
        };
        for e in s["endpoints"].as_array().into_iter().flatten() {
            if e["conditions"]["ready"] == false {
                continue;
            }
            for a in e["addresses"].as_array().into_iter().flatten() {
                if let Some(ip) = a.as_str().and_then(|a| a.parse().ok()) {
                    out.insert(SocketAddrV4::new(ip, port));
                }
            }
        }
    }
    out.into_iter().collect()
}

/// The proxy's plan for `services` and `slices` (all namespaces).
pub fn plan(services: &[&Value], slices: &[&Value]) -> Plan {
    let mut p = Plan::default();
    for svc in services {
        if svc["metadata"]["deletionTimestamp"].is_string() {
            continue;
        }
        let spec = &svc["spec"];
        if spec["type"] == "ExternalName" {
            continue;
        }
        let ips = cluster_ips(svc);
        p.service_ips.extend(&ips);
        let node_ports = matches!(spec["type"].as_str(), Some("NodePort" | "LoadBalancer"));
        let m = &svc["metadata"];
        for sp in spec["ports"].as_array().into_iter().flatten() {
            let protocol = sp["protocol"].as_str().unwrap_or("TCP");
            if protocol != "TCP" {
                continue;
            }
            let Some(port) = port_u16(&sp["port"]) else {
                continue;
            };
            let port_name = sp["name"].as_str().unwrap_or("");
            let label = if port_name.is_empty() {
                port.to_string()
            } else {
                port_name.to_owned()
            };
            let name = format!("{}/{}", str_of(m, "namespace"), str_of(m, "name"));
            let route = Route {
                service: format!("{name}:{label}"),
                name,
                port,
                backends: backends(svc, slices, port_name, protocol),
            };
            for ip in &ips {
                p.listeners.insert(
                    Listener {
                        ip: Some(*ip),
                        port,
                    },
                    route.clone(),
                );
            }
            if node_ports && let Some(np) = port_u16(&sp["nodePort"]) {
                p.listeners
                    .insert(Listener { ip: None, port: np }, route.clone());
            }
        }
    }
    p
}

/// The backend a new connection goes to: uniformly at random, as
/// kube-proxy's default. `None` without backends.
pub fn pick(backends: &[SocketAddrV4], rng: &dyn Rng) -> Option<SocketAddrV4> {
    if backends.is_empty() {
        return None;
    }
    Some(backends[rng.below(backends.len() as u64) as usize])
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn svc(ns: &str, name: &str, spec: Value) -> Value {
        json!({"metadata": {"namespace": ns, "name": name}, "spec": spec})
    }

    fn slice(ns: &str, svc: &str, ports: Value, endpoints: Value) -> Value {
        json!({
            "metadata": {"namespace": ns, "name": format!("{svc}-x"), "labels": {SERVICE_NAME_LABEL: svc}},
            "addressType": "IPv4", "ports": ports, "endpoints": endpoints,
        })
    }

    fn sa(s: &str) -> SocketAddrV4 {
        s.parse().unwrap()
    }

    #[test]
    fn routes_named_ports_to_ready_endpoints_only() {
        let web = svc(
            "app",
            "web",
            json!({
                "type": "NodePort", "clusterIP": "10.128.0.10", "clusterIPs": ["10.128.0.10"],
                "ports": [
                    {"name": "http", "port": 80, "targetPort": "web", "protocol": "TCP", "nodePort": 30080},
                    {"name": "metrics", "port": 9090, "protocol": "TCP"},
                    {"name": "dns", "port": 53, "protocol": "UDP", "nodePort": 30053},
                ],
            }),
        );
        // The pods resolve the named target port differently: two slices.
        let s1 = slice(
            "app",
            "web",
            json!([{"name": "http", "port": 8080, "protocol": "TCP"}, {"name": "metrics", "port": 9090, "protocol": "TCP"}]),
            json!([
                {"addresses": ["10.64.0.5"], "conditions": {"ready": true}},
                {"addresses": ["10.64.0.6"], "conditions": {"ready": false, "serving": true, "terminating": true}},
                {"addresses": ["10.64.0.7"]},
            ]),
        );
        let s2 = slice(
            "app",
            "web",
            json!([{"name": "http", "port": 8081, "protocol": "TCP"}]),
            json!([{"addresses": ["10.64.0.9"], "conditions": {"ready": true}}]),
        );
        // Same Service name in another namespace, and a slice of another Service.
        let other_ns = slice(
            "other",
            "web",
            json!([{"name": "http", "port": 1, "protocol": "TCP"}]),
            json!([{"addresses": ["10.64.9.9"]}]),
        );
        let other_svc = slice(
            "app",
            "api",
            json!([{"name": "http", "port": 2, "protocol": "TCP"}]),
            json!([{"addresses": ["10.64.9.8"]}]),
        );
        let p = plan(&[&web], &[&s1, &s2, &other_ns, &other_svc]);

        assert_eq!(
            p.service_ips,
            BTreeSet::from(["10.128.0.10".parse().unwrap()])
        );
        let http = vec![
            sa("10.64.0.5:8080"),
            sa("10.64.0.7:8080"),
            sa("10.64.0.9:8081"),
        ];
        let ip = Some("10.128.0.10".parse().unwrap());
        assert_eq!(p.listeners[&Listener { ip, port: 80 }].backends, http);
        assert_eq!(
            p.listeners[&Listener { ip, port: 80 }].service,
            "app/web:http"
        );
        assert_eq!(
            p.listeners[&Listener {
                ip: None,
                port: 30080
            }]
                .backends,
            http
        );
        assert_eq!(
            p.listeners[&Listener { ip, port: 9090 }].backends,
            vec![sa("10.64.0.5:9090"), sa("10.64.0.7:9090")]
        );
        // UDP is not proxied: no listener on 53 or its node port.
        assert_eq!(p.listeners.len(), 3, "{:?}", p.listeners.keys());
    }

    #[test]
    fn node_ports_only_for_their_types_and_no_listeners_without_cluster_ip() {
        let cluster = svc(
            "d",
            "c",
            json!({"type": "ClusterIP", "clusterIP": "10.128.0.2",
            "ports": [{"port": 80, "protocol": "TCP", "nodePort": 30001}]}),
        );
        let lb = svc(
            "d",
            "lb",
            json!({"type": "LoadBalancer", "clusterIPs": ["10.128.0.3"],
            "ports": [{"port": 81, "protocol": "TCP", "nodePort": 30002}]}),
        );
        let headless = svc(
            "d",
            "h",
            json!({"clusterIP": "None", "clusterIPs": ["None"],
            "ports": [{"port": 82, "protocol": "TCP"}]}),
        );
        let ext = svc(
            "d",
            "e",
            json!({"type": "ExternalName", "externalName": "example.com"}),
        );
        let mut gone = svc(
            "d",
            "g",
            json!({"clusterIP": "10.128.0.4", "ports": [{"port": 83}]}),
        );
        gone["metadata"]["deletionTimestamp"] = json!("2026-11-29T00:00:00Z");
        let p = plan(&[&cluster, &lb, &headless, &ext, &gone], &[]);
        let keys: Vec<(Option<String>, u16)> = p
            .listeners
            .keys()
            .map(|l| (l.ip.map(|i| i.to_string()), l.port))
            .collect();
        assert_eq!(
            keys,
            vec![
                (None, 30002),
                (Some("10.128.0.2".into()), 80),
                (Some("10.128.0.3".into()), 81),
            ]
        );
        assert_eq!(
            p.listeners[&Listener {
                ip: None,
                port: 30002
            }]
                .service,
            "d/lb:81"
        );
        assert!(p.listeners.values().all(|r| r.backends.is_empty()));
        assert_eq!(p.service_ips.len(), 2);
    }

    #[test]
    fn picks_every_backend_and_none_from_nothing() {
        #[derive(Debug)]
        struct Count(std::sync::Mutex<u64>);
        impl Rng for Count {
            fn next_u64(&self) -> u64 {
                let mut n = self.0.lock().unwrap();
                *n += 1;
                // Spread over the whole range, so `below` sees large values too.
                n.wrapping_mul(0x9e37_79b9_7f4a_7c15)
            }
        }
        let rng = Count(Default::default());
        let b = [sa("10.0.0.1:1"), sa("10.0.0.2:1"), sa("10.0.0.3:1")];
        let picked: BTreeSet<SocketAddrV4> = (0..64).filter_map(|_| pick(&b, &rng)).collect();
        assert_eq!(picked.len(), 3);
        assert_eq!(pick(&[], &rng), None);
    }
}
