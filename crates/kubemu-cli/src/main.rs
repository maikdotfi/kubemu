//! The kubemu binary. Commands are wired up milestone by milestone (PLAN.md §9, §12).

use std::collections::BTreeMap;
use std::process::ExitCode;
use std::sync::Arc;

mod host;
mod report;

const COMMANDS: &[(&str, &str, &str)] = &[
    (
        "up",
        "serve a cluster, and its forks, until interrupted",
        "",
    ),
    ("kubeconfig", "print a kubeconfig for a cluster", ""),
    (
        "image",
        "put images into the host's store: from archives (image load) or registries (image pull)",
        "",
    ),
    ("snapshot", "save, fork and delete cluster snapshots", ""),
    ("down", "stop a fork (kubemu down --cluster F)", ""),
    (
        "faults",
        "apply, show and clear a FaultSchedule; print fired faults",
        "",
    ),
    (
        "replay",
        "apply a FaultSchedule and compare its decisions with a fault log",
        "",
    ),
    (
        "report",
        "join the test runner's JUnit with each cluster's faults (JSON, JUnit, summary)",
        "",
    ),
];

fn usage() {
    println!(
        "kubemu {}: emulated Kubernetes for tests\n",
        env!("CARGO_PKG_VERSION")
    );
    println!("usage: kubemu <command>\n\ncommands:");
    println!("  version      print version and the image store's version");
    for (name, help, milestone) in COMMANDS {
        match *milestone {
            "" => println!("  {name:<12} {help}"),
            m => println!("  {name:<12} {help} [planned for {m}]"),
        }
    }
    println!(
        "\nStop a cluster with Ctrl-C in its `kubemu up`. `kubemu <command> --help` explains a command; docs/quickstart.md gets a web app running."
    );
}

const UP_USAGE: &str = "usage: kubemu up [--cluster NAME] [--host HOST] [--port PORT] [--kubeconfig FILE] [--seed N] [--watch-log EVENTS] [--pod-cidr CIDR] [--service-cidr CIDR] [--executor sim|real] [--state-dir DIR] [--volume-dir DIR] [--ingress-port PORT] [--authorization rbac|allow-all] [--network-policy on|off] [--pull REF]... [--insecure-registry HOST[:PORT]|CIDR]...\n  --executor real runs pods as real containers (needs root, ADR 0004); sim only models them (no containers run). The default is real as root, else sim. State, images and logs live under --state-dir (default /var/lib/kubemu, not on overlayfs); the cluster's objects are in memory only, so a restart starts an empty cluster.\n  CIDRs default to 10.64.0.0/16 (pods) and 10.128.0.0/16 (Services), whatever else runs on the host: with --executor real each cluster has a network namespace of its own (ADR 0032), so pod and Service IPs are reached from pods, kubectl port-forward and exec, or `nsenter --net=/run/kubemu/netns/<pid>-<cluster>`, not from the host.\n  PersistentVolumes are provisioned as directories under DIR/<cluster> (default: <state-dir>/volumes with --executor real, else a fresh directory under the temp dir).\n  --ingress-port serves the built-in Ingress controller (IngressClass kubemu, the default) on HOST:PORT, HTTP and HTTPS on the one port; 0 picks a free port. Without it Ingresses are not served.\n  --authorization rbac (the default) enforces RBAC on every request that carries a ServiceAccount token, as kind; requests without credentials and the kubeconfig's token are cluster-admin. allow-all turns it off (ADR 0036).\n  --network-policy on (the default) enforces NetworkPolicies on connections through Services and on cluster DNS queries, as kind; pod-to-pod connections by IP are not enforced yet. off turns it off (ADR 0037).\n  --pull REF (repeatable, --executor real) starts pulling REF into the image store as the cluster starts, before any pod asks for it, as `kubemu image pull` does ahead of time; a pod that needs REF before its pull ends downloads it too. Pull policies are unchanged: Always still asks the registry.\n  --insecure-registry HOST[:PORT] or CIDR (repeatable, --executor real) pulls from matching registries over plain HTTP, as containerd's hosts.toml does on kind; a CIDR matches registries named by an IP in it, on any port. localhost and 127.* are plain HTTP without it. Pulls of images at a pod or Service IP, such as a registry Service's clusterIP, connect from the cluster's network namespace, as a node does through kube-proxy (ADR 0043): with --insecure-registry 10.128.0.0/16, a registry:2 Service with clusterIP 10.128.0.50 serves image 10.128.0.50:5000/app:1 to pods and to builds in the cluster under the one name.";
const KUBECONFIG_USAGE: &str = "usage: kubemu kubeconfig [--cluster NAME] [--host HOST] [--port PORT]\n  Prints an https kubeconfig for the cluster `kubemu up` serves on HOST:PORT, with its CA, which it reads from the running server (each start makes a new CA).";
const IMAGE_USAGE: &str = "usage: kubemu image load [--state-dir DIR] [--name REF] <PATH | ->...\n       kubemu image pull [--state-dir DIR] REF...\n  Both put images into the host's image store (DIR/images, default /var/lib/kubemu), so pods with imagePullPolicy IfNotPresent or Never find them in every cluster on the host; no restart needed. Both need root, as `kubemu up` with real containers does (ADR 0004, 0024).\n  pull downloads images from their registries ahead of time, anonymously (pods' imagePullSecrets are not available here), so a CI job can pull while it builds; `kubemu up --pull REF` pulls when the cluster starts instead. It always asks the registry for the tag's current image, as `docker pull` does, and skips layers the store already has.\n  load reads images without a registry. PATH is an OCI image layout directory (docker buildx --output type=oci, skopeo copy oci:, podman save --format oci-dir) or a docker save archive, as a directory or a tar (gzip too); - reads the tar from stdin:\n    docker save myapp:dev | sudo kubemu image load -\n  Images keep the names the archive gives them (docker save's tags; io.containerd.image.name or a full org.opencontainers.image.ref.name in an OCI layout), so myapp:dev is docker.io/library/myapp:dev. --name REF names a one-image archive instead, and is needed when it has no full name (buildx writes a bare tag like latest).\n  A same-tag rebuild loads under a new digest: new containers report the new imageID, so `kubectl rollout restart` picks it up. imagePullPolicy Always still asks the registry, as on kind, also for a loaded or pulled image.";

/// `kubemu image load|pull` (ADR 0024).
fn image(args: &[String]) -> ExitCode {
    match args.first().map(String::as_str) {
        Some("load") => image_load(&args[1..]),
        Some("pull") => image_pull(&args[1..]),
        _ => {
            eprintln!("kubemu image: the image commands are load and pull\n{IMAGE_USAGE}");
            ExitCode::from(2)
        }
    }
}

/// The host's image store directory under `state_dir`, created; `cmd`
/// names the command in errors.
fn image_root(cmd: &str, state_dir: &std::path::Path) -> Result<std::path::PathBuf, ExitCode> {
    if !kubemu_env_real::process::is_root() {
        eprintln!(
            "kubemu {cmd}: the image store holds layers with their owners, which needs root (ADR 0004); run `sudo kubemu {cmd} ...`"
        );
        return Err(ExitCode::FAILURE);
    }
    let root = state_dir.join("images");
    if let Err(e) = kubemu_env_real::fs::create_dir_all(&root) {
        eprintln!("kubemu {cmd}: cannot create {}: {e}", root.display());
        return Err(ExitCode::FAILURE);
    }
    if kubemu_env_real::linux::is_overlayfs(&root).unwrap_or(false) {
        eprintln!(
            "kubemu {cmd}: {} is on overlayfs, which cannot hold image layers; pass --state-dir on another filesystem (the one `kubemu up` uses)",
            root.display()
        );
        return Err(ExitCode::FAILURE);
    }
    Ok(root)
}

/// The host's image store at `root`, pulling from registries.
fn registry_store(
    root: &std::path::Path,
    env: &kubemu_env::Env,
) -> Result<kubemu_image::OverlayStore, kubemu_image::Error> {
    kubemu_image::OverlayStore::open(
        root,
        kubemu_image::Mode::Rootful,
        kubemu_image::Platform::host(),
        env.clone(),
        Box::new(kubemu_image::Registry::new()),
    )
}

/// Makes `image` present as `policy` says, anonymously; describes what it
/// pulled and how long that took.
fn pull_image(
    store: &kubemu_image::OverlayStore,
    env: &kubemu_env::Env,
    image: &str,
    policy: kubemu_image::PullPolicy,
) -> Result<String, kubemu_image::Error> {
    use kubemu_image::ImageStore;
    let start = env.clock.now();
    let i = store.ensure(image, policy, None)?;
    let took = env.clock.now().saturating_since(start);
    Ok(format!(
        "{} ({:.1} MB, imageID {}) in {:.1}s",
        i.reference,
        i.size as f64 / 1e6,
        i.image_id(),
        took.as_secs_f64()
    ))
}

/// `kubemu image pull`: registry images into the store ahead of the pods
/// that use them (issue #64).
fn image_pull(args: &[String]) -> ExitCode {
    let fail = |e: &str| {
        eprintln!("kubemu image pull: {e}\n{IMAGE_USAGE}");
        ExitCode::from(2)
    };
    let (mut state_dir, mut refs) = (std::path::PathBuf::from("/var/lib/kubemu"), Vec::new());
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--state-dir" => match it.next() {
                Some(v) => state_dir = v.into(),
                None => return fail("--state-dir needs a value"),
            },
            f if f.starts_with('-') => return fail(&format!("unknown argument {f:?}")),
            r => match kubemu_image::Reference::parse(r) {
                Ok(_) => refs.push(r.to_owned()),
                Err(e) => return fail(&format!("{r:?}: {e}")),
            },
        }
    }
    if refs.is_empty() {
        return fail("no image given");
    }
    let root = match image_root("image pull", &state_dir) {
        Ok(r) => r,
        Err(c) => return c,
    };
    let (env, _) = kubemu_env_real::real_env(None);
    let store = match registry_store(&root, &env) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("kubemu image pull: {e}");
            return ExitCode::FAILURE;
        }
    };
    let mut code = ExitCode::SUCCESS;
    for r in &refs {
        match pull_image(&store, &env, r, kubemu_image::PullPolicy::Always) {
            Ok(done) => println!("pulled {done}"),
            Err(e) => {
                eprintln!("kubemu image pull: {r}: {e}");
                code = ExitCode::FAILURE;
            }
        }
    }
    code
}

/// `kubemu image load`: archives into the image store (ADR 0024).
fn image_load(args: &[String]) -> ExitCode {
    let fail = |e: &str| {
        eprintln!("kubemu image load: {e}\n{IMAGE_USAGE}");
        ExitCode::from(2)
    };
    let (mut state_dir, mut name, mut paths) = (
        std::path::PathBuf::from("/var/lib/kubemu"),
        None,
        Vec::new(),
    );
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--state-dir" | "--name" => {
                let Some(v) = it.next() else {
                    return fail(&format!("{a} needs a value"));
                };
                if a == "--name" {
                    name = Some(v.clone());
                } else {
                    state_dir = v.into();
                }
            }
            "-" => paths.push(a.clone()),
            f if f.starts_with('-') => return fail(&format!("unknown argument {f:?}")),
            p => paths.push(p.to_owned()),
        }
    }
    if paths.is_empty() {
        return fail("no image archive given");
    }
    if name.is_some() && paths.len() > 1 {
        return fail("--name names one archive's image; give one PATH");
    }
    let root = match image_root("image load", &state_dir) {
        Ok(r) => r,
        Err(c) => return c,
    };
    let (env, _) = kubemu_env_real::real_env(None);
    let platform = kubemu_image::Platform::host();
    for p in &paths {
        let input = if p == "-" {
            kubemu_image::archive::Input::Tar(Box::new(std::io::stdin().lock()))
        } else {
            let path = std::path::Path::new(p);
            match kubemu_env_real::fs::symlink_metadata(path)
                .and_then(|_| kubemu_env_real::fs::canonicalize(path))
            {
                Ok(c) if kubemu_env_real::fs::symlink_metadata(&c).is_ok_and(|m| m.is_dir()) => {
                    kubemu_image::archive::Input::Dir(c)
                }
                Ok(c) => match kubemu_env_real::fs::open(&c) {
                    Ok(f) => kubemu_image::archive::Input::Tar(Box::new(f)),
                    Err(e) => {
                        eprintln!("kubemu image load: {p}: {e}");
                        return ExitCode::FAILURE;
                    }
                },
                Err(e) => {
                    eprintln!("kubemu image load: {p}: {e}");
                    return ExitCode::FAILURE;
                }
            }
        };
        let shown = if p == "-" { "stdin" } else { p.as_str() };
        match kubemu_image::archive::load(
            &root,
            kubemu_image::Mode::Rootful,
            &platform,
            &env,
            input,
            name.as_deref(),
        ) {
            Ok(images) => {
                for i in images {
                    println!("loaded {} (imageID {})", i.reference, i.image_id());
                }
            }
            Err(e) => {
                eprintln!("kubemu image load: {shown}: {e}");
                return ExitCode::FAILURE;
            }
        }
    }
    ExitCode::SUCCESS
}

/// Options shared by `up` and `kubeconfig`.
#[derive(Debug)]
struct Opts {
    cluster: String,
    host: String,
    port: u16,
    kubeconfig: Option<std::path::PathBuf>,
    seed: Option<u64>,
    /// Events kept for resuming watches; older resourceVersions get 410.
    watch_log: usize,
    pod_cidr: Option<kubemu_api::Cidr>,
    service_cidr: Option<kubemu_api::Cidr>,
    /// Real containers (ADR 0016, 0017) instead of simulated pods;
    /// `None`: real as root, else simulated.
    real: Option<bool>,
    state_dir: std::path::PathBuf,
    /// Where provisioned volumes live (ADR 0018), as `<dir>/<cluster>`.
    volume_dir: Option<std::path::PathBuf>,
    /// The built-in ingress's host port (ADR 0022); `None`: no ingress.
    ingress_port: Option<u16>,
    /// How requests are authorized (ADR 0036).
    authorization: kubemu_api::authz::Mode,
    /// Whether NetworkPolicies are enforced (ADR 0037).
    network_policy: bool,
    /// Images to pull as the cluster starts (`--pull`, issue #64).
    pull: Vec<String>,
    /// Registries pulled over plain HTTP (`--insecure-registry`, ADR 0043).
    insecure_registries: Vec<kubemu_image::hosts::Insecure>,
}

fn parse_opts(args: &[String], allow_up: bool) -> Result<Opts, String> {
    let mut o = Opts {
        cluster: "kubemu".into(),
        host: "127.0.0.1".into(),
        port: 6443,
        kubeconfig: None,
        seed: None,
        watch_log: kubemu_api::LOG_CAPACITY,
        pod_cidr: None,
        service_cidr: None,
        real: None,
        state_dir: "/var/lib/kubemu".into(),
        volume_dir: None,
        ingress_port: None,
        authorization: kubemu_api::authz::Mode::Rbac,
        network_policy: true,
        pull: Vec::new(),
        insecure_registries: Vec::new(),
    };
    let mut it = args.iter();
    while let Some(a) = it.next() {
        let mut val = || it.next().cloned().ok_or(format!("{a} needs a value"));
        match a.as_str() {
            "--cluster" => o.cluster = val()?,
            "--host" => o.host = val()?,
            "--port" => {
                o.port = val()?
                    .parse()
                    .map_err(|_| "--port needs a number".to_owned())?
            }
            "--kubeconfig" if allow_up => o.kubeconfig = Some(val()?.into()),
            "--seed" if allow_up => {
                o.seed = Some(
                    val()?
                        .parse()
                        .map_err(|_| "--seed needs a number".to_owned())?,
                )
            }
            "--watch-log" if allow_up => {
                o.watch_log = val()?
                    .parse()
                    .ok()
                    .filter(|&n| n > 0)
                    .ok_or("--watch-log needs a positive number")?
            }
            "--pod-cidr" if allow_up => o.pod_cidr = Some(val()?.parse()?),
            "--service-cidr" if allow_up => o.service_cidr = Some(val()?.parse()?),
            "--executor" if allow_up => {
                o.real = match val()?.as_str() {
                    "sim" => Some(false),
                    "real" => Some(true),
                    v => return Err(format!("--executor is sim or real, not {v:?}")),
                }
            }
            "--state-dir" if allow_up => o.state_dir = val()?.into(),
            "--volume-dir" if allow_up => o.volume_dir = Some(val()?.into()),
            "--ingress-port" if allow_up => {
                o.ingress_port = Some(
                    val()?
                        .parse()
                        .map_err(|_| "--ingress-port needs a number".to_owned())?,
                )
            }
            "--authorization" if allow_up => {
                o.authorization = match val()?.as_str() {
                    "rbac" => kubemu_api::authz::Mode::Rbac,
                    "allow-all" => kubemu_api::authz::Mode::AllowAll,
                    v => return Err(format!("--authorization is rbac or allow-all, not {v:?}")),
                }
            }
            "--network-policy" if allow_up => {
                o.network_policy = match val()?.as_str() {
                    "on" => true,
                    "off" => false,
                    v => return Err(format!("--network-policy is on or off, not {v:?}")),
                }
            }
            "--pull" if allow_up => {
                let r = val()?;
                kubemu_image::Reference::parse(&r).map_err(|e| format!("--pull {r:?}: {e}"))?;
                o.pull.push(r);
            }
            "--insecure-registry" if allow_up => {
                let v = val()?;
                o.insecure_registries
                    .push(v.parse().map_err(|e| format!("--insecure-registry: {e}"))?);
            }
            other => return Err(format!("unknown argument {other:?}")),
        }
    }
    Ok(o)
}

/// The cluster's CIDRs: the flags, with the default pair filling in what
/// they leave out. Every cluster may take the same pair (ADR 0032).
fn network(o: &Opts) -> Result<kubemu_api::ClusterNetwork, String> {
    let d = kubemu_api::ClusterNetwork::default();
    kubemu_api::ClusterNetwork::new(
        o.pod_cidr.unwrap_or(d.pod_cidr),
        o.service_cidr.unwrap_or(d.service_cidr),
    )
}

/// `kubemu up`: one cluster, served until Ctrl-C, and the forks of its
/// snapshots that `kubemu snapshot fork` starts in this process (ADR 0033).
fn up(o: Opts) -> ExitCode {
    let real = o.real.unwrap_or_else(kubemu_env_real::process::is_root);
    if !real && !o.pull.is_empty() {
        eprintln!(
            "kubemu up: --pull needs --executor real: simulated pods use no images\n{UP_USAGE}"
        );
        return ExitCode::from(2);
    }
    let net = match network(&o) {
        Ok(n) => n,
        Err(e) => {
            eprintln!("kubemu up: {e}\n{UP_USAGE}");
            return ExitCode::from(2);
        }
    };
    // Only the path: the executor creates each volume's directory when it
    // mounts it (ADR 0018). Each cluster's is `<dir>/<cluster>`.
    let volume_dir = o.volume_dir.clone().unwrap_or_else(|| {
        if real {
            o.state_dir.join("volumes")
        } else {
            kubemu_env_real::fs::temp_dir().join(format!("kubemu-volumes-{}", std::process::id()))
        }
    });
    if !volume_dir.is_absolute() {
        eprintln!("kubemu up: --volume-dir must be absolute\n{UP_USAGE}");
        return ExitCode::from(2);
    }
    // The real executor's checks and zygote come first: the zygote must be
    // forked while this process has one thread (ADR 0016).
    let first_cfg = kubemu_runtime::Config {
        state_dir: o.state_dir.clone(),
        cluster: o.cluster.clone(),
        volume_root: volume_dir.join(&o.cluster),
        index: 0,
        fork: false,
        insecure_registries: o.insecure_registries.clone(),
    };
    let zygote = if real {
        if let Err(e) = kubemu_runtime::check_host(&first_cfg) {
            let hint = if o.real.is_none() {
                " (the real executor is the default as root; --executor sim simulates pods instead)"
            } else {
                ""
            };
            eprintln!("kubemu up: {e}{hint}");
            return ExitCode::FAILURE;
        }
        let pid = std::process::id();
        let mut removed = match kubemu_runtime::sweep(&o.state_dir, pid) {
            Ok(r) => r,
            Err(e) => {
                eprintln!("kubemu up: {e}");
                return ExitCode::FAILURE;
            }
        };
        match kubemu_runtime::network::sweep(pid) {
            Ok(r) => removed.extend(r),
            Err(e) => {
                eprintln!("kubemu up: pod networking: removing leftovers: {e}");
                return ExitCode::FAILURE;
            }
        }
        if !removed.is_empty() {
            eprintln!(
                "kubemu: removed leftovers of killed kubemu processes: {}",
                removed.join(", ")
            );
        }
        match kubemu_runtime::start_zygote(&o.state_dir) {
            Ok(z) => Some(z),
            Err(e) => {
                eprintln!("kubemu up: cannot start the zygote: {e}");
                return ExitCode::FAILURE;
            }
        }
    } else {
        None
    };
    let rt = match tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
    {
        Ok(rt) => rt,
        Err(e) => {
            eprintln!("kubemu up: cannot start the runtime: {e}");
            return ExitCode::FAILURE;
        }
    };
    let (env, seed) = kubemu_env_real::real_env(o.seed);
    let pull_env = env.clone();
    let mut api = kubemu_api::Api::with_log_capacity(env.clone(), o.watch_log);
    api.set_authorization(o.authorization);
    api.add_cluster_with(&o.cluster, net);
    let shared = kubemu_apiserver::Shared::new(api, o.cluster.clone());
    let host = host::Host::new(
        env,
        rt.handle().clone(),
        real,
        o.host.clone(),
        o.state_dir.clone(),
        volume_dir,
        zygote,
        seed,
        shared,
        o.network_policy,
        o.insecure_registries.clone(),
    );
    let control: Arc<dyn kubemu_apiserver::Control> = Arc::new(host::HostControl(host.clone()));
    if let Err(e) = host.start(host::Start {
        name: o.cluster.clone(),
        node: format!("{}-node", o.cluster),
        net,
        port: o.port,
        ingress_port: o.ingress_port,
        control: Some(control),
        from: None,
        lower: None,
    }) {
        eprintln!("kubemu up: {e}");
        return ExitCode::FAILURE;
    }
    let (shown, ingress_addr, pod_net) = host
        .with_running(&o.cluster, |r| (r.server, r.ingress, r.pod_net.clone()))
        .expect("just started");
    let advertised = pod_net
        .as_ref()
        .map_or(shown, |n| std::net::SocketAddr::from((n.gateway, 6443)));
    let url = kubemu_apiserver::server_url(shown);
    let ca = host.api.with_api(|api| {
        api.pki(&o.cluster)
            .expect("the cluster has a PKI")
            .ca_pem()
            .to_owned()
    });
    if let Some(path) = &o.kubeconfig {
        let k = kubemu_apiserver::kubeconfig(&o.cluster, &url, &ca);
        if let Err(e) = kubemu_env_real::fs::write(path, k.as_bytes()) {
            eprintln!("kubemu up: cannot write {}: {e}", path.display());
            return ExitCode::FAILURE;
        }
    }
    // Principle 1.6: say loudly what is emulated or missing.
    eprintln!(
        "kubemu: cluster {:?} ready, serving on {url} (seed {seed}; pods {}, services {})",
        o.cluster, net.pod_cidr, net.service_cidr
    );
    eprintln!(
        "kubemu: HTTPS with the cluster's own CA (in the kubeconfig and kube-root-ca.crt) and plain HTTP on the same port; pods reach it through the kubernetes Service at {advertised}"
    );
    eprintln!(
        "kubemu: snapshots and forks run in this process (ADR 0033): kubemu snapshot save|fork|delete and kubemu down --cluster talk to {url}/kubemu/v1alpha1/"
    );
    match o.authorization {
        kubemu_api::authz::Mode::Rbac => eprintln!(
            "kubemu: RBAC is enforced (ADR 0036); requests without credentials and the kubeconfig's token are cluster-admin (system:masters), and the keys derive from the seed (ADR 0027)"
        ),
        kubemu_api::authz::Mode::AllowAll => eprintln!(
            "kubemu: WARNING: authorization is allow-all (--authorization allow-all): RBAC objects are stored but not enforced; requests without credentials are cluster-admin, and the keys derive from the seed (ADR 0027, ADR 0036)"
        ),
    }
    if !real {
        eprintln!(
            "kubemu: NetworkPolicies are stored but not enforced: pods are simulated (ADR 0037)"
        );
    } else if o.network_policy {
        eprintln!(
            "kubemu: NetworkPolicies are enforced on connections through Services, on cluster DNS queries, and through NFQUEUE on every other connection a pod opens: to pods by IP, to the node and out of the cluster (ADR 0037)"
        );
    } else {
        eprintln!(
            "kubemu: WARNING: NetworkPolicies are stored but not enforced (--network-policy off, ADR 0037)"
        );
    }
    eprintln!(
        "kubemu: APIServices are stored but not aggregated: those naming a Service report Available False and get no requests proxied (ADR 0030)"
    );
    if let Some(addr) = ingress_addr {
        eprintln!(
            "kubemu: ingress on {addr} (HTTP and HTTPS, IngressClass kubemu is the default; Ingresses of other classes are left to their controllers){}",
            if real {
                ""
            } else {
                "; pods are simulated, so routed requests answer 503 naming the backend they would reach"
            }
        );
    }
    if real {
        eprintln!(
            "kubemu: real containers on node {}-node (state in {}); not supported yet, and failing a container with CreateContainerConfigError: volumes other than emptyDir, hostPath, PersistentVolumeClaims, generic ephemeral volumes, Secrets, ConfigMaps, downward API and projected, subPathExpr, Localhost seccomp, shareProcessNamespace; RuntimeDefault seccomp is not applied (containers run unconfined, with a SeccompNotApplied warning event)",
            o.cluster,
            o.state_dir.display()
        );
        if let Some(n) = &pod_net {
            let path =
                n.ns.path()
                    .map_or_else(String::new, |p| p.display().to_string());
            eprintln!(
                "kubemu: pod network in network namespace {path} (gateway and cluster DNS {}, domain {}); pod and Service IPs are not reachable from the host (nsenter --net={path} reaches them); Services are proxied in userspace on TCP only (UDP and SCTP ports are not), DNS answers A and CNAME over UDP only",
                n.gateway, n.domain,
            );
        }
    } else {
        eprintln!(
            "kubemu: WARNING: pods are simulated (SimExecutor on node {}-node): their lifecycle, probes and restarts are modelled but no containers run (--executor real runs them)",
            o.cluster
        );
    }
    eprintln!(
        "kubemu: pod streams: kubectl logs, exec, attach and port-forward over WebSocket and SPDY; no TTYs (exec -t, attach -t) yet (ADR 0021){}",
        if real {
            ""
        } else {
            "; under the sim executor they are synthetic: logs are lifecycle lines, exec runs a few builtins (echo, cat, true, false, hostname, sh -c 'exit N'), attach and port-forward echo"
        }
    );
    let pull_cancel = (!o.pull.is_empty()).then(|| prepull(&rt, pull_env, &o));
    rt.block_on(async {
        let _ = tokio::signal::ctrl_c().await;
        eprintln!("kubemu: shutting down");
    });
    // Pulls run on blocking threads, which the runtime's shutdown waits for:
    // abandoned, they end at their next read and remove their temporary
    // files. The bound covers a download stalled mid-read. Closing the
    // zygotes removes the pods, networks, cgroups, fork volumes and
    // snapshots; the process's zygote exits once every cluster's has and
    // it has removed the rest, so waiting for it means nothing is left
    // when `kubemu up` exits.
    host.close_all();
    if let Some(c) = pull_cancel {
        c.store(true, std::sync::atomic::Ordering::Relaxed);
    }
    rt.shutdown_timeout(std::time::Duration::from_secs(5));
    if let Some(z) = &host.zygote {
        let z = z.lock().expect("zygote poisoned");
        let _ = kubemu_env_real::zygote::close(z.socket());
        let _ = kubemu_env_real::zygote::wait(z.pid());
    }
    ExitCode::SUCCESS
}

/// `kubemu up --pull`: pulls the images into the host's store on a
/// blocking thread, one after another, unless present. Returns the flag
/// that abandons them at shutdown.
fn prepull(
    rt: &tokio::runtime::Runtime,
    env: kubemu_env::Env,
    o: &Opts,
) -> Arc<std::sync::atomic::AtomicBool> {
    let root = o.state_dir.join("images");
    let store = match registry_store(&root, &env) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("kubemu: WARNING: --pull: {e}");
            return Arc::default();
        }
    };
    let cancel = store.cancel_flag();
    let cancelled = Arc::clone(&cancel);
    let images = o.pull.clone();
    eprintln!("kubemu: pulling {} image(s) (--pull)", images.len());
    rt.spawn_blocking(move || {
        for i in &images {
            match pull_image(&store, &env, i, kubemu_image::PullPolicy::IfNotPresent) {
                Ok(done) => eprintln!("kubemu: pulled {done}"),
                // Abandoned at shutdown: nothing to report.
                Err(_) if cancelled.load(std::sync::atomic::Ordering::Relaxed) => return,
                Err(e) => eprintln!("kubemu: WARNING: --pull {i}: {e}"),
            }
        }
    });
    cancel
}

const SNAPSHOT_USAGE: &str = "usage: kubemu snapshot save NAME [--cluster C] | fork NAME --to F [--port P] [--ingress-port P] [--kubeconfig FILE] [--wait] | fork --from C --to F [...] | delete NAME   [--host HOST] [--server-port PORT]\n  Snapshots and forks live in the running `kubemu up` (ADR 0033), reached on HOST:PORT (default 127.0.0.1:6443, its --host and --port).\n  save freezes the cluster's pods, captures its objects and copies its volumes, then thaws them.\n  fork starts cluster F from a snapshot (or, with --from, from a fresh one of a live cluster) with the same objects, addresses and keys; its pods restart as after a node reboot, its volumes are copy-on-write. Its API server and ingress get free ports unless given; --kubeconfig writes its kubeconfig, else the reply prints its server. --wait returns once every pod that was Ready in the snapshot is Ready again. Forks do not serve NodePorts on the host.\n  delete removes a snapshot no running fork uses.";
const DOWN_USAGE: &str = "usage: kubemu down --cluster F [--host HOST] [--server-port PORT]\n  Stops a fork started by kubemu snapshot fork: its pods, network, volumes and ports. `kubemu report` still shows its schedule, faults and warnings until kubemu up exits (or kubemu report --reset). The cluster kubemu up started stops with Ctrl-C.";

const FAULTS_USAGE: &str = "usage: kubemu faults apply -f FILE | get | clear | log [--json]   [--cluster C] [--host HOST] [--server-port PORT]\n       kubemu faults diff A.jsonl B.jsonl\n  A FaultSchedule (ADR 0034) lives in the running `kubemu up`, one per cluster (default kubemu). apply replaces it (YAML or JSON; - reads stdin) and restarts its counters and windows; get shows it with its decision counts; clear removes it. Forks start with their snapshot's schedule.\n  log prints every fault fired in the cluster: offset since apply, injection point, target, n (decisions taken there before it) and the fault; --json prints the faults.jsonl lines, as kept in <state-dir>/clusters/<cluster>/faults.jsonl.\n  Decisions are reproducible per point and target: the n-th connection to a Service gets the same fault in every run, whatever the workload did elsewhere. The workload's own execution is not replayed.\n  diff compares two runs' fault logs per point and target: a decision both runs took with different outcomes is a divergence; a run that took more decisions somewhere (more requests) does not diverge by that alone. Exits 1 on a divergence; runs offline.";
const REPLAY_USAGE: &str = "usage: kubemu replay --schedule FILE --log FAULTS.jsonl [--cluster C] [--for SECONDS] [--host HOST] [--server-port PORT]\n  Applies the schedule to the cluster and compares each decision with the logged one for the same point, target and n, printing the first divergence. Run the workload again while it waits (default: until every logged fault was taken again, or --for SECONDS). Exits 1 on a divergence. Only fault decisions are compared; under the sim, `mise run sim -- --seed X` replays a whole run.";

/// A FaultSchedule file as JSON: YAML or JSON, `-` for stdin.
fn read_schedule(path: &str) -> Result<serde_json::Value, String> {
    let bytes = if path == "-" {
        let mut b = Vec::new();
        std::io::Read::read_to_end(&mut std::io::stdin(), &mut b).map_err(|e| e.to_string())?;
        b
    } else {
        kubemu_env_real::fs::read(std::path::Path::new(path))
            .map_err(|e| format!("cannot read {path}: {e}"))?
    };
    kubemu_api::yaml::to_json(&bytes).map_err(|e| format!("{path}: {e}"))
}

fn print_faults(items: &serde_json::Value, json: bool) {
    for i in items.as_array().into_iter().flatten() {
        if json {
            println!("{i}");
        } else {
            println!(
                "+{}ms {} {} #{} {} ({})",
                i["offsetMs"],
                i["point"].as_str().unwrap_or(""),
                i["target"].as_str().unwrap_or(""),
                i["n"],
                i["fault"].as_str().unwrap_or(""),
                i["source"].as_str().unwrap_or(""),
            );
        }
    }
}

/// `kubemu faults` (ADR 0034).
fn faults(args: &[String]) -> Result<(), String> {
    let json_out = args.iter().any(|a| a == "--json");
    let args: Vec<String> = args
        .iter()
        .filter(|a| *a != "--json")
        .map(|a| {
            if a == "-f" {
                "--filename".to_owned()
            } else {
                a.clone()
            }
        })
        .collect();
    let (words, flags) = control_args(&args)?;
    if let [d, a, b] = words.as_slice()
        && d == "diff"
    {
        let read = |p: &str| {
            let t = kubemu_env_real::fs::read(std::path::Path::new(p))
                .map_err(|e| format!("cannot read {p}: {e}"))?;
            kubemu_faults::Logged::parse_log(&String::from_utf8_lossy(&t))
                .map_err(|e| format!("{p}: {e}"))
        };
        let (la, lb) = (read(a)?, read(b)?);
        let d = kubemu_faults::diff(&la, &lb);
        for l in &d {
            println!("{l}");
        }
        if !d.is_empty() {
            eprintln!("kubemu faults diff: {} decisions differ", d.len());
            std::process::exit(1);
        }
        eprintln!(
            "kubemu: no divergence ({} and {} faults)",
            la.len(),
            lb.len()
        );
        return Ok(());
    }
    let cluster = flags
        .get("cluster")
        .cloned()
        .unwrap_or_else(|| "kubemu".into());
    let path = format!("clusters/{cluster}/faultschedule");
    match words
        .iter()
        .map(String::as_str)
        .collect::<Vec<_>>()
        .as_slice()
    {
        ["apply"] => {
            let file = flags.get("filename").ok_or("apply needs -f FILE")?;
            let v = control(&flags, "PUT", &path, Some(read_schedule(file)?))?;
            eprintln!(
                "kubemu: FaultSchedule applied to cluster {cluster} (seed {}, {} generators, {} scripted)",
                v["seed"].as_u64().unwrap_or(0),
                v["generators"].as_array().map_or(0, Vec::len),
                v["scripted"].as_array().map_or(0, Vec::len),
            );
            Ok(())
        }
        ["get"] => {
            let v = control(&flags, "GET", &path, None)?;
            println!("{}", serde_json::to_string_pretty(&v).unwrap_or_default());
            Ok(())
        }
        ["clear"] => {
            let v = control(&flags, "DELETE", &path, None)?;
            eprintln!(
                "kubemu: {}",
                if v["cleared"] == true {
                    format!("FaultSchedule of cluster {cluster} cleared")
                } else {
                    format!("cluster {cluster} had no FaultSchedule")
                }
            );
            Ok(())
        }
        ["log"] => {
            let v = control(&flags, "GET", &format!("clusters/{cluster}/faults"), None)?;
            print_faults(&v["items"], json_out);
            Ok(())
        }
        _ => Err("unknown faults command".into()),
    }
}

/// `kubemu replay` (ADR 0034): whether the decisions matched the log.
fn replay(args: &[String]) -> Result<bool, String> {
    let (words, flags) = control_args(args)?;
    if !words.is_empty() {
        return Err(format!("unexpected {words:?}"));
    }
    let schedule = read_schedule(flags.get("schedule").ok_or("--schedule is required")?)?;
    let log_path = flags.get("log").ok_or("--log is required")?;
    let log = kubemu_env_real::fs::read(std::path::Path::new(log_path))
        .map_err(|e| format!("cannot read {log_path}: {e}"))?;
    let log = String::from_utf8(log).map_err(|_| format!("{log_path} is not UTF-8"))?;
    let cluster = flags.get("cluster").map_or("kubemu", String::as_str);
    let wait = flags
        .get("for")
        .map(|w| {
            w.parse::<u64>()
                .map_err(|_| "--for needs seconds".to_owned())
        })
        .transpose()?;
    let path = format!("clusters/{cluster}/replay");
    let v = control(
        &flags,
        "POST",
        &path,
        Some(serde_json::json!({"schedule": schedule, "log": log})),
    )?;
    eprintln!(
        "kubemu: replaying {} logged faults on cluster {cluster}; run the workload again",
        v["total"]
    );
    let (env, _) = kubemu_env_real::real_env(None);
    let t0 = env.clock.now();
    let mut matched = 0;
    loop {
        let v = control(&flags, "GET", &path, None)?;
        if let Some(d) = v["divergence"].as_str() {
            eprintln!("kubemu: replay diverged at {d}");
            return Ok(false);
        }
        let m = v["matched"].as_u64().unwrap_or(0);
        if m != matched {
            matched = m;
            eprintln!("kubemu: {m} of {} logged faults matched", v["total"]);
        }
        let total = v["total"].as_u64().unwrap_or(0);
        let elapsed = env.clock.now().saturating_since(t0).as_secs();
        if wait.is_some_and(|w| elapsed >= w) || (wait.is_none() && m >= total && total > 0) {
            eprintln!("kubemu: no divergence ({m} of {total} logged faults matched)");
            return Ok(true);
        }
        kubemu_env_real::process::sleep(std::time::Duration::from_millis(500));
    }
}

/// Flags of the control commands: positional words and `--flag value`s
/// (`--wait` takes none).
fn control_args(args: &[String]) -> Result<(Vec<String>, BTreeMap<String, String>), String> {
    let (mut words, mut flags) = (Vec::new(), BTreeMap::new());
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.strip_prefix("--") {
            Some("wait") => {
                flags.insert("wait".into(), String::new());
            }
            Some(f) => {
                let v = it.next().ok_or(format!("{a} needs a value"))?;
                flags.insert(f.to_owned(), v.clone());
            }
            None => words.push(a.clone()),
        }
    }
    Ok((words, flags))
}

/// Calls `kubemu up`'s control API; the reply's JSON, or its message.
fn control(
    flags: &BTreeMap<String, String>,
    method: &str,
    path: &str,
    body: Option<serde_json::Value>,
) -> Result<serde_json::Value, String> {
    let host = flags.get("host").map_or("127.0.0.1", String::as_str);
    let host = if host == "0.0.0.0" { "127.0.0.1" } else { host };
    let port = flags.get("server-port").map_or("6443", String::as_str);
    let addr = format!("{host}:{port}");
    let bytes = body.map(|b| b.to_string().into_bytes());
    let (status, reply) = kubemu_env_real::net::http_request(
        &addr,
        method,
        &format!("/kubemu/v1alpha1/{path}"),
        bytes.as_deref(),
    )
    .map_err(|e| format!("cannot reach kubemu up on {addr}: {e}"))?;
    let v: serde_json::Value = serde_json::from_slice(&reply).unwrap_or_default();
    if (200..300).contains(&status) {
        Ok(v)
    } else {
        Err(v["message"]
            .as_str()
            .map_or_else(|| format!("{status}"), str::to_owned))
    }
}

fn port_flag(flags: &BTreeMap<String, String>, k: &str) -> Result<Option<u16>, String> {
    flags
        .get(k)
        .map(|p| p.parse().map_err(|_| format!("--{k} needs a number")))
        .transpose()
}

/// `kubemu snapshot` (ADR 0033).
fn snapshot(args: &[String]) -> Result<(), String> {
    let (words, flags) = control_args(args)?;
    match words
        .iter()
        .map(String::as_str)
        .collect::<Vec<_>>()
        .as_slice()
    {
        ["save", name] => {
            let cluster = flags.get("cluster").map_or("kubemu", String::as_str);
            let v = control(
                &flags,
                "POST",
                "snapshots",
                Some(serde_json::json!({"name": name, "cluster": cluster})),
            )?;
            eprintln!(
                "kubemu: saved snapshot {name} of cluster {cluster} (pods paused {} ms)",
                v["pausedMs"]
            );
            Ok(())
        }
        ["delete", name] => {
            control(&flags, "DELETE", &format!("snapshots/{name}"), None)?;
            eprintln!("kubemu: deleted snapshot {name}");
            Ok(())
        }
        ["fork", rest @ ..] if rest.len() <= 1 => {
            let to = flags.get("to").ok_or("--to is required")?;
            let mut body = serde_json::json!({"name": to});
            match (rest.first(), flags.get("from")) {
                (Some(snap), None) => body["snapshot"] = serde_json::json!(snap),
                (None, Some(c)) => body["from"] = serde_json::json!(c),
                _ => return Err("give a snapshot NAME or --from CLUSTER".into()),
            }
            if let Some(p) = port_flag(&flags, "port")? {
                body["port"] = serde_json::json!(p);
            }
            if let Some(p) = port_flag(&flags, "ingress-port")? {
                body["ingressPort"] = serde_json::json!(p);
            }
            let v = control(&flags, "POST", "clusters", Some(body))?;
            if let Some(path) = flags.get("kubeconfig") {
                let k = v["kubeconfig"].as_str().unwrap_or_default();
                kubemu_env_real::fs::write(std::path::Path::new(path), k.as_bytes())
                    .map_err(|e| format!("cannot write {path}: {e}"))?;
            }
            let server = v["server"].as_str().unwrap_or_default();
            eprintln!(
                "kubemu: cluster {to} forked from snapshot {} in {} ms, serving on {server}{}",
                v["snapshot"].as_str().unwrap_or_default(),
                v["forkMs"],
                v["ingress"]
                    .as_str()
                    .map_or_else(String::new, |i| format!(", ingress on {i}"))
            );
            if flags.contains_key("wait") {
                let (env, _) = kubemu_env_real::real_env(None);
                let t0 = env.clock.now();
                wait_ready(&env, server, &host::ready_names(&v))?;
                eprintln!(
                    "kubemu: cluster {to}'s pods are Ready again after {} ms",
                    env.clock.now().saturating_since(t0).as_millis()
                );
            }
            println!("{server}");
            Ok(())
        }
        _ => Err("unknown snapshot command".into()),
    }
}

/// Waits until every pod in `pods` (`namespace/name`) is Ready in the
/// cluster served at `server`, at most five minutes.
fn wait_ready(
    env: &kubemu_env::Env,
    server: &str,
    pods: &std::collections::BTreeSet<String>,
) -> Result<(), String> {
    let addr = server.trim_start_matches("https://");
    let t0 = env.clock.now();
    loop {
        let (_, body) = kubemu_env_real::net::http_get(addr, "/api/v1/pods")
            .map_err(|e| format!("listing pods on {addr}: {e}"))?;
        let list: serde_json::Value = serde_json::from_slice(&body).unwrap_or_default();
        let ready: std::collections::BTreeSet<String> = list["items"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|p| {
                p["status"]["conditions"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .any(|c| c["type"] == "Ready" && c["status"] == "True")
            })
            .map(|p| {
                format!(
                    "{}/{}",
                    p["metadata"]["namespace"].as_str().unwrap_or(""),
                    p["metadata"]["name"].as_str().unwrap_or("")
                )
            })
            .collect();
        let missing: Vec<&String> = pods.difference(&ready).collect();
        if missing.is_empty() {
            return Ok(());
        }
        if env.clock.now().saturating_since(t0) > std::time::Duration::from_secs(300) {
            return Err(format!("pods not Ready after 5 minutes: {missing:?}"));
        }
        kubemu_env_real::process::sleep(std::time::Duration::from_millis(200));
    }
}

/// `kubemu down --cluster F`: stops a fork (ADR 0033).
fn down(args: &[String]) -> Result<(), String> {
    let (words, flags) = control_args(args)?;
    if !words.is_empty() {
        return Err(format!("unexpected {words:?}"));
    }
    let c = flags.get("cluster").ok_or("--cluster is required")?;
    control(&flags, "DELETE", &format!("clusters/{c}"), None)?;
    eprintln!("kubemu: cluster {c} stopped");
    Ok(())
}

/// `kubemu report` (ADR 0035).
fn report(args: &[String]) -> Result<(), String> {
    let (mut flags, mut map, mut reset, mut junit) =
        (BTreeMap::new(), BTreeMap::new(), false, None);
    let mut it = args.iter();
    while let Some(a) = it.next() {
        let mut val = || it.next().cloned().ok_or(format!("{a} needs a value"));
        match a.as_str() {
            "--reset" => reset = true,
            "--junit" => junit = Some(val()?),
            "--map" => {
                let v = val()?;
                let (case, cluster) = v
                    .rsplit_once('=')
                    .ok_or(format!("--map needs CASE=CLUSTER, not {v:?}"))?;
                map.insert(case.to_owned(), cluster.to_owned());
            }
            "--json" | "--junit-out" | "--host" | "--server-port" => {
                flags.insert(a[2..].to_owned(), val()?);
            }
            other => return Err(format!("unknown argument {other:?}")),
        }
    }
    let read = |p: &str| {
        kubemu_env_real::fs::read(std::path::Path::new(p))
            .map_err(|e| format!("cannot read {p}: {e}"))
            .and_then(|b| String::from_utf8(b).map_err(|_| format!("{p} is not UTF-8")))
    };
    let junit = junit.as_deref().map(read).transpose()?;
    let data = control(&flags, if reset { "DELETE" } else { "GET" }, "report", None)?;
    let (json, xml, summary) = report::render(&data, junit.as_deref(), &map)?;
    let write = |k: &str, default: &str, text: &str| {
        let p = flags.get(k).map_or(default, String::as_str);
        kubemu_env_real::fs::write(std::path::Path::new(p), text.as_bytes())
            .map_err(|e| format!("cannot write {p}: {e}"))
    };
    write(
        "json",
        "kubemu-report.json",
        &serde_json::to_string_pretty(&json).unwrap_or_default(),
    )?;
    write("junit-out", "kubemu-report.xml", &xml)?;
    print!("{summary}");
    Ok(())
}

/// `kubemu kubeconfig`: the running cluster's CA comes from its
/// `kube-root-ca.crt`, read over plain HTTP (ADR 0027).
fn kubeconfig(o: &Opts) -> ExitCode {
    let host = match o.host.as_str() {
        "0.0.0.0" => "127.0.0.1",
        "::" | "[::]" => "[::1]",
        h => h,
    };
    let target = format!("{host}:{}", o.port);
    let path = "/api/v1/namespaces/kube-system/configmaps/kube-root-ca.crt";
    let ca = match kubemu_env_real::net::http_get(&target, path) {
        Ok((200, body)) => serde_json::from_slice::<serde_json::Value>(&body)
            .ok()
            .and_then(|v| v["data"]["ca.crt"].as_str().map(str::to_owned)),
        Ok(_) => None,
        Err(e) => {
            eprintln!(
                "kubemu kubeconfig: cannot reach the cluster at {target} ({e}); it reads the CA from a running `kubemu up`"
            );
            return ExitCode::FAILURE;
        }
    };
    let Some(ca) = ca else {
        eprintln!("kubemu kubeconfig: {target} did not return kube-system/kube-root-ca.crt");
        return ExitCode::FAILURE;
    };
    let url = format!("https://{target}");
    print!("{}", kubemu_apiserver::kubeconfig(&o.cluster, &url, &ca));
    ExitCode::SUCCESS
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some(cmd) if args[1..].iter().any(|a| a == "-h" || a == "--help") => {
            match cmd {
                "up" => println!("{UP_USAGE}"),
                "kubeconfig" => println!("{KUBECONFIG_USAGE}"),
                "image" => println!("{IMAGE_USAGE}"),
                "snapshot" => println!("{SNAPSHOT_USAGE}"),
                "down" => println!("{DOWN_USAGE}"),
                "faults" => println!("{FAULTS_USAGE}"),
                "replay" => println!("{REPLAY_USAGE}"),
                "report" => println!("{}", report::USAGE),
                _ => usage(),
            }
            ExitCode::SUCCESS
        }
        Some("up") => match parse_opts(&args[1..], true) {
            Ok(o) => up(o),
            Err(e) => {
                eprintln!("kubemu up: {e}\n{UP_USAGE}");
                ExitCode::from(2)
            }
        },
        Some("kubeconfig") => match parse_opts(&args[1..], false) {
            Ok(o) => kubeconfig(&o),
            Err(e) => {
                eprintln!("kubemu kubeconfig: {e}\n{KUBECONFIG_USAGE}");
                ExitCode::from(2)
            }
        },
        Some("image") => image(&args[1..]),
        None | Some("-h" | "--help" | "help") => {
            usage();
            ExitCode::SUCCESS
        }
        Some("version" | "--version" | "-V") => {
            // The store version keys CI caches of the image store (#60, #64).
            println!(
                "kubemu {} (image store {})",
                env!("CARGO_PKG_VERSION"),
                kubemu_image::store::STORE_VERSION
            );
            ExitCode::SUCCESS
        }
        Some("down") => match down(&args[1..]) {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("kubemu down: {e}\n{DOWN_USAGE}");
                ExitCode::FAILURE
            }
        },
        Some("faults") => match faults(&args[1..]) {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("kubemu faults: {e}\n{FAULTS_USAGE}");
                ExitCode::FAILURE
            }
        },
        Some("replay") => match replay(&args[1..]) {
            Ok(true) => ExitCode::SUCCESS,
            Ok(false) => ExitCode::FAILURE,
            Err(e) => {
                eprintln!("kubemu replay: {e}\n{REPLAY_USAGE}");
                ExitCode::FAILURE
            }
        },
        Some("report") => match report(&args[1..]) {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("kubemu report: {e}\n{}", report::USAGE);
                ExitCode::FAILURE
            }
        },
        Some("snapshot") => match snapshot(&args[1..]) {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("kubemu snapshot: {e}\n{SNAPSHOT_USAGE}");
                ExitCode::FAILURE
            }
        },
        Some(cmd) => match COMMANDS.iter().find(|(name, ..)| *name == cmd) {
            Some((_, _, milestone)) if !milestone.is_empty() => {
                eprintln!("kubemu {cmd}: not implemented yet (planned for {milestone})");
                ExitCode::from(64)
            }
            _ => {
                eprintln!("kubemu: unknown command {cmd:?}\n");
                usage();
                ExitCode::from(2)
            }
        },
    }
}
