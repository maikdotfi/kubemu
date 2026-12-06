//! Pod networking primitives (ADR 0003): blocking rtnetlink for the
//! cluster bridge, pod veths, addresses and routes, nftables for the
//! egress masquerade and NetworkPolicy's queue, and the NFQUEUE reader
//! (ADR 0037). Names and decisions come from `kubemu-net`; this
//! module only talks to the kernel. Needs `CAP_NET_ADMIN` (ADR 0004).
//!
//! A [`Rtnl`] socket stays bound to the network namespace it was opened
//! in, so a zygote worker opens one before entering a pod's netns and one
//! after, and configures both ends of the veth.

use std::io;
use std::net::Ipv4Addr;
use std::os::fd::{AsRawFd, BorrowedFd};

use netlink_packet_core::{
    NLM_F_ACK, NLM_F_CREATE, NLM_F_DUMP, NLM_F_EXCL, NLM_F_REQUEST, NetlinkHeader, NetlinkMessage,
    NetlinkPayload,
};
use netlink_packet_route::address::{AddressAttribute, AddressMessage};
use netlink_packet_route::link::{
    InfoData, InfoKind, InfoVeth, LinkAttribute, LinkFlags, LinkInfo, LinkMessage,
};
use netlink_packet_route::neighbour::{NeighbourAddress, NeighbourAttribute, NeighbourMessage};
use netlink_packet_route::route::{
    RouteAddress, RouteAttribute, RouteHeader, RouteMessage, RouteProtocol, RouteScope, RouteType,
};
use netlink_packet_route::{AddressFamily, RouteNetlinkMessage};
use netlink_sys::{Socket, SocketAddr, protocols::NETLINK_ROUTE};

/// A link: its index and name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Link {
    pub index: u32,
    pub name: String,
}

/// An rtnetlink socket in the network namespace it was opened in.
#[derive(Debug)]
pub struct Rtnl {
    sock: Socket,
    seq: u32,
}

impl Rtnl {
    pub fn open() -> io::Result<Self> {
        let mut sock = Socket::new(NETLINK_ROUTE)?;
        sock.bind_auto()?;
        sock.connect(&SocketAddr::new(0, 0))?;
        Ok(Self { sock, seq: 0 })
    }

    /// Sends one request; returns the messages of the reply (a dump's
    /// parts, or nothing for an ACK), or the kernel's error.
    fn request(
        &mut self,
        msg: RouteNetlinkMessage,
        flags: u16,
    ) -> io::Result<Vec<RouteNetlinkMessage>> {
        self.seq += 1;
        let mut hdr = NetlinkHeader::default();
        hdr.flags = NLM_F_REQUEST | flags;
        hdr.sequence_number = self.seq;
        let mut m = NetlinkMessage::new(hdr, NetlinkPayload::from(msg));
        m.finalize();
        let mut buf = vec![0; m.buffer_len()];
        m.serialize(&mut buf);
        self.sock.send(&buf, 0)?;
        let mut out = Vec::new();
        loop {
            let (data, _) = self.sock.recv_from_full()?;
            let mut off = 0;
            while off < data.len() {
                let m = NetlinkMessage::<RouteNetlinkMessage>::deserialize(&data[off..])
                    .map_err(io::Error::other)?;
                let len = m.header.length as usize;
                if len == 0 {
                    return Err(io::Error::other("netlink: empty message"));
                }
                off += (len + 3) & !3;
                if m.header.sequence_number != self.seq {
                    continue;
                }
                match m.payload {
                    NetlinkPayload::Done(_) => return Ok(out),
                    NetlinkPayload::Error(e) if e.code.is_none() => return Ok(out),
                    NetlinkPayload::Error(e) => return Err(e.to_io()),
                    NetlinkPayload::InnerMessage(i) => {
                        out.push(i);
                        if flags & NLM_F_DUMP == 0 && flags & NLM_F_ACK == 0 {
                            return Ok(out);
                        }
                    }
                    _ => {}
                }
            }
        }
    }

    fn change(&mut self, msg: RouteNetlinkMessage, flags: u16) -> io::Result<()> {
        self.request(msg, flags | NLM_F_ACK).map(drop)
    }

    pub fn links(&mut self) -> io::Result<Vec<Link>> {
        let msgs = self.request(
            RouteNetlinkMessage::GetLink(LinkMessage::default()),
            NLM_F_DUMP,
        )?;
        Ok(msgs
            .into_iter()
            .filter_map(|m| match m {
                RouteNetlinkMessage::NewLink(l) => Some(Link {
                    index: l.header.index,
                    name: l.attributes.iter().find_map(|a| match a {
                        LinkAttribute::IfName(n) => Some(n.clone()),
                        _ => None,
                    })?,
                }),
                _ => None,
            })
            .collect())
    }

    pub fn link_index(&mut self, name: &str) -> io::Result<Option<u32>> {
        Ok(self
            .links()?
            .into_iter()
            .find(|l| l.name == name)
            .map(|l| l.index))
    }

    fn new_link(
        &mut self,
        name: &str,
        info: Vec<LinkInfo>,
        extra: Vec<LinkAttribute>,
    ) -> io::Result<()> {
        let mut m = LinkMessage::default();
        m.attributes = vec![
            LinkAttribute::IfName(name.into()),
            LinkAttribute::LinkInfo(info),
        ];
        m.attributes.extend(extra);
        self.change(RouteNetlinkMessage::NewLink(m), NLM_F_CREATE | NLM_F_EXCL)
    }

    /// Creates bridge `name` with the fixed MAC address `mac`, which it
    /// keeps whatever ports join or leave it.
    pub fn add_bridge(&mut self, name: &str, mac: [u8; 6]) -> io::Result<u32> {
        self.new_link(
            name,
            vec![LinkInfo::Kind(InfoKind::Bridge)],
            vec![LinkAttribute::Address(mac.to_vec())],
        )?;
        self.link_index(name)?
            .ok_or_else(|| io::Error::other(format!("bridge {name} vanished")))
    }

    /// Creates veth `name` here with its peer `peer` in the network
    /// namespace `peer_ns`.
    pub fn add_veth(&mut self, name: &str, peer: &str, peer_ns: BorrowedFd<'_>) -> io::Result<()> {
        let mut p = LinkMessage::default();
        p.attributes = vec![
            LinkAttribute::IfName(peer.into()),
            LinkAttribute::NetNsFd(peer_ns.as_raw_fd()),
        ];
        self.new_link(
            name,
            vec![
                LinkInfo::Kind(InfoKind::Veth),
                LinkInfo::Data(InfoData::Veth(InfoVeth::Peer(p))),
            ],
            Vec::new(),
        )
    }

    pub fn delete_link(&mut self, index: u32) -> io::Result<()> {
        let mut m = LinkMessage::default();
        m.header.index = index;
        match self.change(RouteNetlinkMessage::DelLink(m), 0) {
            Err(e) if e.raw_os_error() == Some(libc::ENODEV) => Ok(()),
            r => r,
        }
    }

    /// Brings a link up and, with `master`, attaches it to that bridge.
    pub fn set_up(&mut self, index: u32, master: Option<u32>) -> io::Result<()> {
        let mut m = LinkMessage::default();
        m.header.index = index;
        m.header.flags = LinkFlags::Up;
        m.header.change_mask = LinkFlags::Up;
        if let Some(b) = master {
            m.attributes.push(LinkAttribute::Controller(b));
        }
        self.change(RouteNetlinkMessage::SetLink(m), 0)
    }

    fn addr_msg(index: u32, ip: Ipv4Addr, prefix: u8) -> AddressMessage {
        let mut m = AddressMessage::default();
        m.header.family = AddressFamily::Inet;
        m.header.prefix_len = prefix;
        m.header.index = index;
        m.attributes = vec![
            AddressAttribute::Local(ip.into()),
            AddressAttribute::Address(ip.into()),
        ];
        m
    }

    /// Adds `ip/prefix` to the link; present already is not an error.
    pub fn add_addr(&mut self, index: u32, ip: Ipv4Addr, prefix: u8) -> io::Result<()> {
        let m = Self::addr_msg(index, ip, prefix);
        match self.change(
            RouteNetlinkMessage::NewAddress(m),
            NLM_F_CREATE | NLM_F_EXCL,
        ) {
            Err(e) if e.raw_os_error() == Some(libc::EEXIST) => Ok(()),
            r => r,
        }
    }

    pub fn del_addr(&mut self, index: u32, ip: Ipv4Addr, prefix: u8) -> io::Result<()> {
        let m = Self::addr_msg(index, ip, prefix);
        match self.change(RouteNetlinkMessage::DelAddress(m), 0) {
            Err(e) if e.raw_os_error() == Some(libc::EADDRNOTAVAIL) => Ok(()),
            r => r,
        }
    }

    /// Removes the IPv4 neighbor entry for `ip` on this link, if present.
    pub fn del_neighbor(&mut self, index: u32, ip: Ipv4Addr) -> io::Result<()> {
        let mut m = NeighbourMessage::default();
        m.header.family = AddressFamily::Inet;
        m.header.ifindex = index;
        m.attributes = vec![NeighbourAttribute::Destination(NeighbourAddress::Inet(ip))];
        match self.change(RouteNetlinkMessage::DelNeighbour(m), 0) {
            Err(e) if e.raw_os_error() == Some(libc::ENOENT) => Ok(()),
            r => r,
        }
    }

    /// Every IPv4 address in this namespace: (link index, ip, prefix).
    pub fn addrs(&mut self) -> io::Result<Vec<(u32, Ipv4Addr, u8)>> {
        let mut q = AddressMessage::default();
        q.header.family = AddressFamily::Inet;
        let msgs = self.request(RouteNetlinkMessage::GetAddress(q), NLM_F_DUMP)?;
        Ok(msgs
            .into_iter()
            .filter_map(|m| match m {
                RouteNetlinkMessage::NewAddress(a) => {
                    let ip = a.attributes.iter().find_map(|x| match x {
                        AddressAttribute::Local(std::net::IpAddr::V4(ip)) => Some(*ip),
                        _ => None,
                    })?;
                    Some((a.header.index, ip, a.header.prefix_len))
                }
                _ => None,
            })
            .collect())
    }

    /// The default route via `gateway`.
    pub fn add_default_route(&mut self, gateway: Ipv4Addr) -> io::Result<()> {
        let mut m = RouteMessage::default();
        m.header.address_family = AddressFamily::Inet;
        m.header.table = RouteHeader::RT_TABLE_MAIN;
        m.header.protocol = RouteProtocol::Boot;
        m.header.scope = RouteScope::Universe;
        m.header.kind = RouteType::Unicast;
        m.attributes = vec![RouteAttribute::Gateway(RouteAddress::Inet(gateway))];
        self.change(RouteNetlinkMessage::NewRoute(m), NLM_F_CREATE | NLM_F_EXCL)
    }
}

/// nftables over `NETLINK_NETFILTER`, encoded by hand: the few messages
/// kubemu sends do not justify a crate that needs libclang to build.
mod nft {
    use super::*;

    const SUBSYS: u16 = 10 << 8; // NFNL_SUBSYS_NFTABLES
    pub const NEW_TABLE: u16 = SUBSYS;
    const GETTABLE: u16 = SUBSYS | 1;
    pub const DEL_TABLE: u16 = SUBSYS | 2;
    pub const NEW_CHAIN: u16 = SUBSYS | 3;
    pub const NEW_RULE: u16 = SUBSYS | 6;
    const BATCH_BEGIN: u16 = 16;
    const BATCH_END: u16 = 17;
    pub const NFPROTO_IPV4: u8 = 2;
    pub const NFPROTO_BRIDGE: u8 = 7;
    const NESTED: u16 = 0x8000;
    const NLMSG_ERROR: u16 = 2;
    const NLMSG_DONE: u16 = 3;

    /// Netlink attributes, appended in order.
    #[derive(Clone, Debug, Default)]
    pub struct Attrs(pub Vec<u8>);

    impl Attrs {
        fn raw(mut self, ty: u16, v: &[u8]) -> Self {
            let len = 4 + v.len();
            self.0.extend_from_slice(&(len as u16).to_ne_bytes());
            self.0.extend_from_slice(&ty.to_ne_bytes());
            self.0.extend_from_slice(v);
            self.0.resize(self.0.len().next_multiple_of(4), 0);
            self
        }
        pub fn str(self, ty: u16, v: &str) -> Self {
            let mut b = v.as_bytes().to_vec();
            b.push(0);
            self.raw(ty, &b)
        }
        pub fn u32(self, ty: u16, v: u32) -> Self {
            self.raw(ty, &v.to_be_bytes())
        }
        pub fn u16(self, ty: u16, v: u16) -> Self {
            self.raw(ty, &v.to_be_bytes())
        }
        pub fn bytes(self, ty: u16, v: &[u8]) -> Self {
            self.raw(ty, v)
        }
        pub fn nest(self, ty: u16, inner: Attrs) -> Self {
            self.raw(ty | NESTED, &inner.0)
        }
    }

    pub fn msg(ty: u16, flags: u16, seq: u32, family: u8, res_id: u16, attrs: &[u8]) -> Vec<u8> {
        let len = 16 + 4 + attrs.len();
        let mut b = Vec::with_capacity(len);
        b.extend_from_slice(&(len as u32).to_ne_bytes());
        b.extend_from_slice(&ty.to_ne_bytes());
        b.extend_from_slice(&(NLM_F_REQUEST | flags).to_ne_bytes());
        b.extend_from_slice(&seq.to_ne_bytes());
        b.extend_from_slice(&0u32.to_ne_bytes());
        b.extend_from_slice(&[family, 0]);
        b.extend_from_slice(&res_id.to_be_bytes());
        b.extend_from_slice(attrs);
        b
    }

    pub fn socket() -> io::Result<Socket> {
        let mut s = Socket::new(netlink_sys::protocols::NETLINK_NETFILTER)?;
        s.bind_auto()?;
        s.connect(&SocketAddr::new(0, 0))?;
        Ok(s)
    }

    /// Splits a datagram into (type, seq, payload after nlmsghdr).
    pub fn parts(data: &[u8]) -> Vec<(u16, u32, &[u8])> {
        let mut out = Vec::new();
        let mut off = 0;
        while off + 16 <= data.len() {
            let len = u32::from_ne_bytes(data[off..off + 4].try_into().expect("4 bytes")) as usize;
            if len < 16 || off + len > data.len() {
                break;
            }
            let ty = u16::from_ne_bytes([data[off + 4], data[off + 5]]);
            let seq = u32::from_ne_bytes(data[off + 8..off + 12].try_into().expect("4 bytes"));
            out.push((ty, seq, &data[off + 16..off + len]));
            off += len.next_multiple_of(4);
        }
        out
    }

    pub fn errno(payload: &[u8]) -> i32 {
        payload
            .get(..4)
            .map_or(0, |b| i32::from_ne_bytes(b.try_into().expect("4 bytes")))
    }

    /// Sends `msgs` (type, flags, attrs) as one transaction on `ip`-family
    /// tables; waits for each one's ACK, returning the first error.
    pub fn batch(msgs: &[(u16, u16, Attrs)]) -> io::Result<()> {
        batch_in(NFPROTO_IPV4, msgs)
    }

    /// [`batch`] on tables of `family`.
    pub fn batch_in(family: u8, msgs: &[(u16, u16, Attrs)]) -> io::Result<()> {
        let s = socket()?;
        let mut buf = msg(BATCH_BEGIN, 0, 0, 0, 10, &[]);
        for (i, (ty, flags, a)) in msgs.iter().enumerate() {
            buf.extend(msg(*ty, flags | NLM_F_ACK, i as u32 + 1, family, 0, &a.0));
        }
        buf.extend(msg(BATCH_END, 0, msgs.len() as u32 + 1, 0, 10, &[]));
        s.send(&buf, 0)?;
        let mut acked = 0;
        while acked < msgs.len() {
            let (data, _) = s.recv_from_full()?;
            for (ty, seq, p) in parts(&data) {
                if ty == NLMSG_ERROR && (1..=msgs.len() as u32).contains(&seq) {
                    match errno(p) {
                        0 => acked += 1,
                        e => return Err(io::Error::from_raw_os_error(-e)),
                    }
                }
            }
        }
        Ok(())
    }

    pub fn tables() -> io::Result<Vec<String>> {
        let s = socket()?;
        s.send(&msg(GETTABLE, NLM_F_DUMP, 1, NFPROTO_IPV4, 0, &[]), 0)?;
        let mut names = Vec::new();
        loop {
            let (data, _) = s.recv_from_full()?;
            for (ty, _, p) in parts(&data) {
                match ty {
                    NLMSG_DONE => return Ok(names),
                    NLMSG_ERROR if errno(p) != 0 => {
                        return Err(io::Error::from_raw_os_error(-errno(p)));
                    }
                    NEW_TABLE => {
                        // NFTA_TABLE_NAME is 1.
                        if let Some((_, v)) = attrs(p).into_iter().find(|(ty, _)| *ty == 1) {
                            let v = v.split(|&b| b == 0).next().unwrap_or_default();
                            names.push(String::from_utf8_lossy(v).into_owned());
                        }
                    }
                    _ => {}
                }
            }
        }
    }

    /// The attributes (type, value) of a message's payload, after its
    /// `nfgenmsg`.
    pub fn attrs(p: &[u8]) -> Vec<(u16, &[u8])> {
        let mut out = Vec::new();
        let mut a = p.get(4..).unwrap_or_default();
        while a.len() >= 4 {
            let len = u16::from_ne_bytes([a[0], a[1]]) as usize;
            let ty = u16::from_ne_bytes([a[2], a[3]]) & !NESTED;
            if len < 4 || len > a.len() {
                break;
            }
            out.push((ty, &a[4..len]));
            a = &a[len.next_multiple_of(4).min(a.len())..];
        }
        out
    }
}

/// One nftables expression: `name` with its data attributes.
fn expr(name: &str, data: nft::Attrs) -> nft::Attrs {
    nft::Attrs::default().nest(1, nft::Attrs::default().str(1, name).nest(2, data))
}

fn data_value(v: &[u8]) -> nft::Attrs {
    nft::Attrs::default().bytes(1, v)
}

/// `meta iifname`/`oifname` (`key` 6 or 7) compared (`op` 0 eq, 1 neq) with `name`.
fn ifname_cmp(key: u32, op: u32, name: &str) -> [nft::Attrs; 2] {
    let mut n = name.as_bytes().to_vec();
    n.push(0);
    [
        expr("meta", nft::Attrs::default().u32(1, 1).u32(2, key)),
        expr(
            "cmp",
            nft::Attrs::default()
                .u32(1, 1)
                .u32(2, op)
                .nest(3, data_value(&n)),
        ),
    ]
}

fn rule(table: &str, chain: &str, exprs: Vec<nft::Attrs>) -> (u16, u16, nft::Attrs) {
    let mut list = nft::Attrs::default();
    for e in exprs {
        list.0.extend(e.0);
    }
    let a = nft::Attrs::default()
        .str(1, table)
        .str(2, chain)
        .nest(4, list);
    (nft::NEW_RULE, NLM_F_CREATE | 0x800, a) // NLM_F_APPEND
}

fn accept() -> nft::Attrs {
    let verdict = nft::Attrs::default().nest(2, nft::Attrs::default().u32(1, 1)); // NF_ACCEPT
    expr(
        "immediate",
        nft::Attrs::default().u32(1, 0).nest(2, verdict),
    )
}

/// A base chain `name` of `table` of type `kind` on `hook` at `prio`.
fn base_chain(table: &str, name: &str, kind: &str, hook: u32, prio: i32) -> (u16, u16, nft::Attrs) {
    let h = nft::Attrs::default().u32(1, hook).u32(2, prio as u32);
    let a = nft::Attrs::default()
        .str(1, table)
        .str(3, name)
        .nest(4, h)
        .str(7, kind);
    (nft::NEW_CHAIN, NLM_F_CREATE, a)
}

/// The egress masquerade, in its own table `table` (family `ip`): pod
/// traffic from `pod_cidr` leaving through any link but `bridge` is
/// masqueraded, and a forward chain accepts traffic to and from the
/// bridge. Replaces an existing table of that name.
pub fn add_masquerade(table: &str, pod_cidr: (Ipv4Addr, u8), bridge: &str) -> io::Result<()> {
    delete_nft_table(table)?;
    let chain =
        |name: &str, kind: &str, hook: u32, prio: i32| base_chain(table, name, kind, hook, prio);
    let (net, prefix) = pod_cidr;
    let mask = (u32::MAX.checked_shl(32 - u32::from(prefix)).unwrap_or(0)).to_be_bytes();
    let mut masq = vec![
        // ip saddr & mask == net
        expr(
            "payload",
            nft::Attrs::default()
                .u32(1, 1)
                .u32(2, 1)
                .u32(3, 12)
                .u32(4, 4),
        ),
        expr(
            "bitwise",
            nft::Attrs::default()
                .u32(1, 1)
                .u32(2, 1)
                .u32(3, 4)
                .nest(4, data_value(&mask))
                .nest(5, data_value(&[0; 4])),
        ),
        expr(
            "cmp",
            nft::Attrs::default()
                .u32(1, 1)
                .u32(2, 0)
                .nest(3, data_value(&net.octets())),
        ),
    ];
    masq.extend(ifname_cmp(7, 1, bridge));
    masq.push(expr("masq", nft::Attrs::default()));
    let mut from = Vec::from(ifname_cmp(6, 0, bridge));
    from.push(accept());
    let mut to = Vec::from(ifname_cmp(7, 0, bridge));
    to.push(accept());
    nft::batch(&[
        (
            nft::NEW_TABLE,
            NLM_F_CREATE,
            nft::Attrs::default().str(1, table),
        ),
        chain("postrouting", "nat", 4, 100), // NF_INET_POST_ROUTING, srcnat
        chain("forward", "filter", 2, 0),    // NF_INET_FORWARD
        rule(table, "postrouting", masq),
        rule(table, "forward", from),
        rule(table, "forward", to),
    ])
}

/// Names of the `ip`-family nftables tables.
pub fn nft_tables() -> io::Result<Vec<String>> {
    nft::tables()
}

/// Deletes the `ip`-family table `name`; absent is not an error.
pub fn delete_nft_table(name: &str) -> io::Result<()> {
    delete_table_in(nft::NFPROTO_IPV4, name)
}

fn delete_table_in(family: u8, name: &str) -> io::Result<()> {
    match nft::batch_in(
        family,
        &[(nft::DEL_TABLE, 0, nft::Attrs::default().str(1, name))],
    ) {
        Err(e) if e.raw_os_error() == Some(libc::ENOENT) => Ok(()),
        r => r,
    }
}

/// `ct state new`: conntrack has not seen a packet of this connection.
fn ct_new() -> [nft::Attrs; 3] {
    let new = 1u32 << 3; // NF_CT_STATE_BIT(IP_CT_NEW), in host order
    [
        expr("ct", nft::Attrs::default().u32(1, 1).u32(2, 0)), // dreg 1, key state
        expr(
            "bitwise",
            nft::Attrs::default()
                .u32(1, 1)
                .u32(2, 1)
                .u32(3, 4)
                .nest(4, data_value(&new.to_ne_bytes()))
                .nest(5, data_value(&[0; 4])),
        ),
        expr(
            "cmp",
            nft::Attrs::default()
                .u32(1, 1)
                .u32(2, 1) // neq
                .nest(3, data_value(&[0; 4])),
        ),
    ]
}

/// `queue num <num>`, without `bypass`: with no reader, packets drop.
fn queue(num: u16) -> nft::Attrs {
    expr("queue", nft::Attrs::default().u16(1, num).u16(2, 1))
}

/// The NetworkPolicy table (ADR 0037), in the `ip` and `bridge` families.
pub const NETPOL_TABLE: &str = "kubemu-netpol";

/// Sends the first packet of each new connection a pod opens to NFQUEUE
/// `num`, in table [`NETPOL_TABLE`] of the current network namespace:
/// bridged pod-to-pod traffic (`bridge` family, forward), pod traffic
/// routed out of the namespace (`ip`, forward from `bridge`) and pod
/// traffic to the node's address `node` (`ip`, input from `bridge`).
/// What the node itself opens is never queued. Replaces existing tables.
pub fn add_netpol_queue(node: Ipv4Addr, bridge: &str, num: u16) -> io::Result<()> {
    delete_table_in(nft::NFPROTO_IPV4, NETPOL_TABLE)?;
    delete_table_in(nft::NFPROTO_BRIDGE, NETPOL_TABLE)?;
    let new_table = (
        nft::NEW_TABLE,
        NLM_F_CREATE,
        nft::Attrs::default().str(1, NETPOL_TABLE),
    );
    let mut to_node = Vec::from(ifname_cmp(6, 0, bridge));
    to_node.extend([
        // ip daddr == node
        expr(
            "payload",
            nft::Attrs::default()
                .u32(1, 1)
                .u32(2, 1)
                .u32(3, 16)
                .u32(4, 4),
        ),
        expr(
            "cmp",
            nft::Attrs::default()
                .u32(1, 1)
                .u32(2, 0)
                .nest(3, data_value(&node.octets())),
        ),
    ]);
    to_node.extend(ct_new());
    to_node.push(queue(num));
    let mut out = Vec::from(ifname_cmp(6, 0, bridge));
    out.extend(ct_new());
    out.push(queue(num));
    nft::batch(&[
        new_table.clone(),
        base_chain(NETPOL_TABLE, "input", "filter", 1, 0), // NF_INET_LOCAL_IN
        base_chain(NETPOL_TABLE, "forward", "filter", 2, 0), // NF_INET_FORWARD
        rule(NETPOL_TABLE, "input", to_node),
        rule(NETPOL_TABLE, "forward", out),
    ])?;
    let mut bridged = Vec::from(ct_new());
    bridged.push(queue(num));
    nft::batch_in(
        nft::NFPROTO_BRIDGE,
        &[
            new_table,
            base_chain(NETPOL_TABLE, "forward", "filter", 2, 0), // NF_BR_FORWARD
            rule(NETPOL_TABLE, "forward", bridged),
        ],
    )
}

/// A packet NFQUEUE holds until its verdict: its id and its bytes from
/// the IP header on (the first [`NfQueue::COPY`] of them).
#[derive(Debug)]
pub struct Queued {
    pub id: u32,
    pub packet: Vec<u8>,
}

/// A nonblocking reader of NFQUEUE (`nfnetlink_queue`) queue `num` in the
/// network namespace it was opened in.
#[derive(Debug)]
pub struct NfQueue {
    sock: Socket,
    num: u16,
    seq: u32,
}

impl NfQueue {
    const CONFIG: u16 = (3 << 8) | 2; // NFNL_SUBSYS_QUEUE, NFQNL_MSG_CONFIG
    const VERDICT: u16 = (3 << 8) | 1;
    const PACKET: u16 = 3 << 8;
    /// Bytes copied per packet: the IP and transport headers.
    pub const COPY: u32 = 128;

    /// Binds queue `num`, copying [`NfQueue::COPY`] bytes of each packet.
    /// Fails if the kernel lacks `nfnetlink_queue` or another process
    /// holds the queue.
    pub fn open(num: u16) -> io::Result<Self> {
        let mut q = NfQueue {
            sock: nft::socket()?,
            num,
            seq: 0,
        };
        // NFQA_CFG_CMD: NFQNL_CFG_CMD_BIND, pad, pf 0.
        q.config(nft::Attrs::default().bytes(1, &[1, 0, 0, 0]))?;
        // NFQA_CFG_PARAMS: copy_range (be32), NFQNL_COPY_PACKET.
        let mut params = Self::COPY.to_be_bytes().to_vec();
        params.push(2);
        q.config(nft::Attrs::default().bytes(2, &params))?;
        q.sock.set_non_blocking(true)?;
        Ok(q)
    }

    fn config(&mut self, a: nft::Attrs) -> io::Result<()> {
        self.seq += 1;
        let m = nft::msg(Self::CONFIG, NLM_F_ACK, self.seq, 0, self.num, &a.0);
        self.sock.send(&m, 0)?;
        loop {
            let (data, _) = self.sock.recv_from_full()?;
            for (ty, seq, p) in nft::parts(&data) {
                if ty == 2 && seq == self.seq {
                    return match nft::errno(p) {
                        0 => Ok(()),
                        e => Err(io::Error::from_raw_os_error(-e)),
                    };
                }
            }
        }
    }

    /// The packets of one read; `WouldBlock` when none are waiting.
    pub fn recv(&mut self) -> io::Result<Vec<Queued>> {
        let data = match self.sock.recv_from_full() {
            Ok((data, _)) => data,
            // The socket overran and the kernel dropped packets; their
            // senders resend them, and they are queued again.
            Err(e) if e.raw_os_error() == Some(libc::ENOBUFS) => return Ok(Vec::new()),
            Err(e) => return Err(e),
        };
        let mut out = Vec::new();
        for (ty, _, p) in nft::parts(&data) {
            if ty != Self::PACKET {
                continue;
            }
            let (mut id, mut packet) = (None, Vec::new());
            for (t, v) in nft::attrs(p) {
                match t {
                    // NFQA_PACKET_HDR: packet_id (be32), hw_protocol, hook.
                    1 => {
                        id = v
                            .get(..4)
                            .map(|b| u32::from_be_bytes([b[0], b[1], b[2], b[3]]))
                    }
                    10 => packet = v.to_vec(), // NFQA_PAYLOAD
                    _ => {}
                }
            }
            if let Some(id) = id {
                out.push(Queued { id, packet });
            }
        }
        Ok(out)
    }

    /// Lets packet `id` through, or drops it.
    pub fn verdict(&mut self, id: u32, accept: bool) -> io::Result<()> {
        let mut hdr = u32::from(accept).to_be_bytes().to_vec(); // NF_DROP 0, NF_ACCEPT 1
        hdr.extend(id.to_be_bytes());
        let a = nft::Attrs::default().bytes(2, &hdr); // NFQA_VERDICT_HDR
        self.sock
            .send(&nft::msg(Self::VERDICT, 0, 0, 0, self.num, &a.0), 0)
            .map(drop)
    }
}

impl AsRawFd for NfQueue {
    fn as_raw_fd(&self) -> std::os::fd::RawFd {
        self.sock.as_raw_fd()
    }
}

/// Sets `/proc/sys/net/ipv4/ip_forward` to 1 (egress needs it); returns
/// whether it was off.
pub fn enable_ip_forward() -> io::Result<bool> {
    let p = std::path::Path::new("/proc/sys/net/ipv4/ip_forward");
    let was = std::fs::read(p)?;
    if was.first() == Some(&b'1') {
        return Ok(false);
    }
    std::fs::write(p, b"1")?;
    Ok(true)
}

/// Whether process `pid` runs and its command name starts with `kubemu`
/// (the main process or its zygote).
pub fn is_kubemu_process(pid: u32) -> bool {
    std::fs::read(format!("/proc/{pid}/comm")).is_ok_and(|c| c.starts_with(b"kubemu"))
}
