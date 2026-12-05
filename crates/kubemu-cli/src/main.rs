//! The kubemu binary. Commands are wired up milestone by milestone (README §9, §12).

use std::process::ExitCode;
use std::sync::Arc;

const COMMANDS: &[(&str, &str, &str)] = &[
    ("up", "serve one cluster until interrupted", ""),
    ("kubeconfig", "print a kubeconfig for a cluster", ""),
    (
        "image",
        "load local images without a registry (image load)",
        "",
    ),
    (
        "snapshot",
        "save | fork | export | import cluster snapshots",
        "M4",
    ),
    ("faults", "apply a FaultSchedule", "M4"),
    ("replay", "replay a run from its seed and trace", "M4"),
    (
        "report",
        "render a test report (JSON, JUnit, summary)",
        "M4",
    ),
];

fn usage() {
    println!(
        "kubemu {}: emulated Kubernetes for tests\n",
        env!("CARGO_PKG_VERSION")
    );
    println!("usage: kubemu <command>\n\ncommands:");
    println!("  version      print version");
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

const UP_USAGE: &str = "usage: kubemu up [--cluster NAME] [--host HOST] [--port PORT] [--kubeconfig FILE] [--seed N] [--watch-log EVENTS] [--pod-cidr CIDR] [--service-cidr CIDR] [--executor sim|real] [--state-dir DIR] [--volume-dir DIR] [--ingress-port PORT]\n  --executor real runs pods as real containers (needs root, ADR 0004); sim only models them (no containers run). The default is real as root, else sim. State, images and logs live under --state-dir (default /var/lib/kubemu, not on overlayfs); the cluster's objects are in memory only, so a restart starts an empty cluster.\n  CIDRs default to 10.64.0.0/16 (pods) and 10.128.0.0/16 (Services), whatever else runs on the host: with --executor real each cluster has a network namespace of its own (ADR 0032), so pod and Service IPs are reached from pods, kubectl port-forward and exec, or `nsenter --net=/run/kubemu/netns/<pid>-<cluster>`, not from the host.\n  PersistentVolumes are provisioned as directories under DIR/<cluster> (default: <state-dir>/volumes with --executor real, else a fresh directory under the temp dir).\n  --ingress-port serves the built-in Ingress controller (IngressClass kubemu, the default) on HOST:PORT, HTTP and HTTPS on the one port; 0 picks a free port. Without it Ingresses are not served.";
const KUBECONFIG_USAGE: &str = "usage: kubemu kubeconfig [--cluster NAME] [--host HOST] [--port PORT]\n  Prints an https kubeconfig for the cluster `kubemu up` serves on HOST:PORT, with its CA, which it reads from the running server (each start makes a new CA).";
const IMAGE_USAGE: &str = "usage: kubemu image load [--state-dir DIR] [--name REF] <PATH | ->...\n  Loads images into the host's image store (DIR/images, default /var/lib/kubemu) without a registry, so pods with imagePullPolicy IfNotPresent or Never find them in every cluster on the host; no restart needed. Needs root, as `kubemu up` with real containers does (ADR 0004, 0024).\n  PATH is an OCI image layout directory (docker buildx --output type=oci, skopeo copy oci:, podman save --format oci-dir) or a docker save archive, as a directory or a tar (gzip too); - reads the tar from stdin:\n    docker save myapp:dev | sudo kubemu image load -\n  Images keep the names the archive gives them (docker save's tags; io.containerd.image.name or a full org.opencontainers.image.ref.name in an OCI layout), so myapp:dev is docker.io/library/myapp:dev. --name REF names a one-image archive instead, and is needed when it has no full name (buildx writes a bare tag like latest).\n  A same-tag rebuild loads under a new digest: new containers report the new imageID, so `kubectl rollout restart` picks it up. imagePullPolicy Always still asks the registry, as on kind.";

/// `kubemu image load`: archives into the image store (ADR 0024).
fn image(args: &[String]) -> ExitCode {
    let fail = |e: &str| {
        eprintln!("kubemu image load: {e}\n{IMAGE_USAGE}");
        ExitCode::from(2)
    };
    if args.first().map(String::as_str) != Some("load") {
        return fail("the only image command is load");
    }
    let (mut state_dir, mut name, mut paths) = (
        std::path::PathBuf::from("/var/lib/kubemu"),
        None,
        Vec::new(),
    );
    let mut it = args[1..].iter();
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
    if !kubemu_env_real::process::is_root() {
        eprintln!(
            "kubemu image load: the image store holds layers with their owners, which needs root (ADR 0004); run `sudo kubemu image load ...`"
        );
        return ExitCode::FAILURE;
    }
    let root = state_dir.join("images");
    if let Err(e) = kubemu_env_real::fs::create_dir_all(&root) {
        eprintln!("kubemu image load: cannot create {}: {e}", root.display());
        return ExitCode::FAILURE;
    }
    if kubemu_env_real::linux::is_overlayfs(&root).unwrap_or(false) {
        eprintln!(
            "kubemu image load: {} is on overlayfs, which cannot hold image layers; pass --state-dir on another filesystem (the one `kubemu up` uses)",
            root.display()
        );
        return ExitCode::FAILURE;
    }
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

/// `kubemu up`: one cluster, served until Ctrl-C.
fn up(o: Opts) -> ExitCode {
    let real = o.real.unwrap_or_else(kubemu_env_real::process::is_root);
    let net = match network(&o) {
        Ok(n) => n,
        Err(e) => {
            eprintln!("kubemu up: {e}\n{UP_USAGE}");
            return ExitCode::from(2);
        }
    };
    // Only the path: the executor creates each volume's directory when it
    // mounts it (ADR 0018).
    let volume_root = o
        .volume_dir
        .clone()
        .unwrap_or_else(|| {
            if real {
                o.state_dir.join("volumes")
            } else {
                kubemu_env_real::fs::temp_dir()
                    .join(format!("kubemu-volumes-{}", std::process::id()))
            }
        })
        .join(&o.cluster);
    if !volume_root.is_absolute() {
        eprintln!("kubemu up: --volume-dir must be absolute\n{UP_USAGE}");
        return ExitCode::from(2);
    }
    // The real executor's checks and zygote come first: the zygote must be
    // forked while this process has one thread (ADR 0016).
    let runtime_cfg = kubemu_runtime::Config {
        state_dir: o.state_dir.clone(),
        cluster: o.cluster.clone(),
        volume_root: volume_root.clone(),
    };
    let zygote = if real {
        if let Err(e) = kubemu_runtime::check_host(&runtime_cfg) {
            let hint = if o.real.is_none() {
                " (the real executor is the default as root; --executor sim simulates pods instead)"
            } else {
                ""
            };
            eprintln!("kubemu up: {e}{hint}");
            return ExitCode::FAILURE;
        }
        match kubemu_runtime::sweep(&runtime_cfg) {
            Ok(removed) if !removed.is_empty() => eprintln!(
                "kubemu: removed leftovers of killed kubemu processes: {}",
                removed.join(", ")
            ),
            Ok(_) => {}
            Err(e) => {
                eprintln!("kubemu up: {e}");
                return ExitCode::FAILURE;
            }
        }
        match kubemu_runtime::start_zygote(&runtime_cfg) {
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
    // Pod networking (ADR 0003, 0032): the cluster's network namespace,
    // after a sweep of dead kubemu processes' leftovers; then cluster DNS
    // and the Service proxy.
    let pod_net = if zygote.is_some() {
        match kubemu_runtime::network::setup(net, &o.cluster, "cluster.local") {
            Ok(n) => Some(n),
            Err(e) => {
                eprintln!("kubemu up: {e}");
                return ExitCode::FAILURE;
            }
        }
    } else {
        None
    };
    let dataplane = match &pod_net {
        Some(n) => match kubemu_runtime::network::start(env.clone(), n, rt.handle()) {
            Ok(p) => Some(p),
            Err(e) => {
                eprintln!("kubemu up: {e}");
                return ExitCode::FAILURE;
            }
        },
        None => None,
    };
    let executor_changed = Arc::new(tokio::sync::Notify::new());
    // Pod streams follow the executor (ADR 0021): the sim's are synthetic.
    let mut streams: Arc<dyn kubemu_apiserver::PodStreams> = Arc::new(kubemu_apiserver::SimStreams);
    let mut pull_cancel = None;
    let executor: Box<dyn kubemu_controllers::kubelet::executor::WorkloadExecutor> = match zygote {
        Some(z) => match kubemu_runtime::RealExecutor::new(
            z,
            runtime_cfg.clone(),
            pod_net.clone().expect("real mode has a pod network"),
            env.clone(),
            rt.handle().clone(),
            executor_changed.clone(),
        ) {
            Ok(x) => {
                streams = x.streams();
                pull_cancel = Some(x.pull_cancel_flag());
                Box::new(x)
            }
            Err(e) => {
                eprintln!("kubemu up: cannot start the real executor: {e}");
                return ExitCode::FAILURE;
            }
        },
        None => Box::new(kubemu_controllers::kubelet::SimExecutor::new(env.clone())),
    };
    let mut controllers = kubemu_controllers::standard_with(
        &env,
        &o.cluster,
        net,
        &volume_root.to_string_lossy(),
        executor,
    );
    controllers.push(Box::new(kubemu_scheduler::Scheduler::new(env.clone())));
    // Only real pods create volume directories; removing those no
    // PersistentVolume references is the shell's (ADR 0018).
    if real {
        controllers.push(Box::new(
            kubemu_controllers::volume::VolumeSweepController::new(Box::new(
                kubemu_runtime::volumes::DirSweeper::new(volume_root.clone()),
            )),
        ));
    }
    if let Some(d) = dataplane {
        controllers.push(Box::new(
            kubemu_controllers::network::ServiceProxyController::new(Box::new(d)),
        ));
    }
    // The built-in ingress (ADR 0022): one port per cluster, under either
    // executor; simulated pods are routed to but not dialled.
    let mut ingress_addr = None;
    if let Some(port) = o.ingress_port {
        let l = match kubemu_env_real::net::bind_tcp(&format!("{}:{port}", o.host)) {
            Ok(l) => l,
            Err(e) => {
                eprintln!(
                    "kubemu up: cannot listen for ingress on {}:{port}: {e}",
                    o.host
                );
                return ExitCode::FAILURE;
            }
        };
        let addr = l.local_addr().expect("bound listener has an address");
        let dialer = pod_net
            .as_ref()
            .map(|n| Arc::clone(&n.ns) as Arc<dyn kubemu_env_real::net::Dialer>);
        let proxy = match kubemu_runtime::ingress::start(env.clone(), l, dialer, rt.handle()) {
            Ok(p) => p,
            Err(e) => {
                eprintln!("kubemu up: {e}");
                return ExitCode::FAILURE;
            }
        };
        // What Ingress status reports: a wildcard bind is reached on loopback.
        let shown = if addr.ip().is_unspecified() {
            "127.0.0.1".to_owned()
        } else {
            addr.ip().to_string()
        };
        controllers.push(Box::new(
            kubemu_controllers::ingress::IngressController::new(Box::new(proxy), &shown),
        ));
        ingress_addr = Some(addr);
    }
    let listener = match kubemu_env_real::net::bind_tcp(&format!("{}:{}", o.host, o.port)) {
        Ok(l) => l,
        Err(e) => {
            eprintln!("kubemu up: cannot listen on {}:{}: {e}", o.host, o.port);
            return ExitCode::FAILURE;
        }
    };
    let addr = listener
        .local_addr()
        .expect("bound listener has an address");
    // Clients on the host use the listener's address, loopback for a
    // wildcard bind; pods use the bridge gateway (ADR 0027), in the
    // cluster's network namespace (ADR 0032).
    let shown = if addr.ip().is_unspecified() {
        std::net::SocketAddr::new(std::net::Ipv4Addr::LOCALHOST.into(), addr.port())
    } else {
        addr
    };
    let mut listeners = vec![listener];
    let mut advertised = shown;
    if let Some(n) = &pod_net {
        let gw = std::net::SocketAddr::from((n.gateway, 6443));
        advertised = match n.ns.bind_tcp(gw) {
            Ok(l) => {
                listeners.push(l);
                gw
            }
            Err(e) => {
                eprintln!("kubemu up: cannot listen on the bridge gateway {gw}: {e}");
                return ExitCode::FAILURE;
            }
        };
    }
    let mut manager = kubemu_controllers::Manager::new(controllers);
    let mut api = kubemu_api::Api::with_log_capacity(env, o.watch_log);
    api.add_cluster_with(&o.cluster, net);
    api.cover_addresses(&o.cluster, &[shown.ip(), advertised.ip()]);
    api.advertise(&o.cluster, advertised);
    // Ready before serving: the node and default ServiceAccounts exist by
    // the first request (the empty-cluster-ready budget, README §4.4).
    manager.settle(&mut api, &o.cluster, 100);
    let url = kubemu_apiserver::server_url(shown);
    let ca = api
        .pki(&o.cluster)
        .expect("the cluster has a PKI")
        .ca_pem()
        .to_owned();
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
        "kubemu: WARNING: authorization is allow-all and requests without credentials are cluster-admin; ServiceAccount tokens are checked, RBAC objects are stored but not enforced, and the keys derive from the seed (ADR 0027)"
    );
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
            "kubemu: real containers on node {}-node (state in {}); not supported yet, and failing a container with CreateContainerConfigError: volumes other than emptyDir, hostPath, PersistentVolumeClaims, Secrets, ConfigMaps, downward API and projected, subPathExpr, Localhost seccomp, shareProcessNamespace; RuntimeDefault seccomp is not applied (containers run unconfined, with a SeccompNotApplied warning event)",
            o.cluster,
            o.state_dir.display()
        );
        if let Some(n) = &pod_net {
            eprintln!(
                "kubemu: pod network in network namespace {} (gateway and cluster DNS {}, domain {}); pod and Service IPs are not reachable from the host (nsenter --net={} reaches them); Services are proxied in userspace on TCP only (UDP and SCTP ports are not), DNS answers A and CNAME over UDP only",
                n.ns.path()
                    .map_or_else(String::new, |p| p.display().to_string()),
                n.gateway,
                n.domain,
                n.ns.path()
                    .map_or_else(String::new, |p| p.display().to_string()),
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
    // Webhook calls reach Services from the cluster's namespace.
    let dialer: Arc<dyn kubemu_env_real::net::Dialer> = match &pod_net {
        Some(n) => n.ns.clone(),
        None => Arc::new(kubemu_env_real::net::Host),
    };
    let shared = kubemu_apiserver::Shared::with_streams(api, o.cluster, streams, dialer);
    rt.spawn(kubemu_apiserver::run_controllers(
        shared.clone(),
        manager,
        executor_changed,
    ));
    let result = rt.block_on(kubemu_apiserver::serve(listeners, shared, async {
        let _ = tokio::signal::ctrl_c().await;
        eprintln!("kubemu: shutting down");
    }));
    // Pulls run on blocking threads, which the runtime's shutdown waits for:
    // abandoned, they end at their next read and remove their temporary
    // files. The bound covers a download stalled mid-read; exiting closes
    // the zygote's socket, which removes the pods, network and cgroups.
    if let Some(flag) = pull_cancel {
        flag.store(true, std::sync::atomic::Ordering::Relaxed);
    }
    rt.shutdown_timeout(std::time::Duration::from_secs(5));
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("kubemu up: {e}");
            ExitCode::FAILURE
        }
    }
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
            println!("kubemu {}", env!("CARGO_PKG_VERSION"));
            ExitCode::SUCCESS
        }
        Some("down") => {
            eprintln!(
                "kubemu down: no such command; stop a cluster with Ctrl-C in its `kubemu up`, which cleans up after itself"
            );
            ExitCode::from(2)
        }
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
