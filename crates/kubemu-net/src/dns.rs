//! Cluster DNS (ADR 0003): what the server on the bridge gateway answers,
//! decided here from the stored Services and EndpointSlices; the shell
//! only moves datagrams and forwards what [`answer`] hands back.
//!
//! - `<svc>.<ns>.svc.<domain>` `A`: the Service's cluster IPs; for a
//!   headless Service, its ready endpoints' addresses. `ExternalName`
//!   Services answer with a `CNAME` (any query type).
//! - `<hostname>.<svc>.<ns>.svc.<domain>` `A`: a headless Service's ready
//!   endpoint with that `hostname` (StatefulSet pods).
//! - Other types for a known name: no records (NODATA); unknown names
//!   inside the domain: NXDOMAIN. Both authoritative.
//! - Names outside the domain go upstream ([`Answer::Forward`]); the
//!   pod's search path is applied by its own resolver ([`resolv_conf`]).
//!
//! Not served yet: pod `A` records (`a-b-c-d.<ns>.pod.<domain>`), `SRV`
//! records, reverse (`PTR`) lookups.

use std::collections::BTreeSet;
use std::net::Ipv4Addr;

use hickory_proto::op::{Message, MessageType, Metadata, OpCode, ResponseCode};
use hickory_proto::rr::rdata::{A, CNAME};
use hickory_proto::rr::{Name, RData, Record, RecordType};
use serde_json::Value;

use crate::proxy::{SERVICE_NAME_LABEL, cluster_ips};

/// The default cluster domain.
pub const DEFAULT_DOMAIN: &str = "cluster.local";

/// TTL of every record, as CoreDNS's `kubernetes` plugin.
const TTL: u32 = 5;

/// What to do with a query.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Answer {
    /// Reply with this message.
    Reply(Vec<u8>),
    /// Not in the cluster domain: send the query upstream unchanged and
    /// relay the reply.
    Forward,
    /// Not a DNS query worth a reply.
    Drop,
}

/// The `resolv.conf` of a pod in namespace `ns`, resolving through
/// `nameserver` (the bridge gateway), as the kubelet writes it for
/// `dnsPolicy: ClusterFirst`.
pub fn resolv_conf(nameserver: Ipv4Addr, ns: &str, domain: &str) -> String {
    format!(
        "search {ns}.svc.{domain} svc.{domain} {domain}\nnameserver {nameserver}\noptions ndots:5\n"
    )
}

/// The `nameserver` addresses of a `resolv.conf` (IPv4 only).
pub fn nameservers(resolv: &str) -> Vec<Ipv4Addr> {
    resolv
        .lines()
        .filter_map(|l| l.trim().strip_prefix("nameserver"))
        .filter_map(|v| v.trim().parse().ok())
        .collect()
}

/// A pod's `resolv.conf` by its `dnsPolicy` and `dnsConfig`, as the
/// kubelet builds it: `ClusterFirst` (the default) uses cluster DNS at
/// `nameserver`, except on a `hostNetwork` pod, which only
/// `ClusterFirstWithHostNet` gives it; `Default` copies the host's `host`
/// file; `None` only `dnsConfig`. `dnsConfig` nameservers and searches are
/// appended, its options replace those of the same name.
pub fn pod_resolv_conf(pod: &Value, nameserver: Ipv4Addr, domain: &str, host: &str) -> String {
    let spec = &pod["spec"];
    let ns = pod["metadata"]["namespace"].as_str().unwrap_or("default");
    let policy = spec["dnsPolicy"].as_str().unwrap_or("ClusterFirst");
    let base = match policy {
        "Default" => host.to_owned(),
        "ClusterFirst" if spec["hostNetwork"] == true => host.to_owned(),
        "None" => String::new(),
        _ => resolv_conf(nameserver, ns, domain),
    };
    let mut servers: Vec<String> = Vec::new();
    let mut searches: Vec<String> = Vec::new();
    let mut options: Vec<(String, Option<String>)> = Vec::new();
    for l in base.lines() {
        let mut w = l.split_whitespace();
        match w.next() {
            Some("nameserver") => servers.extend(w.next().map(str::to_owned)),
            Some("search") => searches = w.map(str::to_owned).collect(),
            Some("options") => options.extend(w.map(|o| match o.split_once(':') {
                Some((k, v)) => (k.to_owned(), Some(v.to_owned())),
                None => (o.to_owned(), None),
            })),
            _ => {}
        }
    }
    let cfg = &spec["dnsConfig"];
    let strs = |k: &str| -> Vec<String> {
        cfg[k]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|v| v.as_str().map(str::to_owned))
            .collect()
    };
    servers.extend(strs("nameservers"));
    searches.extend(strs("searches"));
    for o in cfg["options"].as_array().into_iter().flatten() {
        let Some(name) = o["name"].as_str() else {
            continue;
        };
        let value = o["value"].as_str().map(str::to_owned);
        match options.iter_mut().find(|(k, _)| k == name) {
            Some(e) => e.1 = value,
            None => options.push((name.to_owned(), value)),
        }
    }
    let mut out = String::new();
    if !searches.is_empty() {
        out.push_str(&format!("search {}\n", searches.join(" ")));
    }
    for s in servers {
        out.push_str(&format!("nameserver {s}\n"));
    }
    if !options.is_empty() {
        let o: Vec<String> = options
            .into_iter()
            .map(|(k, v)| v.map_or(k.clone(), |v| format!("{k}:{v}")))
            .collect();
        out.push_str(&format!("options {}\n", o.join(" ")));
    }
    out
}

/// Answers the DNS message `query` from `services` and `slices`.
pub fn answer(query: &[u8], domain: &str, services: &[&Value], slices: &[&Value]) -> Answer {
    let Ok(req) = Message::from_vec(query) else {
        return Answer::Drop;
    };
    if req.metadata.message_type != MessageType::Query {
        return Answer::Drop;
    }
    let mut resp = Message::new(req.metadata.id, MessageType::Response, req.metadata.op_code);
    resp.metadata = Metadata::response_from_request(&req.metadata);
    resp.metadata.recursion_available = true;
    let [q] = req.queries.as_slice() else {
        resp.metadata.response_code = ResponseCode::FormErr;
        return reply(resp);
    };
    resp.add_query(q.clone());
    if req.metadata.op_code != OpCode::Query {
        resp.metadata.response_code = ResponseCode::NotImp;
        return reply(resp);
    }
    let qname = q.name().to_lowercase();
    let ascii = qname.to_ascii();
    let name = ascii.trim_end_matches('.');
    let domain = domain.trim_end_matches('.').to_ascii_lowercase();
    let Some(local) = name
        .strip_suffix(domain.as_str())
        .and_then(|l| l.strip_suffix('.').or(l.is_empty().then_some("")))
    else {
        return Answer::Forward;
    };
    resp.metadata.authoritative = true;
    match lookup(local, services, slices) {
        None => resp.metadata.response_code = ResponseCode::NXDomain,
        Some(Found::Cname(target)) => match Name::from_ascii(format!("{target}.")) {
            Ok(t) => {
                resp.add_answer(Record::from_rdata(
                    q.name().clone(),
                    TTL,
                    RData::CNAME(CNAME(t)),
                ));
            }
            Err(_) => resp.metadata.response_code = ResponseCode::ServFail,
        },
        Some(Found::Ips(ips)) => {
            if q.query_type() == RecordType::A || q.query_type() == RecordType::ANY {
                for ip in ips {
                    resp.add_answer(Record::from_rdata(q.name().clone(), TTL, RData::A(A(ip))));
                }
            }
        }
    }
    reply(resp)
}

/// A query's question: its name (lowercase, without the trailing dot) and
/// type, for the DNS fault point (ADR 0034). `None` for anything but a
/// one-question query.
pub fn question(query: &[u8]) -> Option<(String, String)> {
    let req = Message::from_vec(query).ok()?;
    let [q] = req.queries.as_slice() else {
        return None;
    };
    (req.metadata.message_type == MessageType::Query).then(|| {
        let name = q.name().to_lowercase().to_ascii();
        (
            name.trim_end_matches('.').to_owned(),
            q.query_type().to_string(),
        )
    })
}

/// An injected failure (ADR 0034): `query` answered with SERVFAIL, or
/// with an authoritative NXDOMAIN.
pub fn failure(query: &[u8], nxdomain: bool) -> Answer {
    let Ok(req) = Message::from_vec(query) else {
        return Answer::Drop;
    };
    let mut resp = Message::new(req.metadata.id, MessageType::Response, req.metadata.op_code);
    resp.metadata = Metadata::response_from_request(&req.metadata);
    resp.metadata.recursion_available = true;
    for q in &req.queries {
        resp.add_query(q.clone());
    }
    if nxdomain {
        resp.metadata.authoritative = true;
        resp.metadata.response_code = ResponseCode::NXDomain;
    } else {
        resp.metadata.response_code = ResponseCode::ServFail;
    }
    reply(resp)
}

fn reply(m: Message) -> Answer {
    m.to_vec().map_or(Answer::Drop, Answer::Reply)
}

enum Found {
    /// The name exists; these are its addresses (maybe none).
    Ips(BTreeSet<Ipv4Addr>),
    Cname(String),
}

/// `local` is the query name without the cluster domain.
fn lookup(local: &str, services: &[&Value], slices: &[&Value]) -> Option<Found> {
    let labels: Vec<&str> = if local.is_empty() {
        Vec::new()
    } else {
        local.split('.').collect()
    };
    // `<domain>`, `svc.<domain>`, `<ns>.svc.<domain>` exist without records.
    match labels.as_slice() {
        [] | ["svc"] => return Some(Found::Ips(BTreeSet::new())),
        [ns, "svc"] => {
            let known = services.iter().any(|s| s["metadata"]["namespace"] == *ns);
            return known.then(|| Found::Ips(BTreeSet::new()));
        }
        _ => {}
    }
    let (host, svc, ns) = match labels.as_slice() {
        [svc, ns, "svc"] => (None, *svc, *ns),
        [host, svc, ns, "svc"] => (Some(*host), *svc, *ns),
        _ => return None,
    };
    let s = services.iter().find(|s| {
        let m = &s["metadata"];
        m["namespace"] == ns && m["name"] == svc && !m["deletionTimestamp"].is_string()
    })?;
    let spec = &s["spec"];
    if spec["type"] == "ExternalName" {
        return match host {
            None => spec["externalName"]
                .as_str()
                .map(|t| Found::Cname(t.trim_end_matches('.').to_owned())),
            Some(_) => None,
        };
    }
    let ips = cluster_ips(s);
    if host.is_none() && !ips.is_empty() {
        return Some(Found::Ips(ips.into_iter().collect()));
    }
    // Headless: the ready endpoints, or the one with that hostname.
    let mut out = BTreeSet::new();
    for sl in slices {
        let m = &sl["metadata"];
        if m["namespace"] != ns || m["labels"][SERVICE_NAME_LABEL].as_str() != Some(svc) {
            continue;
        }
        for e in sl["endpoints"].as_array().into_iter().flatten() {
            if e["conditions"]["ready"] == false {
                continue;
            }
            if let Some(h) = host
                && e["hostname"].as_str() != Some(h)
            {
                continue;
            }
            out.extend(
                e["addresses"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|a| a.as_str()?.parse::<Ipv4Addr>().ok()),
            );
        }
    }
    if host.is_some() && out.is_empty() {
        return None;
    }
    Some(Found::Ips(out))
}

#[cfg(test)]
mod tests {
    use super::*;
    use hickory_proto::op::Query;
    use serde_json::json;

    fn query(name: &str, t: RecordType) -> Vec<u8> {
        let mut m = Message::new(4242, MessageType::Query, OpCode::Query);
        m.metadata.recursion_desired = true;
        m.add_query(Query::query(Name::from_ascii(name).unwrap(), t));
        m.to_vec().unwrap()
    }

    fn parse(a: Answer) -> Message {
        match a {
            Answer::Reply(b) => Message::from_vec(&b).unwrap(),
            other => panic!("not a reply: {other:?}"),
        }
    }

    fn a_records(m: &Message) -> Vec<String> {
        m.answers
            .iter()
            .map(|r| match &r.data {
                RData::A(a) => a.0.to_string(),
                RData::CNAME(c) => format!("CNAME {}", c.0),
                other => format!("{other:?}"),
            })
            .collect()
    }

    fn fixtures() -> (Vec<Value>, Vec<Value>) {
        let services = vec![
            json!({"metadata": {"namespace": "app", "name": "web"},
                   "spec": {"clusterIP": "10.128.0.10", "clusterIPs": ["10.128.0.10"]}}),
            json!({"metadata": {"namespace": "app", "name": "db"},
                   "spec": {"clusterIP": "None", "clusterIPs": ["None"]}}),
            json!({"metadata": {"namespace": "app", "name": "ext"},
                   "spec": {"type": "ExternalName", "externalName": "example.com."}}),
            // Same name, other namespace.
            json!({"metadata": {"namespace": "other", "name": "web"},
                   "spec": {"clusterIP": "10.128.0.99"}}),
        ];
        let slices = vec![json!({
            "metadata": {"namespace": "app", "name": "db-1", "labels": {SERVICE_NAME_LABEL: "db"}},
            "addressType": "IPv4",
            "endpoints": [
                {"addresses": ["10.64.0.8"], "hostname": "db-0", "conditions": {"ready": true}},
                {"addresses": ["10.64.0.7"], "hostname": "db-1", "conditions": {"ready": true}},
                {"addresses": ["10.64.0.6"], "hostname": "db-2", "conditions": {"ready": false}},
            ],
        })];
        (services, slices)
    }

    fn ask(name: &str, t: RecordType) -> Answer {
        let (services, slices) = fixtures();
        let s: Vec<&Value> = services.iter().collect();
        let sl: Vec<&Value> = slices.iter().collect();
        answer(&query(name, t), DEFAULT_DOMAIN, &s, &sl)
    }

    #[test]
    fn services_by_name() {
        let m = parse(ask("web.app.svc.cluster.local.", RecordType::A));
        assert_eq!(m.metadata.id, 4242);
        assert_eq!(m.metadata.message_type, MessageType::Response);
        assert!(m.metadata.authoritative && m.metadata.recursion_desired);
        assert_eq!(m.metadata.response_code, ResponseCode::NoError);
        assert_eq!(a_records(&m), ["10.128.0.10"]);
        assert_eq!(m.queries.len(), 1);
        // Case-insensitive; the namespace matters.
        let m = parse(ask("WEB.Other.svc.Cluster.Local.", RecordType::A));
        assert_eq!(a_records(&m), ["10.128.0.99"]);
        // Headless: ready endpoints only, sorted; and one by hostname.
        let m = parse(ask("db.app.svc.cluster.local.", RecordType::A));
        assert_eq!(a_records(&m), ["10.64.0.7", "10.64.0.8"]);
        let m = parse(ask("db-0.db.app.svc.cluster.local.", RecordType::A));
        assert_eq!(a_records(&m), ["10.64.0.8"]);
        let m = parse(ask("ext.app.svc.cluster.local.", RecordType::A));
        assert_eq!(a_records(&m), ["CNAME example.com."]);
    }

    #[test]
    fn nodata_nxdomain_and_forwarding() {
        // AAAA of a known name: NOERROR without records.
        let m = parse(ask("web.app.svc.cluster.local.", RecordType::AAAA));
        assert_eq!(m.metadata.response_code, ResponseCode::NoError);
        assert!(m.answers.is_empty());
        for n in [
            "nope.app.svc.cluster.local.",
            "web.nope.svc.cluster.local.",
            // A not-ready endpoint's hostname, and a ClusterIP Service's.
            "db-2.db.app.svc.cluster.local.",
            "x.web.app.svc.cluster.local.",
            // The search path tried on a short name (ndots:5).
            "example.com.app.svc.cluster.local.",
            "a.b.c.d.e.svc.cluster.local.",
        ] {
            let m = parse(ask(n, RecordType::A));
            assert_eq!(m.metadata.response_code, ResponseCode::NXDomain, "{n}");
            assert!(m.metadata.authoritative);
        }
        for n in [
            "cluster.local.",
            "svc.cluster.local.",
            "app.svc.cluster.local.",
        ] {
            let m = parse(ask(n, RecordType::A));
            assert_eq!(m.metadata.response_code, ResponseCode::NoError, "{n}");
        }
        assert_eq!(ask("example.com.", RecordType::A), Answer::Forward);
        // A suffix match is not enough: the label boundary counts.
        assert_eq!(ask("evilcluster.local.", RecordType::A), Answer::Forward);
        let (s, sl) = fixtures();
        let (s, sl): (Vec<&Value>, Vec<&Value>) = (s.iter().collect(), sl.iter().collect());
        assert_eq!(answer(b"\x01\x02", DEFAULT_DOMAIN, &s, &sl), Answer::Drop);
    }

    #[test]
    fn injected_failures() {
        let q = query("DB.default.svc.cluster.local.", RecordType::AAAA);
        assert_eq!(
            question(&q),
            Some(("db.default.svc.cluster.local".into(), "AAAA".into()))
        );
        for (nx, code) in [
            (false, ResponseCode::ServFail),
            (true, ResponseCode::NXDomain),
        ] {
            let m = parse(failure(&q, nx));
            assert_eq!(m.metadata.response_code, code);
            assert_eq!(m.metadata.message_type, MessageType::Response);
            assert_eq!(m.queries.len(), 1);
            assert!(m.answers.is_empty());
        }
        assert_eq!(question(b"junk"), None);
    }

    #[test]
    fn resolv_conf_by_dns_policy() {
        let gw = Ipv4Addr::new(10, 64, 0, 1);
        let host = "nameserver 1.1.1.1\nsearch corp.example\noptions edns0\n";
        let pod = |spec: Value| json!({"metadata": {"namespace": "app"}, "spec": spec});
        assert_eq!(
            pod_resolv_conf(&pod(json!({})), gw, "cluster.local", host),
            resolv_conf(gw, "app", "cluster.local")
        );
        assert_eq!(
            pod_resolv_conf(
                &pod(json!({"dnsPolicy": "Default"})),
                gw,
                "cluster.local",
                host
            ),
            "search corp.example\nnameserver 1.1.1.1\noptions edns0\n"
        );
        // hostNetwork: ClusterFirst falls back to the host's file, as
        // upstream's getPodDNSType; ClusterFirstWithHostNet keeps cluster DNS.
        assert_eq!(
            pod_resolv_conf(
                &pod(json!({"hostNetwork": true})),
                gw,
                "cluster.local",
                host
            ),
            "search corp.example\nnameserver 1.1.1.1\noptions edns0\n"
        );
        assert_eq!(
            pod_resolv_conf(
                &pod(json!({"hostNetwork": true, "dnsPolicy": "ClusterFirstWithHostNet"})),
                gw,
                "cluster.local",
                host
            ),
            resolv_conf(gw, "app", "cluster.local")
        );
        let cfg = json!({"nameservers": ["9.9.9.9"], "searches": ["x.example"],
            "options": [{"name": "ndots", "value": "2"}, {"name": "rotate"}]});
        assert_eq!(
            pod_resolv_conf(&pod(json!({"dnsConfig": cfg})), gw, "cluster.local", host),
            "search app.svc.cluster.local svc.cluster.local cluster.local x.example\nnameserver 10.64.0.1\nnameserver 9.9.9.9\noptions ndots:2 rotate\n"
        );
        assert_eq!(
            pod_resolv_conf(
                &pod(json!({"dnsPolicy": "None", "dnsConfig": {"nameservers": ["8.8.8.8"]}})),
                gw,
                "cluster.local",
                host
            ),
            "nameserver 8.8.8.8\n"
        );
        assert_eq!(nameservers(host), [Ipv4Addr::new(1, 1, 1, 1)]);
    }

    #[test]
    fn pod_resolv_conf_default() {
        assert_eq!(
            resolv_conf(Ipv4Addr::new(10, 64, 0, 1), "app", "cluster.local"),
            "search app.svc.cluster.local svc.cluster.local cluster.local\nnameserver 10.64.0.1\noptions ndots:5\n"
        );
    }
}
