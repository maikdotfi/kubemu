//! Drives a running `kubemu up` through its CLI, as a test suite does:
//! fork a snapshot per test, apply a FaultSchedule, read the faults that
//! fired, take the fork down (ADR 0033, 0034, 0035). It calls only the
//! kubemu binary, never kubemu's other crates or its state directory: the
//! same calls as the Go package `helpers/kubemuhelper`.
//!
//! ```no_run
//! use kubemu_helper::{Kubemu, cluster_name};
//! # fn main() -> Result<(), kubemu_helper::Error> {
//! // Start `kubemu up` (stopped when `k` drops), or attach to one with
//! // `Kubemu::attach(binary, "6443", dir)`.
//! let k = Kubemu::up("kubemu".as_ref(), "/tmp/kubemu-test".as_ref(), &["--executor", "sim"])?;
//! k.save("base", &k.started().unwrap().name)?;
//!
//! let name = cluster_name("Lists fail while the API answers 503");
//! let fork = k.fork("base", &name)?;
//! k.apply_faults(&name, r#"
//! apiVersion: kubemu.dev/v1alpha1
//! kind: FaultSchedule
//! seed: 7
//! generators:
//!   - {fault: api-error, status: 503, target: {verbs: [list], resources: [configmaps]}}
//! "#)?;
//! // ... run the test against fork.kubeconfig ...
//! let (faults, _jsonl) = k.faults(&name)?;
//! assert!(faults.iter().all(|f| f.point == "api"));
//! k.down(&name)?;
//! # Ok(())
//! # }
//! ```
//!
//! `kubemu report --junit` then joins each test case with the cluster
//! named [`cluster_name`] of it.

use std::fmt;
use std::io::BufRead;
use std::path::{Path, PathBuf};
use std::process::Child;

use kubemu_env_real::process;

/// A failed kubemu call: what was run and what it said.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Error(pub String);

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Error {}

/// A cluster: its name, kubeconfig and ingress address.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cluster {
    pub name: String,
    pub kubeconfig: PathBuf,
    /// `host:port` of its built-in ingress, if it has one.
    pub ingress: Option<String>,
}

/// One line of a cluster's fault log (`faults.jsonl`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fault {
    pub point: String,
    pub target: String,
    pub n: u64,
    pub fault: String,
    pub source: String,
    pub offset_ms: u64,
}

/// A running `kubemu up`, reached through the kubemu binary.
#[derive(Debug)]
pub struct Kubemu {
    binary: PathBuf,
    host: Option<String>,
    server_port: String,
    dir: PathBuf,
    up: Option<(Child, Cluster)>,
}

/// The cluster a test case's name joins in `kubemu report`: lowercased,
/// every run of characters other than a-z and 0-9 one `-`.
pub fn cluster_name(test_case: &str) -> String {
    let mut out = String::new();
    let mut dash = false;
    for c in test_case.chars().flat_map(char::to_lowercase) {
        if c.is_ascii_lowercase() || c.is_ascii_digit() {
            if dash && !out.is_empty() {
                out.push('-');
            }
            dash = false;
            out.push(c);
        } else {
            dash = true;
        }
    }
    out
}

impl Kubemu {
    /// Attaches to a `kubemu up` already serving on `server_port` (its
    /// `--port`) on 127.0.0.1. `dir` must exist; it holds the kubeconfigs
    /// the helper writes.
    pub fn attach(binary: &Path, server_port: &str, dir: &Path) -> Self {
        Self {
            binary: binary.into(),
            host: None,
            server_port: server_port.into(),
            dir: dir.into(),
            up: None,
        }
    }

    /// Reaches `kubemu up` on `host` (its `--host`) instead of 127.0.0.1.
    pub fn with_host(mut self, host: &str) -> Self {
        self.host = Some(host.into());
        self
    }

    /// Starts `kubemu up --port 0 args...` and waits until it serves; it
    /// stops (as on Ctrl-C) when the returned value drops. Its kubeconfig
    /// goes to `dir/up.kubeconfig`. `dir` must exist.
    pub fn up(binary: &Path, dir: &Path, args: &[&str]) -> Result<Self, Error> {
        let kubeconfig = dir.join("up.kubeconfig");
        let kc = kubeconfig.to_string_lossy();
        let mut all = vec!["up", "--port", "0", "--kubeconfig", &kc];
        all.extend_from_slice(args);
        let mut child = process::spawn_stderr_piped(binary, &all)
            .map_err(|e| Error(format!("cannot start {}: {e}", binary.display())))?;
        let mut stderr = std::io::BufReader::new(child.stderr.take().expect("stderr is piped"));
        let (mut name, mut port, mut ingress, mut seen) = (None, None, None, String::new());
        loop {
            let mut line = String::new();
            if stderr.read_line(&mut line).unwrap_or(0) == 0 {
                let _ = child.kill();
                let _ = child.wait();
                return Err(Error(format!("kubemu up exited:\n{seen}")));
            }
            seen.push_str(&line);
            // kubemu: cluster "NAME" ready, serving on https://HOST:PORT (...)
            if let Some(rest) = line.strip_prefix("kubemu: cluster \"")
                && let Some((n, rest)) = rest.split_once("\" ready, serving on https://")
            {
                name = Some(n.to_owned());
                let addr = rest.split_whitespace().next().unwrap_or_default();
                port = addr.rsplit_once(':').map(|(_, p)| p.to_owned());
            }
            if let Some(rest) = line.strip_prefix("kubemu: ingress on ") {
                ingress = rest.split_whitespace().next().map(str::to_owned);
            }
            // The last line `kubemu up` prints before it serves.
            if line.starts_with("kubemu: pod streams:") {
                break;
            }
        }
        process::discard(stderr);
        let (Some(name), Some(port)) = (name, port) else {
            let _ = process::interrupt(&child);
            let _ = child.wait();
            return Err(Error(format!(
                "kubemu up did not say where it serves:\n{seen}"
            )));
        };
        let mut k = Self::attach(binary, &port, dir);
        k.up = Some((
            child,
            Cluster {
                name,
                kubeconfig,
                ingress,
            },
        ));
        Ok(k)
    }

    /// The cluster [`Kubemu::up`] started; `None` when attached.
    pub fn started(&self) -> Option<&Cluster> {
        self.up.as_ref().map(|(_, c)| c)
    }

    /// The control port: `kubemu up`'s `--port`.
    pub fn server_port(&self) -> &str {
        &self.server_port
    }

    fn args<'a>(&'a self, args: &[&'a str]) -> Vec<&'a str> {
        let mut all = args.to_vec();
        if let Some(h) = &self.host {
            all.extend(["--host", h]);
        }
        all.extend(["--server-port", &self.server_port]);
        all
    }

    fn check(
        args: &[&str],
        out: std::io::Result<std::process::Output>,
    ) -> Result<(String, String), Error> {
        let out = out.map_err(|e| Error(format!("kubemu {}: {e}", args.join(" "))))?;
        let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
        let stderr = String::from_utf8_lossy(&out.stderr).into_owned();
        if !out.status.success() {
            return Err(Error(format!(
                "kubemu {}: {}: {}",
                args.join(" "),
                out.status,
                stderr.trim()
            )));
        }
        Ok((stdout, stderr))
    }

    /// Runs `kubemu args...` against the server: its stdout and stderr, or
    /// an error with its stderr.
    pub fn run(&self, args: &[&str]) -> Result<(String, String), Error> {
        Self::check(args, process::output(&self.binary, &self.args(args)))
    }

    /// Saves cluster `cluster` as snapshot `name`.
    pub fn save(&self, name: &str, cluster: &str) -> Result<(), Error> {
        self.run(&["snapshot", "save", name, "--cluster", cluster])
            .map(drop)
    }

    /// Starts cluster `to` from snapshot `snapshot` and waits until the
    /// pods Ready in the snapshot are Ready again.
    pub fn fork(&self, snapshot: &str, to: &str) -> Result<Cluster, Error> {
        let kubeconfig = self.dir.join(format!("{to}.kubeconfig"));
        let kc = kubeconfig.to_string_lossy();
        let (_, stderr) = self.run(&[
            "snapshot",
            "fork",
            snapshot,
            "--to",
            to,
            "--wait",
            "--kubeconfig",
            &kc,
        ])?;
        let ingress = stderr
            .split_once("ingress on ")
            .and_then(|(_, r)| r.split(|c: char| c.is_whitespace()).next())
            .map(str::to_owned);
        Ok(Cluster {
            name: to.into(),
            kubeconfig: kubeconfig.clone(),
            ingress,
        })
    }

    /// Stops a fork; its faults stay in `kubemu report`.
    pub fn down(&self, cluster: &str) -> Result<(), Error> {
        self.run(&["down", "--cluster", cluster]).map(drop)
    }

    /// Replaces the cluster's FaultSchedule with `schedule` (YAML or
    /// JSON), restarting its windows.
    pub fn apply_faults(&self, cluster: &str, schedule: &str) -> Result<(), Error> {
        let args = ["faults", "apply", "-f", "-", "--cluster", cluster];
        let out = process::output_with_stdin(&self.binary, &self.args(&args), schedule.as_bytes());
        Self::check(&args, out).map(drop)
    }

    /// Removes the cluster's FaultSchedule.
    pub fn clear_faults(&self, cluster: &str) -> Result<(), Error> {
        self.run(&["faults", "clear", "--cluster", cluster])
            .map(drop)
    }

    /// Every fault fired in the cluster, in order, and the raw
    /// `faults.jsonl` text for `kubemu replay` and `kubemu faults diff`.
    pub fn faults(&self, cluster: &str) -> Result<(Vec<Fault>, String), Error> {
        let (out, _) = self.run(&["faults", "log", "--json", "--cluster", cluster])?;
        let faults = out
            .lines()
            .filter(|l| !l.trim().is_empty())
            .map(parse_fault)
            .collect::<Result<_, _>>()?;
        Ok((faults, out))
    }
}

fn parse_fault(line: &str) -> Result<Fault, Error> {
    let bad = || Error(format!("fault log line {line:?}"));
    let v: serde_json::Value = serde_json::from_str(line).map_err(|_| bad())?;
    let s = |k: &str| v[k].as_str().map(str::to_owned).ok_or_else(bad);
    let u = |k: &str| v[k].as_u64().ok_or_else(bad);
    Ok(Fault {
        point: s("point")?,
        target: s("target")?,
        n: u("n")?,
        fault: s("fault")?,
        source: s("source")?,
        offset_ms: u("offsetMs")?,
    })
}

impl Drop for Kubemu {
    fn drop(&mut self) {
        if let Some((child, _)) = &mut self.up {
            if process::interrupt(child).is_err() {
                let _ = child.kill();
            }
            let _ = child.wait();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // The names `kubemu report` joins test cases by (kubemu-cli's report.rs, slug).
    #[test]
    fn cluster_names_join_the_report() {
        for (input, want) in [
            (
                "Database unavailable (issue #7)",
                "database-unavailable-issue-7",
            ),
            ("  Flaky  ingress!", "flaky-ingress"),
            ("Ünïcode name", "n-code-name"),
        ] {
            assert_eq!(cluster_name(input), want, "{input:?}");
        }
    }
}
