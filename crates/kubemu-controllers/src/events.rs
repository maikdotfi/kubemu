//! Events (ADR 0023). Controllers return [`Action::Event`](crate::Action)
//! (or an event tied to a request's success); the [`Manager`](crate::Manager)
//! hands them to its cluster's [`Recorder`], which correlates them as
//! client-go v0.37.3 does and turns them into API writes.
//!
//! Two correlators, as upstream has two:
//! - [`Source::Record`] (`tools/record`, the kubelet and
//!   kube-controller-manager): a spam filter (a token bucket per source
//!   and object, burst 25, one token per 300 s), an aggregator (more than
//!   ten events within 600 s that differ only in message become one
//!   `(combined from similar events): ...` event) and a logger that turns
//!   a repeat into a strategic merge PATCH of `count`, `lastTimestamp` and
//!   `message`. Each cache keeps 4096 entries, least recently used out.
//! - [`Source::Series`] (`tools/events`, the scheduler): the first repeat
//!   starts `series` (`count: 2`) and PATCHes it; later repeats only count,
//!   written every 30 minutes and when the series ends (6 minutes without a
//!   repeat). The object is the core/v1 view of an events.k8s.io/v1 Event.
//!
//! Determinism: timestamps come from the wall clock of `Env`, windows from
//! its monotonic clock, caches are ordered, and names
//! (`<object>.<hex Unix nanoseconds>`) are made unique per cluster by
//! taking one nanosecond more than the last name when the clock has not
//! moved.

use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

use kubemu_api::HttpRequest;
use kubemu_api::object::{self, path};
use kubemu_env::{MonoTime, WallTime};
use serde_json::{Value, json};

use crate::res;

pub const NORMAL: &str = "Normal";
pub const WARNING: &str = "Warning";

/// In a message of an event tied to a request, replaced by the name of
/// the object the request returned (a pod created with `generateName`).
pub const CREATED_NAME: &str = "{name}";

const LRU_ENTRIES: usize = 4096;
const AGGREGATE_MAX_EVENTS: usize = 10;
const AGGREGATE_INTERVAL: Duration = Duration::from_secs(600);
const SPAM_BURST: u64 = 25;
/// The spam filter's refill: one token per this long.
const SPAM_TOKEN: Duration = Duration::from_secs(300);
const SERIES_REFRESH: Duration = Duration::from_secs(30 * 60);
const SERIES_FINISH: Duration = Duration::from_secs(6 * 60);

/// Who reports an event, and so which correlator it goes through.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Source {
    /// `tools/record`: `source.component` and `source.host` (also
    /// `reportingComponent` and `reportingInstance`).
    Record {
        component: &'static str,
        host: String,
    },
    /// `tools/events`: reporting controller and instance, and the action.
    Series {
        controller: &'static str,
        instance: String,
        action: &'static str,
    },
}

impl Source {
    /// A kube-controller-manager controller (no host).
    pub fn controller(component: &'static str) -> Self {
        Self::Record {
            component,
            host: String::new(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Event {
    pub source: Source,
    /// The `involvedObject` (`regarding`) reference.
    pub involved: Value,
    /// [`NORMAL`] or [`WARNING`].
    pub type_: &'static str,
    pub reason: String,
    pub message: String,
}

impl Event {
    pub fn new(
        source: Source,
        involved: Value,
        type_: &'static str,
        reason: &str,
        message: impl Into<String>,
    ) -> Self {
        Self {
            source,
            involved,
            type_,
            reason: reason.to_owned(),
            message: message.into(),
        }
    }

    /// An event about `obj` from a kube-controller-manager controller.
    pub fn about(
        component: &'static str,
        obj: &Value,
        type_: &'static str,
        reason: &str,
        message: impl Into<String>,
    ) -> Self {
        Self::new(
            Source::controller(component),
            reference(obj),
            type_,
            reason,
            message,
        )
    }
}

/// An `ObjectReference` to `obj` (`ref.GetReference`), empty fields
/// left out.
pub fn reference(obj: &Value) -> Value {
    let mut r = serde_json::Map::new();
    let mut put = |k: &str, v: Option<&str>| {
        if let Some(v) = v.filter(|v| !v.is_empty()) {
            r.insert(k.into(), json!(v));
        }
    };
    put("kind", obj["kind"].as_str());
    put("namespace", Some(object::namespace(obj)));
    put("name", Some(object::name(obj)));
    put("uid", object::uid(obj));
    put("apiVersion", obj["apiVersion"].as_str());
    put("resourceVersion", object::resource_version(obj));
    Value::Object(r)
}

/// A reference to container `name` of `pod` (`GenerateContainerRef`).
pub fn container_reference(pod: &Value, name: &str) -> Value {
    let init = pod["spec"]["initContainers"]
        .as_array()
        .into_iter()
        .flatten()
        .any(|c| c["name"] == name);
    let list = if init { "initContainers" } else { "containers" };
    let mut r = reference(pod);
    r["fieldPath"] = json!(format!("spec.{list}{{{name}}}"));
    r
}

/// An LRU cache (`k8s.io/utils/lru`): `get` and `add` make an entry the
/// most recent; past capacity the least recent goes.
#[derive(Debug)]
struct Lru<V> {
    tick: u64,
    entries: BTreeMap<String, (u64, V)>,
    order: BTreeMap<u64, String>,
}

impl<V> Default for Lru<V> {
    fn default() -> Self {
        Self {
            tick: 0,
            entries: BTreeMap::new(),
            order: BTreeMap::new(),
        }
    }
}

impl<V> Lru<V> {
    fn touch(&mut self, key: &str) -> u64 {
        self.tick += 1;
        if let Some((t, _)) = self.entries.get(key) {
            self.order.remove(t);
        }
        self.order.insert(self.tick, key.to_owned());
        self.tick
    }

    fn get(&mut self, key: &str) -> Option<&mut V> {
        if !self.entries.contains_key(key) {
            return None;
        }
        let t = self.touch(key);
        let e = self.entries.get_mut(key)?;
        e.0 = t;
        Some(&mut e.1)
    }

    fn add(&mut self, key: &str, v: V) {
        let t = self.touch(key);
        self.entries.insert(key.to_owned(), (t, v));
        if self.entries.len() > LRU_ENTRIES
            && let Some((_, oldest)) = self.order.pop_first()
        {
            self.entries.remove(&oldest);
        }
    }
}

/// A token bucket, its tokens counted in nanoseconds of refill.
#[derive(Debug)]
struct Bucket {
    tokens: u128,
    at: MonoTime,
}

#[derive(Debug, Default)]
struct Aggregate {
    messages: BTreeSet<String>,
    last: Option<MonoTime>,
}

/// What the logger remembers of a written event.
#[derive(Clone, Debug)]
struct Logged {
    count: i64,
    first: Value,
    name: String,
    resource_version: String,
}

/// A `tools/events` event and its series.
#[derive(Debug)]
struct Isomorphic {
    event: Value,
    at: MonoTime,
    /// Count, last observed (wall, for the object; monotonic, for the end).
    series: Option<(i64, WallTime, MonoTime)>,
}

/// A write the [`Manager`](crate::Manager) carries out for the recorder.
#[derive(Clone, Debug)]
pub struct Write {
    pub request: HttpRequest,
    /// Sent instead when `request` (a PATCH) finds no event.
    pub create: Option<HttpRequest>,
    /// Hand the written event back through [`Recorder::recorded`].
    pub update_state: bool,
}

/// One cluster's event correlator (ADR 0023). In memory only: a fork or a
/// restart starts afresh, as a restarted component does upstream.
#[derive(Debug, Default)]
pub struct Recorder {
    last_name: u64,
    spam: Lru<Bucket>,
    aggregate: Lru<Aggregate>,
    log: Lru<Logged>,
    series: BTreeMap<String, Isomorphic>,
    next_refresh: Option<MonoTime>,
    next_finish: Option<MonoTime>,
}

fn after(t: MonoTime, d: Duration) -> MonoTime {
    MonoTime(t.0 + d.as_nanos() as u64)
}

/// `metav1.Time`: RFC 3339 in seconds.
fn time(wall: WallTime) -> String {
    object::rfc3339(wall.0 / 1_000_000_000)
}

/// `metav1.MicroTime`: RFC 3339 with microseconds.
fn micro_time(wall: WallTime) -> String {
    let s = time(wall);
    let micros = wall.0 % 1_000_000_000 / 1_000;
    format!("{}.{micros:06}Z", s.trim_end_matches('Z'))
}

fn namespace_of(involved: &Value) -> &str {
    involved["namespace"]
        .as_str()
        .filter(|n| !n.is_empty())
        .unwrap_or("default")
}

fn field<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or("")
}

/// `getEventKey`.
fn event_key(e: &Value) -> String {
    let (s, o) = (&e["source"], &e["involvedObject"]);
    [
        field(s, "component"),
        field(s, "host"),
        field(o, "kind"),
        field(o, "namespace"),
        field(o, "name"),
        field(o, "fieldPath"),
        field(o, "uid"),
        field(o, "apiVersion"),
        field(e, "type"),
        field(e, "reason"),
        field(e, "message"),
    ]
    .concat()
}

/// `getSpamKey`.
fn spam_key(e: &Value) -> String {
    let (s, o) = (&e["source"], &e["involvedObject"]);
    [
        field(s, "component"),
        field(s, "host"),
        field(o, "kind"),
        field(o, "namespace"),
        field(o, "name"),
        field(o, "uid"),
        field(o, "apiVersion"),
        field(e, "type"),
    ]
    .concat()
}

/// `EventAggregatorByReasonFunc`: the group key and the message.
fn aggregate_key(e: &Value) -> String {
    let (s, o) = (&e["source"], &e["involvedObject"]);
    [
        field(s, "component"),
        field(s, "host"),
        field(o, "kind"),
        field(o, "namespace"),
        field(o, "name"),
        field(o, "uid"),
        field(o, "apiVersion"),
        field(e, "type"),
        field(e, "reason"),
        field(e, "reportingComponent"),
        field(e, "reportingInstance"),
    ]
    .concat()
}

fn events_path(ns: &str, name: Option<&str>) -> String {
    path(res("", "events"), ns, name, None)
}

/// The user agent of the component that writes an event.
fn user_agent(event: &Value) -> &'static str {
    match field(event, "reportingComponent") {
        "kubelet" => crate::KUBELET_UA,
        "default-scheduler" => crate::SCHEDULER_UA,
        _ => crate::CONTROLLER_MANAGER_UA,
    }
}

fn create(event: &Value) -> HttpRequest {
    let mut e = event.clone();
    if let Some(m) = e["metadata"].as_object_mut() {
        m.remove("resourceVersion");
    }
    HttpRequest::new(
        "POST",
        &events_path(field(&e["metadata"], "namespace"), None),
    )
    .json(&e)
    .with_user_agent(user_agent(event))
}

fn patch(event: &Value, body: &Value) -> HttpRequest {
    let m = &event["metadata"];
    let p = events_path(field(m, "namespace"), Some(field(m, "name")));
    HttpRequest::new("PATCH", &p)
        .json(body)
        .with_content_type("application/strategic-merge-patch+json")
        .with_user_agent(user_agent(event))
}

impl Recorder {
    /// `<object>.<hex nanoseconds>`, unique per recorder.
    fn name(&mut self, base: &str, wall: WallTime) -> String {
        let ns = wall.0.max(self.last_name + 1);
        self.last_name = ns;
        format!("{base}.{ns:x}")
    }

    /// The write `ev` needs, if any.
    pub fn record(&mut self, ev: &Event, now: MonoTime, wall: WallTime) -> Option<Write> {
        match &ev.source {
            Source::Record { component, host } => self.record_v1(ev, component, host, now, wall),
            Source::Series {
                controller,
                instance,
                action,
            } => self.record_series(ev, controller, instance, action, now, wall),
        }
    }

    /// `tools/record`: `EventCorrelate`, then the write.
    fn record_v1(
        &mut self,
        ev: &Event,
        component: &str,
        host: &str,
        now: MonoTime,
        wall: WallTime,
    ) -> Option<Write> {
        let ns = namespace_of(&ev.involved).to_owned();
        let ts = time(wall);
        let mut source = json!({"component": component});
        if !host.is_empty() {
            source["host"] = json!(host);
        }
        let base = field(&ev.involved, "name").to_owned();
        let mut event = json!({
            "apiVersion": "v1",
            "kind": "Event",
            "metadata": {"namespace": ns},
            "involvedObject": ev.involved,
            "reason": ev.reason,
            "message": ev.message,
            "source": source,
            "firstTimestamp": ts,
            "lastTimestamp": ts,
            "count": 1,
            "type": ev.type_,
            "eventTime": null,
            "reportingComponent": component,
            "reportingInstance": host,
        });

        // EventAggregate.
        let mut key = event_key(&event);
        let group = aggregate_key(&event);
        let mut rec = self.aggregate.get(&group).map(std::mem::take);
        if rec
            .as_ref()
            .and_then(|r| r.last)
            .is_none_or(|last| now.saturating_since(last) > AGGREGATE_INTERVAL)
        {
            rec = Some(Aggregate::default());
        }
        let mut rec = rec.unwrap_or_default();
        rec.messages.insert(ev.message.clone());
        rec.last = Some(now);
        let aggregated = rec.messages.len() >= AGGREGATE_MAX_EVENTS;
        if aggregated {
            // Upstream pops an arbitrary one; the first is as good.
            rec.messages.pop_first();
        }
        self.aggregate.add(&group, rec);
        if aggregated {
            event["message"] = json!(format!("(combined from similar events): {}", ev.message));
            key = group;
        }

        // eventObserve.
        let mut body = None;
        if let Some(last) = self.log.get(&key).cloned().filter(|l| l.count > 0) {
            event["metadata"]["name"] = json!(last.name);
            if !last.resource_version.is_empty() {
                event["metadata"]["resourceVersion"] = json!(last.resource_version);
            }
            event["firstTimestamp"] = last.first;
            event["count"] = json!(last.count + 1);
            body = Some(json!({
                "count": last.count + 1,
                "lastTimestamp": event["lastTimestamp"],
                "message": event["message"],
            }));
        } else {
            // Named only when new, so repeats use up no names.
            event["metadata"]["name"] = json!(self.name(&base, wall));
        }
        self.observe(&key, &event);

        // The spam filter, on the observed event.
        let bucket = SPAM_TOKEN.as_nanos();
        let cap = bucket * u128::from(SPAM_BURST);
        let skey = spam_key(&event);
        let mut b = self
            .spam
            .get(&skey)
            .map(|b| Bucket {
                tokens: b.tokens,
                at: b.at,
            })
            .unwrap_or(Bucket {
                tokens: cap,
                at: now,
            });
        b.tokens = (b.tokens + now.saturating_since(b.at).as_nanos()).min(cap);
        b.at = now;
        let accept = b.tokens >= bucket;
        if accept {
            b.tokens -= bucket;
        }
        self.spam.add(&skey, b);
        if !accept {
            return None;
        }
        Some(match body {
            Some(b) => Write {
                request: patch(&event, &b),
                create: Some(create(&event)),
                update_state: true,
            },
            None => Write {
                request: create(&event),
                create: None,
                update_state: true,
            },
        })
    }

    fn observe(&mut self, key: &str, event: &Value) {
        let logged = Logged {
            count: event["count"].as_i64().unwrap_or(0),
            first: event["firstTimestamp"].clone(),
            name: object::name(event).to_owned(),
            resource_version: object::resource_version(event).unwrap_or("").to_owned(),
        };
        self.log.add(key, logged);
    }

    /// `UpdateState`: the event as the server wrote it.
    pub fn recorded(&mut self, event: &Value) {
        self.observe(&event_key(event), event);
    }

    /// `tools/events`: a new event, a series' start, or a count.
    fn record_series(
        &mut self,
        ev: &Event,
        controller: &str,
        instance: &str,
        action: &str,
        now: MonoTime,
        wall: WallTime,
    ) -> Option<Write> {
        let key = [
            ev.type_,
            action,
            &ev.reason,
            controller,
            instance,
            &ev.involved.to_string(),
        ]
        .join("\n");
        if self.next_finish.is_none() {
            self.next_finish = Some(after(now, SERIES_FINISH));
            self.next_refresh = Some(after(now, SERIES_REFRESH));
        }
        if let Some(iso) = self.series.get_mut(&key) {
            return match &mut iso.series {
                Some((count, w, m)) => {
                    *count += 1;
                    (*w, *m) = (wall, now);
                    None
                }
                None => {
                    iso.series = Some((2, wall, now));
                    Some(series_write(iso))
                }
            };
        }
        let ns = namespace_of(&ev.involved).to_owned();
        let name = self.name(field(&ev.involved, "name"), wall);
        let event = json!({
            "apiVersion": "v1",
            "kind": "Event",
            "metadata": {"name": name, "namespace": ns},
            "involvedObject": ev.involved,
            "reason": ev.reason,
            "message": ev.message,
            "source": {},
            "firstTimestamp": null,
            "lastTimestamp": null,
            "type": ev.type_,
            "eventTime": micro_time(wall),
            "action": action,
            "reportingComponent": controller,
            "reportingInstance": instance,
        });
        let w = Write {
            request: create(&event),
            create: None,
            update_state: false,
        };
        let iso = Isomorphic {
            event,
            at: now,
            series: None,
        };
        self.series.insert(key, iso);
        Some(w)
    }

    /// Series refreshes and ends due at `now` (`refreshExistingEventSeries`
    /// every 30 minutes, `finishSeries` every 6).
    pub fn tick(&mut self, now: MonoTime) -> Vec<Write> {
        let mut out = Vec::new();
        if self.next_finish.is_some_and(|t| now >= t) {
            self.series.retain(|_, iso| match iso.series {
                Some((_, _, last)) if now.saturating_since(last) > SERIES_FINISH => {
                    out.push(series_write(iso));
                    false
                }
                None => now.saturating_since(iso.at) <= SERIES_FINISH,
                Some(_) => true,
            });
            self.next_finish = Some(after(now, SERIES_FINISH));
        }
        if self.next_refresh.is_some_and(|t| now >= t) {
            out.extend(
                self.series
                    .values()
                    .filter(|i| i.series.is_some())
                    .map(series_write),
            );
            self.next_refresh = Some(after(now, SERIES_REFRESH));
        }
        out
    }

    /// When [`Recorder::tick`] has something to do, while series are open.
    pub fn next_wake(&self) -> Option<MonoTime> {
        if self.series.is_empty() {
            return None;
        }
        self.next_finish.into_iter().chain(self.next_refresh).min()
    }
}

/// The PATCH of a series (`createPatchBytesForSeries`), creating the
/// event with its series if it is gone.
fn series_write(iso: &Isomorphic) -> Write {
    let (count, wall, _) = iso.series.unwrap_or((1, WallTime(0), MonoTime(0)));
    let series = json!({"count": count, "lastObservedTime": micro_time(wall)});
    let mut event = iso.event.clone();
    event["series"] = series.clone();
    Write {
        request: patch(&event, &json!({"series": series})),
        create: Some(create(&event)),
        update_state: false,
    }
}

/// Go's `time.Duration.String()` of `d` truncated to milliseconds.
pub fn go_duration(d: Duration) -> String {
    let ms = d.as_millis();
    if ms == 0 {
        return "0s".into();
    }
    if ms < 1000 {
        return format!("{ms}ms");
    }
    let (h, m) = (ms / 3_600_000, ms / 60_000 % 60);
    let (s, frac) = (ms / 1000 % 60, ms % 1000);
    let mut secs = s.to_string();
    if frac > 0 {
        let f = format!("{frac:03}");
        secs = format!("{s}.{}", f.trim_end_matches('0'));
    }
    match (h, m) {
        (0, 0) => format!("{secs}s"),
        (0, m) => format!("{m}m{secs}s"),
        (h, m) => format!("{h}h{m}m{secs}s"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pod() -> Value {
        json!({"apiVersion": "v1", "kind": "Pod", "metadata": {"name": "web", "namespace": "ns", "uid": "u1", "resourceVersion": "7"},
            "spec": {"initContainers": [{"name": "init"}], "containers": [{"name": "app"}]}})
    }

    fn kubelet(reason: &str, message: &str) -> Event {
        let src = Source::Record {
            component: "kubelet",
            host: "n1".into(),
        };
        Event::new(
            src,
            container_reference(&pod(), "app"),
            WARNING,
            reason,
            message,
        )
    }

    fn body(r: &HttpRequest) -> Value {
        serde_json::from_slice(&r.body).unwrap()
    }

    const S: u64 = 1_000_000_000;

    #[test]
    fn references_and_times() {
        assert_eq!(
            container_reference(&pod(), "init")["fieldPath"],
            "spec.initContainers{init}"
        );
        assert_eq!(
            reference(&pod()),
            json!({"kind": "Pod", "namespace": "ns", "name": "web", "uid": "u1", "apiVersion": "v1", "resourceVersion": "7"})
        );
        assert_eq!(
            micro_time(WallTime(1_700_000_000 * S + 1_234_567)),
            "2023-11-14T22:13:20.001234Z"
        );
        for (ms, want) in [
            (0, "0s"),
            (7, "7ms"),
            (1500, "1.5s"),
            (61_250, "1m1.25s"),
            (3_600_000, "1h0m0s"),
        ] {
            assert_eq!(go_duration(Duration::from_millis(ms)), want);
        }
    }

    /// A repeat PATCHes the first event's count; unique names even when
    /// the clock stands still.
    #[test]
    fn repeats_count_up_on_one_object() {
        let mut r = Recorder::default();
        let wall = WallTime(1_700_000_000 * S);
        let e = kubelet("BackOff", "Back-off restarting failed container app");
        let w1 = r.record(&e, MonoTime(0), wall).unwrap();
        assert_eq!(w1.request.method, "POST");
        let created = body(&w1.request);
        assert_eq!(created["count"], 1);
        assert_eq!(
            created["source"],
            json!({"component": "kubelet", "host": "n1"})
        );
        assert_eq!(
            created["involvedObject"]["fieldPath"],
            "spec.containers{app}"
        );
        let name = object::name(&created).to_owned();
        assert_eq!(name, format!("web.{:x}", wall.0));
        let mut stored = created.clone();
        stored["metadata"]["resourceVersion"] = json!("10");
        r.recorded(&stored);

        let later = WallTime(wall.0 + 20 * S);
        let w2 = r.record(&e, MonoTime(20 * S), later).unwrap();
        assert_eq!(w2.request.method, "PATCH");
        assert!(
            w2.request
                .path
                .ends_with(&format!("/namespaces/ns/events/{name}"))
        );
        assert_eq!(
            body(&w2.request),
            json!({"count": 2, "lastTimestamp": "2023-11-14T22:13:40Z", "message": e.message})
        );
        let fallback = body(w2.create.as_ref().unwrap());
        assert_eq!(fallback["count"], 2);
        assert!(fallback["metadata"].get("resourceVersion").is_none());

        // Another event at the same instant gets the next nanosecond.
        let other = kubelet("Failed", "Error: ErrImagePull");
        let w3 = r.record(&other, MonoTime(20 * S), later).unwrap();
        assert_eq!(
            object::name(&body(&w3.request)),
            format!("web.{:x}", wall.0 + 20 * S)
        );
        let w4 = r
            .record(&kubelet("Failed", "x"), MonoTime(20 * S), later)
            .unwrap();
        assert_eq!(
            object::name(&body(&w4.request)),
            format!("web.{:x}", wall.0 + 20 * S + 1)
        );
    }

    /// 25 writes in a burst, then one per 300 s, as upstream's spam filter.
    #[test]
    fn spam_filter_limits_one_object() {
        let mut r = Recorder::default();
        let e = kubelet("Unhealthy", "Readiness probe failed: nope");
        let wall = WallTime(1_700_000_000 * S);
        let written = (0..40)
            .filter(|i| {
                r.record(&e, MonoTime(i * S), WallTime(wall.0 + i * S))
                    .is_some()
            })
            .count();
        assert_eq!(written, 25);
        // 300 s after the burst began only 25 more seconds of refill are
        // missing; at 325 s one token is back.
        assert!(r.record(&e, MonoTime(299 * S), wall).is_none());
        let w = r.record(&e, MonoTime(325 * S), wall).unwrap();
        // Filtered repeats still counted: 40 + 1 earlier, this is the 42nd.
        assert_eq!(body(&w.request)["count"], 42);
    }

    /// The tenth distinct message within 600 s is combined.
    #[test]
    fn similar_events_are_combined() {
        let mut r = Recorder::default();
        let wall = WallTime(1_700_000_000 * S);
        for i in 0..9 {
            let w = r.record(&kubelet("Failed", &format!("m{i}")), MonoTime(i * S), wall);
            assert!(
                !body(&w.unwrap().request)["message"]
                    .as_str()
                    .unwrap()
                    .starts_with("(combined")
            );
        }
        let w = r
            .record(&kubelet("Failed", "m9"), MonoTime(9 * S), wall)
            .unwrap();
        assert_eq!(
            body(&w.request)["message"],
            "(combined from similar events): m9"
        );
        let w = r
            .record(&kubelet("Failed", "m10"), MonoTime(10 * S), wall)
            .unwrap();
        assert_eq!(w.request.method, "PATCH");
        assert_eq!(
            body(&w.request)["message"],
            "(combined from similar events): m10"
        );
        // After 600 s quiet, messages stand alone again.
        let w = r
            .record(&kubelet("Failed", "m11"), MonoTime(611 * S), wall)
            .unwrap();
        assert_eq!(body(&w.request)["message"], "m11");
    }

    #[test]
    fn scheduler_series() {
        let mut r = Recorder::default();
        let src = Source::Series {
            controller: "default-scheduler",
            instance: "default-scheduler-kubemu".into(),
            action: "Scheduling",
        };
        let e = Event::new(
            src,
            reference(&pod()),
            WARNING,
            "FailedScheduling",
            "0/1 nodes are available",
        );
        let wall = WallTime(1_700_000_000 * S);
        let w = r.record(&e, MonoTime(0), wall).unwrap();
        let created = body(&w.request);
        assert_eq!(created["eventTime"], "2023-11-14T22:13:20.000000Z");
        assert_eq!(created["reportingComponent"], "default-scheduler");
        assert_eq!(created["action"], "Scheduling");
        assert!(created.get("count").is_none());
        assert_eq!(r.next_wake(), Some(MonoTime(360 * S)));

        let w = r.record(&e, MonoTime(S), WallTime(wall.0 + S)).unwrap();
        assert_eq!(
            body(&w.request),
            json!({"series": {"count": 2, "lastObservedTime": "2023-11-14T22:13:21.000000Z"}})
        );
        for i in 2..10 {
            assert!(
                r.record(&e, MonoTime(i * S), WallTime(wall.0 + i * S))
                    .is_none()
            );
        }
        // Not over before 6 minutes without a repeat.
        assert!(r.tick(MonoTime(360 * S)).is_empty());
        let w = r.tick(MonoTime(720 * S));
        assert_eq!(w.len(), 1);
        assert_eq!(body(&w[0].request)["series"]["count"], 10);
        assert_eq!(r.next_wake(), None);
        // A new occurrence starts a new event.
        let w = r.record(&e, MonoTime(721 * S), wall).unwrap();
        assert_eq!(w.request.method, "POST");
    }
}
