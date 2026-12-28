//! Due checks and launches. A job comes due when its
//! latest scheduled instant has passed, the job is
//! enabled, the job was armed before that instant, and
//! no run has covered that instant yet. There is no
//! background execution: a due job is found when the app
//! runs and checks, and it starts then, as an ordinary
//! agent run. A job that came due while the app was
//! closed is late, and its run prompt and its record say
//! so in plain words.

use serde_json::{json, Value};

use crate::model::{Job, JobStore, LastRun};
use crate::timecalc;

/// One due job, ready to launch.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DueJob {
    /// The job id.
    pub job_id: String,
    /// The scheduled instant this run covers, epoch ms.
    pub due_ms: i64,
    /// True when the job came due while the app was
    /// closed: the gap since the due instant is longer
    /// than the check interval.
    pub late: bool,
}

/// Whether a job is due at `now_ms`, and for which
/// scheduled instant. See the module notes for the rule.
pub fn due_at(job: &Job, now_ms: i64, utc_offset_secs: i64) -> Option<i64> {
    if !job.enabled {
        return None;
    }
    let latest = timecalc::latest_due(&job.schedule, now_ms, utc_offset_secs)?;
    if latest < job.armed_from_ms {
        return None;
    }
    if let Some(last) = &job.last_run {
        if last.due_ms >= latest {
            return None;
        }
    }
    Some(latest)
}

/// Every due job in the store at `now_ms`, in creation
/// order. `check_interval_ms` is the named 01-config
/// setting that decides lateness.
pub fn due_jobs(
    store: &JobStore,
    now_ms: i64,
    utc_offset_secs: i64,
    check_interval_ms: i64,
) -> Vec<DueJob> {
    store
        .jobs
        .iter()
        .filter_map(|job| {
            due_at(job, now_ms, utc_offset_secs).map(|due_ms| DueJob {
                job_id: job.id.clone(),
                due_ms,
                late: now_ms - due_ms > check_interval_ms,
            })
        })
        .collect()
}

/// The first due job, the one the shell launches on
/// opening. One run starts at a time, the way the shell
/// starts every run; the rest stay due and start on the
/// next opening or the next check that finds the runner
/// free.
pub fn first_due(
    store: &JobStore,
    now_ms: i64,
    utc_offset_secs: i64,
    check_interval_ms: i64,
) -> Option<DueJob> {
    due_jobs(store, now_ms, utc_offset_secs, check_interval_ms)
        .into_iter()
        .next()
}

/// Mark a job launched: the last-run pointer moves to a
/// fresh run covering `due_ms`, and the launch is
/// recorded in the store's act log. The shell fills in
/// the thread and run ids and the outcome as the run
/// record takes shape, through [`record_run_link`] and
/// [`record_outcome`].
pub fn mark_launched(store: &mut JobStore, due: &DueJob, now_ms: i64) -> bool {
    let Some(job) = store.job_mut(&due.job_id) else {
        return false;
    };
    job.last_run = Some(LastRun {
        due_ms: due.due_ms,
        started_ms: now_ms,
        late: due.late,
        thread_id: String::new(),
        run_id: String::new(),
        outcome: "Running".to_owned(),
    });
    let (id, name) = (job.id.clone(), job.name.clone());
    store.record(&id, &name, "launched", now_ms);
    true
}

/// Link a launched job to the thread and run record its
/// run produced.
pub fn record_run_link(store: &mut JobStore, job_id: &str, thread_id: &str, run_id: &str) -> bool {
    let Some(job) = store.job_mut(job_id) else {
        return false;
    };
    let Some(last) = &mut job.last_run else {
        return false;
    };
    last.thread_id = thread_id.to_owned();
    last.run_id = run_id.to_owned();
    true
}

/// Record a launched job's outcome, in the plain words
/// the run record uses.
pub fn record_outcome(store: &mut JobStore, job_id: &str, outcome: &str) -> bool {
    let Some(job) = store.job_mut(job_id) else {
        return false;
    };
    let Some(last) = &mut job.last_run else {
        return false;
    };
    last.outcome = outcome.to_owned();
    true
}

/// The run prompt for a due job: the first user message
/// of the ordinary agent run the shell starts. It names
/// the job and its playbook, and when the job is late it
/// says the app was closed at the due time, so the run
/// record itself carries the lateness.
pub fn run_prompt(job: &Job, due: &DueJob, utc_offset_secs: i64) -> String {
    let (day, _) = timecalc::local_parts(due.due_ms, utc_offset_secs);
    let when = format!(
        "{} at {}",
        timecalc::date_words(day),
        timecalc::clock_words(job.schedule.minute_of_day())
    );
    if due.late {
        format!(
            "Standing job \"{}\": run the playbook \"{}\" now and report what you find. This job came due {} while the app was closed, so it is running now, on the next opening, later than its schedule.",
            job.name, job.playbook_name, when
        )
    } else {
        format!(
            "Standing job \"{}\": run the playbook \"{}\" now and report what you find. This job came due {}.",
            job.name, job.playbook_name, when
        )
    }
}

/// One job's line for the morning brief and any other
/// reader of the store (Phase 21 step 2 reads standing
/// jobs through this shape): the name, the schedule in
/// plain words, and what its last run did.
pub fn brief_line(job: &Job) -> String {
    match &job.last_run {
        Some(last) if last.late => format!(
            "{}: {}. Last run {} (ran late, the app was closed at its due time).",
            job.name,
            job.schedule.words(),
            last.outcome.to_lowercase()
        ),
        Some(last) => format!(
            "{}: {}. Last run {}.",
            job.name,
            job.schedule.words(),
            last.outcome.to_lowercase()
        ),
        None => format!("{}: {}. Not run yet.", job.name, job.schedule.words()),
    }
}

/// The jobs state JSON the shell renders: every job with
/// its schedule in plain words, its last outcome, its
/// next due instant and words, and whether it is due
/// right now. This is also the interface the morning
/// brief lane reads standing jobs through.
pub fn state_json(
    store: &JobStore,
    now_ms: i64,
    utc_offset_secs: i64,
    check_interval_ms: i64,
) -> Value {
    let jobs: Vec<Value> = store
        .jobs
        .iter()
        .map(|job| {
            let next = timecalc::next_due(&job.schedule, now_ms, utc_offset_secs);
            let (next_day, _) = timecalc::local_parts(next, utc_offset_secs);
            let due = due_at(job, now_ms, utc_offset_secs);
            json!({
                "id": job.id,
                "name": job.name,
                "playbook_name": job.playbook_name,
                "playbook_source": job.playbook_source,
                "schedule_words": job.schedule.words(),
                "enabled": job.enabled,
                "due_now": due.is_some(),
                "last_outcome": job.last_run.as_ref().map(|r| r.outcome.clone())
                    .unwrap_or_else(|| "Not run yet".to_owned()),
                "last_late": job.last_run.as_ref().map(|r| r.late).unwrap_or(false),
                "last_thread_id": job.last_run.as_ref().map(|r| r.thread_id.clone())
                    .unwrap_or_default(),
                "next_due_ms": next,
                "next_due_words": if job.enabled {
                    format!("{} at {}", timecalc::date_words(next_day),
                        timecalc::clock_words(job.schedule.minute_of_day()))
                } else {
                    "Paused".to_owned()
                },
                "brief_line": brief_line(job),
            })
        })
        .collect();
    let due_count = due_jobs(store, now_ms, utc_offset_secs, check_interval_ms).len();
    json!({ "jobs": jobs, "due_count": due_count })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Schedule;

    const EST: i64 = -5 * 3600;
    // Saturday 2026-12-26, 07:00 EST.
    const SAT_0700: i64 = 1_798_286_400_000;
    const HOUR: i64 = 3_600_000;

    fn job() -> Job {
        Job {
            id: "job-1".to_owned(),
            name: "check my week".to_owned(),
            playbook_name: "check-my-week".to_owned(),
            playbook_source: "user".to_owned(),
            schedule: Schedule::Weekly {
                minute_of_day: 480,
                days: vec![5],
            },
            enabled: true,
            created_ms: SAT_0700 - 7 * 24 * HOUR,
            armed_from_ms: SAT_0700 - 7 * 24 * HOUR,
            last_run: None,
        }
    }

    #[test]
    fn due_on_the_morning() {
        let mut store = JobStore::default();
        store.jobs.push(job());
        // Saturday 08:30 EST: the 8:00 firing is due, and
        // half an hour is inside the check interval, so
        // it is not late.
        let now = SAT_0700 + HOUR + HOUR / 2;
        let due = due_jobs(&store, now, EST, HOUR);
        assert_eq!(due.len(), 1);
        assert!(!due[0].late);
        assert_eq!(due[0].due_ms, SAT_0700 + HOUR);
    }

    #[test]
    fn late_after_the_app_was_closed() {
        let mut store = JobStore::default();
        store.jobs.push(job());
        // Saturday 20:00 EST: twelve hours past due.
        let now = SAT_0700 + 13 * HOUR;
        let due = due_jobs(&store, now, EST, HOUR);
        assert_eq!(due.len(), 1);
        assert!(due[0].late);
        let prompt = run_prompt(&store.jobs[0], &due[0], EST);
        assert!(prompt.contains("while the app was closed"), "{prompt}");
        assert!(prompt.contains("check-my-week"), "{prompt}");
    }

    #[test]
    fn launched_job_is_not_due_again_for_the_same_instant() {
        let mut store = JobStore::default();
        store.jobs.push(job());
        let now = SAT_0700 + 13 * HOUR;
        let due = first_due(&store, now, EST, HOUR).expect("due");
        assert!(mark_launched(&mut store, &due, now));
        assert!(due_jobs(&store, now, EST, HOUR).is_empty());
        assert_eq!(store.events.len(), 1);
        assert_eq!(store.events[0].action, "launched");
        // Next Saturday it comes due again.
        let next_week = now + 7 * 24 * HOUR;
        assert_eq!(due_jobs(&store, next_week, EST, HOUR).len(), 1);
    }

    #[test]
    fn paused_and_fresh_jobs_are_not_due() {
        let mut store = JobStore::default();
        let mut paused = job();
        paused.enabled = false;
        store.jobs.push(paused);
        let now = SAT_0700 + 13 * HOUR;
        assert!(due_jobs(&store, now, EST, HOUR).is_empty());
        // A job created after today's firing arms from its
        // creation, so today's instant never fires.
        let mut fresh = job();
        fresh.id = "job-2".to_owned();
        fresh.created_ms = now;
        fresh.armed_from_ms = now;
        store.jobs.push(fresh);
        assert!(due_jobs(&store, now, EST, HOUR).is_empty());
    }

    #[test]
    fn state_json_carries_the_list_fields() {
        let mut store = JobStore::default();
        store.jobs.push(job());
        let state = state_json(&store, SAT_0700, EST, HOUR);
        let first = &state["jobs"][0];
        assert_eq!(first["schedule_words"], "Every Saturday at 8:00 AM");
        assert_eq!(first["last_outcome"], "Not run yet");
        assert_eq!(first["next_due_words"], "Saturday, December 26 at 8:00 AM");
        // The job was armed a week ago and never ran, so
        // last Saturday's instant is still uncovered: it
        // is due, for the missed run.
        assert_eq!(state["due_count"], 1);
        assert_eq!(first["due_now"], true);
    }
}
