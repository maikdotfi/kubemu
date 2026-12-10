//! Fault schedules (PLAN.md §3.3, ADR 0034): the decision engine.
//!
//! A [`FaultSchedule`] is parsed from a `FaultSchedule` object
//! ([`spec`]): a seed, generators (a fault, a target, a probability, a
//! time window) and scripted faults (a pod or node fault at a time). The
//! shells ask it at each injection point ([`Point`]) whether a fault
//! fires, and carry out the typed [`Fault`] it returns; it does no I/O.
//!
//! Each decision is a pure function of the schedule's seed, the
//! generator, the point, the target and `n`, the number of decisions
//! already taken for that point and target: the 3rd connection to
//! `default/db:5432` gets the same answer in every run, whatever else
//! happened before it. A workload that makes extra requests gets extra
//! decisions only for those. Windows and scripted faults are measured
//! from when the schedule was applied, on [`Env`]'s clock (virtual under
//! the sim). Fault injection is not DST: the decisions are reproducible,
//! the workload's execution is not.
//!
//! [`Faults`] is one cluster's handle: its schedule (if any), the log of
//! what fired, and the sink the shell appends it to. The API, the
//! proxies, DNS and the kubelet share it.

pub mod spec;

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use kubemu_env::{Env, MonoTime, Rng, Xoshiro256StarStar};
use serde_json::{Value, json};

use spec::{ApiTarget, DnsAnswer, Kind, Range, ScriptedKind, Spec, Target, glob};
pub use spec::{Direction, PodTarget};

/// Where a fault is injected.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Point {
    /// A connection through the Service proxy, by Service port.
    Connection,
    /// A request through the ingress proxy, by host.
    Ingress,
    /// A cluster DNS query, by name and type.
    Dns,
    /// An API server request, by verb, resource, object and user agent.
    Api,
    /// A watch stream about to deliver events.
    Watch,
    /// A pod, by `namespace/name` (scripted).
    Pod,
    /// A node, by name (scripted).
    Node,
}

impl Point {
    pub const ALL: [Point; 7] = [
        Point::Connection,
        Point::Ingress,
        Point::Dns,
        Point::Api,
        Point::Watch,
        Point::Pod,
        Point::Node,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Connection => "connection",
            Self::Ingress => "ingress",
            Self::Dns => "dns",
            Self::Api => "api",
            Self::Watch => "watch",
            Self::Pod => "pod",
            Self::Node => "node",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|p| p.as_str() == s)
    }
}

impl fmt::Display for Point {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// One injected fault, as the shell must carry it out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    /// Close the client's connection at once, with a reset.
    Refuse,
    /// Reset both ends after `after_bytes` bytes in `direction`.
    Reset {
        after_bytes: u64,
        direction: Direction,
    },
    /// Connect to the backend `delay` late.
    Latency {
        delay: Duration,
    },
    /// Never connect or answer; read and discard until the client gives up.
    Stall,
    DnsServFail,
    DnsNxDomain,
    /// No reply.
    DnsNoAnswer,
    /// The normal answer, `delay` late.
    DnsDelay {
        delay: Duration,
    },
    /// Answer with this status instead of running the request.
    ApiError {
        status: u16,
        retry_after: Option<u64>,
    },
    /// Answer 504 after `delay` instead of running the request.
    ApiTimeout {
        delay: Duration,
    },
    /// The watch stream breaks after delivering `deliver` of the pending
    /// events. The client keeps its cursor and resumes later.
    WatchDrop {
        deliver: usize,
    },
    /// The server answers 410 Gone although the history is retained, like a
    /// watch cache that restarted. The client must relist.
    WatchGone,
    /// The pending events are sent `delay` late.
    WatchDelay {
        delay: Duration,
    },
    /// SIGKILL the pod's containers; the kubelet restarts them per policy.
    PodKill,
    /// Freeze the pod's containers for `length`.
    PodPause {
        length: Duration,
    },
    /// Every pod on the node dies at once; the kubelet starts them again as
    /// after a reboot.
    NodeKill,
    /// Freeze every pod on the node for `length`.
    NodePause {
        length: Duration,
    },
}

fn ms(d: &Duration) -> u128 {
    d.as_millis()
}

impl fmt::Display for Fault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Refuse => write!(f, "refuse"),
            Self::Reset {
                after_bytes,
                direction,
            } => write!(
                f,
                "connection-reset afterBytes={after_bytes} direction={}",
                direction.as_str()
            ),
            Self::Latency { delay } => write!(f, "latency delay={}ms", ms(delay)),
            Self::Stall => write!(f, "stall"),
            Self::DnsServFail => write!(f, "dns servfail"),
            Self::DnsNxDomain => write!(f, "dns nxdomain"),
            Self::DnsNoAnswer => write!(f, "dns none"),
            Self::DnsDelay { delay } => write!(f, "dns delay={}ms", ms(delay)),
            Self::ApiError {
                status,
                retry_after: Some(r),
            } => write!(f, "api-error status={status} retryAfter={r}"),
            Self::ApiError { status, .. } => write!(f, "api-error status={status}"),
            Self::ApiTimeout { delay } => write!(f, "api-timeout delay={}ms", ms(delay)),
            Self::WatchDrop { deliver } => write!(f, "watch-drop deliver={deliver}"),
            Self::WatchGone => write!(f, "watch-gone"),
            Self::WatchDelay { delay } => write!(f, "watch-delay delay={}ms", ms(delay)),
            Self::PodKill => write!(f, "pod-kill"),
            Self::PodPause { length } => write!(f, "pod-pause for={}ms", ms(length)),
            Self::NodeKill => write!(f, "node-kill"),
            Self::NodePause { length } => write!(f, "node-pause for={}ms", ms(length)),
        }
    }
}

/// Which part of the schedule a fault came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    Generator(usize),
    Scripted(usize),
}

impl fmt::Display for Source {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Generator(i) => write!(f, "generators[{i}]"),
            Self::Scripted(i) => write!(f, "scripted[{i}]"),
        }
    }
}

/// A fault that fired: where, the how-many-th decision there, what, and
/// when.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Injected {
    pub point: Point,
    pub target: String,
    /// Decisions taken for this point and target before this one.
    pub n: u64,
    pub fault: Fault,
    pub source: Source,
    /// Since the schedule was applied, on the [`Env`] clock (virtual time
    /// under the sim).
    pub offset: Duration,
    /// The wall clock, in Unix nanoseconds.
    pub wall: u64,
}

impl fmt::Display for Injected {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "fault +{}ms {} {} #{} {} ({})",
            self.offset.as_millis(),
            self.point,
            self.target,
            self.n,
            self.fault,
            self.source
        )
    }
}

impl Injected {
    /// One line of `faults.jsonl`.
    pub fn to_json(&self) -> Value {
        json!({
            "point": self.point.as_str(),
            "target": self.target,
            "n": self.n,
            "fault": self.fault.to_string(),
            "source": self.source.to_string(),
            "offsetMs": self.offset.as_millis() as u64,
            "wallNs": self.wall,
        })
    }

    pub fn logged(&self) -> Logged {
        Logged {
            point: self.point,
            target: self.target.clone(),
            n: self.n,
            fault: self.fault.to_string(),
        }
    }
}

/// What a log line says about a decision, for comparing runs.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Logged {
    pub point: Point,
    pub target: String,
    pub n: u64,
    pub fault: String,
}

impl Logged {
    pub fn from_json(v: &Value) -> Result<Self, String> {
        let s = |k: &str| {
            v[k].as_str()
                .ok_or_else(|| format!("{k} missing in {v}"))
                .map(str::to_owned)
        };
        Ok(Self {
            point: Point::parse(&s("point")?).ok_or_else(|| format!("unknown point in {v}"))?,
            target: s("target")?,
            n: v["n"].as_u64().ok_or_else(|| format!("n missing in {v}"))?,
            fault: s("fault")?,
        })
    }

    /// Parses `faults.jsonl`.
    pub fn parse_log(text: &str) -> Result<Vec<Self>, String> {
        text.lines()
            .enumerate()
            .filter(|(_, l)| !l.trim().is_empty())
            .map(|(i, l)| {
                serde_json::from_str::<Value>(l)
                    .map_err(|e| e.to_string())
                    .and_then(|v| Self::from_json(&v))
                    .map_err(|e| format!("line {}: {e}", i + 1))
            })
            .collect()
    }
}

impl fmt::Display for Logged {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} {} #{}: {}",
            self.point, self.target, self.n, self.fault
        )
    }
}

type Key = (Point, String);

/// A decision taken: its `n`, the target key, and the fault if one fired.
type Decision = (u64, String, Option<(Fault, Source)>);

/// The highest `n` each point and target reached in a log, and the
/// faults by `(point, target, n)`.
#[derive(Debug, Default)]
struct Index {
    faults: BTreeMap<(Point, String, u64), String>,
    reached: BTreeMap<Key, u64>,
}

impl Index {
    fn new(log: &[Logged]) -> Self {
        let mut ix = Self::default();
        for l in log {
            ix.faults
                .insert((l.point, l.target.clone(), l.n), l.fault.clone());
            let r = ix.reached.entry((l.point, l.target.clone())).or_insert(0);
            *r = (*r).max(l.n);
        }
        ix
    }

    /// Whether the run took decision `n` at `key`: known only when a
    /// later one fired there.
    fn passed(&self, key: &Key, n: u64) -> bool {
        self.reached.get(key).is_some_and(|&r| r >= n)
    }
}

/// Where two runs' fault logs disagree: a decision both runs took, but
/// with different outcomes. A run that took more decisions at a point
/// than the other (more requests) does not diverge by that alone.
pub fn diff(a: &[Logged], b: &[Logged]) -> Vec<String> {
    let (ia, ib) = (Index::new(a), Index::new(b));
    let mut keys: BTreeSet<(Point, String, u64)> = ia.faults.keys().cloned().collect();
    keys.extend(ib.faults.keys().cloned());
    let mut out = Vec::new();
    for k in keys {
        let key = (k.0, k.1.clone());
        let n = k.2;
        let (fa, fb) = (ia.faults.get(&k), ib.faults.get(&k));
        let line = match (fa, fb) {
            (Some(x), Some(y)) if x == y => continue,
            (Some(x), Some(y)) => format!("first run {x}, second run {y}"),
            (Some(x), None) if ib.passed(&key, n) => format!("first run {x}, second run none"),
            (None, Some(y)) if ia.passed(&key, n) => format!("first run none, second run {y}"),
            _ => continue,
        };
        out.push(format!("{} {} #{n}: {line}", k.0, k.1));
    }
    out
}

/// A replay in progress: the log being compared against.
#[derive(Clone, Debug, Default)]
struct Replay {
    expected: Arc<Index>,
    total: usize,
    matched: usize,
    divergence: Option<String>,
}

impl Replay {
    fn check(&mut self, point: Point, key: &str, n: u64, fired: Option<&Fault>) {
        let k = (point, key.to_owned(), n);
        let want = self.expected.faults.get(&k);
        let got = fired.map(ToString::to_string);
        let bad = match (want, got) {
            (Some(w), Some(g)) if *w == g => {
                self.matched += 1;
                None
            }
            (Some(w), Some(g)) => Some(format!("logged {w}, replay {g}")),
            (Some(w), None) => Some(format!("logged {w}, replay none")),
            (None, Some(g)) if self.expected.passed(&(point, key.to_owned()), n) => {
                Some(format!("logged none, replay {g}"))
            }
            _ => None,
        };
        if let Some(b) = bad
            && self.divergence.is_none()
        {
            self.divergence = Some(format!("{point} {key} #{n}: {b}"));
        }
    }
}

/// One decision's random stream: seeded from the schedule's seed, the
/// generator, the point, the target and `n` (FNV-1a over them, expanded
/// by [`Xoshiro256StarStar`]).
#[derive(Debug)]
struct Draw(Mutex<Xoshiro256StarStar>);

impl Draw {
    fn new(seed: u64, generator: usize, point: Point, key: &str, n: u64) -> Self {
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        let mut eat = |bytes: &[u8]| {
            for b in bytes {
                h = (h ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3);
            }
        };
        eat(&seed.to_le_bytes());
        eat(&(generator as u64).to_le_bytes());
        eat(point.as_str().as_bytes());
        eat(&[0]);
        eat(key.as_bytes());
        eat(&[0]);
        eat(&n.to_le_bytes());
        Self(Mutex::new(Xoshiro256StarStar::seed_from_u64(h)))
    }

    fn range_u64(&self, r: Range<u64>) -> u64 {
        if r.hi == r.lo {
            return r.lo;
        }
        r.lo + self.below((r.hi - r.lo).saturating_add(1))
    }

    fn range_ms(&self, r: Range<Duration>) -> Duration {
        let lo = r.lo.as_millis() as u64;
        let hi = r.hi.as_millis() as u64;
        Duration::from_millis(self.range_u64(Range { lo, hi }))
    }
}

impl Rng for Draw {
    fn next_u64(&self) -> u64 {
        self.0.lock().expect("draw poisoned").next_u64()
    }
}

/// An API request, as the API point sees it.
#[derive(Clone, Copy, Debug)]
pub struct Request<'a> {
    pub verb: &'a str,
    /// `plural` or `plural/subresource`.
    pub resource: &'a str,
    pub namespace: &'a str,
    pub name: &'a str,
    pub user_agent: &'a str,
}

impl Request<'_> {
    fn key(&self) -> String {
        let obj = match (self.namespace, self.name) {
            ("", "") => String::new(),
            (ns, "") => format!(" {ns}/"),
            ("", n) => format!(" {n}"),
            (ns, n) => format!(" {ns}/{n}"),
        };
        format!("{} {}{obj} ({})", self.verb, self.resource, self.user_agent)
    }
}

fn api_matches(t: &ApiTarget, r: &Request<'_>, watch: bool) -> bool {
    let any =
        |list: &[String], f: &dyn Fn(&str) -> bool| list.is_empty() || list.iter().any(|x| f(x));
    (watch || any(&t.verbs, &|v| v == r.verb))
        && any(&t.resources, &|p| glob(p, r.resource))
        && any(&t.namespaces, &|n| n == r.namespace)
        && (watch || any(&t.names, &|p| glob(p, r.name)))
        && t.user_agent
            .as_deref()
            .is_none_or(|p| glob(p, r.user_agent))
}

/// A scripted fault that is due, for the kubelet of one node to carry
/// out on the pods it runs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Due {
    pub index: usize,
    pub fault: Fault,
    pub target: PodTarget,
}

/// A parsed schedule with its counters: what [`Faults`] runs.
#[derive(Clone, Debug)]
pub struct FaultSchedule {
    env: Env,
    object: Value,
    spec: Spec,
    started: MonoTime,
    /// Decisions taken per point and target.
    counters: BTreeMap<Key, u64>,
    /// Scripted faults each node took.
    taken: BTreeSet<(usize, String)>,
    /// Points that have generators.
    points: BTreeSet<Point>,
}

impl FaultSchedule {
    /// Parses `object` and starts its clock now.
    pub fn new(env: Env, object: &Value) -> Result<Self, String> {
        let spec = spec::parse(object)?;
        let points = spec.generators.iter().map(spec::Generator::point).collect();
        Ok(Self {
            started: env.clock.now(),
            env,
            object: object.clone(),
            spec,
            counters: BTreeMap::new(),
            taken: BTreeSet::new(),
            points,
        })
    }

    pub fn spec(&self) -> &Spec {
        &self.spec
    }

    /// The object it was parsed from.
    pub fn object(&self) -> &Value {
        &self.object
    }

    fn elapsed(&self) -> Duration {
        self.env.clock.now().saturating_since(self.started)
    }

    /// Takes decision `n` for `key` at `point`: the first generator that
    /// matches, is in its window and fires.
    fn decide(
        &mut self,
        point: Point,
        key: &str,
        matches: impl Fn(&Target) -> bool,
        mut make: impl FnMut(&Kind, &Draw) -> Option<Fault>,
    ) -> Option<(u64, Option<(Fault, Source)>)> {
        // Only requests some generator targets count, so `n` numbers the
        // targeted requests and untargeted ones cost no counter.
        let targeted = self
            .spec
            .generators
            .iter()
            .any(|g| g.point() == point && matches(&g.target));
        if !self.points.contains(&point) || !targeted {
            return None;
        }
        let c = self.counters.entry((point, key.to_owned())).or_insert(0);
        let n = *c;
        *c += 1;
        let elapsed = self.elapsed();
        let seed = self.spec.seed;
        for (i, g) in self.spec.generators.iter().enumerate() {
            if g.point() != point || !g.window.contains(elapsed) || !matches(&g.target) {
                continue;
            }
            let d = Draw::new(seed, i, point, key, n);
            if !d.chance(g.probability) {
                continue;
            }
            if let Some(f) = make(&g.kind, &d) {
                return Some((n, Some((f, Source::Generator(i)))));
            }
        }
        Some((n, None))
    }

    fn on_connection(&mut self, service: &str, port: u16) -> Option<Decision> {
        let key = format!("{service}:{port}");
        let (n, f) = self.decide(
            Point::Connection,
            &key,
            |t| match t {
                Target::Service { name, port: p } => {
                    glob(name, service) && p.is_none_or(|p| p == port)
                }
                _ => false,
            },
            connection_fault,
        )?;
        Some((n, key, f))
    }

    fn on_ingress(&mut self, host: &str) -> Option<Decision> {
        let key = host.to_lowercase();
        let (n, f) = self.decide(
            Point::Ingress,
            &key,
            |t| matches!(t, Target::Host(h) if glob(h, &key)),
            connection_fault,
        )?;
        Some((n, key, f))
    }

    fn on_dns(&mut self, name: &str, qtype: &str) -> Option<Decision> {
        let name = name.trim_end_matches('.').to_lowercase();
        let key = format!("{name} {qtype}");
        let (n, f) = self.decide(
            Point::Dns,
            &key,
            |t| matches!(t, Target::Dns(p) if glob(p, &name)),
            |k, d| match k {
                Kind::Dns { answer, delay } => Some(match answer {
                    DnsAnswer::ServFail => Fault::DnsServFail,
                    DnsAnswer::NxDomain => Fault::DnsNxDomain,
                    DnsAnswer::None => Fault::DnsNoAnswer,
                    DnsAnswer::Delay => Fault::DnsDelay {
                        delay: d.range_ms(*delay),
                    },
                }),
                _ => None,
            },
        )?;
        Some((n, key, f))
    }

    fn on_request(&mut self, r: &Request<'_>) -> Option<Decision> {
        let key = r.key();
        let (n, f) = self.decide(
            Point::Api,
            &key,
            |t| matches!(t, Target::Api(a) if api_matches(a, r, false)),
            |k, _| match k {
                Kind::ApiError {
                    status,
                    retry_after,
                } => Some(Fault::ApiError {
                    status: *status,
                    retry_after: *retry_after,
                }),
                Kind::ApiTimeout { delay } => Some(Fault::ApiTimeout { delay: *delay }),
                _ => None,
            },
        )?;
        Some((n, key, f))
    }

    fn on_watch(&mut self, r: &Request<'_>, pending: usize) -> Option<Decision> {
        let key = r.key();
        let (n, f) = self.decide(
            Point::Watch,
            &key,
            |t| matches!(t, Target::Api(a) if api_matches(a, r, true)),
            |k, d| match k {
                Kind::WatchGone => Some(Fault::WatchGone),
                Kind::WatchDrop if pending > 0 => Some(Fault::WatchDrop {
                    deliver: usize::try_from(d.below(pending as u64)).expect("fits usize"),
                }),
                Kind::WatchDelay { delay } => Some(Fault::WatchDelay {
                    delay: d.range_ms(*delay),
                }),
                _ => None,
            },
        )?;
        Some((n, key, f))
    }

    /// Scripted faults due by now that `node` has not taken yet; taking
    /// them marks them taken for `node`.
    fn take_due(&mut self, node: &str) -> Vec<Due> {
        let elapsed = self.elapsed();
        let mut due = Vec::new();
        for (i, s) in self.spec.scripted.iter().enumerate() {
            if s.at > elapsed
                || s.target.node.as_deref().is_some_and(|n| n != node)
                || !self.taken.insert((i, node.to_owned()))
            {
                continue;
            }
            due.push(Due {
                index: i,
                fault: match s.kind {
                    ScriptedKind::PodKill => Fault::PodKill,
                    ScriptedKind::PodPause => Fault::PodPause { length: s.length },
                    ScriptedKind::NodeKill => Fault::NodeKill,
                    ScriptedKind::NodePause => Fault::NodePause { length: s.length },
                },
                target: s.target.clone(),
            });
        }
        due
    }

    /// When the next scripted fault for `node` is due.
    fn next_due(&self, node: &str) -> Option<MonoTime> {
        self.spec
            .scripted
            .iter()
            .enumerate()
            .filter(|(i, s)| {
                s.target.node.as_deref().is_none_or(|n| n == node)
                    && !self.taken.contains(&(*i, node.to_owned()))
            })
            .map(|(_, s)| MonoTime(self.started.0 + s.at.as_nanos() as u64))
            .min()
    }
}

fn connection_fault(k: &Kind, d: &Draw) -> Option<Fault> {
    match k {
        Kind::Refuse => Some(Fault::Refuse),
        Kind::Stall => Some(Fault::Stall),
        Kind::Reset {
            after_bytes,
            direction,
        } => Some(Fault::Reset {
            after_bytes: d.range_u64(*after_bytes),
            direction: *direction,
        }),
        Kind::Latency { delay } => Some(Fault::Latency {
            delay: d.range_ms(*delay),
        }),
        _ => None,
    }
}

/// Where fired faults go besides the in-memory log (the shell appends
/// them to `faults.jsonl`).
pub type Sink = Arc<dyn Fn(&Injected) + Send + Sync>;

/// How many fired faults a cluster keeps in memory; the sink has all.
pub const LOG_CAPACITY: usize = 100_000;

#[derive(Default)]
struct Cluster {
    schedule: Option<FaultSchedule>,
    log: Vec<Injected>,
    sink: Option<Sink>,
    replay: Option<Replay>,
}

/// One cluster's fault state, shared by everything that injects faults
/// into it. Cloning shares it.
#[derive(Clone, Default)]
pub struct Faults(Arc<Mutex<Cluster>>);

impl fmt::Debug for Faults {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let c = self.lock();
        f.debug_struct("Faults")
            .field("schedule", &c.schedule.as_ref().map(|s| s.spec.seed))
            .field("log", &c.log.len())
            .finish()
    }
}

/// Replay progress (`kubemu replay`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReplayStatus {
    /// Logged faults.
    pub total: usize,
    /// Logged faults the replay took again.
    pub matched: usize,
    /// The first decision that differs from the log.
    pub divergence: Option<String>,
}

impl Faults {
    /// A cluster's state starting from `schedule` (a snapshot's), with an
    /// empty log.
    pub fn from_schedule(schedule: Option<FaultSchedule>) -> Self {
        let f = Self::default();
        f.lock().schedule = schedule;
        f
    }

    fn lock(&self) -> MutexGuard<'_, Cluster> {
        self.0.lock().expect("faults poisoned")
    }

    pub fn set_sink(&self, sink: Option<Sink>) {
        self.lock().sink = sink;
    }

    /// Replaces the schedule, restarting its counters and windows.
    pub fn apply(&self, schedule: FaultSchedule) {
        let mut c = self.lock();
        c.schedule = Some(schedule);
        c.replay = None;
    }

    /// [`Faults::apply`], comparing every decision with `log`, the
    /// earlier run's.
    pub fn replay(&self, schedule: FaultSchedule, log: &[Logged]) {
        let mut c = self.lock();
        c.schedule = Some(schedule);
        c.replay = Some(Replay {
            expected: Arc::new(Index::new(log)),
            total: log.len(),
            ..Replay::default()
        });
    }

    pub fn replay_status(&self) -> Option<ReplayStatus> {
        self.lock().replay.as_ref().map(|r| ReplayStatus {
            total: r.total,
            matched: r.matched,
            divergence: r.divergence.clone(),
        })
    }

    pub fn clear(&self) -> bool {
        let mut c = self.lock();
        c.replay = None;
        c.schedule.take().is_some()
    }

    /// The schedule with its counters, for a snapshot.
    pub fn schedule(&self) -> Option<FaultSchedule> {
        self.lock().schedule.clone()
    }

    /// The applied object and its counters, as `kubemu faults get` shows.
    pub fn describe(&self) -> Option<Value> {
        let c = self.lock();
        let s = c.schedule.as_ref()?;
        let mut v = s.object.clone();
        let counters: serde_json::Map<String, Value> = Point::ALL
            .iter()
            .filter_map(|p| {
                let n: u64 = s
                    .counters
                    .iter()
                    .filter(|((q, _), _)| q == p)
                    .map(|(_, n)| n)
                    .sum();
                (n > 0).then(|| (p.as_str().to_owned(), json!(n)))
            })
            .collect();
        let fired = c.log.len();
        if let Some(m) = v.as_object_mut() {
            m.insert(
                "status".into(),
                json!({
                    "elapsedMs": s.elapsed().as_millis() as u64,
                    "decisions": counters,
                    "fired": fired,
                }),
            );
        }
        Some(v)
    }

    /// The faults fired since the cluster started (the latest
    /// [`LOG_CAPACITY`]).
    pub fn log(&self) -> Vec<Injected> {
        self.lock().log.clone()
    }

    /// How many faults fired, for callers that read the log in steps.
    pub fn log_len(&self) -> usize {
        self.lock().log.len()
    }

    /// The faults after the first `from`.
    pub fn log_since(&self, from: usize) -> Vec<Injected> {
        let c = self.lock();
        c.log.get(from..).map(<[_]>::to_vec).unwrap_or_default()
    }

    fn settle(c: &mut Cluster, point: Point, decided: Option<Decision>) -> Option<Fault> {
        let (n, key, fired) = decided?;
        if let Some(r) = &mut c.replay {
            r.check(point, &key, n, fired.as_ref().map(|(f, _)| f));
        }
        let (fault, source) = fired?;
        Self::push(c, point, key, n, fault, source);
        Some(fault)
    }

    fn push(c: &mut Cluster, point: Point, target: String, n: u64, fault: Fault, source: Source) {
        let s = c.schedule.as_ref().expect("a decision needs a schedule");
        let inj = Injected {
            point,
            target,
            n,
            fault,
            source,
            offset: s.elapsed(),
            wall: s.env.clock.wall().0,
        };
        if let Some(sink) = &c.sink {
            sink(&inj);
        }
        if c.log.len() >= LOG_CAPACITY {
            c.log.drain(..LOG_CAPACITY / 10);
        }
        c.log.push(inj);
    }

    /// A connection to Service `namespace/name` on port `port`, through
    /// the Service proxy.
    pub fn on_connection(&self, service: &str, port: u16) -> Option<Fault> {
        let mut c = self.lock();
        let d = c.schedule.as_mut()?.on_connection(service, port);
        Self::settle(&mut c, Point::Connection, d)
    }

    /// A request for `host` through the ingress proxy.
    pub fn on_ingress(&self, host: &str) -> Option<Fault> {
        let mut c = self.lock();
        let d = c.schedule.as_mut()?.on_ingress(host);
        Self::settle(&mut c, Point::Ingress, d)
    }

    /// A DNS query for `name` of type `qtype` (`A`, `AAAA`, ...).
    pub fn on_dns(&self, name: &str, qtype: &str) -> Option<Fault> {
        let mut c = self.lock();
        let d = c.schedule.as_mut()?.on_dns(name, qtype);
        Self::settle(&mut c, Point::Dns, d)
    }

    /// An API request, before it runs.
    pub fn on_request(&self, r: &Request<'_>) -> Option<Fault> {
        let mut c = self.lock();
        let d = c.schedule.as_mut()?.on_request(r);
        Self::settle(&mut c, Point::Api, d)
    }

    /// A watch (`r.verb` is `watch`) about to deliver `pending` events.
    pub fn on_watch(&self, r: &Request<'_>, pending: usize) -> Option<Fault> {
        let mut c = self.lock();
        let d = c.schedule.as_mut()?.on_watch(r, pending);
        Self::settle(&mut c, Point::Watch, d)
    }

    /// Scripted faults due for `node`'s kubelet; each is handed to every
    /// node once.
    pub fn take_due(&self, node: &str) -> Vec<Due> {
        self.lock()
            .schedule
            .as_mut()
            .map(|s| s.take_due(node))
            .unwrap_or_default()
    }

    /// When the next scripted fault for `node` is due.
    pub fn next_due(&self, node: &str) -> Option<MonoTime> {
        self.lock().schedule.as_ref()?.next_due(node)
    }

    /// Logs a scripted fault the kubelet carried out on `target` (a pod's
    /// `namespace/name` or a node).
    pub fn record(&self, due: &Due, point: Point, target: &str) {
        let mut c = self.lock();
        let Some(s) = c.schedule.as_mut() else {
            return;
        };
        let cn = s.counters.entry((point, target.to_owned())).or_insert(0);
        let n = *cn;
        *cn += 1;
        let fired = Some((due.fault, Source::Scripted(due.index)));
        Self::settle(&mut c, point, Some((n, target.to_owned(), fired)));
    }
}

#[cfg(test)]
mod tests;
