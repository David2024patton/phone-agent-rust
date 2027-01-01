//! Subagents in the loop (KG19, extra 3).
//!
//! The original (agent/SubagentRuns.kt, tools/
//! SubagentTools.kt, tools/SubagentControlTools.kt):
//! the `task` tool delegates work to a nested agent with
//! its own context; the parent gets back only the final
//! answer. Runs are named, may run in the background, are
//! capped by a parallelism semaphore, and are steered
//! through `subagent_status`, `subagent_wait`, and
//! `subagent_stop`, all bound to the owning session so an
//! id from another chat never exposes or cancels a run.
//! Spawning itself is read-only; the subagent's own tool
//! calls use their own permission gates.
//!
//! Ours keeps that shape inside the transport-free loop:
//! this book owns the run records, the parallelism and
//! retention caps, the stop flags, and the report text.
//! The session turns a spawn into a `run_subagent`
//! action; the shell runs the delegate as its own agent
//! session and reports the outcome back. Two David laws
//! bind every spawn:
//!
//! - The approvals ladder and the BLOCKED floor govern
//!   the delegate exactly as they govern the parent: a
//!   delegate session is a full `AgentSession`, so its
//!   tool calls go through the same policy, tiers, and
//!   standing answers, and the floor is never waivable.
//!   Nothing in this module widens a permission.
//! - A delegate cannot spawn further subagents and
//!   cannot ask the user questions (the original's rule):
//!   a spawn asked for at depth is refused in plain
//!   words.
//!
//! `wait` here is a status read, not a block: the core
//! never sleeps (no clock, no timers anywhere in this
//! family). The shell may poll status; the report says
//! the real state either way. Diagnostics ride the
//! session trail and `agent_subagent_*` pulses, names
//! only, never prompt or output text.

use pa_config::Settings;
use serde::{Deserialize, Serialize};

/// How deep delegation may nest. One level: a subagent
/// runs no subagents of its own.
pub const MAX_DEPTH: u32 = 1;

/// A subagent run's state, the original's words.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SubagentStatus {
    /// Waiting for a parallelism slot.
    Queued,
    /// Working.
    Running,
    /// Finished with an answer.
    Completed,
    /// Finished with a failure.
    Failed,
    /// Stopped on request.
    Stopped,
    /// The process went away mid-run; a restart marks
    /// live runs this way, as the original does.
    Interrupted,
}

impl SubagentStatus {
    /// The wire word.
    pub fn as_str(&self) -> &'static str {
        match self {
            SubagentStatus::Queued => "queued",
            SubagentStatus::Running => "running",
            SubagentStatus::Completed => "completed",
            SubagentStatus::Failed => "failed",
            SubagentStatus::Stopped => "stopped",
            SubagentStatus::Interrupted => "interrupted",
        }
    }

    /// True while the run can still change state.
    pub fn active(&self) -> bool {
        matches!(self, SubagentStatus::Queued | SubagentStatus::Running)
    }
}

/// One subagent run record.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SubagentRun {
    /// The task call id; the handle every control names.
    pub id: String,
    /// A short recognizable name for the delegate.
    pub name: String,
    /// The delegated task text. The delegate does not
    /// share the parent conversation.
    pub prompt: String,
    /// True when the parent kept working and the result
    /// is delivered when it lands.
    pub background: bool,
    /// Where the run stands.
    pub status: SubagentStatus,
    /// Latest activity lines, newest last, bounded.
    pub steps: Vec<String>,
    /// A short visible update from the delegate.
    pub preview: String,
    /// The final answer or failure text.
    pub output: String,
    /// A stop was asked for and not yet settled.
    pub stop_requested: bool,
    /// A finished background result was delivered to the
    /// parent conversation.
    pub delivered: bool,
}

/// Activity lines kept per run.
pub const STEPS_KEPT: usize = 6;
/// Characters kept from one activity line.
pub const STEP_MAX_CHARS: usize = 240;
/// Characters kept from the visible preview.
pub const PREVIEW_MAX_CHARS: usize = 360;

impl SubagentRun {
    /// The report text the status and wait tools answer
    /// with, the original's `report()` shape and caps.
    pub fn report(&self, settings: &Settings) -> String {
        let mut out = format!("{} [{}]: {}", self.name, self.id, self.status.as_str());
        let task_cap = settings.loop_subagent_report_task_max_chars.max(1) as usize;
        out.push_str(&format!(
            "\nTask: {}",
            self.prompt.chars().take(task_cap).collect::<String>()
        ));
        if let Some(step) = self.steps.last() {
            out.push_str(&format!("\nLatest activity: {step}"));
        }
        if !self.output.is_empty() {
            let cap = settings.loop_subagent_output_max_chars.max(1) as usize;
            out.push_str(&format!(
                "\nResult:\n{}",
                self.output.chars().take(cap).collect::<String>()
            ));
        } else if !self.preview.is_empty() {
            out.push_str(&format!("\nVisible update: {}", self.preview));
        }
        out
    }
}

/// The book of subagent runs for one session.
#[derive(Debug, Default, Serialize, Deserialize)]
pub struct SubagentBook {
    runs: Vec<SubagentRun>,
}

impl SubagentBook {
    /// An empty book.
    pub fn new() -> SubagentBook {
        SubagentBook::default()
    }

    /// Runs currently holding or waiting for a slot.
    pub fn active_count(&self) -> usize {
        self.runs.iter().filter(|r| r.status.active()).count()
    }

    /// True when a new run may start now under the named
    /// parallelism cap.
    pub fn slot_free(&self, settings: &Settings) -> bool {
        let running = self
            .runs
            .iter()
            .filter(|r| r.status == SubagentStatus::Running)
            .count();
        running < settings.loop_subagent_parallelism.max(1) as usize
    }

    /// Register a spawn. Refuses, in plain words, when
    /// the family is switched off, when the spawn comes
    /// from inside a subagent (depth), when the id is
    /// already taken, or when the task text is empty. A
    /// run starts `Running` when a slot is free, else
    /// `Queued`. Finished runs past the retention cap are
    /// pruned oldest first; live runs are never pruned.
    pub fn spawn(
        &mut self,
        id: &str,
        name: &str,
        prompt: &str,
        background: bool,
        depth: u32,
        settings: &Settings,
    ) -> Result<SubagentRun, String> {
        if !settings.loop_subagents_enabled {
            return Err(
                "Subagents are switched off (loop_subagents_enabled is false), so this task cannot be delegated."
                    .to_owned(),
            );
        }
        if depth >= MAX_DEPTH {
            return Err(
                "A subagent cannot spawn further subagents. Do the work directly, or report back to the main agent."
                    .to_owned(),
            );
        }
        if prompt.trim().is_empty() {
            return Err("A delegated task needs its task text in `prompt`.".to_owned());
        }
        if self.runs.iter().any(|r| r.id == id) {
            return Err(format!(
                "A subagent with task_id {id} already exists in this chat."
            ));
        }
        let status = if self.slot_free(settings) {
            SubagentStatus::Running
        } else {
            SubagentStatus::Queued
        };
        let run = SubagentRun {
            id: id.to_owned(),
            name: if name.trim().is_empty() {
                "Subagent".to_owned()
            } else {
                name.trim().to_owned()
            },
            prompt: prompt.to_owned(),
            background,
            status,
            steps: Vec::new(),
            preview: String::new(),
            output: String::new(),
            stop_requested: false,
            delivered: false,
        };
        self.runs.push(run.clone());
        self.prune(settings);
        Ok(run)
    }

    /// Drop finished runs past the retention cap, oldest
    /// first. Live runs always stay. The cap is clamped to
    /// at least one finished run: callers read a run back
    /// right after `finish` (which prunes), and a zero cap
    /// would drop the just-finished run out from under them.
    fn prune(&mut self, settings: &Settings) {
        let keep = (settings.loop_subagent_keep_finished as usize).max(1);
        loop {
            let finished = self.runs.iter().filter(|r| !r.status.active()).count();
            if finished <= keep {
                return;
            }
            if let Some(at) = self.runs.iter().position(|r| !r.status.active()) {
                self.runs.remove(at);
            } else {
                return;
            }
        }
    }

    /// One run by id.
    pub fn get(&self, id: &str) -> Option<&SubagentRun> {
        self.runs.iter().find(|r| r.id == id)
    }

    /// Every run, oldest first.
    pub fn list(&self) -> &[SubagentRun] {
        &self.runs
    }

    /// Record one activity line for a run (bounded).
    pub fn record_step(&mut self, id: &str, line: &str) {
        if let Some(run) = self.runs.iter_mut().find(|r| r.id == id) {
            run.steps.push(line.chars().take(STEP_MAX_CHARS).collect());
            while run.steps.len() > STEPS_KEPT {
                run.steps.remove(0);
            }
        }
    }

    /// Record the visible preview for a run (bounded).
    pub fn record_preview(&mut self, id: &str, text: &str) {
        if let Some(run) = self.runs.iter_mut().find(|r| r.id == id) {
            let kept: String = text.chars().rev().take(PREVIEW_MAX_CHARS).collect();
            run.preview = kept.chars().rev().collect();
        }
    }

    /// Promote the oldest queued run when a slot frees;
    /// returns its id.
    pub fn promote_next(&mut self, settings: &Settings) -> Option<String> {
        if !self.slot_free(settings) {
            return None;
        }
        let run = self
            .runs
            .iter_mut()
            .find(|r| r.status == SubagentStatus::Queued && !r.stop_requested)?;
        run.status = SubagentStatus::Running;
        Some(run.id.clone())
    }

    /// Settle a run with its outcome. A stop already
    /// asked for wins over the outcome's own word.
    pub fn finish(&mut self, id: &str, ok: bool, output: &str, settings: &Settings) {
        if let Some(run) = self.runs.iter_mut().find(|r| r.id == id) {
            run.status = if run.stop_requested {
                SubagentStatus::Stopped
            } else if ok {
                SubagentStatus::Completed
            } else {
                SubagentStatus::Failed
            };
            let cap = settings.loop_subagent_output_max_chars.max(1) as usize;
            run.output = output.chars().take(cap).collect();
        }
        self.prune(settings);
    }

    /// Ask one run to stop. Returns false when no live
    /// run carries the id.
    pub fn stop(&mut self, id: &str) -> bool {
        match self
            .runs
            .iter_mut()
            .find(|r| r.id == id && r.status.active())
        {
            Some(run) => {
                run.stop_requested = true;
                true
            }
            None => false,
        }
    }

    /// Finished background results not yet delivered to
    /// the parent conversation.
    pub fn pending_delivery(&self) -> Vec<&SubagentRun> {
        self.runs
            .iter()
            .filter(|r| r.background && !r.status.active() && !r.delivered)
            .collect()
    }

    /// Mark one background result delivered.
    pub fn acknowledge(&mut self, id: &str) {
        if let Some(run) = self.runs.iter_mut().find(|r| r.id == id) {
            run.delivered = true;
        }
    }

    /// Mark every live run interrupted (the process went
    /// away), the original's restart rule.
    pub fn interrupt_all(&mut self) {
        for run in self.runs.iter_mut() {
            if run.status.active() {
                run.status = SubagentStatus::Interrupted;
                run.output = "Interrupted when the app process stopped. Start a new task to retry."
                    .to_owned();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settings() -> Settings {
        Settings::default()
    }

    #[test]
    fn spawn_runs_then_queues_at_the_cap() {
        let mut book = SubagentBook::new();
        let a = book
            .spawn("t1", "A", "do a", false, 0, &settings())
            .unwrap();
        let b = book.spawn("t2", "B", "do b", true, 0, &settings()).unwrap();
        let c = book.spawn("t3", "C", "do c", true, 0, &settings()).unwrap();
        assert_eq!(a.status, SubagentStatus::Running);
        assert_eq!(b.status, SubagentStatus::Running);
        assert_eq!(c.status, SubagentStatus::Queued);
        book.finish("t1", true, "answer a", &settings());
        assert_eq!(book.promote_next(&settings()), Some("t3".to_owned()));
        assert_eq!(book.get("t3").unwrap().status, SubagentStatus::Running);
    }

    #[test]
    fn a_zero_retention_cap_never_drops_the_just_finished_run() {
        let mut book = SubagentBook::new();
        let mut zero = settings();
        zero.loop_subagent_keep_finished = 0;
        book.spawn("t1", "A", "do a", false, 0, &zero).unwrap();
        book.spawn("t2", "B", "do b", true, 0, &zero).unwrap();
        book.finish("t1", true, "answer a", &zero);
        // finish() prunes; the clamp keeps the finished run
        // readable right after, which the agent loop relies on.
        assert!(book.get("t1").is_some());
        assert_eq!(book.get("t1").unwrap().status, SubagentStatus::Completed);
    }

    #[test]
    fn spawn_refusals_are_plain() {
        let mut book = SubagentBook::new();
        assert!(book.spawn("t1", "A", "x", false, 1, &settings()).is_err());
        assert!(book.spawn("t1", "A", "  ", false, 0, &settings()).is_err());
        book.spawn("t1", "A", "x", false, 0, &settings()).unwrap();
        assert!(book.spawn("t1", "A", "x", false, 0, &settings()).is_err());
        let mut off = settings();
        off.loop_subagents_enabled = false;
        assert!(book.spawn("t2", "A", "x", false, 0, &off).is_err());
    }

    #[test]
    fn stop_wins_over_the_outcome_word() {
        let mut book = SubagentBook::new();
        book.spawn("t1", "A", "x", false, 0, &settings()).unwrap();
        assert!(book.stop("t1"));
        book.finish("t1", true, "done anyway", &settings());
        assert_eq!(book.get("t1").unwrap().status, SubagentStatus::Stopped);
        assert!(!book.stop("t1"));
        assert!(!book.stop("nope"));
    }

    #[test]
    fn report_and_delivery_flow() {
        let mut book = SubagentBook::new();
        book.spawn("t1", "Scout", "find the config", true, 0, &settings())
            .unwrap();
        book.record_step("t1", "reading files");
        book.finish("t1", true, "it lives in settings", &settings());
        let report = book.get("t1").unwrap().report(&settings());
        assert!(report.contains("Scout [t1]: completed"));
        assert!(report.contains("it lives in settings"));
        assert_eq!(book.pending_delivery().len(), 1);
        book.acknowledge("t1");
        assert!(book.pending_delivery().is_empty());
    }

    #[test]
    fn interrupt_marks_live_runs() {
        let mut book = SubagentBook::new();
        book.spawn("t1", "A", "x", false, 0, &settings()).unwrap();
        book.interrupt_all();
        assert_eq!(book.get("t1").unwrap().status, SubagentStatus::Interrupted);
    }
}
