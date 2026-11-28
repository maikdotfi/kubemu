//! The CronJob controller (upstream `pkg/controller/cronjob`,
//! `cronjob_controllerv2.go` and `utils.go`): creates a Job from each
//! CronJob's template at its scheduled times, named
//! `<cronjob>-<scheduled time in minutes since the epoch>`, and keeps its
//! status (`active`, `lastScheduleTime`, `lastSuccessfulTime`). It honors
//! `suspend`, `startingDeadlineSeconds`, `concurrencyPolicy` and the
//! history limits, and requeues itself for the next scheduled time.
//!
//! Upstream writes the status after its create returns, with the new
//! Job's UID in `status.active`. A controller here cannot see a
//! response, so the status follows a round later: an unfinished Job the
//! CronJob controls, named and annotated for a scheduled time after
//! `lastScheduleTime`, is taken as its own create and recorded then
//! (upstream does the same when its create finds the Job already there).
//!
//! Not modeled: events (upstream records `TooManyMissedTimes`,
//! `MissSchedule`, `UnknownTimeZone` and the like; kubemu has no event
//! recorder yet), and time zones other than UTC (see
//! [`kubemu_validation::cron`]): a CronJob in any other zone is not
//! scheduled, as upstream does with a zone it cannot load.

use std::cmp::Ordering;

use kubemu_api::object::{self, parse_rfc3339, rfc3339};
use kubemu_api_types::ResourceInfo;
use kubemu_env::{Env, MonoTime};
use kubemu_validation::cron::{self, Schedule};
use serde_json::{Value, json};

use crate::workload::{controlled_by, controller_ref, earliest, with_status};
use crate::{Action, Controller, View, res};

/// The annotation with a Job's scheduled time.
pub const SCHEDULED_TIMESTAMP: &str = "batch.kubernetes.io/cronjob-scheduled-timestamp";

/// Upstream pads each requeue by this much for clock skew.
const NEXT_SCHEDULE_DELTA_NS: i128 = 100_000_000;

const NS: i128 = 1_000_000_000;

#[derive(Debug)]
pub struct CronJobController {
    env: Env,
}

impl CronJobController {
    pub fn new(env: Env) -> Self {
        Self { env }
    }
}

impl Controller for CronJobController {
    fn name(&self) -> &'static str {
        "cronjob"
    }

    fn reconcile(&mut self, view: View<'_>, now: MonoTime) -> Vec<Action> {
        let cj_r = res("batch", "cronjobs");
        let job_r = res("batch", "jobs");
        let now = Now {
            mono: now,
            wall_ns: i128::from(self.env.clock.wall().0),
        };
        let mut actions = Vec::new();
        let mut wake = None;
        for cj in view.list(cj_r, None) {
            let ns = object::namespace(cj);
            let uid = object::uid(cj).unwrap_or("");
            let jobs: Vec<&Value> = view
                .list(job_r, Some(ns))
                .into_iter()
                .filter(|j| controlled_by(j, uid))
                .collect();
            let mut s = Sync {
                cj,
                cj_r,
                job_r,
                view,
                jobs,
                status: cj["status"].clone(),
                actions: Vec::new(),
            };
            if !s.status.is_object() {
                s.status = json!({});
            }
            s.cleanup_finished();
            let requeue = s.sync(now);
            wake = earliest(wake, requeue);
            let Sync {
                status,
                actions: acts,
                ..
            } = s;
            actions.extend(acts);
            if let Some(updated) = with_status(cj, status) {
                actions.push(Action::update(cj_r, &updated, Some("status")));
            }
        }
        actions.extend(wake.map(Action::RequeueAt));
        actions
    }
}

#[derive(Clone, Copy, Debug)]
struct Now {
    mono: MonoTime,
    wall_ns: i128,
}

impl Now {
    /// Whole Unix seconds. Schedules are in whole seconds, so comparing
    /// them with the truncated time is comparing them with the exact one.
    fn secs(self) -> i64 {
        i64::try_from(self.wall_ns.div_euclid(NS)).unwrap_or(i64::MAX)
    }

    /// The monotonic time `ns` from now (now if that is in the past).
    fn after(self, ns: i128) -> MonoTime {
        let ns = u64::try_from(ns.max(0)).unwrap_or(u64::MAX);
        MonoTime(self.mono.0.saturating_add(ns))
    }
}

/// One CronJob's sync: its Jobs, the status being built, the requests.
struct Sync<'a> {
    cj: &'a Value,
    cj_r: &'static ResourceInfo,
    job_r: &'static ResourceInfo,
    view: View<'a>,
    jobs: Vec<&'a Value>,
    status: Value,
    actions: Vec<Action>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Missed {
    None,
    Few,
    Many,
}

/// `Complete` or `Failed`, whichever condition is `True`.
fn finished(job: &Value) -> Option<&str> {
    job["status"]["conditions"]
        .as_array()?
        .iter()
        .find(|c| {
            matches!(c["type"].as_str(), Some("Complete" | "Failed")) && c["status"] == "True"
        })
        .and_then(|c| c["type"].as_str())
}

fn time_of(v: &Value) -> Option<i64> {
    v.as_str()
        .and_then(parse_rfc3339)
        .and_then(|t| i64::try_from(t).ok())
}

fn format_time(t: i64) -> String {
    rfc3339(u64::try_from(t).unwrap_or(0))
}

/// `getJobName`.
fn job_name(cj: &Value, scheduled: i64) -> String {
    format!("{}-{}", object::name(cj), scheduled.div_euclid(60))
}

/// `getRef`: an `ObjectReference` to a Job.
fn job_ref(job: &Value) -> Value {
    json!({
        "kind": "Job",
        "namespace": object::namespace(job),
        "name": object::name(job),
        "uid": object::uid(job).unwrap_or(""),
        "apiVersion": "batch/v1",
        "resourceVersion": job["metadata"]["resourceVersion"].clone(),
    })
}

/// `byJobStartTime`: started before not started, then by start time,
/// then by name.
fn by_start_time(a: &&Value, b: &&Value) -> Ordering {
    let start = |j: &Value| time_of(&j["status"]["startTime"]);
    match (start(a), start(b)) {
        (None, Some(_)) => Ordering::Greater,
        (Some(_), None) => Ordering::Less,
        (x, y) => x.cmp(&y).then_with(|| object::name(a).cmp(object::name(b))),
    }
}

/// `formatSchedule` and the parse: the schedule in its zone, or `None`
/// when it cannot be used.
fn schedule_of(cj: &Value) -> Option<Schedule> {
    let spec = cj["spec"]["schedule"].as_str().unwrap_or("");
    let formatted = match cj["spec"]["timeZone"].as_str() {
        Some(tz) if !spec.contains("TZ") && cron::load_location(tz).is_ok() => {
            format!("TZ={tz} {spec}")
        }
        _ => spec.to_owned(),
    };
    cron::parse_standard(&formatted).ok()
}

impl Sync<'_> {
    fn spec_i64(&self, k: &str) -> Option<i64> {
        self.cj["spec"][k].as_i64()
    }

    fn active(&self) -> Vec<Value> {
        self.status["active"]
            .as_array()
            .cloned()
            .unwrap_or_default()
    }

    fn set_active(&mut self, active: Vec<Value>) {
        let m = self.status.as_object_mut().expect("status is an object");
        if active.is_empty() {
            m.remove("active");
        } else {
            m.insert("active".into(), Value::Array(active));
        }
    }

    fn in_active(&self, uid: &str) -> bool {
        self.active().iter().any(|r| r["uid"] == uid)
    }

    fn remove_from_active(&mut self, uid: &str) {
        let active = self
            .active()
            .into_iter()
            .filter(|r| r["uid"] != uid)
            .collect();
        self.set_active(active);
    }

    /// `deleteJob`: the Job (Background propagation) and its reference.
    fn delete_job(&mut self, job: &Value) {
        if !object::is_deleting(job) {
            self.actions
                .push(Action::delete(self.job_r, job, "Background", None));
        }
        self.remove_from_active(object::uid(job).unwrap_or(""));
    }

    /// `cleanupFinishedJobs`: past the history limits, the finished Jobs
    /// that started first go.
    fn cleanup_finished(&mut self) {
        for (kind, limit) in [
            ("Complete", "successfulJobsHistoryLimit"),
            ("Failed", "failedJobsHistoryLimit"),
        ] {
            let Some(limit) = self.spec_i64(limit) else {
                continue;
            };
            let mut done: Vec<&Value> = self
                .jobs
                .iter()
                .copied()
                .filter(|j| finished(j) == Some(kind))
                .collect();
            let excess = done
                .len()
                .saturating_sub(usize::try_from(limit).unwrap_or(0));
            done.sort_by(by_start_time);
            for j in done.into_iter().take(excess) {
                self.delete_job(j);
            }
        }
    }

    /// `syncCronJob`; returns when to reconcile again.
    fn sync(&mut self, now: Now) -> Option<MonoTime> {
        let last_schedule = time_of(&self.status["lastScheduleTime"]);
        let jobs = self.jobs.clone();
        let mut adopted: Option<i64> = None;
        for j in &jobs {
            let uid = object::uid(j).unwrap_or("");
            let found = self.in_active(uid);
            match finished(j) {
                None if !found => {
                    // Our own create, its status write still to do.
                    let scheduled = time_of(&j["metadata"]["annotations"][SCHEDULED_TIMESTAMP]);
                    if let Some(t) = scheduled
                        && !object::is_deleting(j)
                        && object::name(j) == job_name(self.cj, t)
                        && last_schedule.is_none_or(|l| t > l)
                    {
                        let mut active = self.active();
                        active.push(job_ref(j));
                        self.set_active(active);
                        adopted = adopted.max(Some(t));
                    }
                }
                None => {}
                Some(kind) => {
                    if found {
                        self.remove_from_active(uid);
                    }
                    if kind == "Complete" {
                        let done = &j["status"]["completionTime"];
                        if let Some(t) = time_of(done)
                            && time_of(&self.status["lastSuccessfulTime"]).is_none_or(|l| t > l)
                        {
                            self.status["lastSuccessfulTime"] = done.clone();
                        }
                    }
                }
            }
        }
        if let Some(t) = adopted {
            self.status["lastScheduleTime"] = json!(format_time(t));
        }

        // Active Jobs that are gone.
        let ns = object::namespace(self.cj);
        for r in self.active() {
            let uid = r["uid"].as_str().unwrap_or("");
            let name = r["name"].as_str().unwrap_or("");
            if !jobs.iter().any(|j| object::uid(j) == Some(uid))
                && self.view.get(self.job_r, ns, name).is_none()
            {
                self.remove_from_active(uid);
            }
        }

        if object::is_deleting(self.cj) {
            return None;
        }
        if let Some(tz) = self.cj["spec"]["timeZone"].as_str()
            && cron::load_location(tz).is_err()
        {
            return None;
        }
        if self.cj["spec"]["suspend"] == true {
            return None;
        }
        let sched = schedule_of(self.cj)?;
        let scheduled = match self.next_schedule_time(&sched, now) {
            Err(()) => return None,
            Ok(None) => return self.requeue(&sched, now),
            Ok(Some(t)) => t,
        };
        if let Some(d) = self.spec_i64("startingDeadlineSeconds")
            && (i128::from(scheduled) + i128::from(d)) * NS < now.wall_ns
        {
            // Missed the starting window.
            return self.requeue(&sched, now);
        }
        let name = job_name(self.cj, scheduled);
        if self.active().iter().any(|r| r["name"] == name.as_str())
            || time_of(&self.status["lastScheduleTime"]) == Some(scheduled)
        {
            return self.requeue(&sched, now);
        }
        let policy = self.cj["spec"]["concurrencyPolicy"]
            .as_str()
            .unwrap_or("Allow");
        if policy == "Forbid" && !self.active().is_empty() {
            return self.requeue(&sched, now);
        }
        if policy == "Replace" {
            for r in self.active() {
                let name = r["name"].as_str().unwrap_or("");
                if let Some(j) = self.view.get(self.job_r, ns, name) {
                    self.delete_job(j);
                }
            }
        }
        match self.view.get(self.job_r, ns, &name) {
            // Already there: record it if it is ours.
            Some(j) => {
                let uid = object::uid(self.cj).unwrap_or("");
                if !controlled_by(j, uid) || self.in_active(object::uid(j).unwrap_or("")) {
                    return None;
                }
                let mut active = self.active();
                active.push(job_ref(j));
                self.set_active(active);
                self.status["lastScheduleTime"] = json!(format_time(scheduled));
                self.requeue(&sched, now)
            }
            None => {
                let job = self.job_from_template(&name, scheduled);
                self.actions.push(Action::create(self.job_r, ns, &job));
                // The status follows once the Job is seen; wake for the
                // schedule after this one in any case.
                self.requeue_after(&sched, scheduled, now)
            }
        }
    }

    /// `getJobFromTemplate2`.
    fn job_from_template(&self, name: &str, scheduled: i64) -> Value {
        let tmpl = &self.cj["spec"]["jobTemplate"];
        let mut annotations = tmpl["metadata"]["annotations"]
            .as_object()
            .cloned()
            .unwrap_or_default();
        annotations.insert(SCHEDULED_TIMESTAMP.into(), json!(format_time(scheduled)));
        let mut meta = json!({
            "name": name,
            "annotations": annotations,
            "ownerReferences": [controller_ref(self.cj, self.cj_r)],
        });
        if let Some(l) = tmpl["metadata"]["labels"].as_object() {
            meta["labels"] = Value::Object(l.clone());
        }
        json!({
            "apiVersion": "batch/v1",
            "kind": "Job",
            "metadata": meta,
            "spec": tmpl["spec"].clone(),
        })
    }

    /// `mostRecentScheduleTime`: the time scheduling starts from, the
    /// latest scheduled time not after now (if any), and how many were
    /// missed. `Err` when the schedule never fires twice.
    fn most_recent(
        &self,
        sched: &Schedule,
        now: Now,
        with_deadline: bool,
    ) -> Result<(i64, Option<i64>, Missed), ()> {
        let now_s = now.secs();
        let mut earliest_time = time_of(&self.status["lastScheduleTime"])
            .or_else(|| time_of(&self.cj["metadata"]["creationTimestamp"]))
            .unwrap_or(0);
        if with_deadline && let Some(d) = self.spec_i64("startingDeadlineSeconds") {
            // Sub-second parts do not change the next activation.
            let deadline = now_s.saturating_sub(d);
            if deadline > earliest_time {
                earliest_time = deadline;
            }
        }
        let Some(t1) = sched.next(earliest_time) else {
            return Err(());
        };
        if now_s < t1 {
            return Ok((earliest_time, None, Missed::None));
        }
        let t2 = sched.next(t1).ok_or(())?;
        if now_s < t2 {
            return Ok((earliest_time, Some(t1), Missed::None));
        }
        let between = t2 - t1;
        if between < 1 {
            return Err(());
        }
        let missed = (now_s - t1) / between + 1;
        let mut most_recent = None;
        let mut t = sched.next(t1 + (missed - 2) * between);
        while let Some(x) = t.filter(|&x| x <= now_s) {
            most_recent = Some(x);
            t = sched.next(x);
        }
        let missed = if missed > 100 {
            // Upstream warns here (TooManyMissedTimes) and goes on.
            Missed::Many
        } else {
            Missed::Few
        };
        Ok((earliest_time, most_recent, missed))
    }

    /// `nextScheduleTime`: the scheduled time to start a Job for now.
    fn next_schedule_time(&self, sched: &Schedule, now: Now) -> Result<Option<i64>, ()> {
        let (_, recent, _) = self.most_recent(sched, now, true)?;
        Ok(recent.filter(|&t| t <= now.secs()))
    }

    /// `nextScheduleTimeDuration`, as a time to wake.
    fn requeue(&self, sched: &Schedule, now: Now) -> Option<MonoTime> {
        let from = match self.most_recent(sched, now, false) {
            Err(()) => now.secs(),
            Ok((_, Some(t), _)) => t,
            Ok((earliest, None, Missed::None)) => earliest,
            Ok((_, None, _)) => now.secs(),
        };
        self.requeue_after(sched, from, now)
    }

    fn requeue_after(&self, sched: &Schedule, from: i64, now: Now) -> Option<MonoTime> {
        let next = sched.next(from)?;
        Some(now.after(i128::from(next) * NS + NEXT_SCHEDULE_DELTA_NS - now.wall_ns))
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use kubemu_api::{Api, HttpRequest};
    use kubemu_env_sim::{SIM_EPOCH_UNIX_NANOS, SimEnv};
    use serde_json::{Value, json};

    use super::*;
    use crate::Manager;

    const CJS: &str = "/apis/batch/v1/namespaces/default/cronjobs";
    const JOBS: &str = "/apis/batch/v1/namespaces/default/jobs";
    /// The simulation's start, 2025-01-01T00:00:00Z, in minutes.
    const EPOCH_MIN: u64 = SIM_EPOCH_UNIX_NANOS / 1_000_000_000 / 60;

    struct H {
        sim: SimEnv,
        api: Api,
        m: Manager,
    }

    impl H {
        fn new(spec: Value) -> Self {
            let sim = SimEnv::new(7);
            let mut api = Api::new(sim.env.clone());
            api.add_cluster("c");
            let mut cj_spec = json!({
                "schedule": "*/5 * * * *",
                "jobTemplate": {"metadata": {"labels": {"from": "cron"}}, "spec": {"template": {"spec": {
                    "restartPolicy": "Never",
                    "containers": [{"name": "c", "image": "busybox"}],
                }}}},
            });
            for (k, v) in spec.as_object().unwrap() {
                cj_spec[k] = v.clone();
            }
            let cj = json!({"metadata": {"name": "cj"}, "spec": cj_spec});
            let r = api.handle("c", &HttpRequest::new("POST", CJS).json(&cj));
            assert_eq!(r.status(), 201, "{:?}", r.response().value());
            let m = Manager::new(vec![Box::new(CronJobController::new(sim.env.clone()))]);
            Self { sim, api, m }
        }

        fn get(&mut self, path: &str) -> Option<Value> {
            let r = self
                .api
                .handle("c", &HttpRequest::new("GET", path))
                .response();
            (r.status == 200).then(|| r.value().unwrap())
        }

        fn cj(&mut self) -> Value {
            self.get(&format!("{CJS}/cj")).unwrap()
        }

        fn put(&mut self, path: &str, body: &Value) {
            let r = self
                .api
                .handle("c", &HttpRequest::new("PUT", path).json(body));
            assert_eq!(r.status(), 200, "{:?}", r.response().value());
        }

        fn edit_spec(&mut self, k: &str, v: Value) {
            let mut cj = self.cj();
            cj["spec"][k] = v;
            self.put(&format!("{CJS}/cj"), &cj);
        }

        /// Names of the Jobs not being deleted.
        fn jobs(&mut self) -> Vec<String> {
            let list = self.get(JOBS).unwrap();
            list["items"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|j| j["metadata"]["deletionTimestamp"].is_null())
                .map(|j| j["metadata"]["name"].as_str().unwrap().to_owned())
                .collect()
        }

        fn active(&mut self) -> Vec<String> {
            self.cj()["status"]["active"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|r| r["name"].as_str().unwrap().to_owned())
                .collect()
        }

        /// Settles, then advances to the controller's next wake-up and
        /// settles again.
        fn tick(&mut self) {
            self.m.settle(&mut self.api, "c", 10);
            let wake = self.m.next_wake().expect("a CronJob requeues");
            let now = self.sim.env.clock.now();
            self.sim
                .clock
                .advance(Duration::from_nanos(wake.0.saturating_sub(now.0)));
            self.m.settle(&mut self.api, "c", 10);
        }

        fn advance(&mut self, by: Duration) {
            self.sim.clock.advance(by);
            self.m.settle(&mut self.api, "c", 10);
        }

        /// Marks a Job finished through `/status`.
        fn finish(&mut self, name: &str, kind: &str, at: &str) {
            let path = format!("{JOBS}/{name}");
            let mut j = self.get(&path).unwrap();
            j["status"] = json!({
                "startTime": at,
                "conditions": [{"type": kind, "status": "True", "lastTransitionTime": at}],
            });
            if kind == "Complete" {
                j["status"]["completionTime"] = json!(at);
                j["status"]["succeeded"] = json!(1);
                j["status"]["conditions"]
                    .as_array_mut()
                    .unwrap()
                    .insert(0, json!({"type": "SuccessCriteriaMet", "status": "True", "lastTransitionTime": at}));
            } else {
                j["status"]["failed"] = json!(1);
                j["status"]["conditions"].as_array_mut().unwrap().insert(
                    0,
                    json!({"type": "FailureTarget", "status": "True", "lastTransitionTime": at}),
                );
            }
            self.put(&format!("{path}/status"), &j);
        }
    }

    fn name_at(minutes_after_epoch: u64) -> String {
        format!("cj-{}", EPOCH_MIN + minutes_after_epoch)
    }

    #[test]
    fn creates_a_job_at_each_tick() {
        let mut h = H::new(json!({}));
        h.m.settle(&mut h.api, "c", 10);
        assert!(h.jobs().is_empty(), "nothing before 00:05");
        let wake = h.m.next_wake().unwrap();
        assert_eq!(
            wake.0,
            300 * 1_000_000_000 + 100_000_000,
            "00:05 plus padding"
        );

        h.tick();
        assert_eq!(h.jobs(), [name_at(5)]);
        let job = h.get(&format!("{JOBS}/{}", name_at(5))).unwrap();
        assert_eq!(
            job["metadata"]["annotations"][SCHEDULED_TIMESTAMP],
            "2025-01-01T00:05:00Z"
        );
        assert_eq!(job["metadata"]["labels"]["from"], "cron");
        let owner = &job["metadata"]["ownerReferences"][0];
        assert_eq!(owner["kind"], "CronJob");
        assert_eq!(owner["controller"], true);
        assert_eq!(owner["uid"], h.cj()["metadata"]["uid"]);
        let cj = h.cj();
        assert_eq!(cj["status"]["lastScheduleTime"], "2025-01-01T00:05:00Z");
        assert_eq!(cj["status"]["active"][0]["uid"], job["metadata"]["uid"]);

        h.tick();
        assert_eq!(h.jobs(), [name_at(5), name_at(10)]);
        assert_eq!(h.active(), [name_at(5), name_at(10)]);

        // A finished Job leaves the active list and sets lastSuccessfulTime.
        h.finish(&name_at(5), "Complete", "2025-01-01T00:11:00Z");
        h.m.settle(&mut h.api, "c", 10);
        assert_eq!(h.active(), [name_at(10)]);
        assert_eq!(
            h.cj()["status"]["lastSuccessfulTime"],
            "2025-01-01T00:11:00Z"
        );

        // A Job deleted by someone else leaves the active list too.
        let r = h.api.handle(
            "c",
            &HttpRequest::new("DELETE", &format!("{JOBS}/{}", name_at(10)))
                .json(&json!({"propagationPolicy": "Background"})),
        );
        assert!(h.get(&format!("{JOBS}/{}", name_at(10))).is_none());
        assert_eq!(r.status(), 200);
        h.m.settle(&mut h.api, "c", 10);
        assert!(h.active().is_empty());
    }

    #[test]
    fn forbid_skips_while_one_is_active() {
        let mut h = H::new(json!({"concurrencyPolicy": "Forbid"}));
        h.tick();
        assert_eq!(h.jobs(), [name_at(5)]);
        h.tick();
        h.tick();
        assert_eq!(h.jobs(), [name_at(5)], "00:10 and 00:15 skipped");
        // Finished mid-period: the 00:15 run still starts (no deadline).
        h.advance(Duration::from_secs(60));
        h.finish(&name_at(5), "Complete", "2025-01-01T00:16:00Z");
        h.m.settle(&mut h.api, "c", 10);
        assert_eq!(h.jobs(), [name_at(5), name_at(15)]);
        assert_eq!(h.active(), [name_at(15)]);
    }

    #[test]
    fn replace_deletes_the_active_job() {
        let mut h = H::new(json!({"concurrencyPolicy": "Replace"}));
        h.tick();
        h.tick();
        assert_eq!(h.jobs(), [name_at(10)]);
        assert_eq!(h.active(), [name_at(10)]);
        h.tick();
        assert_eq!(h.jobs(), [name_at(15)]);
        assert_eq!(h.active(), [name_at(15)]);
    }

    #[test]
    fn history_limits_prune_finished_jobs() {
        let mut h = H::new(json!({"successfulJobsHistoryLimit": 1, "failedJobsHistoryLimit": 1}));
        for (i, kind) in ["Complete", "Failed", "Complete", "Failed", "Complete"]
            .iter()
            .enumerate()
        {
            h.tick();
            let minute = 5 * (i as u64 + 1);
            let at = format!("2025-01-01T00:{:02}:30Z", minute);
            h.finish(&name_at(minute), kind, &at);
            h.m.settle(&mut h.api, "c", 10);
        }
        // The newest of each kind is kept.
        assert_eq!(h.jobs(), [name_at(20), name_at(25)]);
        assert!(h.active().is_empty());
        assert_eq!(
            h.cj()["status"]["lastSuccessfulTime"],
            "2025-01-01T00:25:30Z"
        );
    }

    #[test]
    fn suspend_stops_creation() {
        let mut h = H::new(json!({"suspend": true}));
        h.m.settle(&mut h.api, "c", 10);
        assert_eq!(
            h.m.next_wake(),
            None,
            "a suspended CronJob does not requeue"
        );
        h.advance(Duration::from_secs(20 * 60));
        assert!(h.jobs().is_empty());
        // Resumed: the most recent missed time runs, once.
        h.edit_spec("suspend", json!(false));
        h.m.settle(&mut h.api, "c", 10);
        assert_eq!(h.jobs(), [name_at(20)]);
        h.tick();
        assert_eq!(h.jobs(), [name_at(20), name_at(25)]);
    }

    #[test]
    fn starting_deadline_and_many_missed_times() {
        // Twelve hours late with a 60s deadline: too late for 12:00 at
        // 12:02; the next tick runs.
        let mut h = H::new(json!({"startingDeadlineSeconds": 60, "schedule": "0 * * * *"}));
        h.advance(Duration::from_secs(12 * 3600 + 120));
        assert!(h.jobs().is_empty());
        h.tick();
        assert_eq!(h.jobs(), [name_at(13 * 60)]);

        // Without a deadline, 144 missed runs (more than 100) start one
        // Job, for the most recent.
        let mut h = H::new(json!({}));
        h.advance(Duration::from_secs(12 * 3600 + 60));
        assert_eq!(h.jobs(), [name_at(12 * 60)]);
        assert_eq!(h.cj()["status"]["lastScheduleTime"], "2025-01-01T12:00:00Z");
    }

    #[test]
    fn other_time_zones_are_not_scheduled() {
        let mut h = H::new(json!({"timeZone": "Europe/Helsinki"}));
        h.advance(Duration::from_secs(600));
        assert!(h.jobs().is_empty());
        let mut h = H::new(json!({"timeZone": "UTC", "schedule": "@hourly"}));
        h.advance(Duration::from_secs(3600));
        assert_eq!(h.jobs(), [name_at(60)]);
    }
}
