//! Names of the objects a `kubemu up` process creates (ADR 0003, 0032).
//!
//! On the host: each cluster's network namespace (pinned under
//! `/run/kubemu/netns/<pid>-<cluster>`), the host end of its uplink veth,
//! and the process's nftables table. These carry the owning process's
//! PID, so several kubemu processes on one host never share a name, and a
//! startup sweep can tell its own leftovers (an owner that no longer runs)
//! from another live process's, which it must not touch.
//!
//! Inside a cluster's namespace: the bridge [`BRIDGE`], the uplink's
//! cluster end [`UPLINK_PEER`], and the host ends of the pods' veths. They
//! go with the namespace, so the same names in every cluster are fine.

/// The prefix of every kubemu link name.
pub const PREFIX: &str = "kmu";

/// Linux interface names hold at most 15 bytes (`IFNAMSIZ - 1`).
const IFNAME_MAX: usize = 15;

/// The cluster bridge, inside the cluster's network namespace. No PID
/// owns it (`link_owner` is `None`), so a sweep of the host never matches
/// it.
pub const BRIDGE: &str = "kmu0";

/// The cluster end of the uplink, inside the cluster's network namespace.
pub const UPLINK_PEER: &str = "uplink";

/// The cluster bridge's MAC address for the pod CIDR it serves:
/// `02:<network>:<prefix>`, locally administered and unicast. A bridge
/// without one takes the lowest MAC among its ports, so it changes as pods
/// come and go and pods' neighbour entries for the gateway go stale for
/// tens of seconds (ADR 0031); fixed, as Docker and the CNI bridge plugin
/// fix theirs. Each bridge is alone in its cluster's namespace.
pub fn bridge_mac(pod_cidr: crate::Cidr) -> [u8; 6] {
    let [a, b, c, d] = pod_cidr.network().octets();
    [0x02, a, b, c, d, pod_cidr.prefix()]
}

/// The host end of process `pid`'s `n`th veth: `kmu<pid>v<n in base 36>`,
/// with `n` wrapped to fit 15 bytes (36⁴ veths for a 7-digit PID).
pub fn veth(pid: u32, n: u64) -> String {
    numbered(pid, 'v', n)
}

/// The host end of the uplink of process `pid`'s `n`th cluster:
/// `kmu<pid>u<n in base 36>`.
pub fn uplink(pid: u32, n: u64) -> String {
    numbered(pid, 'u', n)
}

fn numbered(pid: u32, kind: char, n: u64) -> String {
    let head = format!("{PREFIX}{pid}{kind}");
    let room = IFNAME_MAX.saturating_sub(head.len()).max(1) as u32;
    let n = n % 36u64.saturating_pow(room);
    format!("{head}{}", base36(n))
}

/// The name of process `pid`'s network namespace for `cluster`, under
/// `/run/kubemu/netns`: `<pid>-<cluster>`.
pub fn netns(pid: u32, cluster: &str) -> String {
    format!("{pid}-{cluster}")
}

/// The PID that owns network namespace `name`, if it is a kubemu one.
pub fn netns_owner(name: &str) -> Option<u32> {
    let (pid, cluster) = name.split_once('-')?;
    if cluster.is_empty() {
        return None;
    }
    pid_of(pid)
}

/// The host's nftables table (family `ip`) for the uplink of process
/// `pid`'s `n`th cluster: `kubemu-<pid>-<n>`.
pub fn nft_table(pid: u32, n: u64) -> String {
    format!("kubemu-{pid}-{n}")
}

/// The PID that owns link `name`, if it is a kubemu link: `kmu<pid>`
/// (a bridge of a kubemu before ADR 0032), a veth or an uplink.
pub fn link_owner(name: &str) -> Option<u32> {
    let rest = name.strip_prefix(PREFIX)?;
    let (pid, tail) = match rest.split_once(['v', 'u']) {
        Some((pid, n)) => (pid, Some(n)),
        None => (rest, None),
    };
    if let Some(n) = tail
        && (n.is_empty()
            || !n
                .bytes()
                .all(|b| b.is_ascii_digit() || b.is_ascii_lowercase()))
    {
        return None;
    }
    pid_of(pid)
}

/// The PID that owns nftables table `name`, if it is a kubemu table:
/// `kubemu-<pid>-<n>`, or `kubemu-<pid>` of a kubemu before ADR 0032.
pub fn nft_table_owner(name: &str) -> Option<u32> {
    let rest = name.strip_prefix("kubemu-")?;
    match rest.split_once('-') {
        Some((pid, n)) if !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()) => pid_of(pid),
        Some(_) => None,
        None => pid_of(rest),
    }
}

fn pid_of(s: &str) -> Option<u32> {
    if s.is_empty() || !s.bytes().all(|b| b.is_ascii_digit()) || s.starts_with('0') {
        return None;
    }
    s.parse().ok()
}

fn base36(mut n: u64) -> String {
    const DIGITS: &[u8; 36] = b"0123456789abcdefghijklmnopqrstuvwxyz";
    let mut out = Vec::new();
    loop {
        out.push(DIGITS[(n % 36) as usize]);
        n /= 36;
        if n == 0 {
            break;
        }
    }
    out.reverse();
    String::from_utf8(out).expect("ASCII digits")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bridge_macs_are_local_unicast_and_per_cidr() {
        let mac = |c: &str| bridge_mac(c.parse().unwrap());
        assert_eq!(mac("10.84.0.0/16"), [0x02, 10, 84, 0, 0, 16]);
        assert_ne!(mac("10.84.0.0/16"), mac("10.85.0.0/16"));
        assert_ne!(mac("10.84.0.0/16"), mac("10.84.0.0/17"));
    }

    #[test]
    fn names_fit_and_round_trip() {
        // The largest PID Linux hands out (pid_max is at most 2^22).
        let pid = 4_194_304;
        for n in [0, 35, 36, 36u64.pow(4) - 1, 36u64.pow(4), u64::MAX] {
            for v in [veth(pid, n), uplink(pid, n)] {
                assert!(v.len() <= 15, "{v} is longer than 15 bytes");
                assert_eq!(link_owner(&v), Some(pid), "{v}");
            }
        }
        assert_eq!(veth(pid, 36u64.pow(4) - 1), "kmu4194304vzzzz");
        assert_eq!(veth(pid, 36u64.pow(4)), "kmu4194304v0", "wraps");
        assert_eq!(veth(7, 71), "kmu7v1z");
        assert_eq!(uplink(7, 0), "kmu7u0");
        // A bridge an older kubemu left on the host.
        assert_eq!(link_owner("kmu7"), Some(7));
        assert_eq!(nft_table(7, 2), "kubemu-7-2");
        assert_eq!(nft_table_owner(&nft_table(7, 2)), Some(7));
        assert_eq!(nft_table_owner("kubemu-7"), Some(7));
        assert_eq!(netns(7, "dev-2"), "7-dev-2");
        assert_eq!(netns_owner(&netns(7, "dev-2")), Some(7));
    }

    #[test]
    fn foreign_names_have_no_owner() {
        for n in [
            BRIDGE, "kmu", "kmu01", "kmuci42h", "kmu12x", "kmu12v", "kmu12u", "kmu12vA", "kmu-1",
            "eth0",
        ] {
            assert_eq!(link_owner(n), None, "{n}");
        }
        for n in ["7", "7-", "07-a", "x-a", "-a"] {
            assert_eq!(netns_owner(n), None, "{n}");
        }
        for t in [
            "kubemu-",
            "kubemu-0",
            "kubemu-1a",
            "kubemu-1-",
            "kubemu-1-x",
            "nat",
            "kubemu",
        ] {
            assert_eq!(nft_table_owner(t), None, "{t}");
        }
    }
}
