//! The data shapes for scheduled automations: a saved
//! workflow is a name, an ordered list of steps, and one
//! schedule attachment. The shape ports the original's
//! AutomationTask (repowiki 62-scheduled-automations)
//! one for one where it fits, and widens it in exactly
//! one place: the original's task body is a single prompt
//! (or a GitHub push preset) plus an optional check
//! command, while a workflow here holds those same step
//! kinds as an ordered list, plus a Playbook step the
//! original does not have (see the U21 note in
//! docs/DRIFT-0.36.93.md).
//!
//! The Daily and Weekly schedule variants serialize
//! byte-identically to core/29-standing-jobs Schedule
//! ({"kind":"daily","minute_of_day":N} and
//! {"kind":"weekly","minute_of_day":N,"days":[...]}),
//! so a workflow's schedule attachment can register in
//! the standing jobs schedule store at the 0.36.53 join
//! without a format change. Manual, Once, and Hourly are
//! the original's other kinds; standing jobs do not have
//! them yet, and DRIFT-0.36.93 records that.

use serde::{Deserialize, Serialize};

/// Which days a weekly workflow runs on, as weekday
/// indexes with Monday at 0 and Sunday at 6.
pub type Weekdays = Vec<u8>;

/// When a workflow runs. Exactly the original's four
/// schedule kinds (MANUAL, ONCE, HOURLY, DAILY), plus
/// WEEKLY, which ours already speaks in standing jobs
/// and the original reaches only as a daily repeat.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum AutoSchedule {
    /// Never on a clock. Runs only when the user runs it.
    Manual,
    /// Once, at an epoch instant.
    Once {
        /// The instant it fires, epoch ms.
        at_ms: i64,
    },
    /// Every hour, anchored at the workflow's armed
    /// instant: due instants are the anchor plus whole
    /// hours. The original enqueues a one hour periodic
    /// job whose next time is save time plus one hour;
    /// the anchor carries that same rule in the record.
    Hourly,
    /// Every day at `minute_of_day`, local time.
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

/// One step in a workflow. The kinds are the original's
/// task body pieces, made list items, plus the Playbook
/// step that is ours alone.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Step {
    /// An agent prompt run: the original's task prompt.
    Prompt {
        /// The prompt the agent run receives.
        text: String,
    },
    /// Invoke a named playbook from the skills catalog
    /// as this step. The original has no skill step (U21,
    /// a known gap there); this kind is a deliberate
    /// extension, recorded in DRIFT-0.36.93.
    Playbook {
        /// The playbook's catalog name.
        name: String,
        /// Where the playbook came from: "user",
        /// "bundled", or "workspace".
        source: String,
    },
    /// A verification command, the original's
    /// checkCommand: after the step's agent run, the
    /// command is checked; a failure with attempts left
    /// runs the step again with the failure as feedback.
    Check {
        /// The command to verify with.
        command: String,
        /// How many attempts the step gets, coerced to
        /// 1..= the named cap when the run starts.
        max_attempts: u32,
    },
}

impl Step {
    /// The kind word the surfaces and records use.
    pub fn kind_word(&self) -> &'static str {
        match self {
            Step::Prompt { .. } => "prompt",
            Step::Playbook { .. } => "playbook",
            Step::Check { .. } => "check",
        }
    }

    /// The step in one plain line for lists and records:
    /// the prompt's first words, the playbook name, or
    /// the check command.
    pub fn label(&self) -> String {
        match self {
            Step::Prompt { text } => {
                let one: String = text.chars().take(60).collect();
                if text.chars().count() > 60 {
                    format!("Prompt: {one}...")
                } else {
                    format!("Prompt: {one}")
                }
            }
            Step::Playbook { name, .. } => format!("Playbook: {name}"),
            Step::Check { command, .. } => format!("Check: {command}"),
        }
    }
}

/// One saved workflow.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Workflow {
    /// Stable id, unique in the store.
    pub id: String,
    /// The workflow name the user sees.
    pub name: String,
    /// The steps, in the order they run.
    pub steps: Vec<Step>,
    /// When the workflow runs on a clock, if it does.
    pub schedule: AutoSchedule,
    /// Paused workflows have this false. Pause and
    /// resume are the user's own acts and need no
    /// approval.
    pub enabled: bool,
    /// When the workflow was created, epoch ms.
    pub created_ms: i64,
    /// The instant the workflow is armed from: a due
    /// instant before this never fires. Set at creation,
    /// at resume, and at every schedule edit, so a
    /// workflow never fires for a time that passed while
    /// it was paused or differently scheduled. For an
    /// Hourly workflow this is also the hour anchor.
    pub armed_from_ms: i64,
    /// The most recent scheduled instant a run has
    /// covered, epoch ms. Occurrence safety: a due
    /// instant at or before this never fires twice, the
    /// original's lastFinishedOccurrence rule.
    #[serde(default)]
    pub last_covered_ms: Option<i64>,
    /// The most recent run's summary, for the list.
    #[serde(default)]
    pub last_run: Option<LastRunSummary>,
}

/// The list-level pointer to a workflow's most recent
/// run: when, how it was started, and how it ended.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LastRunSummary {
    /// The workflow run id.
    pub run_id: String,
    /// When the run started, epoch ms.
    pub started_ms: i64,
    /// "manual" or "scheduled".
    pub origin: String,
    /// The outcome in plain words: "Running",
    /// "Finished", "Finished with a failed step",
    /// "Blocked", "Stopped", or "Not run yet" before the
    /// first run.
    pub outcome: String,
}

/// One step's record inside a workflow run.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StepRun {
    /// The step's index in the workflow.
    pub index: usize,
    /// The step kind word: "prompt", "playbook", "check".
    pub kind: String,
    /// The step label at run start.
    pub label: String,
    /// The step state: "pending", "running", "finished",
    /// "failed", "blocked", "skipped", or
    /// "waiting_approval" while its run waits on the
    /// approvals ladder.
    pub state: String,
    /// The chat thread the step's run lives in, empty
    /// until the shell reports it.
    #[serde(default)]
    pub thread_id: String,
    /// The run record id, empty until known.
    #[serde(default)]
    pub run_record_id: String,
    /// How many attempts this step has used. A check
    /// step retries up to its max attempts.
    #[serde(default = "one")]
    pub attempts: u32,
    /// The outcome in plain words once the step settles.
    #[serde(default)]
    pub outcome: String,
}

fn one() -> u32 {
    1
}

/// One workflow run, the history entry shape: the
/// original inserts one history row per occurrence and
/// every attempt of that occurrence updates the same
/// row; here the row carries every step's record, so a
/// run reads back step by step.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkflowRun {
    /// The run id, unique in the store.
    pub id: String,
    /// The workflow this run belongs to.
    pub workflow_id: String,
    /// The workflow name at run start.
    pub workflow_name: String,
    /// "manual" or "scheduled".
    pub origin: String,
    /// The scheduled instant this run covers, for a
    /// scheduled run; 0 for a manual run.
    #[serde(default)]
    pub due_ms: i64,
    /// True when a scheduled run started after its due
    /// instant by more than the check interval: the app
    /// was closed when it came due.
    #[serde(default)]
    pub late: bool,
    /// When the run started, epoch ms.
    pub started_ms: i64,
    /// When the run settled, epoch ms; 0 while running.
    #[serde(default)]
    pub finished_ms: i64,
    /// The run state: "running", "finished",
    /// "finished_with_failure", "blocked", "stopped".
    pub state: String,
    /// Why a blocked run could not start or continue,
    /// in plain words. Empty otherwise. A run that
    /// cannot start is recorded with this filled, never
    /// dropped silently.
    #[serde(default)]
    pub blocked_reason: String,
    /// Every step's record, in workflow order.
    pub steps: Vec<StepRun>,
}

impl WorkflowRun {
    /// The index of the step currently in flight, if
    /// any: the first step running, or waiting on the
    /// approvals ladder (a waited step is still the
    /// current step; its terminal outcome lands on it).
    pub fn current_step(&self) -> Option<usize> {
        self.steps
            .iter()
            .position(|s| s.state == "running" || s.state == "waiting_approval")
    }

    /// The run outcome in the plain words the list and
    /// the summary carry.
    pub fn outcome_words(&self) -> String {
        match self.state.as_str() {
            "running" => "Running".to_owned(),
            "finished" => "Finished".to_owned(),
            "finished_with_failure" => "Finished with a failed step".to_owned(),
            "blocked" => "Blocked".to_owned(),
            "stopped" => "Stopped".to_owned(),
            _ => "Running".to_owned(),
        }
    }
}

/// One recorded act on the workflow store: a creation,
/// edit, pause, resume, deletion, or run start, with the
/// time. Pause and delete are recorded here.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkflowEvent {
    /// The workflow the act touched.
    pub workflow_id: String,
    /// The workflow name at the time of the act.
    pub workflow_name: String,
    /// The act: "created", "edited", "paused",
    /// "resumed", "deleted", "run_started", or
    /// "run_blocked".
    pub action: String,
    /// When the act happened, epoch ms.
    pub at_ms: i64,
}

/// The whole store: the workflows, the run history, and
/// the act log.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AutomationStore {
    /// Every workflow, in creation order.
    #[serde(default)]
    pub workflows: Vec<Workflow>,
    /// Run history, newest first, capped at the named
    /// history setting by the caller on each insert.
    #[serde(default)]
    pub history: Vec<WorkflowRun>,
    /// Every recorded act, oldest first.
    #[serde(default)]
    pub events: Vec<WorkflowEvent>,
}

impl AutomationStore {
    /// Find a workflow by id.
    pub fn workflow(&self, id: &str) -> Option<&Workflow> {
        self.workflows.iter().find(|w| w.id == id)
    }

    /// Find a workflow by id, mutable.
    pub fn workflow_mut(&mut self, id: &str) -> Option<&mut Workflow> {
        self.workflows.iter_mut().find(|w| w.id == id)
    }

    /// Find a run in the history by id.
    pub fn run(&self, id: &str) -> Option<&WorkflowRun> {
        self.history.iter().find(|r| r.id == id)
    }

    /// Find a run in the history by id, mutable.
    pub fn run_mut(&mut self, id: &str) -> Option<&mut WorkflowRun> {
        self.history.iter_mut().find(|r| r.id == id)
    }

    /// The run still in flight, if any. One workflow run
    /// runs at a time, the original's execute mutex as a
    /// store rule.
    pub fn active_run(&self) -> Option<&WorkflowRun> {
        self.history.iter().find(|r| r.state == "running")
    }

    /// Record an act in the log.
    pub fn record(&mut self, workflow_id: &str, workflow_name: &str, action: &str, at_ms: i64) {
        self.events.push(WorkflowEvent {
            workflow_id: workflow_id.to_owned(),
            workflow_name: workflow_name.to_owned(),
            action: action.to_owned(),
            at_ms,
        });
    }
}
