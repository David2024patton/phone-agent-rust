//! The data shapes for standing jobs: a job is a playbook
//! with a clock. The body lives in core/13-skills as an
//! ordinary playbook; this module holds only the schedule
//! side: the job name, the playbook reference, the
//! schedule, the enabled flag, and the last-run pointer.
//! That is the one new store Phase 21 allows.

use serde::{Deserialize, Serialize};

/// Which days a weekly job runs on, as weekday indexes
/// with Monday at 0 and Sunday at 6.
pub type Weekdays = Vec<u8>;

/// A job schedule: daily at a time, or weekly at a time
/// on named days. The time is minutes into the local day.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Schedule {
    /// Every day at `minute_of_day`.
    Daily {
        /// Minutes into the local day, 0 to 1439.
        minute_of_day: u32,
    },
    /// On each listed weekday at `minute_of_day`.
    Weekly {
        /// Minutes into the local day, 0 to 1439.
        minute_of_day: u32,
        /// Weekday indexes, Monday 0 to Sunday 6, sorted.
        days: Weekdays,
    },
}

impl Schedule {
    /// The time of day this schedule fires at, in minutes.
    pub fn minute_of_day(&self) -> u32 {
        match self {
            Schedule::Daily { minute_of_day } => *minute_of_day,
            Schedule::Weekly { minute_of_day, .. } => *minute_of_day,
        }
    }

    /// Whether the schedule fires on the given weekday
    /// index (Monday 0 to Sunday 6).
    pub fn fires_on(&self, weekday: u8) -> bool {
        match self {
            Schedule::Daily { .. } => true,
            Schedule::Weekly { days, .. } => days.contains(&weekday),
        }
    }

    /// The schedule in plain words, the way the jobs list
    /// shows it: "Daily at 8:00 AM" or "Every Monday and
    /// Wednesday at 8:00 AM".
    pub fn words(&self) -> String {
        let time = crate::timecalc::clock_words(self.minute_of_day());
        match self {
            Schedule::Daily { .. } => format!("Daily at {time}"),
            Schedule::Weekly { days, .. } => {
                let names: Vec<&str> = days
                    .iter()
                    .map(|d| crate::timecalc::WEEKDAY_NAMES[*d as usize % 7])
                    .collect();
                format!("Every {} at {}", join_words(&names), time)
            }
        }
    }
}

/// Join plain words the English way: "a", "a and b",
/// "a, b, and c".
pub fn join_words(parts: &[&str]) -> String {
    match parts.len() {
        0 => String::new(),
        1 => parts[0].to_owned(),
        2 => format!("{} and {}", parts[0], parts[1]),
        _ => {
            let mut out = parts[..parts.len() - 1].join(", ");
            out.push_str(", and ");
            out.push_str(parts[parts.len() - 1]);
            out
        }
    }
}

/// The pointer to a job's most recent run: which scheduled
/// instant it covered, when it actually started, the
/// thread and run record it produced, and how it ended.
/// The outcome words are filled in by the caller from the
/// run record when known; a run still going reads as
/// running.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LastRun {
    /// The scheduled instant this run covered, epoch ms.
    pub due_ms: i64,
    /// When the run actually started, epoch ms.
    pub started_ms: i64,
    /// True when the run started after its due time by
    /// more than the check interval: the app was closed
    /// when the job came due, and the record says so.
    pub late: bool,
    /// The chat thread the run lives in, empty until the
    /// shell reports it.
    #[serde(default)]
    pub thread_id: String,
    /// The run record id, empty until the shell reports it.
    #[serde(default)]
    pub run_id: String,
    /// The outcome in plain words: "Running", "Finished",
    /// "Failed", "Stopped", "Waiting for approval", or
    /// "Not run yet" before the first run. The shell
    /// refreshes this from the run record.
    #[serde(default)]
    pub outcome: String,
}

/// One standing job.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Job {
    /// Stable id, unique in the store.
    pub id: String,
    /// The job name the user sees.
    pub name: String,
    /// The playbook this job runs, by catalog name. The
    /// body is the playbook in core/13-skills; there is no
    /// second job format.
    pub playbook_name: String,
    /// Where the playbook came from: "user", "bundled",
    /// or "workspace", matching the skills source words.
    pub playbook_source: String,
    /// When the job fires.
    pub schedule: Schedule,
    /// Paused jobs have this false. Pause and resume are
    /// the user's own acts and need no approval.
    pub enabled: bool,
    /// When the job was created, epoch ms.
    pub created_ms: i64,
    /// The instant the job is armed from: a due instant
    /// before this never fires. Set at creation and again
    /// at resume, so a job paused across its due time does
    /// not fire for the missed time when resumed.
    pub armed_from_ms: i64,
    /// The most recent run, if any.
    #[serde(default)]
    pub last_run: Option<LastRun>,
}

/// One recorded act on the job store: a creation, pause,
/// resume, deletion, or launch, with the time. Pause and
/// delete are recorded here, as the phase requires.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct JobEvent {
    /// The job the act touched.
    pub job_id: String,
    /// The job name at the time of the act.
    pub job_name: String,
    /// The act: "created", "paused", "resumed",
    /// "deleted", or "launched".
    pub action: String,
    /// When the act happened, epoch ms.
    pub at_ms: i64,
}

/// The whole store: the jobs and the act log.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct JobStore {
    /// Every job, in creation order.
    #[serde(default)]
    pub jobs: Vec<Job>,
    /// Every recorded act, oldest first.
    #[serde(default)]
    pub events: Vec<JobEvent>,
}

impl JobStore {
    /// Find a job by id.
    pub fn job(&self, id: &str) -> Option<&Job> {
        self.jobs.iter().find(|j| j.id == id)
    }

    /// Find a job by id, mutable.
    pub fn job_mut(&mut self, id: &str) -> Option<&mut Job> {
        self.jobs.iter_mut().find(|j| j.id == id)
    }

    /// Record an act in the log.
    pub fn record(&mut self, job_id: &str, job_name: &str, action: &str, at_ms: i64) {
        self.events.push(JobEvent {
            job_id: job_id.to_owned(),
            job_name: job_name.to_owned(),
            action: action.to_owned(),
            at_ms,
        });
    }
}
