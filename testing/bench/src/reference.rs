//! The reference app's budgets (PLAN.md §4.4), under
//! `kubemu up --executor real`, so as root:
//!
//! - `ref_install_ready_ms`: from spawning `helm install` of
//!   `testing/corpus/reference-app` until `GET /info` through the ingress
//!   answers 200, which PostgREST does only once it has read the database;
//!   with a warm image cache (one install and uninstall first).
//! - `ref_kubemu_rss_mib`: `kubemu up`'s RSS with the app running.
//! - `ref_cold_pull_ms`: `kubemu image pull` of the app's images (its
//!   `values.yaml`'s `image:`s) into an empty store, first; tracked.
//! - `ten_clusters_*`: ten `kubemu up`s, each with its own CIDRs and the
//!   app installed at once; how long until all ten answer, then the host
//!   memory in use (`MemTotal - MemAvailable`) above what it used before
//!   they started, and the host's busy CPU over a steady window; every app must
//!   still answer afterwards and the kernel must have killed nothing for
//!   lack of memory (`oom_kill` in `/proc/vmstat`). Host-wide, because
//!   that is what "fits a 4 vCPU / 8 GB runner" asks, and because pods'
//!   cgroups have no controllers enabled on every host.

use std::io::{BufRead, BufReader};
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStderr};
use std::time::Duration;

use kubemu_env::Env;
use kubemu_env_real::{fs, net, process};

use crate::Metric;

const MIB: f64 = 1024.0 * 1024.0;
const CLUSTERS: usize = 10;
/// How long the ten clusters run before and while they are measured.
const STEADY: Duration = Duration::from_secs(10);
const READY_TIMEOUT: Duration = Duration::from_secs(300);

pub struct Tools<'a> {
    pub kubemu: &'a Path,
    pub helm: &'a Path,
    pub chart: &'a Path,
    pub state: &'a Path,
}

/// One `kubemu up --executor real`, stopped (SIGKILL; the zygote cleans
/// up after it) when dropped.
pub(crate) struct Cluster {
    pub(crate) child: Child,
    /// Held: a closed pipe would fail kubemu's later writes.
    _stderr: BufReader<ChildStderr>,
    pub(crate) kubeconfig: String,
    ingress: SocketAddr,
}

impl Drop for Cluster {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl Cluster {
    pub(crate) fn start(kubemu: &Path, state: &Path, n: usize) -> Result<Self, String> {
        let name = format!("bench{n}");
        // Not the defaults: `mise run ci` runs this beside the real-pod and
        // reference-app checks, and kubemu refuses CIDRs already in use.
        let kubeconfig = state.join(format!("{name}.kubeconfig"));
        let state = state.to_string_lossy();
        let (pods, services) = (
            format!("10.{}.0.0/16", 100 + n),
            format!("10.{}.0.0/16", 120 + n),
        );
        let kc = kubeconfig.to_string_lossy();
        let args = [
            "up",
            "--executor",
            "real",
            "--state-dir",
            &state,
            "--port",
            "0",
            "--ingress-port",
            "0",
            "--cluster",
            &name,
            "--pod-cidr",
            &pods,
            "--service-cidr",
            &services,
            "--kubeconfig",
            &kc,
        ];
        let mut child = process::spawn_stderr_piped(kubemu, &args)
            .map_err(|e| format!("cannot start {}: {e}", kubemu.display()))?;
        let mut stderr = BufReader::new(child.stderr.take().ok_or("no stderr pipe")?);
        let mut ingress = None;
        let mut seen = String::new();
        while ingress.is_none() {
            let mut line = String::new();
            if stderr.read_line(&mut line).map_err(|e| e.to_string())? == 0 {
                let _ = child.kill();
                return Err(format!("kubemu up exited:\n{seen}"));
            }
            seen.push_str(&line);
            if let Some(rest) = line.strip_prefix("kubemu: ingress on ") {
                let addr = rest.split_whitespace().next().unwrap_or_default();
                ingress = Some(
                    addr.parse()
                        .map_err(|_| format!("bad address in {line:?}"))?,
                );
            }
        }
        Ok(Self {
            child,
            _stderr: stderr,
            kubeconfig: kc.into_owned(),
            ingress: ingress.expect("set above"),
        })
    }

    /// Starts `helm install` of the chart as `release`; host-less Ingress,
    /// so the bench's requests need no `Host` header.
    fn install(&self, t: &Tools, release: &str) -> Result<Child, String> {
        let chart = t.chart.to_string_lossy();
        let args = [
            "install",
            release,
            &chart,
            "--kubeconfig",
            &self.kubeconfig,
            "--set",
            "ingress.host=",
        ];
        process::spawn_stderr_piped(t.helm, &args).map_err(|e| format!("cannot start helm: {e}"))
    }

    fn uninstall(&self, t: &Tools, release: &str) -> Result<(), String> {
        let args = [
            "uninstall",
            release,
            "--kubeconfig",
            &self.kubeconfig,
            "--wait",
        ];
        let mut helm = process::spawn_stderr_piped(t.helm, &args)
            .map_err(|e| format!("cannot start helm: {e}"))?;
        finish(&mut helm, "helm uninstall")
    }

    fn serving(&self) -> bool {
        matches!(net::http_get_status(self.ingress, "/info"), Ok(200))
    }
}

pub(crate) fn finish(child: &mut Child, what: &str) -> Result<(), String> {
    let status = child.wait().map_err(|e| e.to_string())?;
    if status.success() {
        Ok(())
    } else {
        let mut err = String::new();
        if let Some(s) = child.stderr.as_mut() {
            let _ = std::io::Read::read_to_string(s, &mut err);
        }
        Err(format!("{what} failed ({status}): {err}"))
    }
}

/// Polls until every cluster serves the app; returns how long it took.
fn wait_serving(env: &Env, clusters: &[&Cluster]) -> Result<Duration, String> {
    let start = env.clock.now();
    loop {
        if clusters.iter().all(|c| c.serving()) {
            return Ok(env.clock.now().saturating_since(start));
        }
        if env.clock.now().saturating_since(start) > READY_TIMEOUT {
            return Err(format!(
                "the reference app did not answer through the ingress within {READY_TIMEOUT:?}"
            ));
        }
        process::sleep(Duration::from_millis(10));
    }
}

pub fn measure(env: &Env, t: &Tools, runs: usize) -> Result<Vec<Metric>, String> {
    if !process::is_root() {
        return Err("--reference needs root (`kubemu up --executor real`, ADR 0004)".into());
    }
    fs::create_dir_all(t.state).map_err(|e| e.to_string())?;
    let ms = |d: Duration| d.as_secs_f64() * 1e3;
    let cold_pull = cold_pull(env, t)?;

    // One cluster: install to ready, warm, `runs` times.
    let c = Cluster::start(t.kubemu, t.state, 0)?;
    let mut ready = Vec::new();
    for i in 0..=runs {
        let release = format!("r{i}");
        let start = env.clock.now();
        let mut helm = c.install(t, &release)?;
        let waited = wait_serving(env, &[&c]);
        finish(&mut helm, "helm install")?;
        let took = env.clock.now().saturating_since(start);
        waited?;
        // The first run pulls the images.
        if i > 0 {
            ready.push(ms(took));
        }
        if i < runs {
            c.uninstall(t, &release)?;
        }
    }
    process::sleep(Duration::from_secs(2));
    let rss = process::rss_bytes(c.child.id()).map_err(|e| e.to_string())? as f64 / MIB;
    drop(c);
    process::sleep(Duration::from_secs(2));

    // Ten clusters, the app installed in all of them at once.
    let (mem0, oom0) = (mem_used()?, oom_kills()?);
    let clusters = (0..CLUSTERS)
        .map(|n| Cluster::start(t.kubemu, t.state, n))
        .collect::<Result<Vec<_>, _>>()?;
    let mut helms = clusters
        .iter()
        .map(|c| c.install(t, "ref"))
        .collect::<Result<Vec<_>, _>>()?;
    let refs: Vec<&Cluster> = clusters.iter().collect();
    let waited = wait_serving(env, &refs);
    for h in &mut helms {
        finish(h, "helm install")?;
    }
    let all_ready = waited?;
    process::sleep(STEADY);
    let busy_start = cpu_ticks()?;
    process::sleep(STEADY);
    let busy_end = cpu_ticks()?;
    let mem = mem_used()? - mem0;
    let cores = busy_end.cores_since(&busy_start);
    let still = clusters.iter().filter(|c| c.serving()).count();
    let ooms = oom_kills()? - oom0;
    drop(clusters);
    if still != CLUSTERS {
        return Err(format!(
            "only {still} of {CLUSTERS} clusters still serve the app after {STEADY:?}"
        ));
    }
    if ooms > 0 {
        return Err(format!("the kernel OOM-killed {ooms} processes"));
    }

    Ok(vec![
        Metric::new(
            "ref_install_ready_ms",
            "ms",
            Some(10_000.0),
            crate::median(ready),
        ),
        Metric::new("ref_kubemu_rss_mib", "MiB", None, rss),
        Metric::new("ref_cold_pull_ms", "ms", None, ms(cold_pull)),
        Metric::new("ten_clusters_ready_ms", "ms", None, ms(all_ready)),
        Metric::new(
            "ten_clusters_mem_mib",
            "MiB",
            Some(8192.0),
            mem as f64 / MIB,
        ),
        Metric::new("ten_clusters_cpu_cores", "cores", Some(4.0), cores),
    ])
}

/// How long `kubemu image pull` of the chart's images takes into an empty
/// store next to the benchmark's (issue #64). Once: the registry's and the
/// network's speed vary more between runs than a median would hide.
fn cold_pull(env: &Env, t: &Tools) -> Result<Duration, String> {
    let values = read(&t.chart.join("values.yaml").to_string_lossy())?;
    let images: Vec<&str> = values
        .lines()
        .filter_map(|l| l.trim().strip_prefix("image: "))
        .collect();
    let dir = t.state.join("cold-pull");
    let dir_arg = dir.to_string_lossy();
    let mut args = vec!["image", "pull", "--state-dir", &dir_arg];
    args.extend(&images);
    let _ = fs::remove_dir_all(&dir);
    let start = env.clock.now();
    let out = process::output(t.kubemu, &args).map_err(|e| format!("kubemu image pull: {e}"))?;
    let took = env.clock.now().saturating_since(start);
    let _ = fs::remove_dir_all(&dir);
    if !out.status.success() {
        return Err(format!(
            "kubemu image pull {}: {}",
            images.join(" "),
            String::from_utf8_lossy(&out.stderr)
        ));
    }
    Ok(took)
}

/// `MemTotal - MemAvailable` in bytes.
pub(crate) fn mem_used() -> Result<u64, String> {
    let info = read("/proc/meminfo")?;
    let kb = |key: &str| {
        info.lines()
            .find_map(|l| l.strip_prefix(key))
            .and_then(|v| v.trim().strip_suffix("kB"))
            .and_then(|v| v.trim().parse::<u64>().ok())
            .ok_or_else(|| format!("no {key} in /proc/meminfo"))
    };
    Ok((kb("MemTotal:")? - kb("MemAvailable:")?) * 1024)
}

fn oom_kills() -> Result<u64, String> {
    read("/proc/vmstat")?
        .lines()
        .find_map(|l| l.strip_prefix("oom_kill "))
        .and_then(|v| v.trim().parse().ok())
        .ok_or_else(|| "no oom_kill in /proc/vmstat".into())
}

/// The host's CPU time from `/proc/stat`, in ticks.
struct CpuTicks {
    busy: u64,
    total: u64,
    cpus: usize,
}

impl CpuTicks {
    /// Cores kept busy on average since `earlier`.
    fn cores_since(&self, earlier: &CpuTicks) -> f64 {
        let total = self.total.saturating_sub(earlier.total).max(1) as f64;
        let busy = self.busy.saturating_sub(earlier.busy) as f64;
        busy / total * self.cpus as f64
    }
}

fn cpu_ticks() -> Result<CpuTicks, String> {
    let stat = read("/proc/stat")?;
    let mut lines = stat.lines();
    let all: Vec<u64> = lines
        .next()
        .and_then(|l| l.strip_prefix("cpu "))
        .ok_or("no cpu line in /proc/stat")?
        .split_whitespace()
        .filter_map(|v| v.parse().ok())
        .collect();
    // user nice system idle iowait irq softirq steal (guest is in user).
    let total: u64 = all.iter().take(8).sum();
    let idle = all.get(3).copied().unwrap_or(0) + all.get(4).copied().unwrap_or(0);
    let cpus = lines
        .filter(|l| l.starts_with("cpu") && l.as_bytes().get(3).is_some_and(u8::is_ascii_digit))
        .count();
    Ok(CpuTicks {
        busy: total - idle,
        total,
        cpus,
    })
}

fn read(path: &str) -> Result<String, String> {
    fs::read(&PathBuf::from(path))
        .map(|b| String::from_utf8_lossy(&b).into_owned())
        .map_err(|e| format!("{path}: {e}"))
}
