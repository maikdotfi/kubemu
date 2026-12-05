//! The `FaultSchedule` object (ADR 0034), parsed and validated.
//!
//! ```yaml
//! apiVersion: kubemu.dev/v1alpha1
//! kind: FaultSchedule
//! seed: 42
//! generators:
//!   - fault: connection-reset
//!     target: {service: default/db, port: 5432}
//!     probability: 0.05
//!     afterBytes: [0, 4096]
//!     window: {after: 10s, for: 60s}
//! scripted:
//!   - {at: 30s, fault: pod-kill, target: {namespace: default, labelSelector: "app=postgres"}}
//! ```

use std::time::Duration;

use serde_json::Value;

use crate::Point;

pub const API_VERSION: &str = "kubemu.dev/v1alpha1";
pub const KIND: &str = "FaultSchedule";

/// A generator's time window, relative to when the schedule was applied.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Window {
    pub after: Duration,
    /// `None`: until the schedule is replaced or cleared.
    pub length: Option<Duration>,
}

impl Window {
    pub fn contains(&self, elapsed: Duration) -> bool {
        elapsed >= self.after && self.length.is_none_or(|l| elapsed < self.after + l)
    }
}

/// An inclusive range a parameter is drawn from per decision.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Range<T> {
    pub lo: T,
    pub hi: T,
}

/// Which bytes count towards a reset's `afterBytes`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    /// Both directions together.
    Any,
    /// Client to backend.
    Request,
    /// Backend to client.
    Response,
}

impl Direction {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Any => "any",
            Self::Request => "request",
            Self::Response => "response",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DnsAnswer {
    ServFail,
    NxDomain,
    /// No reply: the client times out.
    None,
    /// The normal answer, late.
    Delay,
}

/// What a generator injects.
#[derive(Clone, Debug, PartialEq)]
pub enum Kind {
    Refuse,
    Reset {
        after_bytes: Range<u64>,
        direction: Direction,
    },
    Latency {
        delay: Range<Duration>,
    },
    Stall,
    Dns {
        answer: DnsAnswer,
        delay: Range<Duration>,
    },
    ApiError {
        status: u16,
        retry_after: Option<u64>,
    },
    ApiTimeout {
        delay: Duration,
    },
    WatchDrop,
    WatchGone,
    WatchDelay {
        delay: Range<Duration>,
    },
}

/// Requests of the API server: every listed field must match; an empty
/// list matches everything.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ApiTarget {
    pub verbs: Vec<String>,
    /// Globs over `plural` or `plural/subresource`.
    pub resources: Vec<String>,
    pub namespaces: Vec<String>,
    /// Globs over object names.
    pub names: Vec<String>,
    /// A glob over the `User-Agent`; a request without one is `""`.
    pub user_agent: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Target {
    /// A Service port through the Service proxy: a glob over
    /// `namespace/name`, and the Service port (any if `None`).
    Service {
        name: String,
        port: Option<u16>,
    },
    /// Requests through the ingress proxy for a host (a glob).
    Host(String),
    /// DNS queries for a name (a glob, without the trailing dot).
    Dns(String),
    Api(ApiTarget),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Generator {
    pub kind: Kind,
    pub target: Target,
    pub probability: f64,
    pub window: Window,
}

impl Generator {
    pub fn point(&self) -> Point {
        match (&self.kind, &self.target) {
            (Kind::Dns { .. }, _) => Point::Dns,
            (Kind::ApiError { .. } | Kind::ApiTimeout { .. }, _) => Point::Api,
            (Kind::WatchDrop | Kind::WatchGone | Kind::WatchDelay { .. }, _) => Point::Watch,
            (_, Target::Host(_)) => Point::Ingress,
            _ => Point::Connection,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScriptedKind {
    PodKill,
    PodPause,
    NodeKill,
    NodePause,
}

/// Pods or nodes a scripted fault hits; absent fields match all.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PodTarget {
    pub namespace: Option<String>,
    /// A label selector in `kubectl -l` syntax, checked by the API.
    pub label_selector: Option<String>,
    /// A glob over pod names.
    pub name: Option<String>,
    pub node: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Scripted {
    pub at: Duration,
    pub kind: ScriptedKind,
    pub target: PodTarget,
    /// How long a pause lasts.
    pub length: Duration,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Spec {
    pub seed: u64,
    pub generators: Vec<Generator>,
    pub scripted: Vec<Scripted>,
}

/// Parses a duration: `250ms`, `10s`, `1.5s`, `2m`, `1h`, or a number
/// of seconds.
pub fn duration(v: &Value) -> Result<Duration, String> {
    if let Some(n) = v.as_f64() {
        return secs(n, v);
    }
    let s = v.as_str().ok_or_else(|| format!("{v} is not a duration"))?;
    let (num, mult) = if let Some(n) = s.strip_suffix("ms") {
        (n, 0.001)
    } else if let Some(n) = s.strip_suffix('s') {
        (n, 1.0)
    } else if let Some(n) = s.strip_suffix('m') {
        (n, 60.0)
    } else if let Some(n) = s.strip_suffix('h') {
        (n, 3600.0)
    } else {
        (s, 1.0)
    };
    let n: f64 = num
        .trim()
        .parse()
        .map_err(|_| format!("{s:?} is not a duration (like 250ms, 10s, 2m)"))?;
    secs(n * mult, v)
}

fn secs(n: f64, v: &Value) -> Result<Duration, String> {
    if !(0.0..=1e9).contains(&n) {
        return Err(format!("{v} is not a duration of zero or more"));
    }
    Ok(Duration::from_nanos((n * 1e9).round() as u64))
}

fn field<'a>(v: &'a Value, k: &str) -> Option<&'a Value> {
    v.get(k).filter(|x| !x.is_null())
}

fn string(v: &Value, k: &str, at: &str) -> Result<Option<String>, String> {
    match field(v, k) {
        None => Ok(None),
        Some(Value::String(s)) => Ok(Some(s.clone())),
        Some(x) => Err(format!("{at}.{k}: {x} is not a string")),
    }
}

fn strings(v: &Value, k: &str, at: &str) -> Result<Vec<String>, String> {
    match field(v, k) {
        None => Ok(Vec::new()),
        Some(Value::String(s)) => Ok(vec![s.clone()]),
        Some(Value::Array(a)) => a
            .iter()
            .map(|x| {
                x.as_str()
                    .map(str::to_owned)
                    .ok_or_else(|| format!("{at}.{k}: {x} is not a string"))
            })
            .collect(),
        Some(x) => Err(format!("{at}.{k}: {x} is not a list of strings")),
    }
}

fn dur(v: &Value, k: &str, at: &str, default: Duration) -> Result<Duration, String> {
    field(v, k).map_or(Ok(default), |x| {
        duration(x).map_err(|e| format!("{at}.{k}: {e}"))
    })
}

/// `x` or `[lo, hi]`.
fn range<T: Copy + PartialOrd>(
    v: &Value,
    k: &str,
    at: &str,
    default: T,
    one: impl Fn(&Value) -> Result<T, String>,
) -> Result<Range<T>, String> {
    let Some(x) = field(v, k) else {
        return Ok(Range {
            lo: default,
            hi: default,
        });
    };
    let err = |e: String| format!("{at}.{k}: {e}");
    let (lo, hi) = match x.as_array() {
        Some(a) if a.len() == 2 => (one(&a[0]).map_err(err)?, one(&a[1]).map_err(err)?),
        Some(_) => return Err(err("a range is [low, high]".into())),
        None => {
            let n = one(x).map_err(err)?;
            (n, n)
        }
    };
    if lo > hi {
        return Err(err("low is above high".into()));
    }
    Ok(Range { lo, hi })
}

fn known(v: &Value, at: &str, keys: &[&str]) -> Result<(), String> {
    let Some(m) = v.as_object() else {
        return Err(format!("{at}: {v} is not an object"));
    };
    match m.keys().find(|k| !keys.contains(&k.as_str())) {
        Some(k) => Err(format!(
            "{at}: unknown field {k:?} (known: {})",
            keys.join(", ")
        )),
        None => Ok(()),
    }
}

fn api_target(t: &Value, at: &str, watch: bool) -> Result<ApiTarget, String> {
    let keys: &[&str] = if watch {
        &["resources", "namespaces", "userAgent"]
    } else {
        &["verbs", "resources", "namespaces", "names", "userAgent"]
    };
    known(t, at, keys)?;
    Ok(ApiTarget {
        verbs: strings(t, "verbs", at)?,
        resources: strings(t, "resources", at)?,
        namespaces: strings(t, "namespaces", at)?,
        names: strings(t, "names", at)?,
        user_agent: string(t, "userAgent", at)?,
    })
}

fn generator(g: &Value, at: &str) -> Result<Generator, String> {
    let fault = string(g, "fault", at)?.ok_or_else(|| format!("{at}.fault is required"))?;
    let empty = Value::Object(Default::default());
    let t = field(g, "target").unwrap_or(&empty);
    let ta = format!("{at}.target");
    let probability = match field(g, "probability") {
        None => 1.0,
        Some(p) => p
            .as_f64()
            .filter(|p| (0.0..=1.0).contains(p))
            .ok_or_else(|| format!("{at}.probability: {p} is not between 0 and 1"))?,
    };
    let window = match field(g, "window") {
        None => Window::default(),
        Some(w) => {
            let wa = format!("{at}.window");
            known(w, &wa, &["after", "for"])?;
            Window {
                after: dur(w, "after", &wa, Duration::ZERO)?,
                length: field(w, "for")
                    .map(|x| duration(x).map_err(|e| format!("{wa}.for: {e}")))
                    .transpose()?,
            }
        }
    };
    let ms = |x: &Value| duration(x);
    let bytes = |x: &Value| x.as_u64().ok_or_else(|| format!("{x} is not a byte count"));
    let mut params: Vec<&str> = vec!["fault", "target", "probability", "window"];
    let connection_target = || -> Result<Target, String> {
        let has = |k| field(t, k).is_some();
        match (has("service"), has("host")) {
            (true, false) => {
                known(t, &ta, &["service", "port"])?;
                let name = string(t, "service", &ta)?.unwrap_or_default();
                if !name.contains('/') {
                    return Err(format!("{ta}.service: want namespace/name, got {name:?}"));
                }
                let port = field(t, "port")
                    .map(|p| {
                        p.as_u64()
                            .and_then(|p| u16::try_from(p).ok())
                            .filter(|&p| p > 0)
                            .ok_or_else(|| format!("{ta}.port: {p} is not a port"))
                    })
                    .transpose()?;
                Ok(Target::Service { name, port })
            }
            (false, true) => {
                known(t, &ta, &["host"])?;
                Ok(Target::Host(
                    string(t, "host", &ta)?.unwrap_or_default().to_lowercase(),
                ))
            }
            _ => Err(format!(
                "{ta}: give a service (namespace/name, with an optional port) or an ingress host"
            )),
        }
    };
    let (kind, target) = match fault.as_str() {
        "refuse" => (Kind::Refuse, connection_target()?),
        "stall" => (Kind::Stall, connection_target()?),
        "connection-reset" => {
            params.extend(["afterBytes", "direction"]);
            let direction = match string(g, "direction", at)?.as_deref() {
                None | Some("any") => Direction::Any,
                Some("request") => Direction::Request,
                Some("response") => Direction::Response,
                Some(d) => {
                    return Err(format!(
                        "{at}.direction: {d:?} is not any, request or response"
                    ));
                }
            };
            let after_bytes = range(g, "afterBytes", at, 0, bytes)?;
            (
                Kind::Reset {
                    after_bytes,
                    direction,
                },
                connection_target()?,
            )
        }
        "latency" => {
            params.push("delay");
            if field(g, "delay").is_none() {
                return Err(format!("{at}.delay is required"));
            }
            let delay = range(g, "delay", at, Duration::ZERO, ms)?;
            (Kind::Latency { delay }, connection_target()?)
        }
        "dns" => {
            params.extend(["answer", "delay"]);
            known(t, &ta, &["name"])?;
            let name = string(t, "name", &ta)?
                .unwrap_or_else(|| "*".into())
                .trim_end_matches('.')
                .to_lowercase();
            let answer = match string(g, "answer", at)?.as_deref() {
                Some("servfail") => DnsAnswer::ServFail,
                Some("nxdomain") => DnsAnswer::NxDomain,
                Some("none") => DnsAnswer::None,
                Some("delay") => DnsAnswer::Delay,
                a => {
                    return Err(format!(
                        "{at}.answer: {a:?} is not servfail, nxdomain, none or delay"
                    ));
                }
            };
            let delay = range(g, "delay", at, Duration::ZERO, ms)?;
            if answer == DnsAnswer::Delay && field(g, "delay").is_none() {
                return Err(format!("{at}.delay is required for answer: delay"));
            }
            (Kind::Dns { answer, delay }, Target::Dns(name))
        }
        "api-error" => {
            params.extend(["status", "retryAfter"]);
            let status = field(g, "status")
                .and_then(Value::as_u64)
                .and_then(|s| u16::try_from(s).ok())
                .filter(|s| matches!(s, 409 | 429 | 500 | 503))
                .ok_or_else(|| format!("{at}.status: want 409, 429, 500 or 503"))?;
            let retry_after = match field(g, "retryAfter") {
                Some(r) => Some(
                    r.as_u64()
                        .ok_or_else(|| format!("{at}.retryAfter: {r} is not seconds"))?,
                ),
                None if status == 429 => Some(1),
                None => None,
            };
            (
                Kind::ApiError {
                    status,
                    retry_after,
                },
                Target::Api(api_target(t, &ta, false)?),
            )
        }
        "api-timeout" => {
            params.push("delay");
            (
                Kind::ApiTimeout {
                    delay: dur(g, "delay", at, Duration::from_secs(60))?,
                },
                Target::Api(api_target(t, &ta, false)?),
            )
        }
        "watch-drop" => (Kind::WatchDrop, Target::Api(api_target(t, &ta, true)?)),
        "watch-gone" => (Kind::WatchGone, Target::Api(api_target(t, &ta, true)?)),
        "watch-delay" => {
            params.push("delay");
            if field(g, "delay").is_none() {
                return Err(format!("{at}.delay is required"));
            }
            (
                Kind::WatchDelay {
                    delay: range(g, "delay", at, Duration::ZERO, ms)?,
                },
                Target::Api(api_target(t, &ta, true)?),
            )
        }
        "pod-kill" | "pod-pause" | "node-kill" | "node-pause" => {
            return Err(format!(
                "{at}.fault: {fault} is a scripted fault (scripted: [{{at: 30s, fault: {fault}, ...}}])"
            ));
        }
        f => {
            return Err(format!(
                "{at}.fault: unknown fault {f:?} (refuse, connection-reset, latency, stall, dns, api-error, api-timeout, watch-drop, watch-gone, watch-delay)"
            ));
        }
    };
    known(g, at, &params)?;
    Ok(Generator {
        kind,
        target,
        probability,
        window,
    })
}

fn scripted(s: &Value, at: &str) -> Result<Scripted, String> {
    known(s, at, &["at", "fault", "target", "for"])?;
    let fault = string(s, "fault", at)?.ok_or_else(|| format!("{at}.fault is required"))?;
    let kind = match fault.as_str() {
        "pod-kill" => ScriptedKind::PodKill,
        "pod-pause" => ScriptedKind::PodPause,
        "node-kill" => ScriptedKind::NodeKill,
        "node-pause" => ScriptedKind::NodePause,
        f => {
            return Err(format!(
                "{at}.fault: {f:?} is not a scripted fault (pod-kill, pod-pause, node-kill, node-pause)"
            ));
        }
    };
    let at_time = field(s, "at")
        .ok_or_else(|| format!("{at}.at is required"))
        .and_then(|x| duration(x).map_err(|e| format!("{at}.at: {e}")))?;
    let pause = matches!(kind, ScriptedKind::PodPause | ScriptedKind::NodePause);
    let length = match field(s, "for") {
        Some(x) if pause => duration(x).map_err(|e| format!("{at}.for: {e}"))?,
        Some(_) => return Err(format!("{at}.for: only pauses last")),
        None if pause => return Err(format!("{at}.for is required for {fault}")),
        None => Duration::ZERO,
    };
    let empty = Value::Object(Default::default());
    let t = field(s, "target").unwrap_or(&empty);
    let ta = format!("{at}.target");
    let pod = matches!(kind, ScriptedKind::PodKill | ScriptedKind::PodPause);
    if pod {
        known(t, &ta, &["namespace", "labelSelector", "name", "node"])?;
    } else {
        known(t, &ta, &["node"])?;
    }
    let target = PodTarget {
        namespace: string(t, "namespace", &ta)?,
        label_selector: string(t, "labelSelector", &ta)?,
        name: string(t, "name", &ta)?,
        node: string(t, "node", &ta)?,
    };
    if pod && target.namespace.is_none() && target.label_selector.is_none() && target.name.is_none()
    {
        return Err(format!(
            "{ta}: name the pods (namespace, labelSelector or name); a fault on every pod is node-kill"
        ));
    }
    Ok(Scripted {
        at: at_time,
        kind,
        target,
        length,
    })
}

/// Parses and validates a `FaultSchedule` object.
pub fn parse(v: &Value) -> Result<Spec, String> {
    known(
        v,
        "FaultSchedule",
        &[
            "apiVersion",
            "kind",
            "metadata",
            "seed",
            "generators",
            "scripted",
        ],
    )?;
    if let Some(a) = field(v, "apiVersion")
        && a != API_VERSION
    {
        return Err(format!("apiVersion: want {API_VERSION}, got {a}"));
    }
    if let Some(k) = field(v, "kind")
        && k != KIND
    {
        return Err(format!("kind: want {KIND}, got {k}"));
    }
    let seed = match field(v, "seed") {
        None => 0,
        Some(s) => s
            .as_u64()
            .ok_or_else(|| format!("seed: {s} is not a non-negative integer"))?,
    };
    let list = |k: &str| -> Result<&[Value], String> {
        match field(v, k) {
            None => Ok(&[]),
            Some(Value::Array(a)) => Ok(a),
            Some(x) => Err(format!("{k}: {x} is not a list")),
        }
    };
    let generators = list("generators")?
        .iter()
        .enumerate()
        .map(|(i, g)| generator(g, &format!("generators[{i}]")))
        .collect::<Result<_, _>>()?;
    let scripted = list("scripted")?
        .iter()
        .enumerate()
        .map(|(i, s)| scripted(s, &format!("scripted[{i}]")))
        .collect::<Result<_, _>>()?;
    Ok(Spec {
        seed,
        generators,
        scripted,
    })
}

/// `*` matches any run of characters, everything else itself.
pub fn glob(pattern: &str, s: &str) -> bool {
    let (p, s) = (pattern.as_bytes(), s.as_bytes());
    let (mut pi, mut si) = (0, 0);
    let mut star: Option<(usize, usize)> = None;
    while si < s.len() {
        if pi < p.len() && p[pi] == b'*' {
            star = Some((pi, si));
            pi += 1;
        } else if pi < p.len() && p[pi] == s[si] {
            pi += 1;
            si += 1;
        } else if let Some((sp, ss)) = star {
            pi = sp + 1;
            si = ss + 1;
            star = Some((sp, ss + 1));
        } else {
            return false;
        }
    }
    p[pi..].iter().all(|&b| b == b'*')
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn durations() {
        for (v, ms) in [
            (json!("250ms"), 250),
            (json!("10s"), 10_000),
            (json!("1.5s"), 1500),
            (json!("2m"), 120_000),
            (json!("1h"), 3_600_000),
            (json!(3), 3000),
            (json!(0.25), 250),
        ] {
            assert_eq!(duration(&v).unwrap(), Duration::from_millis(ms), "{v}");
        }
        for v in [json!("-1s"), json!("ten"), json!(true), json!("5d")] {
            assert!(duration(&v).is_err(), "{v}");
        }
    }

    #[test]
    fn globs() {
        assert!(glob(
            "*.default.svc.cluster.local",
            "db.default.svc.cluster.local"
        ));
        assert!(!glob(
            "*.default.svc.cluster.local",
            "db.team.svc.cluster.local"
        ));
        assert!(glob("cnpg*", "cnpg/1.27 (linux)"));
        assert!(glob("*", ""));
        assert!(glob("a*b*c", "aXXbYYc"));
        assert!(!glob("a*b*c", "aXXbYY"));
        assert!(glob("default/db", "default/db"));
        assert!(!glob("default/db", "default/dbx"));
    }

    #[test]
    fn the_adr_example_parses() {
        let v = json!({
            "apiVersion": "kubemu.dev/v1alpha1", "kind": "FaultSchedule", "seed": 42,
            "generators": [
                {"fault": "connection-reset", "target": {"service": "default/db", "port": 5432},
                 "probability": 0.05, "afterBytes": [0, 4096], "window": {"after": "10s", "for": "60s"}},
                {"fault": "api-error", "target": {"verbs": ["update", "patch"], "resources": ["leases"], "userAgent": "cnpg*"},
                 "status": 409, "probability": 0.1},
                {"fault": "dns", "target": {"name": "*.default.svc.cluster.local"}, "answer": "servfail", "probability": 0.2},
            ],
            "scripted": [
                {"at": "30s", "fault": "pod-kill", "target": {"namespace": "default", "labelSelector": "app=postgres"}},
                {"at": "45s", "fault": "node-pause", "for": "5s"},
            ],
        });
        let s = parse(&v).unwrap();
        assert_eq!(s.seed, 42);
        assert_eq!(s.generators.len(), 3);
        assert_eq!(s.generators[0].point(), Point::Connection);
        assert_eq!(
            s.generators[0].window,
            Window {
                after: Duration::from_secs(10),
                length: Some(Duration::from_secs(60))
            }
        );
        assert_eq!(s.generators[1].point(), Point::Api);
        assert_eq!(s.generators[2].point(), Point::Dns);
        assert_eq!(s.scripted[1].kind, ScriptedKind::NodePause);
        assert_eq!(s.scripted[1].length, Duration::from_secs(5));
    }

    #[test]
    fn mistakes_are_named() {
        let bad = [
            (
                json!({"generators": [{"fault": "explode"}]}),
                "unknown fault",
            ),
            (
                json!({"generators": [{"fault": "refuse", "target": {"service": "db"}}]}),
                "namespace/name",
            ),
            (
                json!({"generators": [{"fault": "api-error", "status": 404}]}),
                "409, 429, 500 or 503",
            ),
            (
                json!({"generators": [{"fault": "refuse", "target": {"host": "a"}, "probability": 2}]}),
                "between 0 and 1",
            ),
            (
                json!({"generators": [{"fault": "refuse", "target": {"host": "a"}, "afterBytes": 3}]}),
                "unknown field \"afterBytes\"",
            ),
            (
                json!({"scripted": [{"fault": "pod-kill", "at": "1s"}]}),
                "name the pods",
            ),
            (
                json!({"scripted": [{"fault": "node-pause", "at": "1s"}]}),
                "for is required",
            ),
            (
                json!({"generators": [{"fault": "pod-kill"}]}),
                "scripted fault",
            ),
            (json!({"kind": "Pod"}), "want FaultSchedule"),
            (json!({"seeds": 1}), "unknown field \"seeds\""),
        ];
        for (v, want) in bad {
            let e = parse(&v).unwrap_err();
            assert!(e.contains(want), "{v}: {e}");
        }
    }
}
