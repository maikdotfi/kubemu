//! Cluster networking (PLAN.md §6, ADR 0003).
//!
//! The deterministic core of pod networking: IPAM, each cluster's pod and
//! Service CIDRs ([`ClusterNetwork`]) and picking free addresses in them
//! ([`allocate`]); the uplink's transit addresses ([`uplink_subnet`]);
//! what the Service proxy serves ([`proxy`]); what cluster DNS answers
//! ([`dns`]); which connections NetworkPolicies allow ([`policy`]); and
//! the names of links and namespaces ([`links`]). The API allocates Service cluster IPs with it, the
//! kubelet pod IPs. What is allocated is not recorded here: callers derive
//! the addresses in use from the objects in the store (Services'
//! `clusterIPs`, live pods' `podIPs`), so snapshots and forks carry them.
//!
//! This crate is checked as a core crate (`scripts/check-core-deps.sh`):
//! the privileged parts (netlink, nftables, sockets; ADR 0003)
//! live in `kubemu-env-real` and `kubemu-runtime`.
//!
//! IPv4 only, single-stack: a cluster has one pod and one Service CIDR.

pub mod dns;
pub mod links;
pub mod policy;
pub mod proxy;

use std::collections::BTreeSet;
use std::fmt;
use std::net::Ipv4Addr;
use std::str::FromStr;

use kubemu_env::Rng;
use serde_json::{Map, Value};

/// A `metav1.LabelSelector` against labels: none matches nothing, `{}`
/// matches everything. Here for NetworkPolicy ([`policy`]); `kubemu-api`
/// re-exports it for everything else.
pub fn selector_matches(sel: &Value, labels: Option<&Map<String, Value>>) -> bool {
    if !sel.is_object() {
        return false;
    }
    let empty = Map::new();
    let l = labels.unwrap_or(&empty);
    let by_labels = sel["matchLabels"]
        .as_object()
        .into_iter()
        .flatten()
        .all(|(k, v)| l.get(k) == Some(v));
    let by_exprs = sel["matchExpressions"]
        .as_array()
        .into_iter()
        .flatten()
        .all(|e| {
            let k = e["key"].as_str().unwrap_or("");
            let has = |v: &Value| {
                e["values"]
                    .as_array()
                    .is_some_and(|vs| vs.iter().any(|x| x == v))
            };
            match e["operator"].as_str().unwrap_or("") {
                "In" => l.get(k).is_some_and(has),
                "NotIn" => !l.get(k).is_some_and(has),
                "Exists" => l.contains_key(k),
                "DoesNotExist" => !l.contains_key(k),
                _ => false,
            }
        });
    by_labels && by_exprs
}

/// An IPv4 network: address and prefix length, host bits zero.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cidr {
    net: u32,
    prefix: u8,
}

impl Cidr {
    /// The network of `prefix` bits (clamped to 0..=32) that holds `ip`,
    /// such as an interface address's subnet.
    pub fn containing(ip: Ipv4Addr, prefix: u8) -> Self {
        let c = Cidr {
            net: u32::from(ip),
            prefix: prefix.min(32),
        };
        Cidr {
            net: c.net & c.mask(),
            ..c
        }
    }

    fn mask(&self) -> u32 {
        u32::MAX
            .checked_shl(32 - u32::from(self.prefix))
            .unwrap_or(0)
    }

    pub fn prefix(&self) -> u8 {
        self.prefix
    }

    pub fn network(&self) -> Ipv4Addr {
        Ipv4Addr::from(self.net)
    }

    pub fn broadcast(&self) -> Ipv4Addr {
        Ipv4Addr::from(self.net | !self.mask())
    }

    pub fn contains(&self, ip: Ipv4Addr) -> bool {
        u32::from(ip) & self.mask() == self.net
    }

    /// The first host address: the pod bridge's gateway (ADR 0003), the
    /// `kubernetes` Service's cluster IP.
    pub fn first_host(&self) -> Ipv4Addr {
        Ipv4Addr::from(self.net + 1)
    }

    /// The last host address (the one before broadcast).
    pub fn last_host(&self) -> Ipv4Addr {
        Ipv4Addr::from((self.net | !self.mask()) - 1)
    }

    pub fn overlaps(&self, other: &Cidr) -> bool {
        self.contains(other.network()) || other.contains(self.network())
    }

    /// The prefix length of the slices a node gets of this pod CIDR, as
    /// upstream's node IPAM (`--node-cidr-mask-size`): `/24`, as upstream's
    /// default, or two bits longer than a small CIDR, so it still splits
    /// into four; never longer than `/30` nor shorter than the CIDR.
    pub fn node_prefix(&self) -> u8 {
        24.max(self.prefix + 2).min(30).max(self.prefix)
    }

    /// The first slice of `prefix` bits in this CIDR that overlaps none of
    /// `used`: what upstream's range allocator hands a new node. `None`
    /// when every slice is taken.
    pub fn free_subnet(&self, prefix: u8, used: &[Cidr]) -> Option<Cidr> {
        let prefix = prefix.max(self.prefix);
        let count = 1u64 << (prefix - self.prefix);
        let step = 1u64 << (32 - prefix);
        (0..count)
            .map(|i| Cidr {
                net: (u64::from(self.net) + i * step) as u32,
                prefix,
            })
            .find(|c| !used.iter().any(|u| u.overlaps(c)))
    }
}

impl fmt::Display for Cidr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}/{}", self.network(), self.prefix)
    }
}

impl FromStr for Cidr {
    type Err = String;

    /// `a.b.c.d/n` with `n` in 8..=30 and no host bits set.
    fn from_str(s: &str) -> Result<Self, String> {
        let (ip, prefix) = s
            .split_once('/')
            .ok_or_else(|| format!("{s:?} is not a CIDR (want e.g. 10.96.0.0/16)"))?;
        if ip.contains(':') {
            return Err(format!("{s:?}: IPv6 is not supported yet"));
        }
        let ip: Ipv4Addr = ip
            .parse()
            .map_err(|_| format!("{s:?} is not a CIDR (want e.g. 10.96.0.0/16)"))?;
        let prefix: u8 = prefix
            .parse()
            .ok()
            .filter(|p| (8..=30).contains(p))
            .ok_or_else(|| format!("{s:?}: the prefix length must be between 8 and 30"))?;
        let c = Cidr {
            net: u32::from(ip),
            prefix,
        };
        if c.net & !c.mask() != 0 {
            let fixed = Cidr {
                net: c.net & c.mask(),
                prefix,
            };
            return Err(format!("{s:?} has host bits set (did you mean {fixed}?)"));
        }
        Ok(c)
    }
}

/// One cluster's address plan.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ClusterNetwork {
    pub pod_cidr: Cidr,
    pub service_cidr: Cidr,
}

impl ClusterNetwork {
    pub fn new(pod_cidr: Cidr, service_cidr: Cidr) -> Result<Self, String> {
        if pod_cidr.overlaps(&service_cidr) {
            return Err(format!(
                "the pod CIDR {pod_cidr} and the Service CIDR {service_cidr} overlap"
            ));
        }
        Ok(Self {
            pod_cidr,
            service_cidr,
        })
    }
}

/// The default pair (ADR 0032): `10.64.0.0/16` for pods, `10.128.0.0/16`
/// for Services. Every cluster gets it unless told otherwise: each real
/// cluster has a network namespace of its own, and each simulated one an
/// address space of its own, so clusters on one host overlap freely.
impl Default for ClusterNetwork {
    fn default() -> Self {
        let cidr = |second: u8| Cidr {
            net: u32::from(Ipv4Addr::new(10, second, 0, 0)),
            prefix: 16,
        };
        Self {
            pod_cidr: cidr(64),
            service_cidr: cidr(128),
        }
    }
}

/// Where cluster uplinks take their addresses (ADR 0032): the shared
/// address space of RFC 6598, a /30 per uplink.
pub const TRANSIT: Cidr = Cidr {
    net: u32::from_be_bytes([100, 64, 0, 0]),
    prefix: 10,
};

/// The point-to-point network between the host and a cluster's network
/// namespace: the first `/30` of [`TRANSIT`] that overlaps none of
/// `used` (the host's addresses). Its first host address is the host
/// end, its last the cluster end.
pub fn uplink_subnet(used: &[Cidr]) -> Option<Cidr> {
    TRANSIT.free_subnet(30, used)
}

/// A free address in `first..=last`, not in `used`: a random start, then
/// the next free address up, wrapping around. `None` when all are used.
/// Looks at no more than `used.len() + 1` candidates.
pub fn allocate(
    first: Ipv4Addr,
    last: Ipv4Addr,
    used: &BTreeSet<Ipv4Addr>,
    rng: &dyn Rng,
) -> Option<Ipv4Addr> {
    let (lo, hi) = (u32::from(first), u32::from(last));
    if hi < lo {
        return None;
    }
    let size = u64::from(hi - lo) + 1;
    if used.range(first..=last).count() as u64 >= size {
        return None;
    }
    let start = rng.below(size);
    (0..size)
        .map(|i| Ipv4Addr::from(lo + ((start + i) % size) as u32))
        .find(|ip| !used.contains(ip))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    #[derive(Debug)]
    struct Seq(Mutex<u64>);
    impl Rng for Seq {
        fn next_u64(&self) -> u64 {
            let mut s = self.0.lock().unwrap();
            *s = s
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            *s
        }
    }

    #[test]
    fn parses_and_rejects() {
        let c: Cidr = "10.96.0.0/12".parse().unwrap();
        assert_eq!(c.to_string(), "10.96.0.0/12");
        assert_eq!(c.first_host(), Ipv4Addr::new(10, 96, 0, 1));
        assert_eq!(c.last_host(), Ipv4Addr::new(10, 111, 255, 254));
        assert!(c.contains(Ipv4Addr::new(10, 111, 255, 255)));
        assert!(!c.contains(Ipv4Addr::new(10, 112, 0, 0)));
        let err = |s: &str| s.parse::<Cidr>().unwrap_err();
        assert!(err("10.96.0.1/12").contains("did you mean 10.96.0.0/12"));
        assert!(err("fd00::/108").contains("IPv6"));
        assert!(err("10.0.0.0/31").contains("between 8 and 30"));
        assert!(err("10.0.0.0").contains("not a CIDR"));
    }

    #[test]
    fn default_pair_and_overlap_check() {
        let d = ClusterNetwork::default();
        assert_eq!(d.pod_cidr.to_string(), "10.64.0.0/16");
        assert_eq!(d.service_cidr.to_string(), "10.128.0.0/16");
        let c = |s: &str| s.parse::<Cidr>().unwrap();
        assert!(ClusterNetwork::new(c("10.0.0.0/8"), c("10.96.0.0/12")).is_err());
    }

    #[test]
    fn uplinks_take_free_slash_30s_of_the_transit_range() {
        let c = |s: &str| s.parse::<Cidr>().unwrap();
        let first = uplink_subnet(&[]).unwrap();
        assert_eq!(first, c("100.64.0.0/30"));
        assert_eq!(first.first_host(), Ipv4Addr::new(100, 64, 0, 1));
        assert_eq!(first.last_host(), Ipv4Addr::new(100, 64, 0, 2));
        // The host's own addresses, as their subnets: another kubemu's
        // uplink, a VPN's /32, and addresses outside the range.
        let host = Cidr::containing(Ipv4Addr::new(100, 64, 0, 1), 30);
        let vpn = Cidr::containing(Ipv4Addr::new(100, 64, 0, 6), 32);
        let lan = Cidr::containing(Ipv4Addr::new(192, 168, 1, 20), 24);
        assert_eq!(host, c("100.64.0.0/30"));
        assert_eq!(lan, c("192.168.1.0/24"));
        assert_eq!(uplink_subnet(&[host, vpn, lan]), Some(c("100.64.0.8/30")));
        // A host route over the whole range leaves nothing.
        assert_eq!(uplink_subnet(&[c("100.64.0.0/10")]), None);
        assert_eq!(
            Cidr::containing(Ipv4Addr::new(1, 2, 3, 4), 0).to_string(),
            "0.0.0.0/0"
        );
    }

    #[test]
    fn allocates_every_free_address_then_none() {
        let rng = Seq(Mutex::new(7));
        let c: Cidr = "10.0.0.0/29".parse().unwrap();
        let mut used = BTreeSet::from([c.first_host()]);
        // 6 hosts, one taken.
        for _ in 0..5 {
            let ip = allocate(c.first_host(), c.last_host(), &used, &rng).unwrap();
            assert!(c.contains(ip) && ip != c.network() && ip != c.broadcast());
            assert!(used.insert(ip), "{ip} handed out twice");
        }
        assert_eq!(allocate(c.first_host(), c.last_host(), &used, &rng), None);
        // Addresses outside the range do not count as taken.
        let outside = BTreeSet::from([Ipv4Addr::new(192, 168, 0, 1)]);
        assert!(allocate(c.first_host(), c.first_host(), &outside, &rng).is_some());
    }

    #[test]
    fn node_slices() {
        let c = |s: &str| s.parse::<Cidr>().unwrap();
        assert_eq!(c("10.64.0.0/16").node_prefix(), 24);
        assert_eq!(c("10.64.0.0/24").node_prefix(), 26);
        assert_eq!(c("10.64.0.0/29").node_prefix(), 30);
        assert_eq!(c("10.64.0.0/30").node_prefix(), 30);
        let pods = c("10.64.0.0/24");
        let mut used = vec![];
        for want in ["10.64.0.0/26", "10.64.0.64/26", "10.64.0.128/26"] {
            let got = pods.free_subnet(26, &used).unwrap();
            assert_eq!(got, c(want));
            used.push(got);
        }
        // A freed slice in the middle is reused before the last one.
        used.remove(1);
        assert_eq!(pods.free_subnet(26, &used), Some(c("10.64.0.64/26")));
        used.push(c("10.64.0.64/26"));
        used.push(c("10.64.0.192/26"));
        assert_eq!(pods.free_subnet(26, &used), None);
        // A foreign podCIDR overlapping part of a slice blocks it.
        assert_eq!(
            pods.free_subnet(26, &[c("10.64.0.8/29")]),
            Some(c("10.64.0.64/26"))
        );
    }

    mod prop {
        use super::*;
        use proptest::prelude::*;
        use proptest::test_runner::RngSeed;

        proptest! {
            // Fixed seed: the property run is reproducible like everything else.
            #![proptest_config(ProptestConfig {
                cases: 512,
                rng_seed: RngSeed::Fixed(0x6b75_6265_6d75),
                failure_persistence: None,
                ..ProptestConfig::default()
            })]

            /// Allocating until `None` hands out every free address in
            /// `first..=last` exactly once, never one outside the range or
            /// already used, wherever the range sits (including the ends
            /// of the address space and empty ranges).
            #[test]
            fn hands_out_each_free_address_once(
                first in prop_oneof![any::<u32>(), Just(0u32), (u32::MAX - 70)..=u32::MAX],
                len in 0u32..64,
                backwards in proptest::bool::weighted(0.1),
                taken in proptest::collection::vec(any::<i8>(), 0..40),
                seed: u64,
            ) {
                let last = if backwards {
                    first.saturating_sub(len.max(1))
                } else {
                    first.saturating_add(len)
                };
                // Used addresses around and inside the range.
                let mut used: BTreeSet<Ipv4Addr> = taken
                    .iter()
                    .map(|d| Ipv4Addr::from(first.wrapping_add(*d as u32)))
                    .collect();
                let (first, last) = (Ipv4Addr::from(first), Ipv4Addr::from(last));
                let free = if last < first {
                    0
                } else {
                    (u32::from(last) - u32::from(first)) as usize + 1
                        - used.range(first..=last).count()
                };
                let rng = Seq(Mutex::new(seed));
                let mut handed = 0;
                while let Some(ip) = allocate(first, last, &used, &rng) {
                    prop_assert!(first <= ip && ip <= last, "{ip} outside {first}..={last}");
                    prop_assert!(used.insert(ip), "{ip} handed out twice");
                    handed += 1;
                    prop_assert!(handed <= free, "more addresses than the range holds");
                }
                prop_assert_eq!(handed, free);
            }
        }
    }
}
