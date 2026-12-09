//! A container's OCI runtime config (`config.json`) from its pod, its
//! spec and its image, following containerd's defaults for Kubernetes
//! (ADR 0017). Pure: every path and the resolved user come in.
//!
//! An `Err` is a `CreateContainerConfigError` message naming what kubemu
//! does not support yet (principle 1.6): the container fails rather than
//! running differently.

use std::path::{Path, PathBuf};

use kubemu_image::ImageConfig;
use serde_json::{Value, json};

/// containerd's default capabilities.
const DEFAULT_CAPS: &[&str] = &[
    "CAP_CHOWN",
    "CAP_DAC_OVERRIDE",
    "CAP_FSETID",
    "CAP_FOWNER",
    "CAP_MKNOD",
    "CAP_NET_RAW",
    "CAP_SETGID",
    "CAP_SETUID",
    "CAP_SETFCAP",
    "CAP_SETPCAP",
    "CAP_NET_BIND_SERVICE",
    "CAP_SYS_CHROOT",
    "CAP_KILL",
    "CAP_AUDIT_WRITE",
];

/// Every capability, for privileged containers.
const ALL_CAPS: &[&str] = &[
    "CAP_CHOWN",
    "CAP_DAC_OVERRIDE",
    "CAP_DAC_READ_SEARCH",
    "CAP_FOWNER",
    "CAP_FSETID",
    "CAP_KILL",
    "CAP_SETGID",
    "CAP_SETUID",
    "CAP_SETPCAP",
    "CAP_LINUX_IMMUTABLE",
    "CAP_NET_BIND_SERVICE",
    "CAP_NET_BROADCAST",
    "CAP_NET_ADMIN",
    "CAP_NET_RAW",
    "CAP_IPC_LOCK",
    "CAP_IPC_OWNER",
    "CAP_SYS_MODULE",
    "CAP_SYS_RAWIO",
    "CAP_SYS_CHROOT",
    "CAP_SYS_PTRACE",
    "CAP_SYS_PACCT",
    "CAP_SYS_ADMIN",
    "CAP_SYS_BOOT",
    "CAP_SYS_NICE",
    "CAP_SYS_RESOURCE",
    "CAP_SYS_TIME",
    "CAP_SYS_TTY_CONFIG",
    "CAP_MKNOD",
    "CAP_LEASE",
    "CAP_AUDIT_WRITE",
    "CAP_AUDIT_CONTROL",
    "CAP_SETFCAP",
    "CAP_MAC_OVERRIDE",
    "CAP_MAC_ADMIN",
    "CAP_SYSLOG",
    "CAP_WAKE_ALARM",
    "CAP_BLOCK_SUSPEND",
    "CAP_AUDIT_READ",
    "CAP_PERFMON",
    "CAP_BPF",
    "CAP_CHECKPOINT_RESTORE",
];

const MASKED: &[&str] = &[
    "/proc/asound",
    "/proc/acpi",
    "/proc/kcore",
    "/proc/keys",
    "/proc/latency_stats",
    "/proc/timer_list",
    "/proc/timer_stats",
    "/proc/sched_debug",
    "/proc/scsi",
    "/sys/firmware",
    "/sys/devices/virtual/powercap",
];

const READONLY: &[&str] = &[
    "/proc/bus",
    "/proc/fs",
    "/proc/irq",
    "/proc/sys",
    "/proc/sysrq-trigger",
];

/// Where a container's files are, and who it runs as.
#[derive(Clone, Debug)]
pub struct Paths {
    /// The mounted overlay.
    pub rootfs: PathBuf,
    /// Pinned `net`, `ipc` and `uts` namespaces.
    pub ns_dir: PathBuf,
    /// `hosts`, `hostname`, `resolv.conf` for the pod.
    pub etc_dir: PathBuf,
    /// Per-volume directories of the pod (`emptyDir`).
    pub volumes_dir: PathBuf,
    pub termination_log: PathBuf,
    /// Relative to the cgroup root, starting with `/`.
    pub cgroup: String,
}

/// The user a container runs as: uid, gid, supplementary groups.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct User {
    pub uid: u32,
    pub gid: u32,
    pub groups: Vec<u32>,
}

/// The command line as Kubernetes builds it from `command`/`args` and the
/// image's entrypoint and cmd.
pub fn args(c: &Value, image: &ImageConfig) -> Vec<String> {
    let strs = |v: &Value| -> Option<Vec<String>> {
        v.as_array().map(|a| {
            a.iter()
                .filter_map(|s| s.as_str().map(str::to_owned))
                .collect()
        })
    };
    match (strs(&c["command"]), strs(&c["args"])) {
        (Some(cmd), Some(args)) => cmd.into_iter().chain(args).collect(),
        (Some(cmd), None) => cmd,
        (None, Some(args)) => image.entrypoint.iter().cloned().chain(args).collect(),
        (None, None) => image.entrypoint.iter().chain(&image.cmd).cloned().collect(),
    }
}

/// The environment: the image's, then the container's, with `HOSTNAME` and
/// a default `PATH`. The kubelet core resolved and expanded the container's
/// (ADR 0020), so its values are literal here.
fn environment(
    pod: &Value,
    c: &Value,
    image: &ImageConfig,
) -> Result<Vec<(String, String)>, String> {
    let mut vars: Vec<(String, String)> = Vec::new();
    // An override keeps the variable's place, as containerd's `WithEnv` does.
    let set = |vars: &mut Vec<(String, String)>, k: &str, v: String| match vars
        .iter_mut()
        .find(|(n, _)| n == k)
    {
        Some(slot) => slot.1 = v,
        None => vars.push((k.to_owned(), v)),
    };
    if !image.env.iter().any(|e| e.starts_with("PATH=")) {
        set(
            &mut vars,
            "PATH",
            "/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin".into(),
        );
    }
    for e in &image.env {
        let (k, v) = e.split_once('=').unwrap_or((e, ""));
        set(&mut vars, k, v.to_owned());
    }
    set(&mut vars, "HOSTNAME", hostname(pod));
    for e in c["env"].as_array().into_iter().flatten() {
        let name = e["name"].as_str().unwrap_or("");
        set(
            &mut vars,
            name,
            e["value"].as_str().unwrap_or("").to_owned(),
        );
    }
    Ok(vars)
}

/// The pod's hostname: the node's name for a `hostNetwork` pod (it shares
/// the node's, ADR 0042), else `spec.hostname`, else its name (truncated
/// to 63).
pub fn hostname(pod: &Value) -> String {
    let spec = &pod["spec"];
    let field = |k: &str| spec[k].as_str().filter(|h| !h.is_empty());
    let h = field("nodeName")
        .filter(|_| spec["hostNetwork"] == true)
        .or(field("hostname"))
        .or(pod["metadata"]["name"].as_str())
        .unwrap_or("pod");
    h.chars()
        .take(63)
        .collect::<String>()
        .trim_end_matches(['-', '.'])
        .to_owned()
}

/// The user a container asks for, before looking names up in the image:
/// `runAsUser`/`runAsGroup` (container, then pod) over the image's
/// `user` (`name`, `uid`, `name:group` or `uid:gid`).
pub fn wanted_user(
    pod: &Value,
    c: &Value,
    image: &ImageConfig,
) -> (Option<u32>, Option<u32>, Option<String>, Option<String>) {
    let field = |f: &str| {
        c["securityContext"][f]
            .as_u64()
            .or(pod["spec"]["securityContext"][f].as_u64())
            .map(|v| v as u32)
    };
    let (user, group) = match image.user.as_deref().filter(|u| !u.is_empty()) {
        Some(u) => match u.split_once(':') {
            Some((u, g)) => (Some(u.to_owned()), Some(g.to_owned())),
            None => (Some(u.to_owned()), None),
        },
        None => (None, None),
    };
    (field("runAsUser"), field("runAsGroup"), user, group)
}

/// Looks `name` up in a passwd- or group-format file: its id and, for
/// passwd, its primary group.
pub fn lookup(file: &str, name: &str) -> Option<(u32, u32)> {
    file.lines().find_map(|l| {
        let f: Vec<&str> = l.split(':').collect();
        (f.len() >= 3 && f[0] == name).then(|| {
            let id = f[2].parse().ok()?;
            let gid = f.get(3).and_then(|g| g.parse().ok()).unwrap_or(id);
            Some((id, gid))
        })?
    })
}

/// Supplementary groups of user `name` (or `uid`) in a group file.
pub fn groups_of(file: &str, name: Option<&str>) -> Vec<u32> {
    let Some(name) = name else {
        return Vec::new();
    };
    file.lines()
        .filter_map(|l| {
            let f: Vec<&str> = l.split(':').collect();
            (f.len() >= 4 && f[3].split(',').any(|m| m == name))
                .then(|| f[2].parse().ok())
                .flatten()
        })
        .collect()
}

fn caps(c: &Value) -> Vec<String> {
    let sc = &c["securityContext"];
    if sc["privileged"] == true {
        return ALL_CAPS.iter().map(|s| (*s).to_owned()).collect();
    }
    let norm = |v: &Value| -> Vec<String> {
        v.as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .map(|s| {
                let s = s.to_ascii_uppercase();
                if s.starts_with("CAP_") {
                    s
                } else {
                    format!("CAP_{s}")
                }
            })
            .collect()
    };
    let add = norm(&sc["capabilities"]["add"]);
    let drop = norm(&sc["capabilities"]["drop"]);
    // containerd's order: ALL in add, then ALL in drop, set the base; the
    // named adds and then the named drops apply to it, so `drop: [ALL]`
    // with `add: [NET_BIND_SERVICE]` keeps that one.
    let base: &[&str] = if drop.iter().any(|d| d == "CAP_ALL") {
        &[]
    } else if add.iter().any(|a| a == "CAP_ALL") {
        ALL_CAPS
    } else {
        DEFAULT_CAPS
    };
    let mut out: Vec<String> = base.iter().map(|s| (*s).to_owned()).collect();
    out.extend(add.into_iter().filter(|a| ALL_CAPS.contains(&a.as_str())));
    out.retain(|c| !drop.contains(c));
    out.sort();
    out.dedup();
    out
}

/// Volumes whose files the kubelet resolves (ADR 0020); always mounted
/// read-only, as the kubelet does.
const RESOLVED: &[&str] = &["secret", "configMap", "downwardAPI", "projected"];

/// What a pod volume is on the host, and whether it is read-only, or why
/// it is not supported.
fn volume_source(pod: &Value, name: &str, paths: &Paths) -> Result<(PathBuf, bool), String> {
    let v = pod["spec"]["volumes"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|v| v["name"] == name)
        .ok_or_else(|| format!("volume {name:?} is not defined"))?;
    if v["emptyDir"].is_object() {
        return Ok((paths.volumes_dir.join(name), false));
    }
    if RESOLVED.iter().any(|k| v[*k].is_object()) {
        return Ok((paths.volumes_dir.join(name), true));
    }
    if let Some(p) = v["hostPath"]["path"].as_str() {
        return match v["hostPath"]["type"].as_str().unwrap_or("") {
            "" | "DirectoryOrCreate" | "Directory" | "File" | "FileOrCreate" | "Socket"
            | "CharDevice" | "BlockDevice" => Ok((PathBuf::from(p), false)),
            t => Err(format!(
                "volume {name:?}: hostPath type {t:?} is not supported"
            )),
        };
    }
    let kind = v
        .as_object()
        .and_then(|o| o.keys().find(|k| *k != "name"))
        .map_or("unknown", String::as_str);
    Err(format!(
        "volume {name:?}: {kind} volumes are not supported by kubemu yet"
    ))
}

fn bind(dest: &str, src: &Path, ro: bool) -> Value {
    json!({
        "destination": dest,
        "type": "bind",
        "source": src,
        "options": ["rbind", if ro { "ro" } else { "rw" }],
    })
}

/// The runtime config for container `c` of `pod`.
pub fn oci_config(
    pod: &Value,
    c: &Value,
    image: &ImageConfig,
    user: &User,
    paths: &Paths,
) -> Result<Value, String> {
    let sc = &c["securityContext"];
    let pod_sc = &pod["spec"]["securityContext"];
    // RuntimeDefault runs unconfined, which the kubelet warns about (ADR
    // 0029); a Localhost profile is a file kubemu cannot apply either.
    for p in [
        &sc["seccompProfile"]["type"],
        &pod_sc["seccompProfile"]["type"],
    ] {
        if let Some(t) = p
            .as_str()
            .filter(|t| !matches!(*t, "Unconfined" | "RuntimeDefault"))
        {
            return Err(format!("seccompProfile {t} is not supported by kubemu yet"));
        }
    }
    if pod["spec"]["shareProcessNamespace"] == true {
        return Err("shareProcessNamespace is not supported by kubemu yet".into());
    }
    let privileged = sc["privileged"] == true;
    let args = args(c, image);
    if args.is_empty() {
        return Err("no command specified".into());
    }
    let vars = environment(pod, c, image)?;
    let env: Vec<String> = vars.iter().map(|(k, v)| format!("{k}={v}")).collect();
    let cwd = c["workingDir"]
        .as_str()
        .filter(|w| !w.is_empty())
        .or(image.working_dir.as_deref().filter(|w| !w.is_empty()))
        .unwrap_or("/");
    let caps = caps(c);
    let ro_sys = !privileged;
    let mut mounts = vec![
        json!({"destination": "/proc", "type": "proc", "source": "proc", "options": ["nosuid", "noexec", "nodev"]}),
        json!({"destination": "/dev", "type": "tmpfs", "source": "tmpfs", "options": ["nosuid", "strictatime", "mode=755", "size=65536k"]}),
        json!({"destination": "/dev/pts", "type": "devpts", "source": "devpts", "options": ["nosuid", "noexec", "newinstance", "ptmxmode=0666", "mode=0620", "gid=5"]}),
        json!({"destination": "/dev/shm", "type": "tmpfs", "source": "shm", "options": ["nosuid", "noexec", "nodev", "mode=1777", "size=65536k"]}),
        json!({"destination": "/dev/mqueue", "type": "mqueue", "source": "mqueue", "options": ["nosuid", "noexec", "nodev"]}),
        json!({"destination": "/sys", "type": "sysfs", "source": "sysfs", "options": ["nosuid", "noexec", "nodev", if ro_sys { "ro" } else { "rw" }]}),
        json!({"destination": "/sys/fs/cgroup", "type": "cgroup", "source": "cgroup", "options": ["nosuid", "noexec", "nodev", "relatime", if ro_sys { "ro" } else { "rw" }]}),
        bind("/etc/hosts", &paths.etc_dir.join("hosts"), false),
        bind("/etc/hostname", &paths.etc_dir.join("hostname"), false),
        bind(
            "/etc/resolv.conf",
            &paths.etc_dir.join("resolv.conf"),
            false,
        ),
    ];
    let tpath = c["terminationMessagePath"]
        .as_str()
        .unwrap_or("/dev/termination-log");
    mounts.push(bind(tpath, &paths.termination_log, false));
    for m in c["volumeMounts"].as_array().into_iter().flatten() {
        let name = m["name"].as_str().unwrap_or("");
        let dest = m["mountPath"]
            .as_str()
            .ok_or_else(|| format!("volumeMount {name:?} has no mountPath"))?;
        let (mut src, forced_ro) = volume_source(pod, name, paths)?;
        if let Some(sub) = m["subPath"].as_str().filter(|s| !s.is_empty()) {
            if sub.split('/').any(|s| s == "..") || sub.starts_with('/') {
                return Err(format!("volumeMount {name:?}: invalid subPath {sub:?}"));
            }
            src = src.join(sub);
        }
        if m["subPathExpr"].as_str().is_some_and(|s| !s.is_empty()) {
            return Err(format!(
                "volumeMount {name:?}: subPathExpr is not supported by kubemu yet"
            ));
        }
        mounts.push(bind(dest, &src, forced_ro || m["readOnly"] == true));
    }
    let ns = |t: &str, f: &str| json!({"type": t, "path": paths.ns_dir.join(f)});
    let no_new_privs = sc["allowPrivilegeEscalation"] == false;
    let mut linux = json!({
        "namespaces": [
            {"type": "pid"},
            {"type": "mount"},
            {"type": "cgroup"},
            ns("network", "net"),
            ns("ipc", "ipc"),
            ns("uts", "uts"),
        ],
        "cgroupsPath": paths.cgroup,
        "resources": {"devices": [{"allow": true, "access": "rwm"}]},
    });
    if !privileged {
        linux["maskedPaths"] = json!(MASKED);
        linux["readonlyPaths"] = json!(READONLY);
    }
    Ok(json!({
        "ociVersion": "1.0.2",
        "process": {
            "terminal": false,
            "user": {"uid": user.uid, "gid": user.gid, "additionalGids": user.groups},
            "args": args,
            "env": env,
            "cwd": cwd,
            "capabilities": {
                "bounding": caps,
                "effective": caps,
                "permitted": caps,
            },
            "rlimits": [{"type": "RLIMIT_NOFILE", "hard": 1_048_576u64, "soft": 1_048_576u64}],
            "noNewPrivileges": no_new_privs,
        },
        "root": {"path": paths.rootfs, "readonly": sc["readOnlyRootFilesystem"] == true},
        "mounts": mounts,
        "linux": linux,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn image() -> ImageConfig {
        ImageConfig {
            os: "linux".into(),
            architecture: "amd64".into(),
            user: None,
            env: vec!["PATH=/bin".into(), "A=image".into()],
            entrypoint: vec!["/entry".into()],
            cmd: vec!["default".into()],
            working_dir: Some("/work".into()),
            diff_ids: Vec::new(),
        }
    }

    fn paths() -> Paths {
        Paths {
            rootfs: "/s/c/rootfs".into(),
            ns_dir: "/s/p/ns".into(),
            etc_dir: "/s/p/etc".into(),
            volumes_dir: "/s/p/volumes".into(),
            termination_log: "/s/c/termination-log".into(),
            cgroup: "/kubemu-1/u/c".into(),
        }
    }

    fn pod(c: Value) -> Value {
        json!({
            "metadata": {"name": "web-0", "uid": "u"},
            "spec": {"containers": [c], "volumes": [
                {"name": "scratch", "emptyDir": {}},
                {"name": "data", "hostPath": {"path": "/srv/pv/1", "type": "DirectoryOrCreate"}},
                {"name": "cfg", "configMap": {"name": "x"}},
            ]},
        })
    }

    fn config(c: Value) -> Result<Value, String> {
        oci_config(&pod(c.clone()), &c, &image(), &User::default(), &paths())
    }

    #[test]
    fn command_line_follows_kubernetes() {
        let i = image();
        let a = |c: Value| args(&c, &i);
        assert_eq!(a(json!({})), ["/entry", "default"]);
        assert_eq!(a(json!({"args": ["x"]})), ["/entry", "x"]);
        assert_eq!(a(json!({"command": ["sh"]})), ["sh"]);
        assert_eq!(
            a(json!({"command": ["sh"], "args": ["-c", "true"]})),
            ["sh", "-c", "true"]
        );
    }

    #[test]
    fn env_merges_literally() {
        // Resolved and expanded by the kubelet core already (ADR 0020).
        let c = json!({"command": ["echo", "$(B)"], "env": [
            {"name": "A", "value": "container"},
            {"name": "B", "value": "$(A)"},
        ]});
        let cfg = config(c).unwrap();
        let env: Vec<&str> = cfg["process"]["env"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_str().unwrap())
            .collect();
        assert_eq!(
            env,
            ["PATH=/bin", "A=container", "HOSTNAME=web-0", "B=$(A)"]
        );
        assert_eq!(cfg["process"]["args"], json!(["echo", "$(B)"]));
        assert_eq!(cfg["process"]["cwd"], "/work");
    }

    #[test]
    fn unsupported_features_fail_loudly() {
        let e = config(json!({"volumeMounts": [{"name": "nope", "mountPath": "/x"}]}));
        assert!(e.unwrap_err().contains("not defined"));
        let e = config(
            json!({"securityContext": {"seccompProfile": {"type": "Localhost", "localhostProfile": "p.json"}}}),
        );
        assert!(e.unwrap_err().contains("Localhost"));
        // Runs unconfined (ADR 0029): no seccomp section.
        let cfg =
            config(json!({"securityContext": {"seccompProfile": {"type": "RuntimeDefault"}}}));
        assert!(cfg.unwrap()["linux"].get("seccomp").is_none());
    }

    #[test]
    fn volumes_and_capabilities() {
        let cfg = config(json!({
            "volumeMounts": [
                {"name": "scratch", "mountPath": "/tmp/s"},
                {"name": "data", "mountPath": "/data", "subPath": "db", "readOnly": true},
                {"name": "cfg", "mountPath": "/etc/cfg"},
            ],
            "securityContext": {"capabilities": {"add": ["NET_ADMIN"], "drop": ["KILL", "CAP_MKNOD"]}},
        }))
        .unwrap();
        let mounts = cfg["mounts"].as_array().unwrap();
        let m = |d: &str| {
            mounts
                .iter()
                .find(|m| m["destination"] == d)
                .unwrap()
                .clone()
        };
        assert_eq!(m("/tmp/s")["source"], "/s/p/volumes/scratch");
        assert_eq!(m("/data")["source"], "/srv/pv/1/db");
        assert_eq!(m("/data")["options"], json!(["rbind", "ro"]));
        assert_eq!(m("/etc/cfg")["source"], "/s/p/volumes/cfg");
        assert_eq!(
            m("/etc/cfg")["options"],
            json!(["rbind", "ro"]),
            "config volumes are ro"
        );
        let caps = cfg["process"]["capabilities"]["bounding"]
            .as_array()
            .unwrap();
        assert!(caps.contains(&json!("CAP_NET_ADMIN")));
        assert!(!caps.contains(&json!("CAP_KILL")));
        assert!(!caps.contains(&json!("CAP_MKNOD")));
        assert!(caps.contains(&json!("CAP_CHOWN")));
        assert!(cfg["linux"]["maskedPaths"].is_array());
        // ingress-nginx's hardened default: only the added capability is left.
        let only = config(json!({"securityContext": {"capabilities": {
            "add": ["NET_BIND_SERVICE"], "drop": ["ALL"]}}}))
        .unwrap();
        assert_eq!(
            only["process"]["capabilities"]["bounding"],
            json!(["CAP_NET_BIND_SERVICE"])
        );
        let p = config(json!({"securityContext": {"privileged": true}})).unwrap();
        assert!(p["linux"]["maskedPaths"].is_null());
        assert_eq!(
            p["process"]["capabilities"]["bounding"]
                .as_array()
                .unwrap()
                .len(),
            ALL_CAPS.len()
        );
    }

    #[test]
    fn users_from_passwd() {
        let passwd = "root:x:0:0::/root:/bin/sh\npostgres:x:70:71::/var/lib/postgresql:/bin/sh\n";
        let group = "root:x:0:\npostgres:x:71:\nssl:x:101:postgres,other\n";
        assert_eq!(lookup(passwd, "postgres"), Some((70, 71)));
        assert_eq!(lookup(passwd, "nobody"), None);
        assert_eq!(lookup(group, "ssl"), Some((101, 101)));
        assert_eq!(groups_of(group, Some("postgres")), [101]);
        let mut i = image();
        i.user = Some("postgres:ssl".into());
        let pod = json!({"spec": {"securityContext": {"runAsUser": 1000}}});
        assert_eq!(
            wanted_user(&pod, &json!({}), &i),
            (
                Some(1000),
                None,
                Some("postgres".into()),
                Some("ssl".into())
            )
        );
    }
}
