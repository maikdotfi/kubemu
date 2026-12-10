//! The Job controller (upstream `pkg/controller/job`: `job_controller.go`,
//! `indexed_job_utils.go`, `backoff_utils.go`), and the TTL-after-finished
//! controller's one rule (`pkg/controller/ttlafterfinished`).
//!
//! It runs pods from a Job's template until `spec.completions` of them
//! succeed (or, without completions, until one does and the rest are
//! done), at most `spec.parallelism` at a time, and fails the Job once
//! more than `spec.backoffLimit` pods failed (or, under `OnFailure`, its
//! containers restarted that often) or it ran longer than
//! `spec.activeDeadlineSeconds`. `Indexed` Jobs give each pod a completion
//! index (annotation and label `batch.kubernetes.io/job-completion-index`,
//! hostname `<job>-<index>`, env `JOB_COMPLETION_INDEX`) and complete
//! when every index has succeeded. A suspended Job deletes its active
//! pods. A finished Job with `spec.ttlSecondsAfterFinished` is deleted
//! (foreground propagation, as upstream: it stays, terminating and still
//! finished, until the garbage collector has removed its pods) once that
//! has passed.
//!
//! Pods are counted as upstream does, through the
//! `batch.kubernetes.io/job-tracking` finalizer: every pod is created with
//! it, a finished pod is first recorded in `status.uncountedTerminatedPods`
//! (or, Indexed, `status.completedIndexes`), then its finalizer goes, then
//! it moves to `status.succeeded`/`failed`. Upstream does the three steps
//! in one sync; here they take a round each, so no object is written
//! twice in one round and a pod is never counted twice or lost. The Job
//! is marked `Complete`/`Failed` (after the interim `SuccessCriteriaMet`/
//! `FailureTarget`) once nothing is uncounted and no pod is terminating.
//! Pods whose Job is gone or finished lose the finalizer (upstream's
//! orphan pod handling).
//!
//! Differences from upstream, all from the stateless shape (ADR 0001):
//! - No expectations; each round sees the last one's writes.
//! - Upstream removes the finalizer from an active pod and deletes it in
//!   one sync (suspend, too many pods). Here the finalizer goes in one
//!   round and the pod is deleted in the next; pods without the finalizer
//!   are picked for deletion first so the same pods are chosen.
//! - The pod failure backoff (10s doubling, at most 10m as upstream's
//!   `MaxJobPodFailureBackOff`) is computed from the Job's pods each
//!   round instead of an in-memory record: the failed pods that finished
//!   after the last succeeded one, and the last of their finish times.
//! - Orphans claimed by a Job are not given the finalizer, so they are
//!   counted only while they exist.
//!
//! Not implemented: `podFailurePolicy`, `successPolicy`,
//! `backoffLimitPerIndex`/`maxFailedIndexes` (`status.failedIndexes`),
//! `managedBy`, Workload/PodGroup scheduling, metrics, and events other
//! than `SuccessfulCreate`, `Completed` and the failure reason
//! (`BackoffLimitExceeded`, `DeadlineExceeded`).
//! `podReplacementPolicy: Failed` is honoured (terminating pods are not
//! replaced until they are gone).

use std::collections::BTreeSet;
use std::time::Duration;

use kubemu_api::object;
use kubemu_env::{Env, MonoTime};
use serde_json::{Value, json};

use crate::events::{CREATED_NAME, Event, NORMAL, WARNING};
use crate::workload::{
    claim, controlled_by, controller_of, controller_ref, deletion_order, earliest, is_active,
    is_ready, is_terminal, pod_from_template, pods_prefix, wall_secs, with_status,
};
use crate::{Action, Controller, View, res};

const COMPONENT: &str = "job-controller";

/// `batch.JobTrackingFinalizer`.
pub const JOB_TRACKING_FINALIZER: &str = "batch.kubernetes.io/job-tracking";
/// `batch.JobCompletionIndexAnnotation` (also the label).
pub const COMPLETION_INDEX: &str = "batch.kubernetes.io/job-completion-index";
const COMPLETION_INDEX_ENV: &str = "JOB_COMPLETION_INDEX";
/// `DefaultJobPodFailureBackOff`, seconds.
const DEFAULT_BACKOFF: u64 = 10;
/// `MaxJobPodFailureBackOff`, seconds.
const MAX_BACKOFF: u64 = 600;
/// `MaxUncountedPods`.
const MAX_UNCOUNTED_PODS: usize = 500;
/// `MaxPodCreateDeletePerSync`.
const MAX_POD_CREATE_DELETE_PER_SYNC: usize = 500;
/// `names.MaxGeneratedNameLength`.
const MAX_GENERATED_NAME_LENGTH: usize = 58;

#[derive(Debug)]
pub struct JobController {
    env: Env,
}

impl JobController {
    pub fn new(env: Env) -> Self {
        Self { env }
    }
}

/// What one Job's round works with (upstream `syncJobCtx`).
struct JobCtx<'a> {
    job: &'a Value,
    pods: Vec<&'a Value>,
    active_pods: Vec<&'a Value>,
    indexed: bool,
    completions: Option<i64>,
    only_replace_failed: bool,
    succeeded: i64,
    succeeded_indexes: BTreeSet<i64>,
    active: i64,
    ready: i64,
    terminating: i64,
}

/// The pods written this round (`<ns>/<name>`), so none is written twice.
type Touched = BTreeSet<String>;

fn pod_key(p: &Value) -> String {
    format!("{}/{}", object::namespace(p), object::name(p))
}

impl Controller for JobController {
    fn name(&self) -> &'static str {
        "job"
    }

    fn reconcile(&mut self, view: View<'_>, now: MonoTime) -> Vec<Action> {
        let jobs_r = res("batch", "jobs");
        let pods_r = res("", "pods");
        let mut actions = Vec::new();
        let mut wake = None;
        let mut touched = Touched::new();
        let jobs = view.list(jobs_r, None);
        for job in &jobs {
            if is_finished(job) {
                wake = earliest(wake, self.expire(job, now, &mut actions));
                continue;
            }
            if !matches!(
                job["spec"]["completionMode"].as_str(),
                None | Some("NonIndexed" | "Indexed")
            ) {
                continue;
            }
            wake = earliest(wake, self.sync(view, job, now, &mut actions, &mut touched));
        }

        // Orphans (`handleSingleOrphanPod`): a pod whose controller is not
        // a running Job does not need tracking.
        let running: BTreeSet<&str> = jobs
            .iter()
            .filter(|j| !is_finished(j))
            .filter_map(|j| object::uid(j))
            .collect();
        for p in view.list(pods_r, None) {
            if !has_tracking_finalizer(p) {
                continue;
            }
            let orphan = match controller_of(p) {
                None => true,
                Some(r) => {
                    r["kind"] == "Job"
                        && r["apiVersion"] == "batch/v1"
                        && !running.contains(r["uid"].as_str().unwrap_or(""))
                }
            };
            if orphan && touched.insert(pod_key(p)) {
                actions.push(Action::update(pods_r, &without_finalizer(p), None));
            }
        }
        actions.extend(wake.map(Action::RequeueAt));
        actions
    }
}

impl JobController {
    /// `ttlafterfinished`: deletes a finished Job once its TTL passed.
    fn expire(&self, job: &Value, now: MonoTime, actions: &mut Vec<Action>) -> Option<MonoTime> {
        let ttl = job["spec"]["ttlSecondsAfterFinished"].as_i64()?;
        if object::is_deleting(job) {
            return None;
        }
        let finished = finished_condition(job)?["lastTransitionTime"]
            .as_str()
            .and_then(object::parse_rfc3339)?;
        let mut ttl = ttl.unsigned_abs();
        // Not upstream: Helm 4's hook wait misses a hook Job deleted right
        // after it completes and waits until its timeout (helm/helm#31786).
        // A real cluster's TTL controller leaves milliseconds between the
        // two; kubemu leaves microseconds. Helm hook Jobs get at least 1 s
        // (2 s from the finish time, which is truncated to the second).
        // Remove once Helm fixes it (#65).
        if !job["metadata"]["annotations"]["helm.sh/hook"].is_null() {
            ttl = ttl.max(HELM_HOOK_MIN_TTL_SECS);
        }
        let at = finished + ttl;
        let wall = wall_secs(&self.env);
        if wall >= at {
            // Foreground, as upstream.
            actions.push(Action::delete(
                res("batch", "jobs"),
                job,
                "Foreground",
                None,
            ));
            None
        } else {
            Some(after_secs(now, at - wall))
        }
    }

    /// `syncJob` of a Job that has not finished.
    fn sync<'a>(
        &self,
        view: View<'a>,
        job: &'a Value,
        now: MonoTime,
        actions: &mut Vec<Action>,
        touched: &mut Touched,
    ) -> Option<MonoTime> {
        let jobs_r = res("batch", "jobs");
        let pods_r = res("", "pods");
        let ns = object::namespace(job);
        let uid = object::uid(job).unwrap_or("");
        let spec = &job["spec"];
        let now_s = object::rfc3339_now(&self.env);
        let wall = wall_secs(&self.env);
        let mut wake = None;

        let candidates = view.list(pods_r, Some(ns));
        let claimed = claim(
            job,
            jobs_r,
            &spec["selector"],
            candidates.iter().copied(),
            pods_r,
        );
        actions.extend(claimed.actions);
        let owned: BTreeSet<&str> = claimed.owned.iter().map(|p| object::name(p)).collect();
        for p in &candidates {
            // Adopted or released: written this round.
            if controlled_by(p, uid) != owned.contains(object::name(p)) {
                touched.insert(pod_key(p));
            }
        }
        let pods = claimed.owned;

        let indexed = spec["completionMode"] == "Indexed";
        let completions = spec["completions"].as_i64();
        let parallelism = spec["parallelism"].as_i64().unwrap_or(1);
        let backoff_limit = spec["backoffLimit"].as_i64().unwrap_or(6);
        let suspended = spec["suspend"] == true;
        let deleting = object::is_deleting(job);
        let only_replace_failed = spec["podReplacementPolicy"] == "Failed";

        let mut status = job["status"].clone();
        if !status.is_object() {
            status = json!({});
        }
        let uncounted = |k: &str| -> Vec<String> {
            status["uncountedTerminatedPods"][k]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|u| u.as_str().map(str::to_owned))
                .collect()
        };
        let stored_unc_s: BTreeSet<String> = uncounted("succeeded").into_iter().collect();
        let stored_unc_f: BTreeSet<String> = uncounted("failed").into_iter().collect();
        let mut unc_s = uncounted("succeeded");
        let mut unc_f = uncounted("failed");
        let mut succeeded_n = status["succeeded"].as_i64().unwrap_or(0);
        let mut failed_n = status["failed"].as_i64().unwrap_or(0);

        // `cleanUncountedPodsWithoutFinalizers`: pods that lost the
        // finalizer (or are gone) move to the counters.
        let with_finalizer: BTreeSet<&str> = pods
            .iter()
            .filter(|p| has_tracking_finalizer(p))
            .filter_map(|p| object::uid(p))
            .collect();
        let before = (unc_s.len(), unc_f.len());
        unc_s.retain(|u| with_finalizer.contains(u.as_str()));
        unc_f.retain(|u| with_finalizer.contains(u.as_str()));
        succeeded_n += (before.0 - unc_s.len()) as i64;
        failed_n += (before.1 - unc_f.len()) as i64;

        let valid_index = |p: &Value| -> Option<i64> {
            completion_index(p).filter(|ix| completions.is_some_and(|c| *ix < c))
        };
        // `getNewFinishedPods`.
        let countable =
            |p: &Value| has_tracking_finalizer(p) && (!indexed || valid_index(p).is_some());
        let uid_of = |p: &Value| object::uid(p).unwrap_or("").to_owned();
        let new_succeeded = pods
            .iter()
            .filter(|p| countable(p) && phase(p) == "Succeeded")
            .filter(|p| !stored_unc_s.contains(&uid_of(p)))
            .count() as i64;
        let new_failed = pods
            .iter()
            .filter(|p| countable(p) && is_pod_failed(p, only_replace_failed))
            .filter(|p| !stored_unc_f.contains(&uid_of(p)))
            .count() as i64;
        let mut succeeded = succeeded_n + new_succeeded + unc_s.len() as i64;
        let failed = failed_n + new_failed + unc_f.len() as i64;

        if status["startTime"].is_null() && !suspended {
            status["startTime"] = json!(now_s);
        }

        let mut conds: Vec<Value> = status["conditions"].as_array().cloned().unwrap_or_default();
        let mut finished: Option<Value> = true_condition(&conds, "SuccessCriteriaMet").cloned();
        if finished.is_none()
            && let Some(ft) = true_condition(&conds, "FailureTarget")
        {
            finished = Some(condition(
                "Failed",
                "True",
                str_of(ft, "reason"),
                str_of(ft, "message"),
                &now_s,
            ));
        }
        if finished.is_none() {
            let start = status["startTime"].as_str().and_then(object::parse_rfc3339);
            let deadline = spec["activeDeadlineSeconds"]
                .as_i64()
                .filter(|_| !suspended);
            if failed > backoff_limit || past_backoff_limit_on_failure(job, &pods, backoff_limit) {
                finished = Some(condition(
                    "FailureTarget",
                    "True",
                    "BackoffLimitExceeded",
                    "Job has reached the specified backoff limit",
                    &now_s,
                ));
            } else if let (Some(d), Some(start)) = (deadline, start) {
                let elapsed = wall.saturating_sub(start);
                if elapsed >= d.unsigned_abs() {
                    finished = Some(condition(
                        "FailureTarget",
                        "True",
                        "DeadlineExceeded",
                        "Job was active longer than specified deadline",
                        &now_s,
                    ));
                } else {
                    wake = earliest(wake, Some(after_secs(now, d.unsigned_abs() - elapsed)));
                }
            }
        }

        // `calculateSucceededIndexes`.
        let prev_indexes = parse_indexes(
            status["completedIndexes"].as_str().unwrap_or(""),
            completions.unwrap_or(0),
        );
        let mut succeeded_indexes = prev_indexes.clone();
        if indexed {
            succeeded_indexes.extend(
                pods.iter()
                    .filter(|p| phase(p) == "Succeeded" && has_tracking_finalizer(p))
                    .filter_map(|p| valid_index(p)),
            );
            succeeded = succeeded_indexes.len() as i64;
        }

        let active_pods: Vec<&Value> = pods.iter().copied().filter(|p| is_active(p)).collect();
        let mut ctx = JobCtx {
            job,
            ready: active_pods.iter().filter(|p| is_ready(p)).count() as i64,
            active: active_pods.len() as i64,
            terminating: pods
                .iter()
                .filter(|p| object::is_deleting(p) && !is_terminal(p))
                .count() as i64,
            pods,
            active_pods,
            indexed,
            completions,
            only_replace_failed,
            succeeded,
            succeeded_indexes,
        };

        if finished.is_some() {
            // `deleteActivePods`: finalizers stay, so they are counted.
            let mut deleted = 0;
            for p in &ctx.active_pods {
                if touched.insert(pod_key(p)) {
                    actions.push(Action::delete(pods_r, p, "Background", None));
                    deleted += 1;
                    if is_ready(p) {
                        ctx.ready -= 1;
                    }
                }
            }
            if deleted != ctx.active {
                finished = None;
            }
            ctx.active -= deleted;
            ctx.terminating += deleted;
        } else {
            let mut managed = false;
            if !deleting {
                wake = earliest(
                    wake,
                    self.manage(&mut ctx, parallelism, suspended, now, actions, touched),
                );
                managed = true;
            }
            let complete = match completions {
                None => ctx.succeeded > 0 && ctx.active == 0,
                Some(c) => ctx.succeeded >= c && ctx.active == 0,
            };
            if complete {
                finished = Some(condition(
                    "SuccessCriteriaMet",
                    "True",
                    "CompletionsReached",
                    "Reached expected number of succeeded pods",
                    &now_s,
                ));
            } else if managed {
                if suspended {
                    if ensure_condition(
                        &mut conds,
                        "Suspended",
                        "True",
                        "JobSuspended",
                        "Job suspended",
                        &now_s,
                    ) && let Some(s) = status.as_object_mut()
                    {
                        s.remove("startTime");
                    }
                } else if ensure_condition(
                    &mut conds,
                    "Suspended",
                    "False",
                    "JobResumed",
                    "Job resumed",
                    &now_s,
                ) {
                    status["startTime"] = json!(now_s);
                }
            }
        }

        // `trackJobStatusAndRemoveFinalizers`.
        let failing = finished
            .as_ref()
            .is_some_and(|f| f["type"] != "SuccessCriteriaMet");
        let mut new_indexes = Vec::new();
        let mut reached_max = false;
        let mut tracked: Vec<&Value> = ctx
            .pods
            .iter()
            .copied()
            .filter(|p| has_tracking_finalizer(p))
            .collect();
        if indexed {
            tracked.sort_by_key(|p| completion_index(p).unwrap_or(-1));
        }
        for p in tracked {
            let pod_failed = is_pod_failed(p, only_replace_failed);
            if !(deleting || finished.is_some() || phase(p) == "Succeeded" || pod_failed) {
                continue;
            }
            let u = uid_of(p);
            let valid = !indexed || valid_index(p).is_some();
            let mut recorded = false;
            if phase(p) == "Succeeded" && !stored_unc_f.contains(&u) {
                if indexed {
                    if let Some(ix) = valid_index(p).filter(|ix| !prev_indexes.contains(ix)) {
                        new_indexes.push(ix);
                        recorded = true;
                    }
                } else if !stored_unc_s.contains(&u) {
                    unc_s.push(u);
                    recorded = true;
                }
            } else if (pod_failed || failing) && valid && !stored_unc_f.contains(&u) {
                unc_f.push(u);
                recorded = true;
            }
            // Counted in the stored status already (or never counted):
            // the finalizer can go.
            if !recorded && touched.insert(pod_key(p)) {
                actions.push(Action::update(pods_r, &without_finalizer(p), None));
            }
            if new_indexes.len() + unc_s.len() + unc_f.len() >= MAX_UNCOUNTED_PODS {
                reached_max = true;
                break;
            }
        }
        if indexed {
            ctx.succeeded_indexes.extend(new_indexes);
            succeeded_n = ctx.succeeded_indexes.len() as i64;
            set_or_remove(&mut status, "completedIndexes", {
                let s = format_indexes(&ctx.succeeded_indexes);
                (!s.is_empty()).then(|| json!(s))
            });
        }
        let mut finished_event = None;
        if let Some(f) = finished.take() {
            let final_type = match f["type"].as_str() {
                Some("FailureTarget") => {
                    ensure_condition(
                        &mut conds,
                        "FailureTarget",
                        "True",
                        str_of(&f, "reason"),
                        str_of(&f, "message"),
                        &now_s,
                    );
                    "Failed"
                }
                Some("SuccessCriteriaMet") => {
                    if true_condition(&conds, "SuccessCriteriaMet").is_none() {
                        ensure_condition(
                            &mut conds,
                            "SuccessCriteriaMet",
                            "True",
                            str_of(&f, "reason"),
                            str_of(&f, "message"),
                            &now_s,
                        );
                    }
                    "Complete"
                }
                _ => "Failed",
            };
            // `enactJobFinished`, and `recordJobFinished` once the
            // status is written.
            if !reached_max && unc_s.is_empty() && unc_f.is_empty() && ctx.terminating == 0 {
                if !is_finished(job) {
                    finished_event = Some(if final_type == "Complete" {
                        Event::about(COMPONENT, job, NORMAL, "Completed", "Job completed")
                    } else {
                        let (reason, msg) = (str_of(&f, "reason"), str_of(&f, "message"));
                        Event::about(COMPONENT, job, WARNING, reason, msg)
                    });
                }
                ensure_condition(
                    &mut conds,
                    final_type,
                    "True",
                    str_of(&f, "reason"),
                    str_of(&f, "message"),
                    &now_s,
                );
                if final_type == "Complete" {
                    status["completionTime"] = json!(now_s);
                }
            }
        }

        let count = |n: i64| (n != 0).then(|| json!(n));
        set_or_remove(&mut status, "active", count(ctx.active));
        status["ready"] = json!(ctx.ready);
        status["terminating"] = json!(ctx.terminating);
        set_or_remove(&mut status, "succeeded", count(succeeded_n));
        set_or_remove(&mut status, "failed", count(failed_n));
        let mut unc = json!({});
        if !unc_s.is_empty() {
            unc["succeeded"] = json!(unc_s);
        }
        if !unc_f.is_empty() {
            unc["failed"] = json!(unc_f);
        }
        status["uncountedTerminatedPods"] = unc;
        set_or_remove(
            &mut status,
            "conditions",
            (!conds.is_empty()).then(|| json!(conds)),
        );
        if let Some(updated) = with_status(job, status) {
            let a = Action::update(jobs_r, &updated, Some("status"));
            actions.push(match finished_event {
                Some(ev) => a.then(ev),
                None => a,
            });
        }
        wake
    }

    /// `manageJob`: creates or deletes pods towards the wanted number of
    /// active ones. Updates `ctx.active`, `ready` and `terminating`.
    fn manage(
        &self,
        ctx: &mut JobCtx<'_>,
        parallelism: i64,
        suspended: bool,
        now: MonoTime,
        actions: &mut Vec<Action>,
        touched: &mut Touched,
    ) -> Option<MonoTime> {
        let active = ctx.active;
        if suspended {
            let rm = active_pods_for_removal(ctx, active.unsigned_abs() as usize);
            delete_job_pods(ctx, &rm, actions, touched);
            return None;
        }
        let want = match ctx.completions {
            None if ctx.succeeded > 0 => active,
            None => parallelism,
            Some(c) => (c - ctx.succeeded).min(parallelism).max(0),
        };
        let rm_at_least = (active - want).max(0).unsigned_abs() as usize;
        let mut rm = active_pods_for_removal(ctx, rm_at_least);
        rm.truncate(MAX_POD_CREATE_DELETE_PER_SYNC);
        if !rm.is_empty() {
            delete_job_pods(ctx, &rm, actions, touched);
            return None;
        }
        let held = if ctx.only_replace_failed {
            ctx.terminating
        } else {
            0
        };
        let mut diff = want - held - active;
        if diff <= 0 {
            return None;
        }
        let remaining = backoff_remaining(ctx, wall_secs(&self.env));
        if remaining > 0 {
            return Some(after_secs(now, remaining));
        }
        diff = diff.min(MAX_POD_CREATE_DELETE_PER_SYNC as i64);
        let indexes = if ctx.indexed {
            let ixs = first_pending_indexes(ctx, diff.unsigned_abs() as usize);
            diff = ixs.len() as i64;
            ixs
        } else {
            Vec::new()
        };

        let job = ctx.job;
        let jobs_r = res("batch", "jobs");
        let mut template = job["spec"]["template"].clone();
        if ctx.indexed {
            add_completion_index_env(&mut template);
        }
        let fins = &mut template["metadata"]["finalizers"];
        if !fins.is_array() {
            *fins = json!([]);
        }
        let fins = fins.as_array_mut().expect("set above");
        if !fins.iter().any(|f| f == JOB_TRACKING_FINALIZER) {
            fins.push(json!(JOB_TRACKING_FINALIZER));
        }
        let name = object::name(job);
        let ns = object::namespace(job);
        for i in 0..diff.unsigned_abs() as usize {
            let pod = match indexes.get(i) {
                Some(ix) => {
                    let mut t = template.clone();
                    for k in ["annotations", "labels"] {
                        if !t["metadata"][k].is_object() {
                            t["metadata"][k] = json!({});
                        }
                        t["metadata"][k][COMPLETION_INDEX] = json!(ix.to_string());
                    }
                    t["spec"]["hostname"] = json!(format!("{name}-{ix}"));
                    pod_from_template(
                        &t,
                        None,
                        &generate_name_with_index(name, *ix),
                        controller_ref(job, jobs_r),
                    )
                }
                None => pod_from_template(
                    &template,
                    None,
                    &pods_prefix(job),
                    controller_ref(job, jobs_r),
                ),
            };
            let msg = format!("Created pod: {CREATED_NAME}");
            let ev = Event::about(COMPONENT, job, NORMAL, "SuccessfulCreate", msg);
            actions.push(Action::create(res("", "pods"), ns, &pod).then(ev));
        }
        ctx.active += diff;
        None
    }
}

/// `deleteJobPods`: an active pod first loses its finalizer, so it is not
/// counted as failed, and is deleted in a later round.
fn delete_job_pods(
    ctx: &mut JobCtx<'_>,
    rm: &[&Value],
    actions: &mut Vec<Action>,
    touched: &mut Touched,
) {
    let pods_r = res("", "pods");
    for p in rm {
        if !touched.insert(pod_key(p)) {
            continue;
        }
        if has_tracking_finalizer(p) {
            actions.push(Action::update(pods_r, &without_finalizer(p), None));
            continue;
        }
        actions.push(Action::delete(pods_r, p, "Background", None));
        ctx.active -= 1;
        ctx.terminating += 1;
        if is_ready(p) {
            ctx.ready -= 1;
        }
    }
}

/// `activePodsForRemoval`: for Indexed Jobs, pods without a valid index
/// and repeated indexes first; then by `controller.ActivePods`, pods that
/// already lost the finalizer first.
fn active_pods_for_removal<'a>(ctx: &JobCtx<'a>, rm_at_least: usize) -> Vec<&'a Value> {
    let mut rm = Vec::new();
    let mut left = Vec::new();
    if ctx.indexed {
        let completions = ctx.completions.unwrap_or(0);
        let mut pods = ctx.active_pods.clone();
        pods.sort_by_key(|p| completion_index(p).unwrap_or(-1));
        let mut i = 0;
        while i < pods.len() {
            let ix = completion_index(pods[i]);
            let mut j = i;
            while j < pods.len() && completion_index(pods[j]) == ix {
                j += 1;
            }
            let mut group = pods[i..j].to_vec();
            match ix {
                Some(ix) if ix < completions => {
                    group.sort_by(|a, b| deletion_order(a, b));
                    let keep = group.pop().expect("non-empty group");
                    rm.extend(group);
                    left.push(keep);
                }
                _ => rm.extend(group),
            }
            i = j;
        }
    } else {
        left = ctx.active_pods.clone();
    }
    if rm.len() < rm_at_least {
        left.sort_by(|a, b| {
            has_tracking_finalizer(a)
                .cmp(&has_tracking_finalizer(b))
                .then(deletion_order(a, b))
        });
        let n = (rm_at_least - rm.len()).min(left.len());
        rm.extend(left.drain(..n));
    }
    rm
}

/// `firstPendingIndexes`: the lowest `count` indexes neither succeeded
/// nor held by an active (or, under `podReplacementPolicy: Failed`,
/// terminating) pod.
fn first_pending_indexes(ctx: &JobCtx<'_>, count: usize) -> Vec<i64> {
    let mut taken = ctx.succeeded_indexes.clone();
    taken.extend(ctx.active_pods.iter().filter_map(|p| completion_index(p)));
    if ctx.only_replace_failed {
        taken.extend(
            ctx.pods
                .iter()
                .filter(|p| object::is_deleting(p) && !is_terminal(p))
                .filter_map(|p| completion_index(p)),
        );
    }
    (0..ctx.completions.unwrap_or(0))
        .filter(|ix| !taken.contains(ix))
        .take(count)
        .collect()
}

/// `getRemainingTimeForFailuresCount` of the failures since the last
/// success, in seconds.
fn backoff_remaining(ctx: &JobCtx<'_>, wall: u64) -> u64 {
    let last_success = ctx
        .pods
        .iter()
        .filter(|p| phase(p) == "Succeeded")
        .map(|p| finished_time(p))
        .max();
    let failures: Vec<u64> = ctx
        .pods
        .iter()
        .filter(|p| {
            phase(p) == "Failed"
                || (has_tracking_finalizer(p) && is_pod_failed(p, ctx.only_replace_failed))
        })
        .map(|p| finished_time(p))
        .filter(|t| last_success.is_none_or(|s| *t > s))
        .collect();
    let Some(last_failure) = failures.iter().max().copied() else {
        return 0;
    };
    let mut backoff = DEFAULT_BACKOFF;
    for _ in 1..failures.len() {
        backoff *= 2;
        if backoff >= MAX_BACKOFF {
            backoff = MAX_BACKOFF;
            break;
        }
    }
    backoff.saturating_sub(wall.saturating_sub(last_failure))
}

/// `getFinishedTime`, Unix seconds: the containers' last finish, else when
/// Ready went False, else the deletion time minus grace, else creation.
fn finished_time(p: &Value) -> u64 {
    let ts = |v: &Value| v.as_str().and_then(object::parse_rfc3339);
    let containers: Vec<&Value> = p["status"]["containerStatuses"]
        .as_array()
        .into_iter()
        .flatten()
        .collect();
    let finishes: Vec<Option<u64>> = containers
        .iter()
        .map(|c| ts(&c["state"]["terminated"]["finishedAt"]))
        .collect();
    if !finishes.is_empty() && finishes.iter().all(Option::is_some) {
        return finishes.into_iter().flatten().max().unwrap_or(0);
    }
    let ready_false = p["status"]["conditions"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|c| c["type"] == "Ready" && c["status"] == "False")
        .and_then(|c| ts(&c["lastTransitionTime"]));
    if let Some(t) = ready_false {
        return t;
    }
    if let Some(t) = ts(&p["metadata"]["deletionTimestamp"]) {
        let grace = p["metadata"]["deletionGracePeriodSeconds"]
            .as_i64()
            .unwrap_or(0);
        return t.saturating_sub(grace.unsigned_abs());
    }
    ts(&p["metadata"]["creationTimestamp"]).unwrap_or(0)
}

/// `pastBackoffLimitOnFailure`: under `OnFailure`, the container restarts
/// of running and pending pods reach the backoff limit.
fn past_backoff_limit_on_failure(job: &Value, pods: &[&Value], limit: i64) -> bool {
    if job["spec"]["template"]["spec"]["restartPolicy"] != "OnFailure" {
        return false;
    }
    let restarts: i64 = pods
        .iter()
        .filter(|p| matches!(phase(p), "Running" | "Pending"))
        .flat_map(|p| {
            ["initContainerStatuses", "containerStatuses"]
                .into_iter()
                .flat_map(|k| p["status"][k].as_array().into_iter().flatten())
        })
        .map(|c| c["restartCount"].as_i64().unwrap_or(0))
        .sum();
    if limit == 0 {
        restarts > 0
    } else {
        restarts >= limit
    }
}

/// `isPodFailed`: Failed, or (unless only failed pods are replaced) being
/// deleted without having succeeded.
fn is_pod_failed(p: &Value, only_replace_failed: bool) -> bool {
    if phase(p) == "Failed" {
        return true;
    }
    !only_replace_failed && object::is_deleting(p) && phase(p) != "Succeeded"
}

fn phase(p: &Value) -> &str {
    p["status"]["phase"].as_str().unwrap_or("")
}

fn has_tracking_finalizer(p: &Value) -> bool {
    object::finalizers(p)
        .iter()
        .any(|f| f == JOB_TRACKING_FINALIZER)
}

fn without_finalizer(p: &Value) -> Value {
    let mut p = p.clone();
    let fins: Vec<String> = object::finalizers(&p)
        .into_iter()
        .filter(|f| f != JOB_TRACKING_FINALIZER)
        .collect();
    let m = object::meta_mut(&mut p);
    if fins.is_empty() {
        m.remove("finalizers");
    } else {
        m.insert("finalizers".into(), json!(fins));
    }
    p
}

/// `getCompletionIndex`: the annotation as a non-negative integer.
fn completion_index(p: &Value) -> Option<i64> {
    p["metadata"]["annotations"][COMPLETION_INDEX]
        .as_str()?
        .parse()
        .ok()
        .filter(|ix| *ix >= 0)
}

/// `podGenerateNameWithIndex`.
fn generate_name_with_index(job: &str, ix: i64) -> String {
    let suffix = format!("-{ix}-");
    let mut prefix = format!("{job}{suffix}");
    if prefix.len() > MAX_GENERATED_NAME_LENGTH {
        let keep = MAX_GENERATED_NAME_LENGTH - suffix.len();
        prefix = format!("{}{suffix}", &job[..keep.min(job.len())]);
    }
    prefix
}

/// `addCompletionIndexEnvVariables`.
fn add_completion_index_env(template: &mut Value) {
    for k in ["initContainers", "containers"] {
        let Some(cs) = template["spec"][k].as_array_mut() else {
            continue;
        };
        for c in cs {
            if !c["env"].is_array() {
                c["env"] = json!([]);
            }
            let env = c["env"].as_array_mut().expect("set above");
            if env.iter().any(|e| e["name"] == COMPLETION_INDEX_ENV) {
                continue;
            }
            env.push(
                json!({"name": COMPLETION_INDEX_ENV, "valueFrom": {"fieldRef": {
                    "fieldPath": format!("metadata.labels['{COMPLETION_INDEX}']"),
                }}}),
            );
        }
    }
}

/// `parseIndexesFromString`: `1,3-5` as indexes below `completions`;
/// corrupt intervals are skipped.
fn parse_indexes(s: &str, completions: i64) -> BTreeSet<i64> {
    let mut out = BTreeSet::new();
    if s.is_empty() {
        return out;
    }
    for part in s.split(',') {
        let mut limits = part.split('-');
        let Some(Ok(first)) = limits.next().map(str::parse::<i64>) else {
            continue;
        };
        if first >= completions {
            break;
        }
        let last = match limits.next().map(str::parse::<i64>) {
            None => first,
            Some(Ok(l)) => l.min(completions - 1),
            Some(Err(_)) => continue,
        };
        out.extend(first..=last);
    }
    out
}

/// `orderedIntervals.String`: `0-2,4,6,7`.
fn format_indexes(ixs: &BTreeSet<i64>) -> String {
    let mut parts: Vec<String> = Vec::new();
    let mut it = ixs.iter().copied().peekable();
    while let Some(first) = it.next() {
        let mut last = first;
        while it.peek() == Some(&(last + 1)) {
            last += 1;
            it.next();
        }
        parts.push(match last - first {
            0 => first.to_string(),
            1 => format!("{first},{last}"),
            _ => format!("{first}-{last}"),
        });
    }
    parts.join(",")
}

fn str_of<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or("")
}

fn condition(ty: &str, status: &str, reason: &str, message: &str, now: &str) -> Value {
    json!({"type": ty, "status": status, "lastProbeTime": now, "lastTransitionTime": now,
           "reason": reason, "message": message})
}

fn true_condition<'a>(conds: &'a [Value], ty: &str) -> Option<&'a Value> {
    conds
        .iter()
        .find(|c| c["type"] == ty && c["status"] == "True")
}

/// `util.FinishedCondition`: `Complete` or `Failed`, True.
fn finished_condition(job: &Value) -> Option<&Value> {
    job["status"]["conditions"].as_array()?.iter().find(|c| {
        matches!(c["type"].as_str(), Some("Complete" | "Failed")) && c["status"] == "True"
    })
}

fn is_finished(job: &Value) -> bool {
    finished_condition(job).is_some()
}

/// `ensureJobConditionStatus`: replaces the condition of `ty` when its
/// status, reason or message differ; adds it unless it would be False.
/// Returns whether anything changed.
fn ensure_condition(
    conds: &mut Vec<Value>,
    ty: &str,
    status: &str,
    reason: &str,
    message: &str,
    now: &str,
) -> bool {
    let new = condition(ty, status, reason, message, now);
    match conds.iter_mut().find(|c| c["type"] == ty) {
        Some(c) => {
            if c["status"] != status || c["reason"] != reason || c["message"] != message {
                *c = new;
                true
            } else {
                false
            }
        }
        None if status != "False" => {
            conds.push(new);
            true
        }
        None => false,
    }
}

fn set_or_remove(status: &mut Value, k: &str, v: Option<Value>) {
    match v {
        Some(v) => status[k] = v,
        None => {
            if let Some(s) = status.as_object_mut() {
                s.remove(k);
            }
        }
    }
}

/// The least `ttlSecondsAfterFinished` of a Helm hook Job (#65).
const HELM_HOOK_MIN_TTL_SECS: u64 = 2;

fn after_secs(now: MonoTime, secs: u64) -> MonoTime {
    MonoTime(now.0 + Duration::from_secs(secs).as_nanos() as u64)
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use kubemu_api::{Api, HttpRequest};
    use kubemu_env_sim::SimEnv;

    use super::*;
    use crate::kubelet::{Kubelet, SIM_EXIT_CODE};
    use crate::{Manager, gc};

    const JOBS: &str = "/apis/batch/v1/namespaces/default/jobs";
    const PODS: &str = "/api/v1/namespaces/default/pods";

    /// Binds every unbound pod to `n1` (the scheduler lives in another
    /// crate).
    #[derive(Debug)]
    struct Binder;

    impl Controller for Binder {
        fn name(&self) -> &'static str {
            "binder"
        }

        fn reconcile(&mut self, view: View<'_>, _now: MonoTime) -> Vec<Action> {
            let pods = res("", "pods");
            view.list(pods, None)
                .into_iter()
                .filter(|p| p["spec"]["nodeName"].as_str().unwrap_or("").is_empty())
                .filter(|p| !object::is_deleting(p))
                .map(|p| {
                    let b = json!({"apiVersion": "v1", "kind": "Binding",
                        "metadata": {"name": object::name(p)}, "target": {"kind": "Node", "name": "n1"}});
                    Action::post(pods, object::namespace(p), object::name(p), "binding", &b)
                })
                .collect()
        }
    }

    struct Cluster {
        sim: SimEnv,
        api: Api,
        m: Manager,
    }

    impl Cluster {
        fn new(seed: u64) -> Self {
            let sim = SimEnv::new(seed);
            let mut api = Api::new(sim.env.clone());
            api.add_cluster("c");
            let cidr = "10.244.0.0/24".parse().unwrap();
            let m = Manager::new(vec![
                Box::new(crate::serviceaccount::ServiceAccountController),
                Box::new(crate::rootca::RootCaPublisher),
                Box::new(gc::GarbageCollector::default()),
                Box::new(crate::nodeipam::NodeIpamController::new(cidr)),
                Box::new(Kubelet::sim(sim.env.clone(), "n1")),
                Box::new(Binder),
                Box::new(JobController::new(sim.env.clone())),
            ]);
            Self { sim, api, m }
        }

        /// Steps the controllers, advancing the clock to each wake, until
        /// nothing changes and no wake is due within `limit`. `check` sees
        /// the cluster after every round.
        fn run_checked(&mut self, limit: Duration, mut check: impl FnMut(&mut Self)) {
            let deadline = self.sim.env.clock.now().0 + limit.as_nanos() as u64;
            for _ in 0..5000 {
                let busy = self.m.step(&mut self.api, "c").succeeded > 0;
                check(self);
                if busy {
                    continue;
                }
                let now = self.sim.env.clock.now().0;
                match self.m.next_wake() {
                    Some(w) if w.0 <= deadline => {
                        self.sim
                            .clock
                            .advance(Duration::from_nanos(w.0.saturating_sub(now).max(1)));
                    }
                    _ => return,
                }
            }
            panic!("did not settle");
        }

        fn run(&mut self, limit: Duration) {
            self.run_checked(limit, |_| {});
        }

        fn req(&mut self, method: &str, p: &str, body: Option<&Value>) -> (u16, Value) {
            let mut r = HttpRequest::new(method, p);
            if let Some(b) = body {
                r = r.json(b);
            }
            let resp = self.api.handle("c", &r).response();
            (resp.status, resp.value().unwrap_or(Value::Null))
        }

        fn create(&mut self, job: &Value) {
            let (s, v) = self.req("POST", JOBS, Some(job));
            assert_eq!(s, 201, "{v}");
        }

        fn job(&mut self, name: &str) -> (u16, Value) {
            self.req("GET", &format!("{JOBS}/{name}"), None)
        }

        fn status(&mut self, name: &str) -> Value {
            let (s, v) = self.job(name);
            assert_eq!(s, 200, "{v}");
            v["status"].clone()
        }

        fn pods(&mut self) -> Vec<Value> {
            let (_, v) = self.req("GET", PODS, None);
            v["items"].as_array().cloned().unwrap_or_default()
        }

        fn active_pods(&mut self) -> usize {
            self.pods().iter().filter(|p| is_active(p)).count()
        }
    }

    fn job(name: &str, spec: Value) -> Value {
        let mut spec = spec;
        spec["template"] = json!({"spec": {"restartPolicy": "Never",
            "containers": [{"name": "c", "image": "busybox"}]}});
        json!({"metadata": {"name": name}, "spec": spec})
    }

    fn cond<'a>(status: &'a Value, ty: &str) -> Option<&'a Value> {
        status["conditions"]
            .as_array()?
            .iter()
            .find(|c| c["type"] == ty && c["status"] == "True")
    }

    #[test]
    fn completions_with_parallelism() {
        let mut c = Cluster::new(1);
        c.create(&job("pi", json!({"completions": 3, "parallelism": 2})));
        let mut max_active = 0;
        c.run_checked(Duration::from_secs(120), |c| {
            let n = c.active_pods();
            max_active = max_active.max(n);
            let st = c.status("pi");
            assert!(st["active"].as_i64().unwrap_or(0) <= 2, "{st}");
        });
        assert_eq!(max_active, 2, "ran in parallel, never more than 2");
        let st = c.status("pi");
        assert_eq!(st["succeeded"], 3, "{st}");
        assert!(st.get("failed").is_none(), "{st}");
        assert!(st.get("active").is_none(), "{st}");
        assert_eq!(st["ready"], 0);
        assert_eq!(st["terminating"], 0);
        assert_eq!(st["uncountedTerminatedPods"], json!({}));
        assert!(cond(&st, "SuccessCriteriaMet").is_some(), "{st}");
        let complete = cond(&st, "Complete").expect("Complete");
        assert_eq!(complete["reason"], "CompletionsReached");
        assert!(st["startTime"].is_string() && st["completionTime"].is_string());

        let pods = c.pods();
        assert_eq!(pods.len(), 3);
        for p in &pods {
            assert_eq!(p["status"]["phase"], "Succeeded");
            assert!(object::name(p).starts_with("pi-"));
            assert_eq!(object::name(p).len(), "pi-".len() + 5, "generateName");
            assert!(!has_tracking_finalizer(p), "finalizer removed once counted");
            assert_eq!(
                p["metadata"]["labels"]["batch.kubernetes.io/job-name"],
                "pi"
            );
        }
    }

    #[test]
    fn indexed_completes_every_index() {
        let mut c = Cluster::new(2);
        c.create(&job(
            "idx",
            json!({"completions": 4, "parallelism": 2, "completionMode": "Indexed"}),
        ));
        c.run(Duration::from_secs(120));
        let st = c.status("idx");
        assert_eq!(st["completedIndexes"], "0-3", "{st}");
        assert_eq!(st["succeeded"], 4);
        assert!(cond(&st, "Complete").is_some(), "{st}");
        let mut seen: Vec<i64> = c
            .pods()
            .iter()
            .map(|p| {
                let ix = completion_index(p).expect("indexed");
                assert_eq!(p["metadata"]["labels"][COMPLETION_INDEX], ix.to_string());
                assert_eq!(p["spec"]["hostname"], format!("idx-{ix}"));
                assert!(object::name(p).starts_with(&format!("idx-{ix}-")));
                let env = &p["spec"]["containers"][0]["env"][0];
                assert_eq!(env["name"], "JOB_COMPLETION_INDEX");
                assert_eq!(
                    env["valueFrom"]["fieldRef"]["fieldPath"],
                    "metadata.labels['batch.kubernetes.io/job-completion-index']"
                );
                ix
            })
            .collect();
        seen.sort_unstable();
        assert_eq!(seen, vec![0, 1, 2, 3]);
    }

    #[test]
    fn failing_pods_exhaust_the_backoff_limit() {
        let mut c = Cluster::new(3);
        let mut j = job("bad", json!({"backoffLimit": 2}));
        j["spec"]["template"]["metadata"] = json!({"annotations": {SIM_EXIT_CODE: "1"}});
        c.create(&j);
        let start = c.sim.env.clock.now();
        c.run(Duration::from_secs(600));
        let st = c.status("bad");
        assert_eq!(st["failed"], 3, "{st}");
        assert!(cond(&st, "FailureTarget").is_some(), "{st}");
        let failed = cond(&st, "Failed").expect("Failed");
        assert_eq!(failed["reason"], "BackoffLimitExceeded");
        assert!(cond(&st, "Complete").is_none());
        let pods = c.pods();
        assert_eq!(pods.len(), 3);
        assert!(pods.iter().all(|p| p["status"]["phase"] == "Failed"));
        assert!(pods.iter().all(|p| !has_tracking_finalizer(p)));
        // Backoff 10s then 20s between the three pods.
        let took = c.sim.env.clock.now().saturating_since(start);
        assert!(took >= Duration::from_secs(30), "{took:?}");
        let r = HttpRequest::new(
            "GET",
            "/api/v1/namespaces/default/events?fieldSelector=involvedObject.kind=Job",
        );
        let v = c.api.handle("c", &r).response().value().unwrap();
        let rows: Vec<(String, String, String)> = v["items"]
            .as_array()
            .unwrap()
            .iter()
            .map(|e| {
                let s = |k: &str| e[k].as_str().unwrap().to_owned();
                (s("type"), s("reason"), s("message"))
            })
            .collect();
        let created = rows.iter().filter(|r| r.1 == "SuccessfulCreate").count();
        assert_eq!(created, 3, "{rows:?}");
        let failed = (
            "Warning".to_owned(),
            "BackoffLimitExceeded".to_owned(),
            "Job has reached the specified backoff limit".to_owned(),
        );
        assert_eq!(rows.iter().filter(|r| **r == failed).count(), 1, "{rows:?}");
    }

    #[test]
    fn on_failure_restarts_count_against_the_backoff_limit() {
        let mut c = Cluster::new(4);
        let mut j = job("crash", json!({"backoffLimit": 2}));
        j["spec"]["template"]["metadata"] = json!({"annotations": {SIM_EXIT_CODE: "1"}});
        j["spec"]["template"]["spec"]["restartPolicy"] = json!("OnFailure");
        c.create(&j);
        c.run(Duration::from_secs(600));
        let st = c.status("crash");
        assert_eq!(
            cond(&st, "Failed").expect("Failed")["reason"],
            "BackoffLimitExceeded"
        );
        assert_eq!(st["failed"], 1, "the deleted pod counts: {st}");
        assert!(c.pods().is_empty(), "the active pod was deleted");
    }

    #[test]
    fn suspend_stops_pods_and_resume_finishes() {
        let mut c = Cluster::new(5);
        let mut j = job("s", json!({"completions": 2, "parallelism": 2}));
        // Long-running until resumed: no clock advance past pod exits.
        j["spec"]["suspend"] = json!(true);
        c.create(&j);
        c.run(Duration::from_secs(60));
        let st = c.status("s");
        assert!(c.pods().is_empty());
        assert_eq!(
            cond(&st, "Suspended").expect("Suspended")["reason"],
            "JobSuspended"
        );
        assert!(st.get("startTime").is_none(), "{st}");

        // Resume, let pods start, then suspend again before they finish.
        let (_, mut j) = c.job("s");
        j["spec"]["suspend"] = json!(false);
        assert_eq!(c.req("PUT", &format!("{JOBS}/s"), Some(&j)).0, 200);
        c.m.settle(&mut c.api, "c", 20);
        assert_eq!(c.active_pods(), 2);
        let st = c.status("s");
        assert!(st["startTime"].is_string());
        let resumed = st["conditions"]
            .as_array()
            .unwrap()
            .iter()
            .find(|c| c["type"] == "Suspended")
            .unwrap();
        assert_eq!(resumed["status"], "False");
        assert_eq!(resumed["reason"], "JobResumed");

        let (_, mut j) = c.job("s");
        j["spec"]["suspend"] = json!(true);
        assert_eq!(c.req("PUT", &format!("{JOBS}/s"), Some(&j)).0, 200);
        c.m.settle(&mut c.api, "c", 20);
        assert!(c.pods().is_empty(), "suspend deletes active pods");
        let st = c.status("s");
        assert!(
            st.get("active").is_none() && st.get("failed").is_none(),
            "{st}"
        );
        assert!(cond(&st, "Suspended").is_some());
        c.run(Duration::from_secs(60));
        assert!(c.pods().is_empty(), "stays stopped");

        let (_, mut j) = c.job("s");
        j["spec"]["suspend"] = json!(false);
        assert_eq!(c.req("PUT", &format!("{JOBS}/s"), Some(&j)).0, 200);
        c.run(Duration::from_secs(120));
        let st = c.status("s");
        assert_eq!(st["succeeded"], 2, "{st}");
        assert!(cond(&st, "Complete").is_some());
    }

    #[test]
    fn active_deadline_fails_the_job() {
        let mut c = Cluster::new(6);
        // A crash-looping pod never finishes; the deadline ends it.
        let mut j = job(
            "slow",
            json!({"activeDeadlineSeconds": 2, "backoffLimit": 100}),
        );
        j["spec"]["template"]["spec"]["restartPolicy"] = json!("OnFailure");
        j["spec"]["template"]["metadata"] = json!({"annotations": {SIM_EXIT_CODE: "1"}});
        c.create(&j);
        c.run(Duration::from_secs(60));
        let st = c.status("slow");
        assert_eq!(
            cond(&st, "Failed").expect("Failed")["reason"],
            "DeadlineExceeded",
            "{st}"
        );
        assert!(c.pods().is_empty());
    }

    #[test]
    fn ttl_after_finished_deletes_the_job() {
        let mut c = Cluster::new(7);
        c.create(&job("t", json!({"ttlSecondsAfterFinished": 30})));
        c.run(Duration::from_secs(20));
        let st = c.status("t");
        assert!(cond(&st, "Complete").is_some(), "{st}");
        // Foreground deletion: the Job is seen terminating, still Complete,
        // while its pods exist, and is gone only after them.
        let mut terminating_with_pods = false;
        c.run_checked(Duration::from_secs(60), |c| {
            let (s, j) = c.job("t");
            if s == 200 && j["metadata"]["deletionTimestamp"].is_string() && !c.pods().is_empty() {
                assert!(cond(&j["status"], "Complete").is_some(), "{j}");
                terminating_with_pods = true;
            }
        });
        assert!(
            terminating_with_pods,
            "the Job was never seen terminating with its pods"
        );
        assert_eq!(c.job("t").0, 404, "deleted after its TTL");
        assert!(c.pods().is_empty(), "its pods went with it");
    }

    /// Seconds between the Job's Complete and its deletion by a TTL of 0.
    fn ttl_zero_lifetime(annotations: Value) -> f64 {
        let mut c = Cluster::new(9);
        let mut j = job("h", json!({"ttlSecondsAfterFinished": 0}));
        j["metadata"]["annotations"] = annotations;
        c.create(&j);
        let (mut complete, mut gone) = (None, None);
        c.run_checked(Duration::from_secs(60), |c| {
            let now = c.sim.env.clock.now().0;
            let (s, j) = c.job("h");
            if s == 404 {
                gone.get_or_insert(now);
            } else if cond(&j["status"], "Complete").is_some() {
                complete.get_or_insert(now);
            }
        });
        let (complete, gone) = (complete.expect("Complete"), gone.expect("deleted"));
        (gone - complete) as f64 / 1e9
    }

    #[test]
    fn helm_hook_jobs_outlive_a_ttl_of_zero_by_a_second() {
        let hook = ttl_zero_lifetime(json!({"helm.sh/hook": "pre-install"}));
        assert!(hook >= 1.0, "a Helm hook Job lived {hook}s after Complete");
        let plain = ttl_zero_lifetime(json!({}));
        assert!(plain < 1.0, "a plain Job lived {plain}s after Complete");
    }

    #[test]
    fn orphaned_pods_lose_the_finalizer() {
        let mut c = Cluster::new(8);
        let mut j = job("o", json!({}));
        j["spec"]["template"]["metadata"] = json!({"annotations": {SIM_EXIT_CODE: "1"}});
        j["spec"]["template"]["spec"]["restartPolicy"] = json!("OnFailure");
        c.create(&j);
        c.m.settle(&mut c.api, "c", 20);
        assert_eq!(c.pods().len(), 1);
        assert!(has_tracking_finalizer(&c.pods()[0]));
        // batch/v1 orphans a Job's pods by default.
        assert_eq!(c.req("DELETE", &format!("{JOBS}/o"), None).0, 200);
        c.m.settle(&mut c.api, "c", 20);
        let pods = c.pods();
        assert_eq!(pods.len(), 1);
        assert!(!has_tracking_finalizer(&pods[0]));
        assert!(controller_of(&pods[0]).is_none());
    }

    #[test]
    fn index_strings() {
        let s = parse_indexes("0-2,4,6,7,9-12,x,20", 11);
        assert_eq!(format_indexes(&s), "0-2,4,6,7,9,10");
        assert_eq!(format_indexes(&BTreeSet::new()), "");
        assert_eq!(generate_name_with_index("a", 3), "a-3-");
        let long = "x".repeat(63);
        let g = generate_name_with_index(&long, 12);
        assert_eq!(g.len(), MAX_GENERATED_NAME_LENGTH);
        assert!(g.ends_with("-12-"));
    }
}
