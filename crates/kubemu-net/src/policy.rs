//! Which connections the cluster's NetworkPolicies allow (ADR 0037): one
//! decision per new connection, asked by the Service proxy, cluster DNS
//! and the shell's NFQUEUE reader. A port of kind's enforcer,
//! kube-network-policies (`pkg/networkpolicy`), which follows upstream's
//! semantics:
//!
//! - A pod is isolated in a direction when a policy of its namespace
//!   selects it with that direction in `policyTypes`. Its connections in
//!   that direction need a rule of one of those policies; a connection
//!   needs the source's egress and the destination's ingress.
//! - A rule allows a connection when one of its ports and one of its
//!   peers match; no ports means every port, no peers every peer. An
//!   `ipBlock` matches the other end's address, a pod's too; pod and
//!   namespace selectors match pods only. Named ports are the destination
//!   pod's container ports.
//! - Pods are found by IP among those that hold one: not `hostNetwork`,
//!   not finished; of several with one IP, the one not being deleted,
//!   then the running one.
//!
//! kubemu's own rules (ADR 0037): connections the node (the cluster's
//! gateway) opens are always allowed, as kind accepts what root on the
//! node opens; a pod's connections to the node are egress like any other,
//! allowed by `ipBlock` only; DNS is a virtual pod `kube-system/kube-dns`
//! ([`View::decide_dns`]). A pod reaching its own IP goes over its
//! loopback and is never asked about; one reaching itself through a
//! Service is decided like any other connection, as on kind (ADR 0037,
//! amended).

use std::collections::BTreeMap;
use std::fmt;
use std::net::Ipv4Addr;

use serde_json::{Map, Value, json};

use crate::{Cidr, selector_matches};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Protocol {
    Tcp,
    Udp,
    Sctp,
}

impl Protocol {
    pub fn as_str(self) -> &'static str {
        match self {
            Protocol::Tcp => "TCP",
            Protocol::Udp => "UDP",
            Protocol::Sctp => "SCTP",
        }
    }
}

/// A new connection: its first packet's addresses and destination port.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Conn {
    pub src: Ipv4Addr,
    pub dst: Ipv4Addr,
    pub protocol: Protocol,
    pub port: u16,
}

impl Conn {
    /// The connection the Service proxy decides (ADR 0037 B1): from the
    /// client to the backend it picked, as after kube-proxy's DNAT.
    pub fn proxied(client: Ipv4Addr, backend: std::net::SocketAddrV4) -> Conn {
        Conn {
            src: client,
            dst: *backend.ip(),
            protocol: Protocol::Tcp,
            port: backend.port(),
        }
    }

    /// The connection an IPv4 packet opens, as the NFQUEUE reader gets it
    /// (from the IP header on): `None` for other protocols (ICMP and the
    /// rest, which kubemu lets through), fragments after the first, and
    /// packets too short to hold the destination port.
    pub fn of_packet(p: &[u8]) -> Option<Conn> {
        if p.len() < 20 || p[0] >> 4 != 4 {
            return None;
        }
        let ihl = usize::from(p[0] & 0x0f) * 4;
        let frag_offset = u16::from_be_bytes([p[6], p[7]]) & 0x1fff;
        let protocol = match p[9] {
            6 => Protocol::Tcp,
            17 => Protocol::Udp,
            132 => Protocol::Sctp,
            _ => return None,
        };
        if ihl < 20 || frag_offset != 0 {
            return None;
        }
        let port = p.get(ihl + 2..ihl + 4)?;
        Some(Conn {
            src: Ipv4Addr::new(p[12], p[13], p[14], p[15]),
            dst: Ipv4Addr::new(p[16], p[17], p[18], p[19]),
            protocol,
            port: u16::from_be_bytes([port[0], port[1]]),
        })
    }

    /// The source port of the packet [`Conn::of_packet`] reads, which
    /// with its source address names the connection to the Service proxy.
    pub fn source_port(p: &[u8]) -> Option<u16> {
        let ihl = usize::from(*p.first()? & 0x0f) * 4;
        let port = p.get(ihl..ihl + 2)?;
        Some(u16::from_be_bytes([port[0], port[1]]))
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Verdict {
    pub allowed: bool,
    /// Why, for logs and reports: the policies that allowed it, the pod
    /// whose policies denied it, or a rule (`node`, `not isolated`).
    pub by: String,
}

impl fmt::Display for Verdict {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let what = if self.allowed { "allowed" } else { "denied" };
        write!(f, "{what} ({})", self.by)
    }
}

/// One end of a connection.
#[derive(Clone, Copy, Debug)]
enum End<'v> {
    Pod(&'v Value),
    Node,
    Other,
}

/// The objects decisions are made from: a cluster's pods, namespaces and
/// NetworkPolicies, and its node address (the gateway).
#[derive(Debug)]
pub struct View<'a> {
    node: Ipv4Addr,
    pods: BTreeMap<Ipv4Addr, &'a Value>,
    /// Namespace name to its labels.
    namespaces: BTreeMap<&'a str, &'a Value>,
    /// Namespace to its policies, by name.
    policies: BTreeMap<&'a str, Vec<&'a Value>>,
    dns: Value,
}

fn str_at<'v>(v: &'v Value, k: &str) -> &'v str {
    v[k].as_str().unwrap_or("")
}

fn list(v: &Value) -> &[Value] {
    v.as_array().map(Vec::as_slice).unwrap_or_default()
}

fn labels(v: &Value) -> Option<&Map<String, Value>> {
    v["metadata"]["labels"].as_object()
}

/// `ownershipRank`: how likely a pod is to still hold its IPs.
fn rank(pod: &Value) -> u8 {
    u8::from(pod["metadata"]["deletionTimestamp"].is_null()) * 2
        + u8::from(pod["status"]["phase"] == "Running")
}

impl<'a> View<'a> {
    pub fn new(
        node: Ipv4Addr,
        pods: &[&'a Value],
        namespaces: &[&'a Value],
        policies: &[&'a Value],
    ) -> Self {
        let mut by_ip: BTreeMap<Ipv4Addr, &'a Value> = BTreeMap::new();
        for &p in pods {
            if p["spec"]["hostNetwork"] == true
                || matches!(p["status"]["phase"].as_str(), Some("Succeeded" | "Failed"))
            {
                continue;
            }
            for ip in list(&p["status"]["podIPs"]) {
                let Some(ip) = ip["ip"].as_str().and_then(|s| s.parse().ok()) else {
                    continue;
                };
                let e = by_ip.entry(ip).or_insert(p);
                if rank(p) > rank(e) {
                    *e = p;
                }
            }
        }
        let mut by_ns: BTreeMap<&'a str, Vec<&'a Value>> = BTreeMap::new();
        for &np in policies {
            by_ns
                .entry(str_at(&np["metadata"], "namespace"))
                .or_default()
                .push(np);
        }
        for v in by_ns.values_mut() {
            v.sort_by_key(|np| str_at(&np["metadata"], "name"));
        }
        View {
            node,
            pods: by_ip,
            namespaces: namespaces
                .iter()
                .map(|n| (str_at(&n["metadata"], "name"), &n["metadata"]["labels"]))
                .collect(),
            policies: by_ns,
            dns: json!({
                "metadata": {"namespace": "kube-system", "name": "kube-dns",
                             "labels": {"k8s-app": "kube-dns"}},
                "spec": {"containers": [{"name": "coredns", "ports": [
                    {"name": "dns", "containerPort": 53, "protocol": "UDP"},
                    {"name": "dns-tcp", "containerPort": 53, "protocol": "TCP"},
                ]}]},
            }),
        }
    }

    fn end(&self, ip: Ipv4Addr) -> End<'_> {
        if ip == self.node {
            End::Node
        } else if let Some(p) = self.pods.get(&ip) {
            End::Pod(p)
        } else {
            End::Other
        }
    }

    /// Whether `c` may be opened.
    pub fn decide(&self, c: &Conn) -> Verdict {
        self.between(self.end(c.src), self.end(c.dst), c)
    }

    /// Whether a connection whose first packet came in from a pod's side
    /// of the bridge may be opened (the NFQUEUE path). Its source is a
    /// pod whatever address it claims: one claiming the node's is
    /// dropped, so a pod with `CAP_NET_RAW` cannot pass as the node.
    /// Queries to cluster DNS pass, since DNS decides per query
    /// ([`View::decide_dns`]).
    pub fn decide_from_pod(&self, c: &Conn) -> Verdict {
        if c.src == self.node {
            return Verdict {
                allowed: false,
                by: "a pod claimed the node's address".to_owned(),
            };
        }
        if c.dst == self.node && c.protocol == Protocol::Udp && c.port == 53 {
            return allow("DNS decides per query");
        }
        self.decide(c)
    }

    /// Whether `src` may query cluster DNS over `protocol`: egress to the
    /// virtual pod `kube-system/kube-dns` (labels `k8s-app: kube-dns`,
    /// ports `dns` UDP 53 and `dns-tcp` TCP 53) at the node's address,
    /// and that pod's ingress under `kube-system`'s policies.
    pub fn decide_dns(&self, src: Ipv4Addr, protocol: Protocol) -> Verdict {
        let c = Conn {
            src,
            dst: self.node,
            protocol,
            port: 53,
        };
        self.between(self.end(src), End::Pod(&self.dns), &c)
    }

    fn between(&self, src: End<'_>, dst: End<'_>, c: &Conn) -> Verdict {
        // ADR 0037 (amended): what the node opens is allowed; what pods
        // open to it goes through their egress, the node matching
        // `ipBlock` only.
        if matches!(src, End::Node) {
            return allow("node");
        }
        let dst_pod = match dst {
            End::Pod(p) => Some(p),
            _ => None,
        };
        let mut by = Vec::new();
        if let End::Pod(p) = src {
            match self.direction(p, "Egress", dst, c.dst, dst_pod, c) {
                Isolation::None => {}
                Isolation::Allowed(name) => by.push(format!("egress by {name}")),
                Isolation::Denied => return deny(p, "egress"),
            }
        }
        if let End::Pod(p) = dst {
            match self.direction(p, "Ingress", src, c.src, Some(p), c) {
                Isolation::None => {}
                Isolation::Allowed(name) => by.push(format!("ingress by {name}")),
                Isolation::Denied => return deny(p, "ingress"),
            }
        }
        if by.is_empty() {
            allow("not isolated")
        } else {
            allow(&by.join(", "))
        }
    }

    /// `EvaluatePolicyDirection` for `subject` in `dir` (`Ingress` or
    /// `Egress`), with `peer` at `peer_ip` on the other end and named
    /// ports resolved on `port_pod`.
    fn direction(
        &self,
        subject: &Value,
        dir: &str,
        peer: End<'_>,
        peer_ip: Ipv4Addr,
        port_pod: Option<&Value>,
        c: &Conn,
    ) -> Isolation {
        let ns = str_at(&subject["metadata"], "namespace");
        let (rules_key, peers_key) = if dir == "Egress" {
            ("egress", "to")
        } else {
            ("ingress", "from")
        };
        let mut isolated = false;
        for np in self.policies.get(ns).into_iter().flatten() {
            let spec = &np["spec"];
            // A missing podSelector is Go's empty one: every pod.
            let sel = &spec["podSelector"];
            if !(sel.is_null() || selector_matches(sel, labels(subject)))
                || !list(&spec["policyTypes"]).iter().any(|t| t == dir)
            {
                continue;
            }
            isolated = true;
            let allows = list(&spec[rules_key]).iter().any(|rule| {
                ports_match(list(&rule["ports"]), port_pod, c)
                    && self.peers_match(list(&rule[peers_key]), ns, peer, peer_ip)
            });
            if allows {
                return Isolation::Allowed(format!("{ns}/{}", str_at(&np["metadata"], "name")));
            }
        }
        if isolated {
            Isolation::Denied
        } else {
            Isolation::None
        }
    }

    fn peers_match(&self, peers: &[Value], policy_ns: &str, peer: End<'_>, ip: Ipv4Addr) -> bool {
        if peers.is_empty() {
            return true;
        }
        peers.iter().any(|p| {
            if !p["ipBlock"].is_null() {
                return ip_block(&p["ipBlock"], ip);
            }
            let End::Pod(pod) = peer else {
                return false;
            };
            let (pods, nss) = (&p["podSelector"], &p["namespaceSelector"]);
            let pod_ns = str_at(&pod["metadata"], "namespace");
            if !pods.is_null() {
                if !selector_matches(pods, labels(pod)) {
                    return false;
                }
                if nss.is_null() {
                    return pod_ns == policy_ns;
                }
            }
            if nss.is_null() {
                return false;
            }
            let ns_labels = self.namespaces.get(pod_ns).and_then(|l| l.as_object());
            selector_matches(nss, ns_labels)
        })
    }
}

enum Isolation {
    None,
    Allowed(String),
    Denied,
}

fn allow(by: &str) -> Verdict {
    Verdict {
        allowed: true,
        by: by.to_owned(),
    }
}

fn deny(pod: &Value, dir: &str) -> Verdict {
    let m = &pod["metadata"];
    Verdict {
        allowed: false,
        by: format!(
            "no {dir} rule of {}/{}'s policies allows it",
            str_at(m, "namespace"),
            str_at(m, "name")
        ),
    }
}

/// `evaluatePorts`.
fn ports_match(ports: &[Value], pod: Option<&Value>, c: &Conn) -> bool {
    if ports.is_empty() {
        return true;
    }
    let proto = c.protocol.as_str();
    let port = i64::from(c.port);
    ports.iter().any(|p| {
        if p["protocol"].as_str().unwrap_or("TCP") != proto {
            return false;
        }
        match &p["port"] {
            Value::Null => true,
            Value::String(name) => pod.is_some_and(|pod| {
                list(&pod["spec"]["containers"])
                    .iter()
                    .flat_map(|ct| list(&ct["ports"]))
                    .any(|cp| {
                        cp["name"] == name.as_str()
                            && cp["containerPort"].as_i64() == Some(port)
                            && cp["protocol"].as_str().unwrap_or("TCP") == proto
                    })
            }),
            n => {
                let n = n.as_i64().unwrap_or(0);
                port == n || p["endPort"].as_i64().is_some_and(|e| port > n && port <= e)
            }
        }
    })
}

/// `evaluateIPBlocks`: in `cidr` and in no `except`. IPv6 blocks never
/// match (kubemu is IPv4-only).
fn ip_block(b: &Value, ip: Ipv4Addr) -> bool {
    let contains = |s: &Value| parse_cidr(s.as_str().unwrap_or("")).is_some_and(|c| c.contains(ip));
    contains(&b["cidr"]) && !list(&b["except"]).iter().any(contains)
}

/// An IPv4 `a.b.c.d/n`, `n` in 0..=32, as `net.ParseCIDR` reads it.
fn parse_cidr(s: &str) -> Option<Cidr> {
    let (ip, n) = s.split_once('/')?;
    let prefix: u8 = n.parse().ok().filter(|n| *n <= 32)?;
    Some(Cidr::containing(ip.parse().ok()?, prefix))
}

#[cfg(test)]
mod tests {
    use super::*;

    const NODE: Ipv4Addr = Ipv4Addr::new(10, 64, 0, 1);
    const WEB: Ipv4Addr = Ipv4Addr::new(10, 64, 0, 2);
    const DB: Ipv4Addr = Ipv4Addr::new(10, 64, 0, 3);

    fn pod(ns: &str, name: &str, app: &str, ip: Ipv4Addr) -> Value {
        json!({"metadata": {"namespace": ns, "name": name, "labels": {"app": app}},
               "spec": {"containers": [{"name": "c", "ports": [{"name": "pg", "containerPort": 5432, "protocol": "TCP"}]}]},
               "status": {"phase": "Running", "podIPs": [{"ip": ip.to_string()}]}})
    }

    fn ns(name: &str) -> Value {
        json!({"metadata": {"name": name, "labels": {"kubernetes.io/metadata.name": name}}})
    }

    fn np(ns: &str, name: &str, spec: Value) -> Value {
        json!({"metadata": {"namespace": ns, "name": name}, "spec": spec})
    }

    fn tcp(src: Ipv4Addr, dst: Ipv4Addr, port: u16) -> Conn {
        Conn {
            src,
            dst,
            protocol: Protocol::Tcp,
            port,
        }
    }

    fn decide(policies: &[Value], c: Conn) -> Verdict {
        let pods = [pod("app", "web", "web", WEB), pod("app", "db", "db", DB)];
        let nss = [ns("app"), ns("kube-system")];
        let (p, n, np): (Vec<&Value>, Vec<&Value>, Vec<&Value>) = (
            pods.iter().collect(),
            nss.iter().collect(),
            policies.iter().collect(),
        );
        View::new(NODE, &p, &n, &np).decide(&c)
    }

    fn deny_all(ns: &str) -> Value {
        np(
            ns,
            "deny-all",
            json!({"podSelector": {}, "policyTypes": ["Ingress", "Egress"]}),
        )
    }

    #[test]
    fn node_and_hairpin() {
        let p = [deny_all("app")];
        assert!(!decide(&p, tcp(WEB, DB, 5432)).allowed);
        assert_eq!(decide(&p, tcp(NODE, DB, 5432)).by, "node");
        // To the node (the API server) is egress: denied, unless an
        // ipBlock holds the gateway; a selector never matches the node.
        assert!(!decide(&p, tcp(DB, NODE, 6443)).allowed);
        let to = |peer: Value| {
            np(
                "app",
                "api",
                json!({"podSelector": {}, "policyTypes": ["Egress"],
                "egress": [{"to": [peer], "ports": [{"port": 6443, "protocol": "TCP"}]}]}),
            )
        };
        let api = [
            deny_all("app"),
            to(json!({"ipBlock": {"cidr": "10.64.0.1/32"}})),
        ];
        assert_eq!(decide(&api, tcp(DB, NODE, 6443)).by, "egress by app/api");
        let sel = [deny_all("app"), to(json!({"namespaceSelector": {}}))];
        assert!(!decide(&sel, tcp(DB, NODE, 6443)).allowed);
        // A pod to itself (through a Service: over loopback it is never
        // asked) is decided by its own rules, as on kind.
        assert!(!decide(&p, tcp(DB, DB, 5432)).allowed);
        assert_eq!(decide(&[], tcp(WEB, DB, 5432)).by, "not isolated");
    }

    #[test]
    fn packets_from_pods() {
        // A TCP SYN from WEB:40000 to DB:5432 with a 24-byte IP header
        // (one option word), as NFQUEUE hands it over.
        let mut syn = vec![0x46, 0, 0, 44, 0, 1, 0x40, 0, 64, 6, 0, 0];
        syn.extend(WEB.octets());
        syn.extend(DB.octets());
        syn.extend([1, 0, 0, 0]); // the option word
        syn.extend([0x9c, 0x40, 0x15, 0x38]); // ports 40000 -> 5432
        syn.extend([0; 16]);
        let c = Conn::of_packet(&syn).unwrap();
        assert_eq!(c, tcp(WEB, DB, 5432));
        assert_eq!(Conn::source_port(&syn), Some(40000));
        // A later fragment, ICMP and a truncated header open nothing.
        let mut later = syn.clone();
        later[7] = 1;
        assert_eq!(Conn::of_packet(&later), None);
        let mut icmp = syn.clone();
        icmp[9] = 1;
        assert_eq!(Conn::of_packet(&icmp), None);
        assert_eq!(Conn::of_packet(&syn[..27]), None);

        let pods = [pod("app", "web", "web", WEB), pod("app", "db", "db", DB)];
        let nss = [ns("app")];
        let nps = [deny_all("app")];
        let (p, n, np): (Vec<&Value>, Vec<&Value>, Vec<&Value>) = (
            pods.iter().collect(),
            nss.iter().collect(),
            nps.iter().collect(),
        );
        let v = View::new(NODE, &p, &n, &np);
        assert!(!v.decide_from_pod(&c).allowed);
        // Claiming the node's address does not get a pod through, even
        // where nothing is isolated.
        let empty = View::new(NODE, &p, &n, &[]);
        assert!(!empty.decide_from_pod(&tcp(NODE, DB, 5432)).allowed);
        assert!(empty.decide_from_pod(&tcp(WEB, DB, 5432)).allowed);
        // DNS on the node passes to the DNS server; other ports on the
        // node are egress.
        let dns = Conn {
            protocol: Protocol::Udp,
            ..tcp(WEB, NODE, 53)
        };
        assert!(v.decide_from_pod(&dns).allowed);
        assert!(!v.decide_from_pod(&tcp(WEB, NODE, 53)).allowed);
        assert!(!v.decide_from_pod(&tcp(WEB, NODE, 6443)).allowed);
    }

    #[test]
    fn verdicts_name_the_deciding_policy_or_pod() {
        let allow = np(
            "app",
            "db-from-web",
            json!({"podSelector": {"matchLabels": {"app": "db"}},
            "policyTypes": ["Ingress"],
            "ingress": [{"from": [{"podSelector": {"matchLabels": {"app": "web"}}}], "ports": [{"port": "pg", "protocol": "TCP"}]}]}),
        );
        let v = decide(std::slice::from_ref(&allow), tcp(WEB, DB, 5432));
        assert_eq!(v.to_string(), "allowed (ingress by app/db-from-web)");
        let v = decide(&[allow], tcp(WEB, DB, 5433));
        assert_eq!(
            v.to_string(),
            "denied (no ingress rule of app/db's policies allows it)"
        );
    }

    #[test]
    fn end_port_is_inclusive() {
        let range = np(
            "app",
            "range",
            json!({"podSelector": {"matchLabels": {"app": "db"}},
            "policyTypes": ["Ingress"], "ingress": [{"ports": [{"port": 5000, "endPort": 5432, "protocol": "TCP"}]}]}),
        );
        let p = [range];
        assert!(decide(&p, tcp(WEB, DB, 5432)).allowed);
        assert!(decide(&p, tcp(WEB, DB, 5000)).allowed);
        assert!(!decide(&p, tcp(WEB, DB, 5433)).allowed);
        assert!(!decide(&p, tcp(WEB, DB, 4999)).allowed);
    }

    #[test]
    fn dns_is_the_kube_dns_pod() {
        let pods = [pod("app", "web", "web", WEB)];
        let nss = [ns("app"), ns("kube-system")];
        let view = |policies: &[Value]| {
            let (p, n, np): (Vec<&Value>, Vec<&Value>, Vec<&Value>) = (
                pods.iter().collect(),
                nss.iter().collect(),
                policies.iter().collect(),
            );
            View::new(NODE, &p, &n, &np)
                .decide_dns(WEB, Protocol::Udp)
                .allowed
        };
        // Default deny egress breaks DNS, as on kind.
        assert!(view(&[]));
        assert!(!view(&[deny_all("app")]));
        // The usual allowances: kube-system with k8s-app: kube-dns on the
        // named port; or port 53 to anyone; or the node's address.
        let to = |peer: Value, ports: Value| {
            np(
                "app",
                "dns",
                json!({"podSelector": {}, "policyTypes": ["Egress"],
                "egress": [{"to": [peer], "ports": ports}]}),
            )
        };
        let kube_dns = json!({"namespaceSelector": {"matchLabels": {"kubernetes.io/metadata.name": "kube-system"}},
                              "podSelector": {"matchLabels": {"k8s-app": "kube-dns"}}});
        assert!(view(&[
            deny_all("app"),
            to(
                kube_dns.clone(),
                json!([{"port": "dns", "protocol": "UDP"}])
            )
        ]));
        assert!(!view(&[
            deny_all("app"),
            to(
                kube_dns.clone(),
                json!([{"port": "dns-tcp", "protocol": "TCP"}])
            )
        ]));
        assert!(!view(&[
            deny_all("app"),
            to(
                json!({"podSelector": {"matchLabels": {"k8s-app": "kube-dns"}}}),
                json!([])
            )
        ]));
        assert!(view(&[
            deny_all("app"),
            to(json!({"ipBlock": {"cidr": "10.64.0.1/32"}}), json!([]))
        ]));
        let any_53 = np(
            "app",
            "dns",
            json!({"podSelector": {}, "policyTypes": ["Egress"],
            "egress": [{"ports": [{"port": 53, "protocol": "UDP"}]}]}),
        );
        assert!(view(&[deny_all("app"), any_53]));
        // kube-system's own ingress policies apply to the virtual pod.
        assert!(!view(&[deny_all("kube-system")]));
    }
}
