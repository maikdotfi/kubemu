//! Names of the host objects a `kubemu up` process creates (ADR 0003):
//! its cluster bridge, the host ends of its pods' veths, and its nftables
//! table. Every name carries the owning process's PID, so several kubemu
//! processes on one host never share a name (README §12.4), and a startup
//! sweep can tell its own leftovers (an owner that no longer runs) from
//! another live process's links, which it must not touch.

/// The prefix of every kubemu link name.
pub const PREFIX: &str = "kmu";

/// Linux interface names hold at most 15 bytes (`IFNAMSIZ - 1`).
const IFNAME_MAX: usize = 15;

/// The cluster bridge of process `pid`: `kmu<pid>`.
pub fn bridge(pid: u32) -> String {
    format!("{PREFIX}{pid}")
}

/// The host end of process `pid`'s `n`th veth: `kmu<pid>v<n in base 36>`,
/// with `n` wrapped to fit 15 bytes (36⁴ veths for a 7-digit PID).
pub fn veth(pid: u32, n: u64) -> String {
    let head = format!("{PREFIX}{pid}v");
    let room = IFNAME_MAX.saturating_sub(head.len()).max(1) as u32;
    let n = n % 36u64.saturating_pow(room);
    format!("{head}{}", base36(n))
}

/// The nftables table (family `ip`) of process `pid`: `kubemu-<pid>`.
pub fn nft_table(pid: u32) -> String {
    format!("kubemu-{pid}")
}

/// The PID that owns link `name`, if it is a kubemu bridge or veth.
pub fn link_owner(name: &str) -> Option<u32> {
    let rest = name.strip_prefix(PREFIX)?;
    let (pid, tail) = match rest.split_once('v') {
        Some((pid, n)) => (pid, Some(n)),
        None => (rest, None),
    };
    if pid.is_empty() || !pid.bytes().all(|b| b.is_ascii_digit()) || pid.starts_with('0') {
        return None;
    }
    if let Some(n) = tail
        && (n.is_empty()
            || !n
                .bytes()
                .all(|b| b.is_ascii_digit() || b.is_ascii_lowercase()))
    {
        return None;
    }
    pid.parse().ok()
}

/// The PID that owns nftables table `name`, if it is a kubemu table.
pub fn nft_table_owner(name: &str) -> Option<u32> {
    let pid = name.strip_prefix("kubemu-")?;
    if pid.is_empty() || !pid.bytes().all(|b| b.is_ascii_digit()) || pid.starts_with('0') {
        return None;
    }
    pid.parse().ok()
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
    fn names_fit_and_round_trip() {
        // The largest PID Linux hands out (pid_max is at most 2^22).
        let pid = 4_194_304;
        assert_eq!(bridge(pid), "kmu4194304");
        for n in [0, 35, 36, 36u64.pow(4) - 1, 36u64.pow(4), u64::MAX] {
            let v = veth(pid, n);
            assert!(v.len() <= 15, "{v} is longer than 15 bytes");
            assert_eq!(link_owner(&v), Some(pid), "{v}");
        }
        assert_eq!(veth(pid, 36u64.pow(4) - 1), "kmu4194304vzzzz");
        assert_eq!(veth(pid, 36u64.pow(4)), "kmu4194304v0", "wraps");
        assert_eq!(veth(7, 71), "kmu7v1z");
        assert_eq!(link_owner(&bridge(7)), Some(7));
        assert_eq!(nft_table_owner(&nft_table(7)), Some(7));
    }

    #[test]
    fn foreign_names_have_no_owner() {
        for n in [
            "kmu", "kmu0", "kmu01", "kmuci42h", "kmu12x", "kmu12v", "kmu12vA", "kmu-1", "eth0",
        ] {
            assert_eq!(link_owner(n), None, "{n}");
        }
        for t in ["kubemu-", "kubemu-0", "kubemu-1a", "nat", "kubemu"] {
            assert_eq!(nft_table_owner(t), None, "{t}");
        }
    }
}
