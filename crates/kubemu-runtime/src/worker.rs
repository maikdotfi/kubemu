//! What the zygote's workers do (ADR 0016, 0017). Each request is one
//! JSON object with an `op`; each reply is `{"ok": ...}` or
//! `{"error": "..."}`, plus fds. Workers are single-threaded, blocking,
//! and exit after replying, so they may change their own namespaces.

use std::os::fd::{AsFd, OwnedFd};
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock};
use std::time::Duration;

use kubemu_env_real::netlink::Rtnl;
use kubemu_env_real::{fs, linux};
use libcontainer::container::Container;
use libcontainer::container::builder::ContainerBuilder;
use libcontainer::container::tenant_builder::TenantContainerBuilder;
use libcontainer::oci_spec::runtime::Spec;
use libcontainer::syscall::syscall::SyscallType;
use libcontainer::workload::default::DefaultExecutor;
use libcontainer::workload::{Executor, ExecutorError, ExecutorValidationError};
use serde_json::{Value, json};

use crate::spec;

/// The zygote's request handler.
pub fn handle(req: &[u8], _fds: Vec<OwnedFd>) -> (Vec<u8>, Vec<OwnedFd>) {
    let (reply, fds) = match serde_json::from_slice::<Value>(req) {
        Ok(r) => match dispatch(&r) {
            Ok((v, fds)) => (json!({"ok": v}), fds),
            Err(e) => (json!({"error": e}), Vec::new()),
        },
        Err(e) => (json!({"error": format!("bad request: {e}")}), Vec::new()),
    };
    (reply.to_string().into_bytes(), fds)
}

type Reply = Result<(Value, Vec<OwnedFd>), String>;

fn path(v: &Value) -> PathBuf {
    PathBuf::from(v.as_str().unwrap_or(""))
}

fn err(what: &str, e: impl std::fmt::Display) -> String {
    format!("{what}: {e}")
}

fn dispatch(r: &Value) -> Reply {
    match r["op"].as_str() {
        Some("sandbox") => sandbox(r),
        Some("start") => start(r),
        Some("exec") => exec(r),
        Some("exec_stream") => exec_stream(r),
        Some("dial") => dial(r),
        Some("probe") => probe(r),
        Some("remove") => {
            remove(
                &path(&r["dir"]),
                &path(&r["containers"]),
                &r["ids"],
                &path(&r["cgroup"]),
            );
            Ok((Value::Null, Vec::new()))
        }
        Some("close") => {
            close(r);
            Ok((Value::Null, Vec::new()))
        }
        Some("close-process") => {
            // Every cluster's zygote has cleaned up after itself by now;
            // this catches what a killed one left.
            if let Some(pid) = r["pid"].as_u64() {
                let _ = crate::network::remove_owned(pid as u32);
            }
            remove_cgroups(&path(&r["cgroup"]));
            let _ = fs::remove_dir_all(&path(&r["snapshots"]));
            Ok((Value::Null, Vec::new()))
        }
        op => Err(format!("unknown op {op:?}")),
    }
}

/// The pod's namespaces, `/etc` files and volume directories.
fn sandbox(r: &Value) -> Reply {
    let dir = path(&r["dir"]);
    let hostname = r["hostname"].as_str().unwrap_or("pod");
    let etc = dir.join("etc");
    fs::create_dir_all(&etc).map_err(|e| err("pod directory", e))?;
    let ip = r["ip"].as_str().unwrap_or("127.0.0.1");
    let hosts = format!(
        "# Kubernetes-managed hosts file (kubemu).\n127.0.0.1\tlocalhost\n::1\tlocalhost ip6-localhost ip6-loopback\n{ip}\t{hostname}\n"
    );
    let resolv = match r["resolv"].as_str() {
        Some(r) => r.as_bytes().to_vec(),
        None => fs::read(Path::new("/etc/resolv.conf")).unwrap_or_default(),
    };
    for (f, b) in [
        ("hosts", hosts.into_bytes()),
        ("hostname", format!("{hostname}\n").into_bytes()),
        ("resolv.conf", resolv),
    ] {
        fs::write(&etc.join(f), &b).map_err(|e| err(f, e))?;
    }
    for d in r["dirs"].as_array().into_iter().flatten() {
        fs::create_dir_all(&path(d)).map_err(|e| err("volume directory", e))?;
    }
    // emptyDirs as the kubelet's: world-writable, and with an fsGroup
    // group-owned with setgid (`SetVolumeOwnership`).
    let fs_group = r["fsGroup"].as_u64().and_then(|g| u32::try_from(g).ok());
    for d in r["emptyDirs"].as_array().into_iter().flatten() {
        let d = path(d);
        fs::create_dir_all(&d).map_err(|e| err("emptyDir", e))?;
        let mode = match fs_group {
            Some(g) => {
                fs::lchown(&d, 0, g).map_err(|e| err("emptyDir fsGroup", e))?;
                0o2777
            }
            None => 0o777,
        };
        fs::chmod(&d, mode).map_err(|e| err("emptyDir mode", e))?;
    }
    // Provisioned volumes as local-path-provisioner's: 0777 when created,
    // then left to the workload.
    for d in r["provisioned"].as_array().into_iter().flatten() {
        let d = path(d);
        if let Some(parent) = d.parent() {
            fs::create_dir_all(parent).map_err(|e| err("volume root", e))?;
        }
        match fs::create_dir(&d, 0o777) {
            Ok(()) => fs::chmod(&d, 0o777).map_err(|e| err("volume mode", e))?,
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(err("volume directory", e)),
        }
    }
    // Secret, ConfigMap, downward API and projected volumes: a tmpfs each,
    // as the kubelet's, filled by the executor (ADR 0020).
    for d in r["tmpfs"].as_array().into_iter().flatten() {
        let d = path(d);
        fs::create_dir_all(&d).map_err(|e| err("volume directory", e))?;
        linux::mount_tmpfs(&d, 0o755).map_err(|e| err("volume tmpfs", e))?;
    }
    // Opened in the cluster's netns before unsharing, so it keeps working
    // on the bridge's side (ADR 0032).
    let host = match r["network"].is_object() {
        true => {
            if r["network"]["netns"].is_string() {
                linux::enter_netns(&path(&r["network"]["netns"]))
                    .map_err(|e| err("cluster netns", e))?;
            }
            Some(Rtnl::open().map_err(|e| err("netlink", e))?)
        }
        false => None,
    };
    let host_net = r["hostNetNs"].as_str().map(Path::new);
    linux::create_pod_namespaces(&dir.join("ns"), hostname, host_net)
        .map_err(|e| err("pod namespaces", e))?;
    if let Some(host) = host {
        pod_link(host, &r["network"], ip).map_err(|e| err("pod network", e))?;
    }
    Ok((Value::Null, Vec::new()))
}

/// From inside the new pod netns: a veth with one end on the bridge, in
/// the cluster's netns (`host`), and `eth0` here, with the pod IP and a default route.
fn pod_link(mut host: Rtnl, n: &Value, ip: &str) -> std::io::Result<()> {
    let bad = |what: &str| std::io::Error::other(format!("bad {what}"));
    let s = |k: &str| n[k].as_str().unwrap_or("");
    let ip: std::net::Ipv4Addr = ip.parse().map_err(|_| bad("pod IP"))?;
    let gw: std::net::Ipv4Addr = s("gateway").parse().map_err(|_| bad("gateway"))?;
    let prefix = n["prefix"].as_u64().ok_or_else(|| bad("prefix"))? as u8;
    let own_ns = fs::open(Path::new("/proc/self/ns/net"))?;
    host.add_veth(s("veth"), "eth0", std::os::fd::AsFd::as_fd(&own_ns))?;
    let missing = |l: &str| std::io::Error::other(format!("link {l} is missing"));
    let bridge = host
        .link_index(s("bridge"))?
        .ok_or_else(|| missing(s("bridge")))?;
    let veth = host
        .link_index(s("veth"))?
        .ok_or_else(|| missing(s("veth")))?;
    host.set_up(veth, Some(bridge))?;
    let mut pod = Rtnl::open()?;
    let eth0 = pod.link_index("eth0")?.ok_or_else(|| missing("eth0"))?;
    pod.add_addr(eth0, ip, prefix)?;
    pod.set_up(eth0, None)?;
    pod.add_default_route(gw)?;
    // The bridge may still cache the previous pod's MAC for this IP.
    // Clear it before probes or Service traffic use the new interface.
    host.del_neighbor(bridge, ip)
}

/// The uid, gid and groups the container runs as, from the image's
/// `/etc/passwd` and `/etc/group` where names need looking up.
fn resolve_user(rootfs: &Path, w: &Value) -> Result<spec::User, String> {
    let read = |f: &str| {
        String::from_utf8(fs::read(&rootfs.join(f)).unwrap_or_default()).unwrap_or_default()
    };
    let (passwd, group) = (read("etc/passwd"), read("etc/group"));
    let num = |v: &Value| v.as_u64().map(|n| n as u32);
    let mut uid = num(&w["uid"]);
    let mut gid = num(&w["gid"]);
    let mut name = None;
    if uid.is_none() {
        match w["user"].as_str() {
            Some(u) => match u.parse::<u32>() {
                Ok(n) => uid = Some(n),
                Err(_) => {
                    let (id, g) = spec::lookup(&passwd, u)
                        .ok_or_else(|| format!("user {u:?} is not in the image's /etc/passwd"))?;
                    uid = Some(id);
                    gid = gid.or(Some(g));
                    name = Some(u.to_owned());
                }
            },
            None => uid = Some(0),
        }
    }
    let uid = uid.unwrap_or(0);
    let name = name.or_else(|| {
        passwd.lines().find_map(|l| {
            let f: Vec<&str> = l.split(':').collect();
            (f.len() >= 3 && f[2] == uid.to_string()).then(|| f[0].to_owned())
        })
    });
    if gid.is_none() {
        gid = match w["group"].as_str() {
            Some(g) => Some(match g.parse::<u32>() {
                Ok(n) => n,
                Err(_) => {
                    spec::lookup(&group, g)
                        .ok_or_else(|| format!("group {g:?} is not in the image's /etc/group"))?
                        .0
                }
            }),
            None => name
                .as_deref()
                .and_then(|n| spec::lookup(&passwd, n))
                .map(|(_, g)| g),
        };
    }
    let mut groups = spec::groups_of(&group, name.as_deref());
    groups.extend(
        w["supplemental"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|g| g.as_u64().map(|g| g as u32)),
    );
    Ok(spec::User {
        uid,
        gid: gid.unwrap_or(0),
        groups,
    })
}

/// Mounts the rootfs and runs a container with libcontainer. Replies with
/// the init's pid and fds `[pidfd, stdout, stderr]`, plus the write end of
/// its stdin with `"stdin": true`.
fn start(r: &Value) -> Reply {
    let rootfs = path(&r["rootfs"]["target"]);
    let lower: Vec<PathBuf> = r["rootfs"]["lower"]
        .as_array()
        .into_iter()
        .flatten()
        .map(path)
        .collect();
    linux::mount_overlay(
        &lower,
        &path(&r["rootfs"]["upper"]),
        &path(&r["rootfs"]["work"]),
        &rootfs,
        r["rootfs"]["userxattr"] == true,
    )
    .map_err(|e| err("mounting the rootfs", e))?;
    let mut config = r["config"].clone();
    let user = resolve_user(&rootfs, &r["user"])?;
    config["process"]["user"] =
        json!({"uid": user.uid, "gid": user.gid, "additionalGids": user.groups});
    // Mount targets that are not in the image are created by the runtime;
    // hostPath sources with DirectoryOrCreate are created here.
    for d in r["create"].as_array().into_iter().flatten() {
        fs::create_dir_all(&path(d)).map_err(|e| err("hostPath directory", e))?;
    }
    prepare_cgroup(config["linux"]["cgroupsPath"].as_str().unwrap_or(""))?;
    let bundle = path(&r["bundle"]);
    fs::write(&bundle.join("config.json"), config.to_string().as_bytes())
        .map_err(|e| err("config.json", e))?;
    let (out_r, out_w) = linux::pipe().map_err(|e| err("pipe", e))?;
    let (err_r, err_w) = linux::pipe().map_err(|e| err("pipe", e))?;
    // `stdin: true` containers read a pipe whose write end goes back to
    // the main process, for `kubectl attach` (ADR 0021).
    let (stdin, stdin_w) = if r["stdin"] == true {
        let (r, w) = linux::pipe().map_err(|e| err("pipe", e))?;
        (r, Some(w))
    } else {
        let null = fs::open(Path::new("/dev/null")).map_err(|e| err("/dev/null", e))?;
        (OwnedFd::from(null), None)
    };
    // nginx and other images log to /dev/stdout and /dev/stderr, which a
    // non-root user reopens only on pipes it owns (runc chowns them too).
    for fd in [&out_w, &err_w] {
        linux::fchown(fd.as_fd(), user.uid, user.gid).map_err(|e| err("stdio", e))?;
    }
    if stdin_w.is_some() {
        linux::fchown(stdin.as_fd(), user.uid, user.gid).map_err(|e| err("stdio", e))?;
    }
    let id = r["id"].as_str().unwrap_or("").to_owned();
    let (mut container, _) = ContainerBuilder::new(id, SyscallType::Linux)
        .with_executor(Workload)
        .with_root_path(path(&r["root"]))
        .map_err(|e| err("container root", e))?
        .with_stdin(stdin)
        .with_stdout(out_w)
        .with_stderr(err_w)
        .as_init(&bundle)
        .with_systemd(false)
        .as_sibling(true)
        .with_detach(true)
        .build()
        .map_err(|e| err("creating the container", e))?;
    // The pidfd is opened while the init still waits for `start`: once
    // started, a container that exits at once can be reaped by the zygote
    // before `pidfd_open` runs (ESRCH, reported as a StartError).
    let pid = container.pid().ok_or("the container has no pid")?.as_raw();
    let pidfd = linux::pidfd_open(pid).map_err(|e| err("pidfd", e))?;
    container
        .start()
        .map_err(|e| err("starting the container", e))?;
    let mut fds = vec![pidfd, out_r, err_r];
    fds.extend(stdin_w);
    Ok((json!({"pid": pid}), fds))
}

/// Creates the container's cgroup path. Under a threaded parent (some
/// container hosts make the cgroup root `domain threaded`), a new child
/// is `domain invalid` and refuses processes until it is made threaded
/// too; libcontainer does not do that, so it is done here first.
fn prepare_cgroup(rel: &str) -> Result<(), String> {
    let mut dir = PathBuf::from("/sys/fs/cgroup");
    for part in rel.split('/').filter(|p| !p.is_empty()) {
        let parent_type = fs::read(&dir.join("cgroup.type")).unwrap_or_default();
        dir.push(part);
        match fs::create_dir(&dir, 0o755) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(err("cgroup", e)),
        }
        let threaded = String::from_utf8_lossy(&parent_type).contains("threaded");
        let own = fs::read(&dir.join("cgroup.type")).unwrap_or_default();
        if threaded && String::from_utf8_lossy(&own).trim() == "domain invalid" {
            fs::write(&dir.join("cgroup.type"), b"threaded").map_err(|e| err("cgroup.type", e))?;
        }
    }
    Ok(())
}

/// Runs a command in a container as its process user from its
/// `config.json`, as `runc exec` does. libcontainer's tenant builder runs
/// it as root otherwise, and root without the dropped `CAP_KILL` cannot
/// signal a non-root container's processes (ingress-nginx's preStop hook).
fn as_container_user(
    b: TenantContainerBuilder,
    root: &Path,
    id: &str,
) -> Result<TenantContainerBuilder, String> {
    let c = Container::load(root.join(id)).map_err(|e| err("container state", e))?;
    let spec = Spec::load(c.bundle().join("config.json")).map_err(|e| err("config.json", e))?;
    let Some(p) = spec.process() else {
        return Ok(b);
    };
    let u = p.user();
    Ok(b.with_user(Some(u.uid()))
        .with_group(Some(u.gid()))
        .with_additional_gids(u.additional_gids().clone().unwrap_or_default()))
}

/// Runs a command in a running container and waits for it, at most
/// `timeoutMs`. Replies with its exit code, or an error on timeout.
fn exec(r: &Value) -> Reply {
    let args: Vec<String> = r["args"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|a| a.as_str().map(str::to_owned))
        .collect();
    let null = || fs::open(Path::new("/dev/null")).map(OwnedFd::from);
    let id = r["id"].as_str().unwrap_or("").to_owned();
    let root = path(&r["root"]);
    let b = ContainerBuilder::new(id.clone(), SyscallType::Linux)
        .with_executor(Workload)
        .with_root_path(&root)
        .map_err(|e| err("container root", e))?
        .with_stdin(null().map_err(|e| err("/dev/null", e))?)
        .with_stdout(null().map_err(|e| err("/dev/null", e))?)
        .with_stderr(null().map_err(|e| err("/dev/null", e))?)
        .as_tenant();
    let (pid, _) = as_container_user(b, &root, &id)?
        .with_container_args(args)
        .with_detach(true)
        .build()
        .map_err(|e| err("exec", e))?;
    let pid = pid.as_raw();
    let pidfd = linux::pidfd_open(pid).map_err(|e| err("pidfd", e))?;
    let timeout = Duration::from_millis(r["timeoutMs"].as_u64().unwrap_or(1000));
    let done = linux::pidfd_wait(std::os::fd::AsFd::as_fd(&pidfd), timeout)
        .map_err(|e| err("waiting", e))?;
    if !done {
        let _ = linux::pidfd_signal(std::os::fd::AsFd::as_fd(&pidfd), true);
    }
    let status = linux::waitpid(pid).map_err(|e| err("waiting", e))?;
    if !done {
        return Err(format!("command timed out after {timeout:?}"));
    }
    Ok((
        json!(kubemu_env_real::zygote::exit_code(status)),
        Vec::new(),
    ))
}

/// Starts a command in a running container with piped stdio, for `kubectl
/// exec` (ADR 0021). Replies with its pid and fds `[stdin, stdout,
/// stderr]` at once; the zygote reports its exit, as for containers.
fn exec_stream(r: &Value) -> Reply {
    let args: Vec<String> = r["args"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|a| a.as_str().map(str::to_owned))
        .collect();
    let (in_r, in_w) = linux::pipe().map_err(|e| err("pipe", e))?;
    let (out_r, out_w) = linux::pipe().map_err(|e| err("pipe", e))?;
    let (err_r, err_w) = linux::pipe().map_err(|e| err("pipe", e))?;
    let id = r["id"].as_str().unwrap_or("").to_owned();
    let root = path(&r["root"]);
    let b = ContainerBuilder::new(id.clone(), SyscallType::Linux)
        .with_executor(Workload)
        .with_root_path(&root)
        .map_err(|e| err("container root", e))?
        .with_stdin(in_r)
        .with_stdout(out_w)
        .with_stderr(err_w)
        .as_tenant();
    let (pid, _) = as_container_user(b, &root, &id)?
        .with_container_args(args)
        .with_detach(true)
        .build()
        .map_err(|e| err("exec", e))?;
    Ok((json!({"pid": pid.as_raw()}), vec![in_w, out_r, err_r]))
}

/// Connects to `localhost:<port>` inside the pod's netns, as the
/// kubelet's port-forward does, and replies with the socket.
fn dial(r: &Value) -> Reply {
    linux::enter_netns(&path(&r["netns"])).map_err(|e| err("netns", e))?;
    let port = r["port"].as_u64().unwrap_or(0) as u16;
    let timeout = Duration::from_secs(10);
    let v4 = std::net::SocketAddr::from(([127, 0, 0, 1], port));
    let v6 = std::net::SocketAddr::from((std::net::Ipv6Addr::LOCALHOST, port));
    let s = kubemu_env_real::net::connect_tcp_timeout(v4, timeout)
        .or_else(|_| kubemu_env_real::net::connect_tcp_timeout(v6, timeout))
        .map_err(|e| err(&format!("dial localhost:{port}"), e))?;
    Ok((Value::Null, vec![OwnedFd::from(s)]))
}

/// A `tcpSocket` or `httpGet` handler from inside `netns`: the cluster's
/// for the pod IP, or the pod's own.
fn probe(r: &Value) -> Reply {
    if r["netns"].is_string() {
        linux::enter_netns(&path(&r["netns"])).map_err(|e| err("netns", e))?;
    }
    let addr: std::net::SocketAddr = format!(
        "{}:{}",
        r["host"].as_str().unwrap_or("127.0.0.1"),
        r["port"].as_u64().unwrap_or(0)
    )
    .parse()
    .map_err(|e| err("address", e))?;
    let timeout = Duration::from_millis(r["timeoutMs"].as_u64().unwrap_or(1000));
    if r["path"].is_null() {
        kubemu_env_real::net::probe_tcp(addr, timeout).map_err(|e| err("dial", e))?;
        return Ok((json!(0), Vec::new()));
    }
    let headers: Vec<(String, String)> = r["headers"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|h| {
            (
                h["name"].as_str().unwrap_or("").to_owned(),
                h["value"].as_str().unwrap_or("").to_owned(),
            )
        })
        .collect();
    // HTTPS as the kubelet: no certificate verification, and no SNI for
    // the IP address it dials.
    let tls = (r["tls"] == true).then(|| {
        (
            Arc::clone(&NO_VERIFY_TLS),
            rustls_pki_types::ServerName::IpAddress(addr.ip().into()),
        )
    });
    let code = kubemu_env_real::net::probe_http(
        addr,
        r["path"].as_str().unwrap_or("/"),
        &headers,
        timeout,
        tls,
    )
    .map_err(|e| err("GET", e))?;
    Ok((json!(code), Vec::new()))
}

/// Deletes libcontainer's state of containers `ids` (killing what is
/// left), unmounts everything under `dir` and removes it and `cgroup`.
fn remove(dir: &Path, root: &Path, ids: &Value, cgroup: &Path) {
    for id in ids
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
    {
        if let Ok(mut c) = Container::load(root.join(id)) {
            let _ = c.delete(true);
        }
        let _ = fs::remove_dir_all(&root.join(id));
    }
    for m in linux::mounts_under(dir) {
        let _ = linux::unmount(&m);
    }
    let _ = fs::remove_dir_all(dir);
    remove_cgroups(cgroup);
}

/// Removes a cgroup tree bottom-up (its processes are gone).
pub(crate) fn remove_cgroups(dir: &Path) {
    let Ok(names) = fs::read_dir_names(dir) else {
        return;
    };
    for n in names {
        let p = dir.join(n);
        if fs::symlink_metadata(&p).is_ok_and(|m| m.is_dir()) {
            remove_cgroups(&p);
        }
    }
    let _ = linux::remove_dir(dir);
}

/// The main process went away (the zygote already killed every
/// container): clean up everything this process created.
fn close(r: &Value) {
    let containers = path(&r["containers"]);
    let ids: Vec<Value> = fs::read_dir_names(&containers)
        .unwrap_or_default()
        .into_iter()
        .map(|n| json!(n.to_string_lossy()))
        .collect();
    remove(
        &path(&r["pods"]),
        &containers,
        &json!(ids),
        &path(&r["cgroup"]),
    );
    let _ = fs::remove_dir_all(&containers);
    // The cluster netns with its bridge and veths, the uplink and the
    // nftables table (ADR 0003, 0032).
    if let (Some(pid), Some(n), Some(cluster)) = (
        r["pid"].as_u64(),
        r["index"].as_u64(),
        r["cluster"].as_str(),
    ) {
        let _ = crate::network::remove_cluster(pid as u32, n, cluster);
    }
    // A fork's volumes: overlays on its snapshot's copy (ADR 0033).
    if let Some(root) = r["fork_volumes"].as_str() {
        crate::volumes::remove_root(Path::new(root));
    }
}

/// The kubelet's HTTPS probe client: `InsecureSkipVerify`, so any
/// certificate is accepted, but handshake signatures are still checked.
static NO_VERIFY_TLS: LazyLock<Arc<rustls::ClientConfig>> = LazyLock::new(|| {
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let cfg = rustls::ClientConfig::builder_with_provider(Arc::clone(&provider))
        .with_safe_default_protocol_versions()
        .expect("ring supports the default protocol versions")
        .dangerous()
        .with_custom_certificate_verifier(Arc::new(AnyCertificate(provider)))
        .with_no_client_auth();
    Arc::new(cfg)
});

#[derive(Debug)]
struct AnyCertificate(Arc<rustls::crypto::CryptoProvider>);

impl rustls::client::danger::ServerCertVerifier for AnyCertificate {
    fn verify_server_cert(
        &self,
        _: &rustls_pki_types::CertificateDer<'_>,
        _: &[rustls_pki_types::CertificateDer<'_>],
        _: &rustls_pki_types::ServerName<'_>,
        _: &[u8],
        _: rustls_pki_types::UnixTime,
    ) -> Result<rustls::client::danger::ServerCertVerified, rustls::Error> {
        Ok(rustls::client::danger::ServerCertVerified::assertion())
    }

    fn verify_tls12_signature(
        &self,
        msg: &[u8],
        cert: &rustls_pki_types::CertificateDer<'_>,
        dss: &rustls::DigitallySignedStruct,
    ) -> Result<rustls::client::danger::HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls12_signature(
            msg,
            cert,
            dss,
            &self.0.signature_verification_algorithms,
        )
    }

    fn verify_tls13_signature(
        &self,
        msg: &[u8],
        cert: &rustls_pki_types::CertificateDer<'_>,
        dss: &rustls::DigitallySignedStruct,
    ) -> Result<rustls::client::danger::HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls13_signature(
            msg,
            cert,
            dss,
            &self.0.signature_verification_algorithms,
        )
    }

    fn supported_verify_schemes(&self) -> Vec<rustls::SignatureScheme> {
        self.0.signature_verification_algorithms.supported_schemes()
    }
}

/// libcontainer's default executor with runc's executable check (ADR
/// 0031). `DefaultExecutor::validate` wants the *others* execute bit,
/// whoever runs the file, so a `0750` binary its non-root owner runs
/// fails; runc looks the file up as Go's `exec.LookPath` does (a regular
/// file with any execute bit) and leaves the rest to `execve` as the
/// container's user.
#[derive(Clone)]
struct Workload;

/// containerd's default `PATH`, for a process without one.
const DEFAULT_PATH: &str = "/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin";

impl Executor for Workload {
    fn exec(&self, spec: &Spec) -> Result<(), ExecutorError> {
        DefaultExecutor {}.exec(spec)
    }

    fn validate(&self, spec: &Spec) -> Result<(), ExecutorValidationError> {
        let invalid = ExecutorValidationError::ArgValidationError;
        let process = spec
            .process()
            .as_ref()
            .ok_or_else(|| invalid("spec did not contain process".into()))?;
        let Some(name) = process.args().as_ref().and_then(|a| a.first()) else {
            return Ok(());
        };
        let path_var = process
            .env()
            .as_ref()
            .and_then(|e| e.iter().find_map(|v| v.strip_prefix("PATH=")))
            .unwrap_or(DEFAULT_PATH);
        let candidates: Vec<PathBuf> = match name.contains('/') {
            true => vec![PathBuf::from(name)],
            false => path_var
                .split(':')
                .map(|d| Path::new(if d.is_empty() { "." } else { d }).join(name))
                .collect(),
        };
        use std::os::unix::fs::PermissionsExt;
        let executable = |p: &Path| {
            std::fs::metadata(p).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
        };
        if candidates.iter().any(|p| executable(p)) {
            return Ok(());
        }
        Err(invalid(match candidates.iter().any(|p| p.exists()) {
            true => format!("exec: {name:?}: permission denied"),
            false if name.contains('/') => format!("exec: {name:?}: no such file or directory"),
            false => format!("exec: {name:?}: executable file not found in $PATH"),
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustls_pki_types::pem::PemObject;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    /// A server on loopback answering `GET /bad` with 503 and anything
    /// else with 200, over TLS with a certificate no client trusts, or
    /// over plain TCP.
    fn server(tls: bool) -> u16 {
        let crt = include_bytes!("ingress/testdata/a.crt");
        let key = include_bytes!("ingress/testdata/a.key");
        let cfg = rustls::ServerConfig::builder_with_provider(Arc::new(
            rustls::crypto::ring::default_provider(),
        ))
        .with_safe_default_protocol_versions()
        .unwrap()
        .with_no_client_auth()
        .with_single_cert(
            rustls_pki_types::CertificateDer::pem_slice_iter(crt)
                .map(Result::unwrap)
                .collect(),
            rustls_pki_types::PrivateKeyDer::from_pem_slice(key).unwrap(),
        )
        .unwrap();
        let acceptor = tokio_rustls::TlsAcceptor::from(Arc::new(cfg));
        let l = kubemu_env_real::net::bind_tcp("127.0.0.1:0").unwrap();
        let port = l.local_addr().unwrap().port();
        let l = tokio::net::TcpListener::from_std(l.into_std()).unwrap();
        tokio::spawn(async move {
            while let Ok((s, _)) = l.accept().await {
                let acceptor = acceptor.clone();
                tokio::spawn(async move {
                    async fn answer(mut s: impl AsyncReadExt + AsyncWriteExt + Unpin) {
                        let mut req = Vec::new();
                        let mut buf = [0u8; 1024];
                        while !req.windows(4).any(|w| w == b"\r\n\r\n") {
                            match s.read(&mut buf).await {
                                Ok(0) | Err(_) => return,
                                Ok(n) => req.extend_from_slice(&buf[..n]),
                            }
                        }
                        let code = match req.starts_with(b"GET /bad ") {
                            true => "503 Service Unavailable",
                            false => "200 OK",
                        };
                        let resp = format!("HTTP/1.1 {code}\r\nContent-Length: 0\r\n\r\n");
                        let _ = s.write_all(resp.as_bytes()).await;
                        let _ = s.shutdown().await;
                    }
                    match tls {
                        true => {
                            if let Ok(t) = acceptor.accept(s).await {
                                answer(t).await;
                            }
                        }
                        false => answer(s).await,
                    }
                });
            }
        });
        port
    }

    async fn probe(port: u16, path: &str, tls: bool) -> Value {
        let req = json!({"op": "probe", "host": "127.0.0.1", "port": port, "path": path,
                         "timeoutMs": 2000, "tls": tls});
        let reply =
            tokio::task::spawn_blocking(move || handle(req.to_string().as_bytes(), Vec::new()).0)
                .await
                .unwrap();
        serde_json::from_slice(&reply).unwrap()
    }

    /// HTTPS probes as the kubelet's (ADR 0031): any certificate, the
    /// status code decides; a server that does not speak TLS fails.
    #[tokio::test(flavor = "multi_thread")]
    async fn https_probes_skip_verification() {
        let https = server(true);
        assert_eq!(probe(https, "/", true).await, json!({"ok": 200}));
        assert_eq!(probe(https, "/bad", true).await, json!({"ok": 503}));
        let http = server(false);
        assert_eq!(probe(http, "/", false).await, json!({"ok": 200}));
        let r = probe(http, "/", true).await;
        assert!(
            r["error"].as_str().is_some_and(|e| e.starts_with("GET: ")),
            "{r}"
        );
    }
}
