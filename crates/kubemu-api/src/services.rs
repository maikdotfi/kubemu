//! Service cluster IPs (README §12.3 step 1, ADR 0003): what upstream's
//! Service REST storage does to a Service before the registry strategy
//! sees it (`pkg/registry/core/service/storage`, `beginCreate` and
//! `beginUpdate`), for a single-stack IPv4 cluster:
//!
//! - `normalizeClusterIPs`, and on update `patchAllocatedValues`: keep
//!   `clusterIP` and `clusterIPs` in step, and carry the allocated IPs
//!   over an update that leaves them out;
//! - `initIPFamilyFields`: default `ipFamilyPolicy` and `ipFamilies`, and
//!   refuse families and policies the cluster cannot serve;
//! - allocation: a requested IP must be in the Service CIDR and free, with
//!   the 1.37 allocator's messages; otherwise a free one is picked.
//!
//! - node ports (`initNodePorts`, `updateNodePorts` and the health check
//!   node port): from 30000-32767, the default `--service-node-port-range`;
//!   a requested port must be in it and free, with the allocator's
//!   messages; otherwise a free one is picked.
//!
//! What is in use comes from the cluster's stored Services: their
//! `clusterIPs`, `nodePort`s and `healthCheckNodePort`. There is no
//! separate record (no `IPAddress`, `ServiceCIDR` or range allocation
//! objects), so deleting a Service, or an update that drops a port (the
//! strategy wipes node ports on a change to a type without them), frees
//! it, and forks and snapshots carry them.

use std::collections::{BTreeMap, BTreeSet};
use std::net::Ipv4Addr;

use kubemu_env::Rng;
use kubemu_net::{Cidr, ClusterNetwork};
use kubemu_validation::field::{Cause, invalid_json};
use serde_json::{Map, Value, json};

use crate::status::{ApiError, ApiResult};

fn spec_mut(svc: &mut Value) -> &mut Map<String, Value> {
    if !svc["spec"].is_object() {
        svc["spec"] = json!({});
    }
    svc["spec"].as_object_mut().expect("set above")
}

fn str_of<'a>(spec: &'a Map<String, Value>, k: &str) -> &'a str {
    spec.get(k).and_then(Value::as_str).unwrap_or("")
}

fn strs(spec: &Map<String, Value>, k: &str) -> Vec<String> {
    spec.get(k)
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(str::to_owned)
        .collect()
}

fn set_strs(spec: &mut Map<String, Value>, k: &str, v: &[String]) {
    if v.is_empty() {
        spec.remove(k);
    } else {
        spec.insert(k.into(), json!(v));
    }
}

fn policy(spec: &Map<String, Value>) -> Option<&str> {
    spec.get("ipFamilyPolicy").and_then(Value::as_str)
}

fn needs_cluster_ip(spec: &Map<String, Value>) -> bool {
    str_of(spec, "type") != "ExternalName"
}

fn selectorless(spec: &Map<String, Value>) -> bool {
    spec.get("selector")
        .and_then(Value::as_object)
        .is_none_or(Map::is_empty)
}

/// `familyOf`, for IPs that passed validation.
fn family_of(ip: &str) -> &'static str {
    match ip.parse::<std::net::IpAddr>() {
        Ok(std::net::IpAddr::V6(a)) if a.to_ipv4_mapped().is_none() => "IPv6",
        _ => "IPv4",
    }
}

fn invalid_service(svc: &Value, causes: Vec<Cause>) -> ApiError {
    ApiError::invalid("Service", "", crate::object::name(svc), causes)
}

/// What the stored Services hold. On an update that includes the
/// Service's own: upstream frees them only once the update commits, so a
/// newly allocated IP or port cannot be one the Service has now.
pub(crate) struct InUse {
    pub ips: BTreeSet<Ipv4Addr>,
    pub node_ports: BTreeSet<i64>,
}

pub(crate) fn in_use<'a>(services: impl Iterator<Item = &'a Value>) -> InUse {
    let empty = Map::new();
    let mut u = InUse {
        ips: BTreeSet::new(),
        node_ports: BTreeSet::new(),
    };
    for s in services {
        let spec = s["spec"].as_object().unwrap_or(&empty);
        u.ips.extend(
            strs(spec, "clusterIPs")
                .iter()
                .filter_map(|ip| ip.parse::<Ipv4Addr>().ok()),
        );
        u.node_ports.extend(node_ports(spec));
        u.node_ports
            .extend(Some(int_of(spec, "healthCheckNodePort")).filter(|&p| p != 0));
    }
    u
}

/// `beginCreate`: normalize, default families, allocate.
pub(crate) fn begin_create(
    svc: &mut Value,
    net: &ClusterNetwork,
    used: &InUse,
    dry_run: bool,
    rng: &dyn Rng,
) -> ApiResult<()> {
    let spec = spec_mut(svc);
    // normalizeClusterIPs, create.
    let ip = str_of(spec, "clusterIP").to_owned();
    if !ip.is_empty() && strs(spec, "clusterIPs").is_empty() {
        spec.insert("clusterIPs".into(), json!([ip]));
    }
    init_ip_families(svc, None)?;
    alloc_cluster_ips(svc, net.service_cidr, &used.ips, dry_run, rng)?;
    // txnAllocNodePorts.
    let mut op = PortOp::new(&used.node_ports, dry_run, rng);
    if matches!(str_of(spec_mut(svc), "type"), "NodePort" | "LoadBalancer") {
        init_node_ports(svc, &mut op)?;
    }
    if needs_health_check(spec_mut(svc)) {
        alloc_health_check_node_port(svc, &mut op)?;
    }
    Ok(())
}

/// `beginUpdate`: carry allocated values over, normalize, default
/// families, allocate a cluster IP when an ExternalName Service gets a
/// type that needs one, and node ports for the ports that lack them.
pub(crate) fn begin_update(
    svc: &mut Value,
    old: &Value,
    net: &ClusterNetwork,
    used: &InUse,
    dry_run: bool,
    rng: &dyn Rng,
) -> ApiResult<()> {
    let empty = Map::new();
    let old_spec = old["spec"].as_object().unwrap_or(&empty);
    let (old_ip, old_ips) = (str_of(old_spec, "clusterIP"), strs(old_spec, "clusterIPs"));
    let spec = spec_mut(svc);
    // patchAllocatedValues.
    if needs_cluster_ip(old_spec) && needs_cluster_ip(spec) {
        if str_of(spec, "clusterIP").is_empty() {
            spec.insert("clusterIP".into(), json!(old_ip));
        }
        if strs(spec, "clusterIPs").is_empty() && !old_ips.is_empty() {
            set_strs(spec, "clusterIPs", &old_ips);
        }
    }
    patch_node_ports(spec, old_spec);
    // normalizeClusterIPs, update.
    let ip = str_of(spec, "clusterIP").to_owned();
    let ips = strs(spec, "clusterIPs");
    if !old_ips.is_empty() && ips.is_empty() && old_ip == ip {
        set_strs(spec, "clusterIPs", &old_ips);
    }
    if old_ip != ip {
        let same = strs(spec, "clusterIPs") == old_ips;
        if !old_ip.is_empty() && ip.is_empty() {
            if same {
                spec.remove("clusterIPs");
            }
        } else if same {
            set_strs(spec, "clusterIPs", &[ip]);
        }
    }
    init_ip_families(svc, Some(old_spec))?;
    if !needs_cluster_ip(old_spec) && needs_cluster_ip(spec_mut(svc)) {
        alloc_cluster_ips(svc, net.service_cidr, &used.ips, dry_run, rng)?;
    } else {
        upgrade_cluster_ips(svc, old_spec, net.service_cidr, &used.ips, dry_run, rng)?;
    }
    // txnUpdateNodePorts.
    let mut op = PortOp::new(&used.node_ports, dry_run, rng);
    if matches!(str_of(spec_mut(svc), "type"), "NodePort" | "LoadBalancer") {
        update_node_ports(svc, old_spec, &mut op)?;
    }
    if !needs_health_check(old_spec) && needs_health_check(spec_mut(svc)) {
        alloc_health_check_node_port(svc, &mut op)?;
    }
    Ok(())
}

/// `isMatchingPreferDualStackClusterIPFields`: an update that leaves a
/// PreferDualStack Service's IPs and families alone is not re-examined.
fn matching_prefer_dual_stack(spec: &Map<String, Value>, old: Option<&Map<String, Value>>) -> bool {
    let Some(old) = old else { return false };
    let Some(p) = policy(spec) else { return false };
    let ty = str_of(spec, "type");
    str_of(old, "type") == ty
        && matches!(ty, "ClusterIP" | "NodePort" | "LoadBalancer")
        && p == "PreferDualStack"
        && policy(old).is_none_or(|p| p == "PreferDualStack")
        && strs(spec, "clusterIPs") == strs(old, "clusterIPs")
        && strs(spec, "ipFamilies") == strs(old, "ipFamilies")
}

/// `initIPFamilyFields` for a cluster whose only family is IPv4.
fn init_ip_families(svc: &mut Value, old: Option<&Map<String, Value>>) -> ApiResult<()> {
    const PRIMARY: &str = "IPv4";
    let spec = spec_mut(svc);
    if !needs_cluster_ip(spec) || matching_prefer_dual_stack(spec, old) {
        return Ok(());
    }
    let headless_selectorless = str_of(spec, "clusterIP") == "None" && selectorless(spec);
    if policy(spec).is_none() {
        let p = match old.and_then(policy) {
            Some(p) => p,
            None if headless_selectorless => "RequireDualStack",
            None => "SingleStack",
        };
        spec.insert("ipFamilyPolicy".into(), json!(p));
    }
    let causes = kubemu_validation::validation::service_cluster_ips(spec, old);
    if !causes.is_empty() {
        return Err(invalid_service(svc, causes));
    }
    let p = policy(spec).unwrap_or("").to_owned();
    let pv = json!(p);
    let mut ips = strs(spec, "clusterIPs");
    let mut families = strs(spec, "ipFamilies");
    let mut c = Vec::new();
    if let Some(old) = old {
        if p == "SingleStack" {
            if ips == strs(old, "clusterIPs") && ips.len() > 1 {
                ips.truncate(1);
            }
            if families == strs(old, "ipFamilies") && families.len() > 1 {
                families.truncate(1);
            }
        } else {
            if !ips.is_empty() && ips.len() < strs(old, "clusterIPs").len() {
                c.push(invalid_json(
                    "spec.ipFamilyPolicy",
                    &pv,
                    "must be 'SingleStack' to release the secondary cluster IP",
                ));
            }
            if !families.is_empty() && families.len() < strs(old, "ipFamilies").len() {
                c.push(invalid_json(
                    "spec.ipFamilyPolicy",
                    &pv,
                    "must be 'SingleStack' to release the secondary IP family",
                ));
            }
        }
    }
    if p == "SingleStack" {
        if ips.len() == 2 {
            c.push(invalid_json(
                "spec.ipFamilyPolicy",
                &pv,
                "must be 'RequireDualStack' or 'PreferDualStack' when multiple cluster IPs are specified",
            ));
        }
        if families.len() == 2 {
            c.push(invalid_json(
                "spec.ipFamilyPolicy",
                &pv,
                "must be 'RequireDualStack' or 'PreferDualStack' when multiple IP families are specified",
            ));
        }
    }
    for (i, ip) in ips.iter().enumerate() {
        if ip == "None" {
            break;
        }
        let fam = family_of(ip);
        if i >= families.len() {
            if fam == PRIMARY {
                families.push(fam.to_owned());
            } else {
                c.push(invalid_json(
                    &format!("spec.clusterIPs[{i}]"),
                    &json!(ips),
                    &format!("{fam} is not configured on this cluster"),
                ));
            }
        }
    }
    let commit = |spec: &mut Map<String, Value>, ips: &[String], families: &[String]| {
        set_strs(spec, "clusterIPs", ips);
        set_strs(spec, "ipFamilies", families);
    };
    if !c.is_empty() {
        return Err(invalid_service(svc, c));
    }
    if headless_selectorless {
        if families.is_empty() {
            families.push(PRIMARY.into());
        }
        if families.len() < 2 && p != "SingleStack" {
            let other = if families[0] == "IPv4" {
                "IPv6"
            } else {
                "IPv4"
            };
            families.push(other.into());
        }
        commit(spec, &ips, &families);
        return Ok(());
    }
    if p == "RequireDualStack" {
        c.push(invalid_json(
            "spec.ipFamilyPolicy",
            &pv,
            "this cluster is not configured for dual-stack services",
        ));
    }
    for (i, f) in families.iter().enumerate() {
        if f != PRIMARY {
            c.push(invalid_json(
                &format!("spec.ipFamilies[{i}]"),
                &json!(f),
                "not configured on this cluster",
            ));
        }
    }
    if !c.is_empty() {
        return Err(invalid_service(svc, c));
    }
    if families.is_empty() {
        families.push(PRIMARY.into());
    }
    commit(spec, &ips, &families);
    Ok(())
}

/// `allocClusterIPs` for a single-stack cluster: `ipFamilies` is
/// `["IPv4"]` by now, so one IP.
fn alloc_cluster_ips(
    svc: &mut Value,
    cidr: Cidr,
    used: &BTreeSet<Ipv4Addr>,
    dry_run: bool,
    rng: &dyn Rng,
) -> ApiResult<()> {
    let spec = spec_mut(svc);
    let mut ips = strs(spec, "clusterIPs");
    if !needs_cluster_ip(spec) || ips.first().is_some_and(|ip| ip == "None") {
        return Ok(());
    }
    if ips.is_empty() {
        ips.push(String::new());
    }
    let ip = alloc_ip(svc, &ips, 0, cidr, used, dry_run, rng)?;
    let spec = spec_mut(svc);
    spec.insert("clusterIP".into(), json!(ip));
    spec.insert("clusterIPs".into(), json!([ip]));
    Ok(())
}

/// `updateClusterIPs`, case C: a family was added. On a single-stack
/// cluster only the headless-selectorless default does that, adding the
/// secondary family to a primary of IPv6; when the added family is IPv4,
/// upstream allocates it (and validation then refuses the update). When
/// it is IPv6 upstream panics (no IPv6 allocator); kubemu leaves it to
/// validation.
fn upgrade_cluster_ips(
    svc: &mut Value,
    old: &Map<String, Value>,
    cidr: Cidr,
    used: &BTreeSet<Ipv4Addr>,
    dry_run: bool,
    rng: &dyn Rng,
) -> ApiResult<()> {
    let spec = spec_mut(svc);
    let families = strs(spec, "ipFamilies");
    let old_headless = strs(old, "clusterIPs")
        .first()
        .is_some_and(|ip| ip == "None");
    if !needs_cluster_ip(old)
        || old_headless
        || strs(old, "ipFamilies").len() != 1
        || families.len() != 2
        || families[1] != "IPv4"
    {
        return Ok(());
    }
    let mut ips = strs(spec, "clusterIPs");
    if ips.len() < 2 {
        ips.push(String::new());
    }
    let ip = alloc_ip(svc, &ips, 1, cidr, used, dry_run, rng)?;
    ips[1] = ip;
    set_strs(spec_mut(svc), "clusterIPs", &ips);
    Ok(())
}

/// `allocIPs` for `ips[i]` with the 1.37 allocator (`MetaAllocator` over
/// one ServiceCIDR; its dry run skips the CIDR match and the in-use
/// check): the requested IP, or a free one when it is empty.
fn alloc_ip(
    svc: &Value,
    ips: &[String],
    i: usize,
    cidr: Cidr,
    used: &BTreeSet<Ipv4Addr>,
    dry_run: bool,
    rng: &dyn Rng,
) -> ApiResult<String> {
    let requested = &ips[i];
    if requested.is_empty() {
        return kubemu_net::allocate(cidr.first_host(), cidr.last_host(), used, rng)
            .map(|ip| ip.to_string())
            .ok_or_else(|| {
                ApiError::internal(format!(
                    "Internal error occurred: failed to allocate a serviceIP for Service {:?}: range is full",
                    crate::object::name(svc)
                ))
            });
    }
    // Validation let through only well-formed addresses of the family.
    let addr: Ipv4Addr = requested.parse().map_err(|_| {
        ApiError::internal(format!(
            "Internal error occurred: failed to parse service IP {requested:?}"
        ))
    })?;
    let why = if !dry_run && !cidr.contains(addr) {
        "the provided network does not match the current range".to_owned()
    } else if addr < cidr.first_host() || addr > cidr.last_host() {
        format!(
            "the provided IP ({addr}) is not in the valid range. The range of valid IPs is {cidr}"
        )
    } else if !dry_run && used.contains(&addr) {
        "provided IP is already allocated".to_owned()
    } else {
        return Ok(requested.clone());
    };
    Err(invalid_service(
        svc,
        vec![invalid_json(
            "spec.clusterIPs",
            &json!(ips),
            &format!("failed to allocate IP {requested}: {why}"),
        )],
    ))
}

fn int_of(spec: &Map<String, Value>, k: &str) -> i64 {
    spec.get(k).and_then(Value::as_i64).unwrap_or(0)
}

fn ports_of(spec: &Map<String, Value>) -> Vec<Value> {
    spec.get("ports")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default()
}

fn port_num(p: &Value, k: &str) -> i64 {
    p[k].as_i64().unwrap_or(0)
}

/// `collectServiceNodePorts`: the ports' node ports that are set.
fn node_ports(spec: &Map<String, Value>) -> Vec<i64> {
    ports_of(spec)
        .iter()
        .map(|p| port_num(p, "nodePort"))
        .filter(|&n| n != 0)
        .collect()
}

/// `shouldAllocateNodePorts`, and the storage's `needsNodePort`.
fn needs_node_port(spec: &Map<String, Value>) -> bool {
    match str_of(spec, "type") {
        "NodePort" => true,
        "LoadBalancer" => spec
            .get("allocateLoadBalancerNodePorts")
            .and_then(Value::as_bool)
            .unwrap_or(true),
        _ => false,
    }
}

/// `NeedsHealthCheck`.
fn needs_health_check(spec: &Map<String, Value>) -> bool {
    str_of(spec, "type") == "LoadBalancer" && str_of(spec, "externalTrafficPolicy") == "Local"
}

/// `patchAllocatedValues`, the node port part: a port left without its
/// node port gets the one the old port of that name had, unless another
/// port of the update keeps it; likewise the health check node port.
fn patch_node_ports(spec: &mut Map<String, Value>, old: &Map<String, Value>) {
    if needs_node_port(old) && needs_node_port(spec) {
        let new_set: BTreeSet<i64> = node_ports(spec).into_iter().collect();
        let kept: BTreeSet<i64> = node_ports(old)
            .into_iter()
            .filter(|p| new_set.contains(p))
            .collect();
        let by_name: BTreeMap<String, i64> = ports_of(old)
            .iter()
            .map(|p| {
                (
                    p["name"].as_str().unwrap_or("").to_owned(),
                    port_num(p, "nodePort"),
                )
            })
            .collect();
        if let Some(ports) = spec.get_mut("ports").and_then(Value::as_array_mut) {
            for p in ports.iter_mut().filter_map(Value::as_object_mut) {
                let name = p.get("name").and_then(Value::as_str).unwrap_or("");
                let was = by_name.get(name).copied().unwrap_or(0);
                if int_of(p, "nodePort") == 0 && was != 0 && !kept.contains(&was) {
                    p.insert("nodePort".into(), json!(was));
                }
            }
        }
    }
    let hc = int_of(old, "healthCheckNodePort");
    if needs_health_check(old)
        && needs_health_check(spec)
        && int_of(spec, "healthCheckNodePort") == 0
        && hc != 0
    {
        spec.insert("healthCheckNodePort".into(), json!(hc));
    }
}

const NODE_PORT_BASE: i64 = 30000;
const NODE_PORT_LAST: i64 = 32767;
/// `calculateRangeOffset` for that range: random picks come from above
/// `NODE_PORT_BASE + NODE_PORT_OFFSET` until it is full, leaving the
/// lowest ports for requests.
const NODE_PORT_OFFSET: i64 = 86;

/// The portallocator's errors.
enum PortError {
    NotInRange,
    Allocated,
    Full,
}

impl PortError {
    fn message(&self) -> String {
        match self {
            Self::NotInRange => format!(
                "provided port is not in the valid range. The range of valid ports is {NODE_PORT_BASE}-{NODE_PORT_LAST}"
            ),
            Self::Allocated => "provided port is already allocated".into(),
            Self::Full => "range is full".into(),
        }
    }
}

/// `PortAllocationOperation` over the ports the stored Services hold.
struct PortOp<'a> {
    used: &'a BTreeSet<i64>,
    allocated: Vec<i64>,
    dry_run: bool,
    rng: &'a dyn Rng,
}

impl<'a> PortOp<'a> {
    fn new(used: &'a BTreeSet<i64>, dry_run: bool, rng: &'a dyn Rng) -> Self {
        Self {
            used,
            allocated: Vec::new(),
            dry_run,
            rng,
        }
    }

    /// `Allocate`. A dry run checks only what is taken (`Has`, which knows
    /// nothing outside the range).
    fn allocate(&mut self, port: i64) -> Result<(), PortError> {
        let in_range = (NODE_PORT_BASE..=NODE_PORT_LAST).contains(&port);
        if !self.dry_run && !in_range {
            return Err(PortError::NotInRange);
        }
        if (in_range && self.used.contains(&port)) || self.allocated.contains(&port) {
            return Err(PortError::Allocated);
        }
        self.allocated.push(port);
        Ok(())
    }

    /// `AllocateNext`: a random free port above the offset, then below it.
    /// A dry run answers one past the highest port it handed out (32769
    /// for the first), as upstream's does.
    fn allocate_next(&mut self) -> Result<i64, PortError> {
        if self.dry_run {
            let p = self
                .allocated
                .iter()
                .max()
                .copied()
                .unwrap_or(NODE_PORT_LAST + 1)
                + 1;
            self.allocated.push(p);
            return Ok(p);
        }
        let pick = |lo: i64, hi: i64| {
            let size = (hi - lo + 1) as u64;
            let start = self.rng.below(size);
            (0..size)
                .map(|i| lo + ((start + i) % size) as i64)
                .find(|p| !self.used.contains(p) && !self.allocated.contains(p))
        };
        let p = pick(NODE_PORT_BASE + NODE_PORT_OFFSET, NODE_PORT_LAST)
            .or_else(|| pick(NODE_PORT_BASE, NODE_PORT_BASE + NODE_PORT_OFFSET - 1))
            .ok_or(PortError::Full)?;
        self.allocated.push(p);
        Ok(p)
    }
}

fn node_port_invalid(svc: &Value, i: usize, port: i64, e: &PortError) -> ApiError {
    invalid_service(
        svc,
        vec![invalid_json(
            &format!("spec.ports[{i}].nodePort"),
            &json!(port),
            &e.message(),
        )],
    )
}

fn internal(msg: String) -> ApiError {
    ApiError::internal(format!("Internal error occurred: {msg}"))
}

fn set_ports(svc: &mut Value, ports: Vec<Value>) {
    let spec = spec_mut(svc);
    if spec.get("ports").is_some_and(Value::is_array) {
        spec.insert("ports".into(), Value::Array(ports));
    }
}

/// `initNodePorts`: ports with the same port number share a node port,
/// the first one requested for that number if any.
fn init_node_ports(svc: &mut Value, op: &mut PortOp<'_>) -> ApiResult<()> {
    let spec = spec_mut(svc);
    let alloc = needs_node_port(spec);
    let mut ports = ports_of(spec);
    let mut by_port: BTreeMap<i64, i64> = BTreeMap::new();
    for i in 0..ports.len() {
        let (port, np) = (port_num(&ports[i], "port"), port_num(&ports[i], "nodePort"));
        if np == 0 && !alloc {
            continue;
        }
        match by_port.get(&port).copied() {
            None => {
                let requested = ports
                    .iter()
                    .map(|p| (port_num(p, "port"), port_num(p, "nodePort")))
                    .find(|&(p, n)| p == port && n != 0)
                    .map_or(0, |(_, n)| n);
                let got = if requested != 0 {
                    op.allocate(requested)
                        .map_err(|e| node_port_invalid(svc, i, requested, &e))?;
                    requested
                } else {
                    op.allocate_next().map_err(|e| {
                        internal(format!("failed to allocate a nodePort: {}", e.message()))
                    })?
                };
                ports[i]["nodePort"] = json!(got);
                by_port.insert(port, got);
            }
            Some(shared) if np == 0 => ports[i]["nodePort"] = json!(shared),
            Some(shared) if np != shared => {
                op.allocate(np)
                    .map_err(|e| node_port_invalid(svc, i, np, &e))?;
            }
            Some(_) => {}
        }
    }
    set_ports(svc, ports);
    Ok(())
}

/// `updateNodePorts`: allocate what the old Service did not hold, and a
/// free port for each port without one. The ports the update drops are
/// freed by storing it.
fn update_node_ports(
    svc: &mut Value,
    old: &Map<String, Value>,
    op: &mut PortOp<'_>,
) -> ApiResult<()> {
    let spec = spec_mut(svc);
    let alloc = needs_node_port(spec);
    let had = node_ports(old);
    let mut ports = ports_of(spec);
    let mut seen: Vec<(String, i64)> = Vec::new();
    let mut allocated = BTreeSet::new();
    for (i, p) in ports.iter_mut().enumerate() {
        let mut np = port_num(p, "nodePort");
        if np == 0 && !alloc {
            continue;
        }
        if np != 0 {
            if !had.contains(&np) && !allocated.contains(&np) {
                op.allocate(np)
                    .map_err(|e| node_port_invalid(svc, i, np, &e))?;
                allocated.insert(np);
            }
        } else {
            np = op
                .allocate_next()
                .map_err(|e| internal(format!("failed to allocate a nodePort: {}", e.message())))?;
            p["nodePort"] = json!(np);
        }
        let key = (p["protocol"].as_str().unwrap_or("").to_owned(), np);
        if seen.contains(&key) {
            // A plain error upstream, which the apiserver answers as an
            // unknown 500.
            return Err(ApiError::new(
                500,
                "",
                format!("duplicate nodePort: {{{} {}}}", key.0, key.1),
            ));
        }
        seen.push(key);
    }
    set_ports(svc, ports);
    Ok(())
}

/// `allocHealthCheckNodePort`.
fn alloc_health_check_node_port(svc: &mut Value, op: &mut PortOp<'_>) -> ApiResult<()> {
    let spec = spec_mut(svc);
    let hc = int_of(spec, "healthCheckNodePort");
    if hc != 0 {
        op.allocate(hc).map_err(|e| {
            internal(format!(
                "failed to allocate requested HealthCheck NodePort {hc}: {}",
                e.message()
            ))
        })?;
    } else {
        let p = op.allocate_next().map_err(|e| {
            internal(format!(
                "failed to allocate a HealthCheck NodePort 0: {}",
                e.message()
            ))
        })?;
        spec.insert("healthCheckNodePort".into(), json!(p));
    }
    Ok(())
}
