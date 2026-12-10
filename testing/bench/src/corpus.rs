//! The operator corpus cases' budgets (PLAN.md §4.4, M3), under
//! `kubemu up --executor real`, so as root. Each run starts a fresh
//! cluster sharing `--state-dir`'s image store; the first run pulls the
//! images and is not counted.
//!
//! - cert-manager (`testing/corpus/cert-manager`): `cm_install_ready_ms`,
//!   from spawning `helm install` of the chart (pulled once beforehand)
//!   with Helm 4's defaults until it exits, which is when its
//!   startupapicheck hook has had the webhook admit a Certificate; then
//!   `cm_certificate_ready_ms`, from applying a self-signed ClusterIssuer
//!   and a Certificate until the Certificate is Ready.
//! - CloudNativePG (`testing/corpus/cloudnative-pg`): `cnpg_operator_ready_ms`,
//!   from server-side applying the release manifest until the operator's
//!   Deployment has rolled out; then `cnpg_cluster_ready_ms`, from first
//!   applying the case's three-instance Cluster (retried until the
//!   operator's webhooks admit it) until it reports three ready instances
//!   and a healthy phase.
//!
//! Both then record `kubemu up`'s RSS and the host memory in use above
//! what it used before the cluster started (`*_kubemu_rss_mib`,
//! `*_mem_mib`), with the workload running.

use std::path::Path;
use std::process::Output;
use std::time::Duration;

use kubemu_env::Env;
use kubemu_env_real::{fs, process};

use crate::Metric;
use crate::reference::{Cluster, finish, mem_used};

const MIB: f64 = 1024.0 * 1024.0;
const READY_TIMEOUT: Duration = Duration::from_secs(900);
/// How long the workload runs before memory is read.
const SETTLE: Duration = Duration::from_secs(5);

pub struct Tools<'a> {
    pub kubemu: &'a Path,
    pub kubectl: &'a Path,
    pub helm: Option<&'a Path>,
    /// `testing/corpus/<case>`.
    pub case: &'a Path,
    /// CloudNativePG's release manifest (the caller checks its sha256).
    pub manifest: Option<&'a Path>,
    pub state: &'a Path,
}

const CERTIFICATE: &str = "apiVersion: cert-manager.io/v1
kind: ClusterIssuer
metadata:
  name: selfsigned
spec:
  selfSigned: {}
---
apiVersion: cert-manager.io/v1
kind: Certificate
metadata:
  name: bench
  namespace: default
spec:
  secretName: bench-tls
  commonName: bench.example
  issuerRef:
    name: selfsigned
    kind: ClusterIssuer
";

pub fn measure(env: &Env, t: &Tools, runs: usize) -> Result<Vec<Metric>, String> {
    if !process::is_root() {
        return Err("--corpus needs root (`kubemu up --executor real`, ADR 0004)".into());
    }
    fs::create_dir_all(t.state).map_err(|e| e.to_string())?;
    let case = t
        .case
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or_default();
    let version = read(&t.case.join("VERSION"))?.trim().to_owned();
    let (prefix, chart) = match case {
        "cert-manager" => {
            let helm = t.helm.ok_or("--corpus cert-manager needs --helm")?;
            ("cm", Some(pull_chart(helm, t.state, &version)?))
        }
        "cloudnative-pg" => {
            t.manifest
                .ok_or("--corpus cloudnative-pg needs --manifest")?;
            ("cnpg", None)
        }
        other => return Err(format!("no corpus case {other:?}")),
    };

    let (mut install, mut workload, mut rss, mut mem) = (vec![], vec![], vec![], vec![]);
    for i in 0..=runs {
        process::sleep(Duration::from_secs(2)); // The last run's zygote cleans up.
        let mem0 = mem_used()?;
        let c = Cluster::start(t.kubemu, t.state, 0)?;
        let k = Kubectl {
            bin: t.kubectl,
            kubeconfig: &c.kubeconfig,
        };
        let (a, b) = match &chart {
            Some(chart) => cert_manager(env, t, &k, chart)?,
            None => cloudnative_pg(env, t, &k)?,
        };
        process::sleep(SETTLE);
        // The first run pulls the images.
        if i > 0 {
            install.push(ms(a));
            workload.push(ms(b));
            rss.push(process::rss_bytes(c.child.id()).map_err(|e| e.to_string())? as f64 / MIB);
            mem.push(mem_used()?.saturating_sub(mem0) as f64 / MIB);
        }
    }
    let (install_name, workload_name, rss_name, mem_name, budgets) = if prefix == "cm" {
        (
            "cm_install_ready_ms",
            "cm_certificate_ready_ms",
            "cm_kubemu_rss_mib",
            "cm_mem_mib",
            CM_BUDGETS,
        )
    } else {
        (
            "cnpg_operator_ready_ms",
            "cnpg_cluster_ready_ms",
            "cnpg_kubemu_rss_mib",
            "cnpg_mem_mib",
            CNPG_BUDGETS,
        )
    };
    let median = crate::median;
    Ok(vec![
        Metric::new(install_name, "ms", Some(budgets[0]), median(install)),
        Metric::new(workload_name, "ms", Some(budgets[1]), median(workload)),
        Metric::new(rss_name, "MiB", None, median(rss)),
        Metric::new(mem_name, "MiB", Some(budgets[2]), median(mem)),
    ])
}

/// Install, workload and memory budgets (PLAN.md §4.4): about 2-3 times
/// the first measurement, for shared runners' noise.
const CM_BUDGETS: [f64; 3] = [30_000.0, 5_000.0, 512.0];
const CNPG_BUDGETS: [f64; 3] = [20_000.0, 120_000.0, 1536.0];

fn cert_manager(
    env: &Env,
    t: &Tools,
    k: &Kubectl,
    chart: &Path,
) -> Result<(Duration, Duration), String> {
    let helm = t.helm.expect("checked");
    let chart = chart.to_string_lossy();
    let start = env.clock.now();
    let args = [
        "install",
        "cert-manager",
        &chart,
        "--kubeconfig",
        k.kubeconfig,
        "--namespace",
        "cert-manager",
        "--create-namespace",
        "--set",
        "crds.enabled=true",
        "--timeout",
        "15m",
    ];
    let mut h =
        process::spawn_stderr_piped(helm, &args).map_err(|e| format!("cannot start helm: {e}"))?;
    finish(&mut h, "helm install")?;
    let installed = env.clock.now().saturating_since(start);

    let file = t.state.join("bench-certificate.yaml");
    fs::write(&file, CERTIFICATE.as_bytes()).map_err(|e| e.to_string())?;
    let file = file.to_string_lossy();
    let start = env.clock.now();
    k.ok(&["apply", "-f", &file])?;
    wait(env, "the Certificate to be Ready", || {
        k.get("-n default get certificate bench -o jsonpath={.status.conditions[?(@.type==\"Ready\")].status}")
            == "True"
    })?;
    Ok((installed, env.clock.now().saturating_since(start)))
}

fn cloudnative_pg(env: &Env, t: &Tools, k: &Kubectl) -> Result<(Duration, Duration), String> {
    let manifest = t.manifest.expect("checked").to_string_lossy();
    let start = env.clock.now();
    k.ok(&["apply", "--server-side", "-f", &manifest])?;
    k.ok(&[
        "-n",
        "cnpg-system",
        "rollout",
        "status",
        "deploy/cnpg-controller-manager",
        "--timeout",
        "15m",
    ])?;
    let installed = env.clock.now().saturating_since(start);

    k.ok(&["create", "namespace", "app"])?;
    let cluster = t.case.join("cluster.yaml");
    let cluster = cluster.to_string_lossy();
    let start = env.clock.now();
    wait(env, "the webhooks to admit the Cluster", || {
        k.run(&["apply", "-f", &cluster])
            .is_ok_and(|o| o.status.success())
    })?;
    wait(env, "a healthy three-instance Cluster", || {
        k.get("-n app get cluster pg -o jsonpath={.status.readyInstances}/{.status.phase}")
            == "3/Cluster in healthy state"
    })?;
    Ok((installed, env.clock.now().saturating_since(start)))
}

/// `helm pull`s the cert-manager chart once, so the timed installs do
/// not fetch it.
fn pull_chart(helm: &Path, state: &Path, version: &str) -> Result<std::path::PathBuf, String> {
    let tgz = state.join(format!("cert-manager-{version}.tgz"));
    if fs::read(&tgz).is_err() {
        let dir = state.to_string_lossy();
        let args = [
            "pull",
            "cert-manager",
            "--repo",
            "https://charts.jetstack.io",
            "--version",
            version,
            "--destination",
            &dir,
        ];
        let mut h = process::spawn_stderr_piped(helm, &args)
            .map_err(|e| format!("cannot start helm: {e}"))?;
        finish(&mut h, "helm pull")?;
    }
    Ok(tgz)
}

struct Kubectl<'a> {
    bin: &'a Path,
    kubeconfig: &'a str,
}

impl Kubectl<'_> {
    fn run(&self, args: &[&str]) -> Result<Output, String> {
        let mut all = vec!["--kubeconfig", self.kubeconfig];
        all.extend_from_slice(args);
        process::output(self.bin, &all).map_err(|e| format!("cannot start kubectl: {e}"))
    }

    fn ok(&self, args: &[&str]) -> Result<(), String> {
        let o = self.run(args)?;
        if o.status.success() {
            Ok(())
        } else {
            Err(format!(
                "kubectl {} failed ({}): {}",
                args.join(" "),
                o.status,
                String::from_utf8_lossy(&o.stderr)
            ))
        }
    }

    /// stdout of a space-separated `kubectl` command, empty on failure.
    fn get(&self, args: &str) -> String {
        let args: Vec<&str> = args.split(' ').collect();
        self.run(&args)
            .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_owned())
            .unwrap_or_default()
    }
}

fn wait(env: &Env, what: &str, mut done: impl FnMut() -> bool) -> Result<(), String> {
    let start = env.clock.now();
    while !done() {
        if env.clock.now().saturating_since(start) > READY_TIMEOUT {
            return Err(format!(
                "timed out after {READY_TIMEOUT:?} waiting for {what}"
            ));
        }
        process::sleep(Duration::from_millis(100));
    }
    Ok(())
}

fn ms(d: Duration) -> f64 {
    d.as_secs_f64() * 1e3
}

fn read(path: &Path) -> Result<String, String> {
    fs::read(path)
        .map(|b| String::from_utf8_lossy(&b).into_owned())
        .map_err(|e| format!("{}: {e}", path.display()))
}
