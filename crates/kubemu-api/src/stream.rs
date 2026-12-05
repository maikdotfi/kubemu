//! Pod streams (ADR 0021): `pods/log`, `pods/exec`, `pods/attach` and
//! `pods/portforward`, resolved here and carried out by the shell.
//!
//! The frontend checks and parses the request, picks the container and
//! the container instance as upstream's apiserver and kubelet do
//! (`pkg/registry/core/pod`, `Kubelet.validateContainerLogStatus`,
//! v1.37.3), and answers with a [`StreamRequest`]. The shell speaks the
//! protocol and moves the bytes. CRI log lines are filtered by
//! [`LogWriter`], ported from `k8s.io/cri-client/pkg/logs`.

use serde_json::Value;

use crate::http::{HttpRequest, HttpResponse, Query};
use crate::meta::parse_rfc3339;
use crate::object::{self, key};
use crate::status::{ApiError, ApiResult, Cause};
use crate::{Api, Ctx};

/// The pod a stream is for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PodRef {
    pub namespace: String,
    pub name: String,
    pub uid: String,
    /// The pod IP, once allocated.
    pub ip: Option<String>,
}

/// Which of a process's standard streams the client wants.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct StdStreams {
    pub stdin: bool,
    pub stdout: bool,
    pub stderr: bool,
}

/// A stream the shell carries out.
#[derive(Clone, Debug, PartialEq)]
pub struct StreamRequest {
    pub pod: PodRef,
    pub op: StreamOp,
}

#[derive(Clone, Debug, PartialEq)]
pub enum StreamOp {
    /// Read a container instance's CRI log through a [`LogWriter`].
    Log(LogRequest),
    Exec {
        container: String,
        /// Without the `kubemu://` prefix.
        container_id: String,
        command: Vec<String>,
        streams: StdStreams,
    },
    Attach {
        container: String,
        container_id: String,
        streams: StdStreams,
    },
    /// `ports` from the query (the WebSocket channel protocol's); SPDY
    /// clients name a port per stream instead.
    PortForward { ports: Vec<u16> },
}

#[derive(Clone, Debug, PartialEq)]
pub struct LogRequest {
    pub container: String,
    /// The instance whose log is read, without the `kubemu://` prefix.
    pub container_id: String,
    /// The instance's state (`{"running": ...}` or `{"terminated": ...}`),
    /// from which the sim builds its synthetic log.
    pub state: Value,
    pub options: LogOptions,
}

/// `PodLogOptions`, resolved.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LogOptions {
    pub follow: bool,
    pub timestamps: bool,
    pub tail_lines: Option<u64>,
    pub limit_bytes: Option<u64>,
    /// Wall-clock nanoseconds; earlier lines are skipped (0: none).
    pub since_ns: u64,
}

const CONNECT: [&str; 3] = ["exec", "attach", "portforward"];

/// Whether `sub` is a pod subresource served as a stream.
pub(crate) fn is_stream(sub: &str) -> bool {
    sub == "log" || CONNECT.contains(&sub)
}

/// The answer to a stream request: a stream, or (logs of a pod without a
/// node) an empty body, as upstream's empty location gives.
pub(crate) enum Resolved {
    Stream(StreamRequest),
    Empty(HttpResponse),
}

fn container_names(spec: &Value) -> Vec<&str> {
    ["initContainers", "containers", "ephemeralContainers"]
        .iter()
        .flat_map(|k| spec[k].as_array().into_iter().flatten())
        .filter_map(|c| c["name"].as_str())
        .collect()
}

/// `validateContainer` from `pkg/registry/core/pod/strategy.go`.
fn pick_container(pod: &Value, wanted: Option<&str>) -> ApiResult<String> {
    let name = object::name(pod);
    let spec = &pod["spec"];
    match wanted.filter(|c| !c.is_empty()) {
        Some(c) if container_names(spec).contains(&c) => Ok(c.to_owned()),
        Some(c) => Err(ApiError::bad_request(format!(
            "container {c} is not valid for pod {name}"
        ))),
        None => match spec["containers"].as_array().map_or(&[][..], Vec::as_slice) {
            [one] => Ok(one["name"].as_str().unwrap_or("").to_owned()),
            [] => Err(ApiError::bad_request(format!(
                "a container name must be specified for pod {name}"
            ))),
            _ => {
                // Go's `%s` of a string slice.
                let all = container_names(spec).join(" ");
                Err(ApiError::bad_request(format!(
                    "a container name must be specified for pod {name}, choose one of: [{all}]"
                )))
            }
        },
    }
}

fn container_status<'a>(pod: &'a Value, container: &str) -> Option<&'a Value> {
    [
        "containerStatuses",
        "initContainerStatuses",
        "ephemeralContainerStatuses",
    ]
    .iter()
    .flat_map(|k| pod["status"][k].as_array().into_iter().flatten())
    .find(|s| s["name"] == container)
}

fn strip_id(id: &str) -> String {
    id.split_once("://").map_or(id, |(_, i)| i).to_owned()
}

/// `Kubelet.validateContainerLogStatus`: the instance whose log is read,
/// with its ID and state.
fn log_instance(pod: &Value, container: &str, previous: bool) -> ApiResult<(String, Value)> {
    let name = object::name(pod);
    let bad = |what: String| Err(ApiError::bad_request(what));
    let Some(cs) = container_status(pod, container) else {
        return bad(format!(
            "container {container:?} in pod {name:?} is not available"
        ));
    };
    let last = &cs["lastState"]["terminated"];
    let last_id = last["containerID"].as_str().filter(|s| !s.is_empty());
    let state = &cs["state"];
    let terminated = &state["terminated"];
    let from_last = || {
        (
            strip_id(last_id.unwrap_or("")),
            serde_json::json!({"terminated": last}),
        )
    };
    if previous {
        return match last_id {
            Some(_) => Ok(from_last()),
            None => bad(format!(
                "previous terminated container {container:?} in pod {name:?} not found"
            )),
        };
    }
    if state["running"].is_object() {
        let id = cs["containerID"].as_str().unwrap_or("");
        return Ok((strip_id(id), state.clone()));
    }
    if terminated.is_object() {
        return match terminated["containerID"].as_str().filter(|s| !s.is_empty()) {
            Some(id) => Ok((strip_id(id), state.clone())),
            None if last_id.is_some() => Ok(from_last()),
            None => bad(format!(
                "container {container:?} in pod {name:?} is terminated"
            )),
        };
    }
    if last.is_object() {
        return match last_id {
            Some(_) => Ok(from_last()),
            None => bad(format!(
                "container {container:?} in pod {name:?} is terminated"
            )),
        };
    }
    match state["waiting"]["reason"].as_str() {
        Some("ErrImagePull") => bad(format!(
            "container {container:?} in pod {name:?} is waiting to start: image can't be pulled"
        )),
        Some("ImagePullBackOff") => bad(format!(
            "container {container:?} in pod {name:?} is waiting to start: trying and failing to pull image"
        )),
        Some(reason) => bad(format!(
            "container {container:?} in pod {name:?} is waiting to start: {reason}"
        )),
        None => bad(format!(
            "container {container:?} in pod {name:?} is waiting to start - no logs yet"
        )),
    }
}

/// `ValidatePodLogOptions` (stream selection is alpha upstream, off).
fn log_options(q: &Query, wall_ns: u64, name: &str) -> ApiResult<LogOptions> {
    let int = |k: &str| q.int(k);
    // The kubelet's backwards-compatible `tail` (`all`: no limit).
    let tail = match q.get("tail") {
        Some("all") => None,
        Some(t) if !t.is_empty() && q.get("tailLines").is_none() => Some(
            t.parse::<i64>()
                .map_err(|_| ApiError::bad_request(format!("invalid value for tail: {t:?}")))?,
        ),
        _ => int("tailLines")?,
    };
    let limit = int("limitBytes")?;
    let since_seconds = int("sinceSeconds")?;
    let since_time =
        match q.get("sinceTime").filter(|s| !s.is_empty()) {
            Some(t) => Some(parse_rfc3339(t).ok_or_else(|| {
                ApiError::bad_request(format!("invalid value for sinceTime: {t:?}"))
            })?),
            None => None,
        };
    if q.get("stream").is_some_and(|s| !s.is_empty()) {
        return Err(invalid(name, "stream", "Forbidden: may not be specified"));
    }
    let mut causes = Vec::new();
    if let Some(t) = tail.filter(|t| *t < 0) {
        causes.push(cause(
            "tailLines",
            format!("Invalid value: {t}: must be greater than or equal to 0"),
        ));
    }
    if let Some(l) = limit.filter(|l| *l < 1) {
        causes.push(cause(
            "limitBytes",
            format!("Invalid value: {l}: must be greater than 0"),
        ));
    }
    match (since_seconds, since_time) {
        (Some(_), Some(_)) => causes.push(cause(
            "",
            "Forbidden: at most one of `sinceTime` or `sinceSeconds` may be specified".into(),
        )),
        (Some(s), None) if s < 1 => {
            causes.push(cause(
                "sinceSeconds",
                format!("Invalid value: {s}: must be greater than 0"),
            ));
        }
        _ => {}
    }
    if !causes.is_empty() {
        return Err(ApiError::invalid("PodLogOptions", "", name, causes));
    }
    let since_ns = match (since_seconds, since_time) {
        (Some(s), _) => wall_ns.saturating_sub((s as u64).saturating_mul(1_000_000_000)),
        (None, Some(t)) => t.saturating_mul(1_000_000_000),
        (None, None) => 0,
    };
    Ok(LogOptions {
        follow: q.bool("follow")?,
        timestamps: q.bool("timestamps")?,
        tail_lines: tail.map(|t| t as u64),
        limit_bytes: limit.map(|l| l as u64),
        since_ns,
    })
}

fn cause(field: &str, message: String) -> Cause {
    Cause {
        reason: if message.starts_with("Forbidden") {
            "FieldValueForbidden"
        } else {
            "FieldValueInvalid"
        },
        message,
        field: field.to_owned(),
    }
}

fn invalid(name: &str, field: &str, message: &str) -> ApiError {
    ApiError::invalid(
        "PodLogOptions",
        "",
        name,
        vec![cause(field, message.into())],
    )
}

fn streams(q: &Query) -> ApiResult<StdStreams> {
    Ok(StdStreams {
        stdin: q.bool("stdin")? || q.bool("input")?,
        stdout: q.bool("stdout")? || q.bool("output")?,
        stderr: q.bool("stderr")? || q.bool("error")?,
    })
}

/// A CONNECT request's options object, as webhooks see it (ADR 0028):
/// `PodExecOptions`, `PodAttachOptions` or `PodPortForwardOptions`.
pub(crate) fn connect_options(sub: &str, q: &Query) -> ApiResult<Value> {
    let kind = match sub {
        "exec" => "PodExecOptions",
        "attach" => "PodAttachOptions",
        _ => "PodPortForwardOptions",
    };
    let mut v = serde_json::json!({"kind": kind, "apiVersion": "v1"});
    if sub == "portforward" {
        let ports: Vec<Value> = q
            .all("ports")
            .iter()
            .flat_map(|p| p.split(','))
            .map(|p| p.trim().parse::<i64>().map_or(Value::Null, Value::from))
            .collect();
        if !ports.is_empty() {
            v["ports"] = Value::Array(ports);
        }
        return Ok(v);
    }
    let s = streams(q)?;
    for (k, on) in [
        ("stdin", s.stdin),
        ("stdout", s.stdout),
        ("stderr", s.stderr),
        ("tty", q.bool("tty")?),
    ] {
        if on {
            v[k] = Value::Bool(true);
        }
    }
    if let Some(c) = q.get("container").filter(|c| !c.is_empty()) {
        v["container"] = Value::from(c);
    }
    if sub == "exec" {
        let command = q.all("command");
        v["command"] = if command.is_empty() {
            Value::Null
        } else {
            Value::from(command.to_vec())
        };
    }
    Ok(v)
}

/// Whether `sub` is a CONNECT subresource.
pub(crate) fn is_connect(sub: &str) -> bool {
    CONNECT.contains(&sub)
}

impl Api {
    pub(crate) fn stream(&self, ctx: &Ctx<'_>, req: &HttpRequest) -> ApiResult<Resolved> {
        let sub = ctx.subresource.as_deref().unwrap_or("");
        let name = ctx.name.as_deref().unwrap_or("");
        let pod = self
            .cluster(ctx.cluster)?
            .get(&key(ctx.r, ctx.ns(), name))
            .map(|o| (*o.value).clone())
            .ok_or_else(|| ApiError::not_found(ctx.subject(name)))?;
        let q = &ctx.query;
        if CONNECT.contains(&sub) && req.upgrade.as_deref().is_none_or(str::is_empty) {
            return Err(ApiError::bad_request("Upgrade request required"));
        }
        let pod_ref = PodRef {
            namespace: ctx.ns().to_owned(),
            name: name.to_owned(),
            uid: object::uid(&pod).unwrap_or("").to_owned(),
            ip: pod["status"]["podIP"].as_str().map(str::to_owned),
        };
        let scheduled = pod["spec"]["nodeName"]
            .as_str()
            .is_some_and(|n| !n.is_empty());
        let op = match sub {
            "log" => {
                let options = log_options(q, self.env.clock.wall().0, name)?;
                let container = pick_container(&pod, q.get("container"))?;
                if !scheduled {
                    return Ok(Resolved::Empty(HttpResponse {
                        status: 200,
                        content_type: "text/plain".into(),
                        body: crate::Body::Text(String::new()),
                        warnings: Vec::new(),
                        retry_after: None,
                        delay: None,
                    }));
                }
                let (container_id, state) = log_instance(&pod, &container, q.bool("previous")?)?;
                StreamOp::Log(LogRequest {
                    container,
                    container_id,
                    state,
                    options,
                })
            }
            "portforward" => {
                let not_scheduled = !scheduled;
                if not_scheduled {
                    return Err(ApiError::bad_request(format!(
                        "pod {name} does not have a host assigned"
                    )));
                }
                let mut ports = Vec::new();
                for p in q.all("ports").iter().flat_map(|p| p.split(',')) {
                    let n = p.trim().parse::<u16>().ok().filter(|n| *n > 0);
                    ports.push(
                        n.ok_or_else(|| ApiError::bad_request(format!("invalid port {p:?}")))?,
                    );
                }
                StreamOp::PortForward { ports }
            }
            _ => {
                let container = pick_container(&pod, q.get("container"))?;
                if !scheduled {
                    return Err(ApiError::bad_request(format!(
                        "pod {name} does not have a host assigned"
                    )));
                }
                if q.bool("tty")? {
                    return Err(ApiError::bad_request(
                        "kubemu does not support TTYs yet; run without -t (ADR 0021)",
                    ));
                }
                let streams = streams(q)?;
                if !(streams.stdin || streams.stdout || streams.stderr) {
                    return Err(ApiError::bad_request(
                        "you must specify at least 1 of stdin, stdout, stderr",
                    ));
                }
                let running = container_status(&pod, &container)
                    .filter(|cs| cs["state"]["running"].is_object())
                    .and_then(|cs| cs["containerID"].as_str());
                let Some(id) = running else {
                    return Err(ApiError::internal(format!(
                        "unable to upgrade connection: container not found ({container:?})"
                    )));
                };
                let container_id = strip_id(id);
                if sub == "exec" {
                    let command = q.all("command").to_vec();
                    if command.is_empty() {
                        return Err(ApiError::bad_request(
                            "you must specify at least one command for the container",
                        ));
                    }
                    StreamOp::Exec {
                        container,
                        container_id,
                        command,
                        streams,
                    }
                } else {
                    StreamOp::Attach {
                        container,
                        container_id,
                        streams,
                    }
                }
            }
        };
        Ok(Resolved::Stream(StreamRequest { pod: pod_ref, op }))
    }

    /// The state of container instance `container_id` of `pod`
    /// (`{"running": ...}` or `{"terminated": ...}`), as its status says
    /// now; `None` once the pod or the instance is gone. For `follow`.
    pub fn container_instance(
        &self,
        cluster: &str,
        pod: &PodRef,
        container_id: &str,
    ) -> Option<Value> {
        let cs = self.cluster(cluster).ok()?;
        let r = kubemu_api_types::resource("", "v1", "pods").expect("pods are served");
        let o = cs.get(&key(r, &pod.namespace, &pod.name))?;
        let v = &*o.value;
        if object::uid(v) != Some(pod.uid.as_str()) {
            return None;
        }
        let is = |id: &Value| id.as_str().is_some_and(|id| strip_id(id) == container_id);
        [
            "containerStatuses",
            "initContainerStatuses",
            "ephemeralContainerStatuses",
        ]
        .iter()
        .flat_map(|k| v["status"][k].as_array().into_iter().flatten())
        .find_map(|s| {
            let last = &s["lastState"]["terminated"];
            let current = (s["state"]["running"].is_object() && is(&s["containerID"]))
                || is(&s["state"]["terminated"]["containerID"]);
            if current {
                Some(s["state"].clone())
            } else if is(&last["containerID"]) {
                Some(serde_json::json!({"terminated": last}))
            } else {
                None
            }
        })
    }

    /// Whether container instance `container_id` of `pod` still runs.
    pub fn container_running(&self, cluster: &str, pod: &PodRef, container_id: &str) -> bool {
        self.container_instance(cluster, pod, container_id)
            .is_some_and(|s| s["running"].is_object())
    }
}

/// Where the last `tail` lines of `buf` start (`None`: all of it). A
/// partial (`P`) record counts as a line, as upstream's
/// `findTailLineStartIndex` counts newlines.
pub fn tail_start(buf: &[u8], tail: Option<u64>) -> usize {
    let Some(n) = tail else { return 0 };
    if n == 0 {
        return buf.len();
    }
    // Ignore a final newline: it ends the last line rather than starting one.
    let end = buf.len() - usize::from(buf.last() == Some(&b'\n'));
    let mut seen = 0;
    for i in (0..end).rev() {
        if buf[i] == b'\n' {
            seen += 1;
            if seen == n {
                return i + 1;
            }
        }
    }
    0
}

/// Unix nanoseconds of an RFC 3339 timestamp with optional fraction.
fn parse_time_ns(s: &str) -> Option<u64> {
    let secs = parse_rfc3339(s)?;
    let frac = s
        .get(19..)
        .and_then(|r| r.strip_prefix('.'))
        .map_or(0, |r| {
            let digits: String = r.chars().take_while(char::is_ascii_digit).collect();
            let n = digits.len().min(9);
            digits[..n].parse::<u64>().unwrap_or(0) * 10u64.pow((9 - n) as u32)
        });
    Some(secs * 1_000_000_000 + frac)
}

/// Turns CRI log records (`<RFC 3339 nano> <stdout|stderr> <P|F> <text>`)
/// into what `kubectl logs` prints: `since`, `timestamps`, `limitBytes`,
/// and the line count of a non-follow `tailLines`, as upstream's
/// `ReadLogs`. Feed it the file from [`tail_start`] on, one record at a
/// time.
#[derive(Debug)]
pub struct LogWriter {
    opts: LogOptions,
    remain: u64,
    new_line: bool,
    /// Records left in a non-follow `tailLines` read.
    left: Option<u64>,
}

impl LogWriter {
    pub fn new(opts: &LogOptions) -> Self {
        Self {
            opts: opts.clone(),
            remain: opts.limit_bytes.unwrap_or(u64::MAX),
            new_line: true,
            left: opts.tail_lines.filter(|_| !opts.follow),
        }
    }

    /// Whether the read is over (limit or tail count reached).
    pub fn done(&self) -> bool {
        self.remain == 0 || self.left == Some(0)
    }

    /// Appends one record (a whole file line, with its `\n`) to `out`.
    /// Malformed records are skipped, as upstream logs and skips them.
    pub fn record(&mut self, line: &[u8], out: &mut Vec<u8>) {
        if self.done() {
            return;
        }
        let mut f = line.splitn(4, |b| *b == b' ');
        let (Some(ts), Some(stream), Some(tag), Some(text)) =
            (f.next(), f.next(), f.next(), f.next())
        else {
            return;
        };
        if stream != b"stdout" && stream != b"stderr" {
            return;
        }
        let Some(t) = std::str::from_utf8(ts).ok().and_then(parse_time_ns) else {
            return;
        };
        let partial = tag.split(|b| *b == b':').next() == Some(b"P");
        let text = if partial {
            text.strip_suffix(b"\n").unwrap_or(text)
        } else {
            text
        };
        if let Some(l) = &mut self.left {
            *l -= 1;
        }
        let new_line = self.new_line;
        self.new_line = text.last().is_none_or(|b| *b == b'\n');
        if t < self.opts.since_ns {
            return;
        }
        let mut chunk = Vec::with_capacity(text.len() + 32);
        if self.opts.timestamps && new_line {
            chunk.extend_from_slice(ts);
            chunk.push(b' ');
        }
        chunk.extend_from_slice(text);
        let n = chunk
            .len()
            .min(usize::try_from(self.remain).unwrap_or(usize::MAX));
        out.extend_from_slice(&chunk[..n]);
        self.remain -= n as u64;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LOG: &[u8] = b"2026-11-29T10:00:00.000000001Z stdout F one\n\
2026-11-29T10:00:01.500000000Z stderr P par\n\
2026-11-29T10:00:01.600000000Z stderr F tial\n\
2026-11-29T10:00:02.000000000Z stdout F three\n";

    fn read(opts: LogOptions) -> String {
        let mut w = LogWriter::new(&opts);
        let mut out = Vec::new();
        let start = tail_start(LOG, opts.tail_lines);
        for l in LOG[start..].split_inclusive(|b| *b == b'\n') {
            w.record(l, &mut out);
        }
        String::from_utf8(out).unwrap()
    }

    #[test]
    fn plain_partial_and_timestamps() {
        assert_eq!(read(LogOptions::default()), "one\npartial\nthree\n");
        assert_eq!(
            read(LogOptions {
                timestamps: true,
                ..LogOptions::default()
            }),
            "2026-11-29T10:00:00.000000001Z one\n\
2026-11-29T10:00:01.500000000Z partial\n\
2026-11-29T10:00:02.000000000Z three\n"
        );
    }

    #[test]
    fn tail_counts_records_and_limit_cuts_bytes() {
        let tail = |n| {
            read(LogOptions {
                tail_lines: Some(n),
                ..LogOptions::default()
            })
        };
        assert_eq!(tail(0), "");
        assert_eq!(tail(1), "three\n");
        // A partial record is a line of its own, as upstream counts them.
        assert_eq!(tail(2), "tial\nthree\n");
        assert_eq!(tail(9), "one\npartial\nthree\n");
        let limited = read(LogOptions {
            limit_bytes: Some(6),
            ..LogOptions::default()
        });
        assert_eq!(limited, "one\npa");
    }

    #[test]
    fn since_skips_earlier_records() {
        let since = parse_time_ns("2026-11-29T10:00:01.550000000Z").unwrap();
        let out = read(LogOptions {
            since_ns: since,
            timestamps: true,
            ..LogOptions::default()
        });
        // The record after the cut has no prefix: it continues a line.
        assert_eq!(out, "tial\n2026-11-29T10:00:02.000000000Z three\n");
    }
}
