//! Module 29-standing-jobs: standing jobs for the
//! Assistant (Phase 21 step 3). A standing job is a
//! playbook with a clock: the body is an ordinary
//! core/13-skills playbook, picked from the catalog or
//! written through the existing editor, and this module
//! owns the one new store the phase allows: job name,
//! playbook reference, schedule (daily or weekly, a
//! time, and days where weekly), enabled flag, and
//! last-run pointer.
//!
//! The rules this module keeps:
//!
//! - No background execution is promised or claimed. A
//!   job that comes due starts when the app next runs
//!   and checks, as an ordinary agent run under the
//!   active Pal, producing an ordinary run record. A job
//!   that came due while the app was closed runs on the
//!   next opening and says so in its record.
//! - Pause, resume, and delete are the user's own acts
//!   on his own jobs: no approval, and each one is
//!   recorded in the store's act log.
//! - A job never holds a standing approval. Its runs go
//!   through the same approvals ladder a live run goes
//!   through (core/12-approvals), because a job run IS a
//!   live run: this module holds no approval state at
//!   all, and a fenced step in a job's playbook stops at
//!   exactly the rung a live run would stop at.
//! - Every value that is global (the check interval, the
//!   job cap, the name and task caps) is a named setting
//!   in core/01-config, passed in by the caller; per-job
//!   values are record fields in the store.
//!
//! Diagnostics: every refusal and decision in this
//! module carries a plain words reason the caller writes
//! to the diagnostic log, and the caller pulses the
//! event names from [`events`] to the Beacon collector
//! (pulse.itak.live/pulse) with counts only, never job
//! names, task words, or any chat content.
//!
//! File map, one job per file:
//!
//! - `model` holds the data shapes: the job, the
//!   schedule, the last-run pointer, and the act log.
//! - `timecalc` holds the calendar math in local time.
//! - `store` holds the JSON store file: load, save, and
//!   the drop-with-a-note rules.
//! - `parse` holds plain-words creation: "every Monday
//!   at 8, check my week" read into a schedule and a
//!   task.
//! - `due` holds the due check, the launch marking, the
//!   run prompt, the brief line, and the state JSON the
//!   shell and the morning brief read.

pub mod due;
pub mod model;
pub mod parse;
pub mod store;
pub mod timecalc;

/// Telemetry event names for this module. Pulses carry
/// the event name and counts only, never job names, task
/// words, or chat content.
pub mod events {
    /// A job was created, from plain words or the picker.
    pub const JOB_CREATED: &str = "standing_job_created";
    /// A due check found at least one job due.
    pub const JOB_DUE: &str = "standing_job_due";
    /// A due job was launched as an ordinary run.
    pub const JOB_LAUNCHED: &str = "standing_job_launched";
    /// A launched job came due while the app was closed.
    pub const JOB_LAUNCHED_LATE: &str = "standing_job_launched_late";
    /// The user paused a job.
    pub const JOB_PAUSED: &str = "standing_job_paused";
    /// The user resumed a job.
    pub const JOB_RESUMED: &str = "standing_job_resumed";
    /// The user deleted a job.
    pub const JOB_DELETED: &str = "standing_job_deleted";
    /// A creation or store action was refused; the reason
    /// goes to the diagnostic log in plain words.
    pub const JOB_REFUSED: &str = "standing_job_refused";
}

pub use due::{
    brief_line, due_at, due_jobs, first_due, mark_launched, record_outcome, record_run_link,
    run_prompt, state_json, DueJob,
};
pub use model::{Job, JobEvent, JobStore, LastRun, Schedule};
pub use parse::{parse_plain_words, slugify, ParsedWords};
pub use store::{load, save, LoadedJobs};

/// Create a job in the store from its parts, recording
/// the creation. Refuses, in plain words, when the store
/// is at the named cap, the name or playbook reference is
/// empty, or a weekly schedule names no days. The id is
/// built from the creation instant and the store size,
/// so ids stay unique without a random source.
pub fn create_job(
    store: &mut JobStore,
    name: String,
    playbook_name: String,
    playbook_source: String,
    schedule: Schedule,
    now_ms: i64,
    max_jobs: usize,
) -> Result<Job, String> {
    if name.trim().is_empty() {
        return Err("The job needs a name.".to_owned());
    }
    if playbook_name.trim().is_empty() {
        return Err("The job needs a playbook to run.".to_owned());
    }
    if let Schedule::Weekly { days, .. } = &schedule {
        if days.is_empty() {
            return Err("A weekly job needs at least one day.".to_owned());
        }
    }
    if store.jobs.len() >= max_jobs {
        return Err(format!(
            "The jobs list is full at {max_jobs} jobs. Delete one before adding another."
        ));
    }
    let job = Job {
        id: format!("job-{now_ms}-{}", store.jobs.len() + store.events.len()),
        name,
        playbook_name,
        playbook_source,
        schedule,
        enabled: true,
        created_ms: now_ms,
        armed_from_ms: now_ms,
        last_run: None,
    };
    store.record(&job.id, &job.name, "created", now_ms);
    store.jobs.push(job.clone());
    Ok(job)
}

/// Pause a job: it stops coming due until resumed. The
/// user's own act, no approval, recorded in the store.
pub fn pause_job(store: &mut JobStore, id: &str, now_ms: i64) -> Result<(), String> {
    let Some(job) = store.job_mut(id) else {
        return Err("That job is no longer on the list.".to_owned());
    };
    job.enabled = false;
    let (id, name) = (job.id.clone(), job.name.clone());
    store.record(&id, &name, "paused", now_ms);
    Ok(())
}

/// Resume a job: it comes due again from the next
/// scheduled instant after now. A due time that passed
/// while the job was paused does not fire. The user's
/// own act, no approval, recorded in the store.
pub fn resume_job(store: &mut JobStore, id: &str, now_ms: i64) -> Result<(), String> {
    let Some(job) = store.job_mut(id) else {
        return Err("That job is no longer on the list.".to_owned());
    };
    job.enabled = true;
    job.armed_from_ms = now_ms;
    let (id, name) = (job.id.clone(), job.name.clone());
    store.record(&id, &name, "resumed", now_ms);
    Ok(())
}

/// Delete a job. The deletion is recorded in the store's
/// act log before the job leaves the list, so the record
/// of the act survives the job. The user's own act, no
/// approval.
pub fn delete_job(store: &mut JobStore, id: &str, now_ms: i64) -> Result<(), String> {
    let Some(pos) = store.jobs.iter().position(|j| j.id == id) else {
        return Err("That job is no longer on the list.".to_owned());
    };
    let job = store.jobs.remove(pos);
    store.record(&job.id, &job.name, "deleted", now_ms);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn schedule() -> Schedule {
        Schedule::Daily { minute_of_day: 480 }
    }

    #[test]
    fn create_pause_resume_delete_are_recorded() {
        let mut store = JobStore::default();
        let job = create_job(
            &mut store,
            "Check my week".to_owned(),
            "check-my-week".to_owned(),
            "user".to_owned(),
            schedule(),
            5000,
            50,
        )
        .expect("create");
        pause_job(&mut store, &job.id, 6000).expect("pause");
        assert!(!store.job(&job.id).expect("job").enabled);
        resume_job(&mut store, &job.id, 7000).expect("resume");
        let resumed = store.job(&job.id).expect("job");
        assert!(resumed.enabled);
        assert_eq!(resumed.armed_from_ms, 7000);
        delete_job(&mut store, &job.id, 8000).expect("delete");
        assert!(store.jobs.is_empty());
        let actions: Vec<&str> = store.events.iter().map(|e| e.action.as_str()).collect();
        assert_eq!(actions, ["created", "paused", "resumed", "deleted"]);
    }

    #[test]
    fn create_refusals_are_plain() {
        let mut store = JobStore::default();
        assert!(create_job(
            &mut store,
            " ".to_owned(),
            "p".to_owned(),
            "user".to_owned(),
            schedule(),
            1,
            50
        )
        .is_err());
        assert!(create_job(
            &mut store,
            "n".to_owned(),
            " ".to_owned(),
            "user".to_owned(),
            schedule(),
            1,
            50
        )
        .is_err());
        assert!(create_job(
            &mut store,
            "n".to_owned(),
            "p".to_owned(),
            "user".to_owned(),
            Schedule::Weekly {
                minute_of_day: 1,
                days: vec![]
            },
            1,
            50
        )
        .is_err());
        create_job(
            &mut store,
            "n".to_owned(),
            "p".to_owned(),
            "user".to_owned(),
            schedule(),
            1,
            1,
        )
        .expect("one");
        assert!(create_job(
            &mut store,
            "n".to_owned(),
            "p".to_owned(),
            "user".to_owned(),
            schedule(),
            2,
            1
        )
        .is_err());
    }
}
