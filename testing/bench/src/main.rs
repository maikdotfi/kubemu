//! `kubemu-bench --kubemu PATH [--runs N] [--record]
//!   [--reference CHART --helm PATH --state-dir DIR]
//!   [--corpus CASE --kubectl PATH [--helm PATH] [--manifest FILE] --state-dir DIR]`
//!
//! Measures the resource and latency budgets of PLAN.md §4.4 and compares
//! them with the budgets and with `baseline.json`. Without `--reference`,
//! those of an empty cluster:
//!
//! - empty-cluster-ready: from spawning `kubemu up` to its default
//!   ServiceAccount answering 200 over HTTP (the cluster settles its
//!   controllers before serving);
//! - idle RSS of `kubemu up`, a few seconds after ready;
//! - scenario fork (ADR 0033): `kubemu snapshot fork` of a snapshot of a
//!   cluster with about 10k objects, through the control endpoint, until
//!   the fork serves ([`snapshot_fork_times`]);
//! - store fork: `Api::fork_cluster` of a settled empty cluster and of one
//!   with 10k ConfigMaps, in process.
//!
//! With `--reference`, as root, those of the reference app ([`reference`]);
//! with `--corpus`, those of an operator corpus case ([`corpus`]).
//!
//! Exits 1 when a metric is over budget. Idle RSS more than
//! [`MAX_RSS_GROWTH`] over the baseline is reported, not gated: the
//! baseline comes from another machine, and shared CI runners differ by
//! more than that between runs (issue #34). Gating against a baseline
//! waits for the self-hosted runners (ADR 0008). `--record` prints a new
//! `baseline.json`.

use std::io::{BufRead, BufReader};
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::process::{ChildStderr, ExitCode};
use std::time::Duration;

use kubemu_api::{Api, HttpRequest};
use kubemu_env::Env;
use kubemu_env_real::{net, process};
use serde_json::{Value, json};

mod corpus;
mod reference;

const USAGE: &str = "usage: kubemu-bench --kubemu PATH [--runs N] [--record] [--reference CHART --helm PATH --state-dir DIR] [--corpus CASE --kubectl PATH [--helm PATH] [--manifest FILE] --state-dir DIR]";
const BASELINE: &str = include_str!("../baseline.json");
/// How long `kubemu up` sits idle before its RSS is read.
const IDLE: Duration = Duration::from_secs(2);
const MAX_RSS_GROWTH: f64 = 1.25;
const FORKS: usize = 50;
/// The snapshot `snapshot_fork_ms` forks, shaped like the reference app
/// that ADR 0033's BDD suites fork (an app and its database, one pod
/// each, with Services), plus ConfigMaps: about 10k objects in all.
const SCENARIO_DEPLOYMENTS: [&str; 2] = ["app", "db"];
const SCENARIO_CONFIGMAPS: usize = 10_000;
/// Forks timed end to end; the median counts.
const SCENARIO_FORKS: usize = 11;
const MIB: f64 = 1024.0 * 1024.0;

#[derive(Debug)]
struct Metric {
    name: &'static str,
    unit: &'static str,
    /// PLAN.md §4.4; `None`: tracked only.
    budget: Option<f64>,
    /// Median over the runs.
    value: f64,
}

impl Metric {
    fn new(name: &'static str, unit: &'static str, budget: Option<f64>, value: f64) -> Self {
        Self {
            name,
            unit,
            budget,
            value,
        }
    }
}

fn main() -> ExitCode {
    let mut kubemu = None;
    let mut runs = 5usize;
    let mut record = false;
    let (mut chart, mut helm, mut state) = (None, None, None);
    let (mut case, mut kubectl, mut manifest) = (None, None, None);
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--kubemu" => kubemu = args.next().map(PathBuf::from),
            "--runs" => match args.next().and_then(|n| n.parse().ok()).filter(|&n| n > 0) {
                Some(n) => runs = n,
                None => return usage("--runs needs a positive number"),
            },
            "--record" => record = true,
            "--reference" => chart = args.next().map(PathBuf::from),
            "--helm" => helm = args.next().map(PathBuf::from),
            "--state-dir" => state = args.next().map(PathBuf::from),
            "--corpus" => case = args.next().map(PathBuf::from),
            "--kubectl" => kubectl = args.next().map(PathBuf::from),
            "--manifest" => manifest = args.next().map(PathBuf::from),
            other => return usage(&format!("unknown argument {other:?}")),
        }
    }
    let Some(kubemu) = kubemu else {
        return usage("--kubemu is required");
    };

    let (env, _) = kubemu_env_real::real_env(Some(1));
    let metrics = match (chart, helm, state) {
        (None, helm, Some(state)) if case.is_some() => {
            let (Some(case), Some(kubectl)) = (case, kubectl) else {
                return usage("--corpus needs --kubectl");
            };
            let tools = corpus::Tools {
                kubemu: &kubemu,
                kubectl: &kubectl,
                helm: helm.as_deref(),
                case: &case,
                manifest: manifest.as_deref(),
                state: &state,
            };
            corpus::measure(&env, &tools, runs)
        }
        (None, None, None) => empty_cluster(&env, &kubemu, runs),
        (Some(chart), Some(helm), Some(state)) => {
            let tools = reference::Tools {
                kubemu: &kubemu,
                helm: &helm,
                chart: &chart,
                state: &state,
            };
            reference::measure(&env, &tools, runs)
        }
        _ => return usage("--reference needs --helm and --state-dir"),
    };
    let metrics = match metrics {
        Ok(m) => m,
        Err(e) => return fail(&e),
    };
    report(&metrics, runs, record)
}

fn empty_cluster(env: &Env, kubemu: &Path, runs: usize) -> Result<Vec<Metric>, String> {
    let ms = |d: Duration| d.as_secs_f64() * 1e3;
    let mut ready = Vec::new();
    let mut rss = Vec::new();
    for _ in 0..runs {
        let start = env.clock.now();
        let mut child = process::spawn_stderr_piped(
            kubemu,
            &[
                "up",
                "--executor",
                "sim",
                "--port",
                "0",
                "--cluster",
                "bench",
            ],
        )
        .map_err(|e| format!("cannot start {}: {e}", kubemu.display()))?;
        // Held until the kill: a closed pipe would fail kubemu's later writes.
        let mut stderr = child.stderr.take().map(BufReader::new);
        let measured = wait_ready(stderr.as_mut()).map(|_| {
            let r = ms(env.clock.now().saturating_since(start));
            process::sleep(IDLE);
            (r, process::rss_bytes(child.id()))
        });
        let _ = child.kill();
        let _ = child.wait();
        drop(stderr);
        match measured {
            Ok((r, Ok(bytes))) => {
                ready.push(r);
                rss.push(bytes as f64 / MIB);
            }
            Ok((_, Err(e))) => return Err(format!("cannot read RSS: {e}")),
            Err(e) => return Err(e),
        }
    }
    let fork_us = |objects| {
        let times = fork_times(objects);
        median(times.into_iter().map(|d| d.as_secs_f64() * 1e6).collect())
    };
    let fork = snapshot_fork_times(env, kubemu)?;
    Ok(vec![
        Metric::new("idle_rss_mib", "MiB", Some(20.0), median(rss)),
        Metric::new("empty_cluster_ready_ms", "ms", Some(100.0), median(ready)),
        Metric::new("snapshot_fork_ms", "ms", Some(50.0), median(fork)),
        Metric::new("fork_empty_us", "us", Some(50_000.0), fork_us(0)),
        Metric::new("fork_10k_objects_us", "us", Some(50_000.0), fork_us(10_000)),
    ])
}

fn report(metrics: &[Metric], runs: usize, record: bool) -> ExitCode {
    if record {
        let m: serde_json::Map<String, Value> = metrics
            .iter()
            .map(|m| (m.name.to_owned(), json!((m.value * 1e3).round() / 1e3)))
            .collect();
        let out = json!({ "runs": runs, "metrics": m });
        println!(
            "{}",
            serde_json::to_string_pretty(&out).expect("JSON serializes")
        );
        return ExitCode::SUCCESS;
    }

    let baseline: Value = serde_json::from_str(BASELINE).expect("baseline.json is JSON");
    let mut ok = true;
    println!(
        "{:<24} {:>10} {:>10} {:>10}  result",
        "metric", "value", "budget", "baseline"
    );
    for m in metrics {
        let base = baseline["metrics"][m.name].as_f64();
        let mut verdict = if m.budget.is_some() { "ok" } else { "tracked" };
        if m.budget.is_some_and(|b| m.value > b) {
            verdict = "OVER BUDGET";
        } else if m.name == "idle_rss_mib" && base.is_some_and(|b| m.value > b * MAX_RSS_GROWTH) {
            verdict = "ok (above baseline)";
        }
        ok &= verdict != "OVER BUDGET";
        println!(
            "{:<24} {:>10.3} {:>10} {:>10}  {verdict}",
            m.name,
            m.value,
            m.budget.map_or("-".into(), |b| format!("{b} {}", m.unit)),
            base.map_or("-".into(), |b| format!("{b:.3}")),
        );
    }
    if ok {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

/// Reads `kubemu up`'s stderr up to its address, then probes the default
/// ServiceAccount until it answers 200.
fn wait_ready(stderr: Option<&mut BufReader<ChildStderr>>) -> Result<SocketAddr, String> {
    let stderr = stderr.ok_or("no stderr pipe")?;
    let addr: SocketAddr = loop {
        let mut line = String::new();
        if stderr.read_line(&mut line).map_err(|e| e.to_string())? == 0 {
            return Err("kubemu up exited before serving".into());
        }
        if let Some(url) = line.split("serving on https://").nth(1) {
            let addr = url.split_whitespace().next().unwrap_or_default();
            break addr
                .parse()
                .map_err(|_| format!("bad address in {line:?}"))?;
        }
    };
    for _ in 0..5000 {
        match net::http_get_status(addr, "/api/v1/namespaces/default/serviceaccounts/default") {
            Ok(200) => return Ok(addr),
            Ok(_) | Err(_) => process::sleep(Duration::from_millis(1)),
        }
    }
    Err("kubemu up never became ready".into())
}

/// `snapshot_fork_ms`, end to end through the control endpoint (ADR 0033):
/// one `kubemu up --executor sim` holding the [`SCENARIO_DEPLOYMENTS`]
/// with their Services and [`SCENARIO_CONFIGMAPS`] ConfigMaps, saved as a
/// snapshot once its pods are Ready; then [`SCENARIO_FORKS`] forks of it, each timed
/// from sending `POST /kubemu/v1alpha1/clusters` (what `kubemu snapshot
/// fork` sends) until the fork's API answers its first request, and each
/// stopped again before the next. Milliseconds per fork.
fn snapshot_fork_times(env: &Env, kubemu: &Path) -> Result<Vec<f64>, String> {
    let mut child = process::spawn_stderr_piped(
        kubemu,
        &[
            "up",
            "--executor",
            "sim",
            "--port",
            "0",
            "--cluster",
            "bench",
        ],
    )
    .map_err(|e| format!("cannot start {}: {e}", kubemu.display()))?;
    let mut stderr = child.stderr.take().map(BufReader::new);
    let result = wait_ready(stderr.as_mut()).and_then(|addr| fork_scenarios(env, addr));
    let _ = child.kill();
    let _ = child.wait();
    drop(stderr);
    result
}

fn fork_scenarios(env: &Env, addr: SocketAddr) -> Result<Vec<f64>, String> {
    let at = addr.to_string();
    let call = |method: &str, path: &str, body: Value| -> Result<Value, String> {
        let b = body.to_string();
        let (status, reply) =
            net::http_request(&at, method, path, (!body.is_null()).then_some(b.as_bytes()))
                .map_err(|e| format!("{method} {path}: {e}"))?;
        if !(200..300).contains(&status) {
            return Err(format!(
                "{method} {path}: {status} {}",
                String::from_utf8_lossy(&reply)
            ));
        }
        Ok(serde_json::from_slice(&reply).unwrap_or_default())
    };
    for name in SCENARIO_DEPLOYMENTS {
        let labels = json!({"app": name});
        call(
            "POST",
            "/apis/apps/v1/namespaces/default/deployments",
            json!({"apiVersion": "apps/v1", "kind": "Deployment",
                "metadata": {"name": name},
                "spec": {"replicas": 1, "selector": {"matchLabels": labels},
                    "template": {"metadata": {"labels": labels},
                        "spec": {"containers": [{"name": "app", "image": "app:1",
                            "ports": [{"containerPort": 8080}]}]}}}}),
        )?;
        call(
            "POST",
            "/api/v1/namespaces/default/services",
            json!({"apiVersion": "v1", "kind": "Service",
                "metadata": {"name": name},
                "spec": {"selector": labels, "ports": [{"port": 80, "targetPort": 8080}]}}),
        )?;
    }
    for i in 0..SCENARIO_CONFIGMAPS {
        call(
            "POST",
            "/api/v1/namespaces/default/configmaps",
            json!({"apiVersion": "v1", "kind": "ConfigMap",
                "metadata": {"name": format!("cm-{i}")}, "data": {"k": "v"}}),
        )?;
    }
    // The base is saved once its pods are Ready, as a BDD suite's would be.
    let want = SCENARIO_DEPLOYMENTS.len();
    let start = env.clock.now();
    loop {
        let pods = call("GET", "/api/v1/namespaces/default/pods", Value::Null)?;
        let ready = pods["items"]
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
            .count();
        if ready >= want {
            break;
        }
        if env.clock.now().saturating_since(start) > Duration::from_secs(60) {
            return Err(format!("only {ready} of {want} pods Ready after 60 s"));
        }
        process::sleep(Duration::from_millis(50));
    }
    call(
        "POST",
        "/kubemu/v1alpha1/snapshots",
        json!({"name": "base", "cluster": "bench"}),
    )?;
    let mut times = Vec::new();
    for i in 0..SCENARIO_FORKS {
        let name = format!("s{i}");
        let t = env.clock.now();
        let v = call(
            "POST",
            "/kubemu/v1alpha1/clusters",
            json!({"name": name, "snapshot": "base"}),
        )?;
        let server: SocketAddr = v["server"]
            .as_str()
            .and_then(|s| s.trim_start_matches("https://").parse().ok())
            .ok_or_else(|| format!("no server in the fork's reply {v}"))?;
        let path = "/api/v1/namespaces/default/serviceaccounts/default";
        while net::http_get_status(server, path).ok() != Some(200) {
            if env.clock.now().saturating_since(t) > Duration::from_secs(10) {
                return Err(format!("fork {name} not serving after 10 s"));
            }
        }
        times.push(env.clock.now().saturating_since(t).as_secs_f64() * 1e3);
        call(
            "DELETE",
            &format!("/kubemu/v1alpha1/clusters/{name}"),
            Value::Null,
        )?;
    }
    Ok(times)
}

/// Times [`FORKS`] forks of a settled cluster holding `objects` extra
/// ConfigMaps.
fn fork_times(objects: usize) -> Vec<Duration> {
    let (env, _) = kubemu_env_real::real_env(Some(1));
    let mut api = Api::new(env.clone());
    api.add_cluster("bench");
    let net = *api.network("bench").expect("added");
    let mut controllers = kubemu_controllers::standard(&env, "bench", net, "/kubemu-bench/volumes");
    controllers.push(Box::new(kubemu_scheduler::Scheduler::new(env.clone())));
    let mut manager = kubemu_controllers::Manager::new(controllers);
    manager.settle(&mut api, "bench", 100);
    for i in 0..objects {
        let body = json!({"apiVersion": "v1", "kind": "ConfigMap",
            "metadata": {"name": format!("cm-{i}")}, "data": {"k": "v"}});
        let req = HttpRequest::new("POST", "/api/v1/namespaces/default/configmaps").json(&body);
        assert_eq!(api.handle("bench", &req).status(), 201, "create cm-{i}");
    }
    (0..FORKS)
        .map(|i| {
            let t = env.clock.now();
            api.fork_cluster("bench", &format!("fork-{i}"))
                .expect("fork succeeds");
            env.clock.now().saturating_since(t)
        })
        .collect()
}

fn median(mut v: Vec<f64>) -> f64 {
    v.sort_by(f64::total_cmp);
    v[v.len() / 2]
}

fn usage(msg: &str) -> ExitCode {
    eprintln!("kubemu-bench: {msg}\n{USAGE}");
    ExitCode::from(2)
}

fn fail(msg: &str) -> ExitCode {
    eprintln!("kubemu-bench: {msg}");
    ExitCode::FAILURE
}
