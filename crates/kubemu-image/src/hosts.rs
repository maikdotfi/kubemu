//! How registries are reached (ADR 0043): which speak plain HTTP
//! (`kubemu up --insecure-registry`, as containerd's `hosts.toml`), and
//! which are dialed from the cluster's network namespace (literal pod and
//! Service IPs, as a node reaches them through kube-proxy). Core logic: no
//! I/O.

use std::fmt;
use std::net::{IpAddr, Ipv4Addr};
use std::str::FromStr;

/// An IPv4 network, `a.b.c.d/n` with `n` in 0..=32.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Cidr {
    net: Ipv4Addr,
    prefix: u8,
}

impl Cidr {
    /// The network of `prefix` bits (at most 32) that holds `ip`.
    pub fn new(ip: Ipv4Addr, prefix: u8) -> Self {
        let prefix = prefix.min(32);
        Self {
            net: Ipv4Addr::from(u32::from(ip) & mask(prefix)),
            prefix,
        }
    }

    pub fn contains(&self, ip: IpAddr) -> bool {
        match ip {
            IpAddr::V4(v4) => u32::from(v4) & mask(self.prefix) == u32::from(self.net),
            IpAddr::V6(_) => false,
        }
    }
}

fn mask(prefix: u8) -> u32 {
    u32::MAX.checked_shl(32 - u32::from(prefix)).unwrap_or(0)
}

impl FromStr for Cidr {
    type Err = String;

    /// No host bits may be set, so a typo does not widen the network.
    fn from_str(s: &str) -> Result<Self, String> {
        let bad = || format!("{s:?} is not a CIDR such as 10.128.0.0/16");
        let (ip, prefix) = s.split_once('/').ok_or_else(bad)?;
        let ip: Ipv4Addr = ip.parse().map_err(|_| bad())?;
        let prefix: u8 = prefix.parse().ok().filter(|&p| p <= 32).ok_or_else(bad)?;
        let c = Self::new(ip, prefix);
        if c.net != ip {
            return Err(format!("{s:?} has host bits set; did you mean {c}?"));
        }
        Ok(c)
    }
}

impl fmt::Display for Cidr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}/{}", self.net, self.prefix)
    }
}

/// One `--insecure-registry` value.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Insecure {
    /// A registry `host[:port]`, matched exactly.
    Host(String),
    /// Registries whose host is a literal IP in it, on any port.
    Net(Cidr),
}

impl FromStr for Insecure {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, String> {
        if s.contains('/') {
            return s.parse().map(Self::Net);
        }
        // Checked as the registry part of an image reference.
        crate::Reference::parse(&format!("{s}/x"))
            .ok()
            .filter(|r| r.registry == s)
            .map(|_| Self::Host(s.to_owned()))
            .ok_or_else(|| format!("{s:?} is not a registry host[:port] or a CIDR"))
    }
}

/// Whether registry `registry` (`host[:port]`, as in a [`Reference`]) speaks
/// plain HTTP: loopback always, as Docker treats it, and what `insecure`
/// matches.
///
/// [`Reference`]: crate::Reference
pub fn plain_http(registry: &str, insecure: &[Insecure]) -> bool {
    let host = host_ip(registry);
    let bare = registry.rsplit_once(':').map_or(registry, |(h, _)| h);
    bare == "localhost"
        || host.is_some_and(|ip| ip.is_loopback())
        || insecure.iter().any(|i| match i {
            Insecure::Host(h) => h == registry,
            Insecure::Net(c) => host.is_some_and(|ip| c.contains(ip)),
        })
}

/// Whether a connection to `ip` is made from the cluster's network
/// namespace: it is in one of the cluster's networks (pod and Service
/// CIDRs).
pub fn in_cluster(ip: IpAddr, cluster: &[Cidr]) -> bool {
    cluster.iter().any(|c| c.contains(ip))
}

/// The literal IP of `host[:port]`, if it is one.
pub(crate) fn host_ip(registry: &str) -> Option<IpAddr> {
    if let Some(rest) = registry.strip_prefix('[') {
        return rest.split_once(']')?.0.parse().ok();
    }
    let host = registry.split_once(':').map_or(registry, |(h, _)| h);
    host.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ins(v: &[&str]) -> Vec<Insecure> {
        v.iter().map(|s| s.parse().unwrap()).collect()
    }

    #[test]
    fn plain_http_for_loopback_and_what_the_flag_matches() {
        let flags = ins(&["10.128.0.0/16", "myreg:5000"]);
        for (registry, want) in [
            ("localhost:5000", true),
            ("localhost", true),
            ("127.0.0.1:5000", true),
            ("127.3.4.5", true),
            ("[::1]:5000", true),
            ("10.128.4.7:5000", true),
            ("10.128.4.7", true),
            // Just outside the CIDR.
            ("10.129.0.1:5000", false),
            ("10.127.255.255:5000", false),
            ("myreg:5000", true),
            // A host entry names one port.
            ("myreg:5001", false),
            ("myreg", false),
            // A CIDR matches literal IPs only, never names.
            ("10.128.0.1.nip.io:5000", false),
            ("ghcr.io", false),
            ("docker.io", false),
        ] {
            assert_eq!(plain_http(registry, &flags), want, "{registry}");
        }
        assert!(!plain_http("10.128.4.7:5000", &[]));
    }

    #[test]
    fn routes_literal_cluster_ips_only() {
        let cluster: Vec<Cidr> = ["10.64.0.0/16", "10.128.0.0/16"]
            .iter()
            .map(|s| s.parse().unwrap())
            .collect();
        let ip = |s: &str| s.parse::<IpAddr>().unwrap();
        assert!(in_cluster(ip("10.64.1.2"), &cluster));
        assert!(in_cluster(ip("10.128.255.254"), &cluster));
        assert!(!in_cluster(ip("10.65.0.1"), &cluster));
        assert!(!in_cluster(ip("127.0.0.1"), &cluster));
        assert!(!in_cluster(ip("::1"), &cluster));
    }

    #[test]
    fn parses_flag_values() {
        assert_eq!(
            "10.128.0.0/16".parse::<Insecure>().unwrap(),
            Insecure::Net(Cidr::new(Ipv4Addr::new(10, 128, 0, 0), 16))
        );
        assert_eq!(
            "10.128.4.7/32".parse::<Insecure>().unwrap(),
            Insecure::Net(Cidr::new(Ipv4Addr::new(10, 128, 4, 7), 32))
        );
        assert_eq!(
            "0.0.0.0/0".parse::<Insecure>().unwrap(),
            Insecure::Net(Cidr::new(Ipv4Addr::UNSPECIFIED, 0))
        );
        assert_eq!(
            "10.128.4.7:5000".parse::<Insecure>().unwrap(),
            Insecure::Host("10.128.4.7:5000".into())
        );
        assert_eq!(
            "registry.local".parse::<Insecure>().unwrap(),
            Insecure::Host("registry.local".into())
        );
        for bad in [
            "10.128.0.1/16",
            "10.128.0.0/33",
            "10.128.0.0/",
            "host/16",
            "",
            "http://myreg:5000",
            "myreg:port",
            "MyReg:5000/app",
        ] {
            assert!(
                bad.parse::<Insecure>().is_err(),
                "{bad:?} should be rejected"
            );
        }
    }
}
