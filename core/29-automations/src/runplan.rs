//! The workflow run state machine. A workflow run is a
//! sequence of ordinary agent runs, one per step: this
//! module owns the run record (which step is current,
//! what each step did) and the step prompts, and it
//! never starts a run itself. The shell opens each step
//! through the same MainActivity path a typed Code
//! message takes, so every step run goes through the
//! active Pro and the approvals ladder exactly like a
//! live run, and the step's outcome is read back from
//! the ordinary run record.
//!
//! The rules this module keeps:
//!
//! - One workflow run at a time in the whole store, the
//!   original's execute mutex as a store rule. A start
//!   asked for while a run is in flight is refused in
//!   plain words, and a scheduled start that is refused
//!   is recorded as a blocked run, never dropped.
//! - A check step retries the way the original's
//!   verification loop does: a failed check with
//!   attempts left runs the step again, and the retry
//!   prompt carries the failure as feedback.
//! - A step that fails (and is not a check with
//!   attempts left) ends the run as finished with a
//!   failed step; the steps after it are marked skipped,
//!   never silently left pending.
//! - A run that cannot start at all is recorded blocked
//!   with its reason in the history, so the surface
//!   always has an outcome to show.

use crate::model::{AutomationStore, Step, StepRun, Workflow, WorkflowRun};

/// What the shell does after a step outcome lands.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StepAdvance {
    /// Launch the next step with this prompt.
    NextStep {
        /// The step index to launch.
        index: usize,
        /// The run prompt for the step.
        prompt: String,
    },
    /// Relaunch the same step with this prompt (a check
    /// retry carrying the failure as feedback).
    RetryStep {
        /// The step index to relaunch.
        index: usize,
        /// The run prompt for the retry.
        prompt: String,
    },
    /// The step's run is waiting on the approvals ladder;
    /// the run stays open and the outcome lands later.
    WaitingApproval,
    /// The run settled; carries its outcome words.
    RunSettled {
        /// The run outcome in plain words.
        outcome: String,
    },
}

/// Start a run of a workflow. The run record is written
/// before any step launches, the original's rule that a
/// persisted run exists before any agent call. Refuses
/// in plain words when the workflow is gone, has no
/// steps, is paused (scheduled starts only; a manual run
/// of a paused workflow is the user's own act and is
/// allowed), or another run is already in flight.
/// `attempts_cap` is the named 01-config ceiling a check
/// step's max attempts is coerced to.
pub fn begin_run(
    store: &mut AutomationStore,
    workflow_id: &str,
    origin: &str,
    due_ms: i64,
    late: bool,
    now_ms: i64,
    history_max: usize,
) -> Result<WorkflowRun, String> {
    let Some(workflow) = store.workflow(workflow_id).cloned() else {
        return Err("That workflow is no longer on the list.".to_owned());
    };
    if workflow.steps.is_empty() {
        return Err("That workflow has no steps to run.".to_owned());
    }
    if origin == "scheduled" && !workflow.enabled {
        return Err("That workflow is paused, so its schedule does not start it.".to_owned());
    }
    if store.active_run().is_some() {
        return Err("Another workflow run is still going. Wait for it to finish first.".to_owned());
    }
    let run = WorkflowRun {
        id: format!("wfr-{now_ms}-{}", store.history.len() + store.events.len()),
        workflow_id: workflow.id.clone(),
        workflow_name: workflow.name.clone(),
        origin: origin.to_owned(),
        due_ms,
        late,
        started_ms: now_ms,
        finished_ms: 0,
        state: "running".to_owned(),
        blocked_reason: String::new(),
        steps: workflow
            .steps
            .iter()
            .enumerate()
            .map(|(index, step)| StepRun {
                index,
                kind: step.kind_word().to_owned(),
                label: step.label(),
                state: if index == 0 {
                    "running".to_owned()
                } else {
                    "pending".to_owned()
                },
                thread_id: String::new(),
                run_record_id: String::new(),
                attempts: 1,
                outcome: String::new(),
            })
            .collect(),
    };
    if origin == "scheduled" {
        if let Some(w) = store.workflow_mut(workflow_id) {
            w.last_covered_ms = Some(due_ms);
        }
    }
    if let Some(w) = store.workflow_mut(workflow_id) {
        w.last_run = Some(crate::model::LastRunSummary {
            run_id: run.id.clone(),
            started_ms: now_ms,
            origin: origin.to_owned(),
            outcome: "Running".to_owned(),
        });
    }
    store.record(workflow_id, &workflow.name, "run_started", now_ms);
    store.history.insert(0, run.clone());
    trim_history(store, history_max);
    Ok(run)
}

/// Record a start that could not happen as a blocked
/// run in the history, with the reason. This is how a
/// refused or impossible start says so in its outcome
/// instead of vanishing.
pub fn record_blocked_start(
    store: &mut AutomationStore,
    workflow: &Workflow,
    origin: &str,
    due_ms: i64,
    reason: &str,
    now_ms: i64,
    history_max: usize,
) {
    let run = WorkflowRun {
        id: format!("wfr-{now_ms}-{}", store.history.len() + store.events.len()),
        workflow_id: workflow.id.clone(),
        workflow_name: workflow.name.clone(),
        origin: origin.to_owned(),
        due_ms,
        late: false,
        started_ms: now_ms,
        finished_ms: now_ms,
        state: "blocked".to_owned(),
        blocked_reason: reason.to_owned(),
        steps: workflow
            .steps
            .iter()
            .enumerate()
            .map(|(index, step)| StepRun {
                index,
                kind: step.kind_word().to_owned(),
                label: step.label(),
                state: "skipped".to_owned(),
                thread_id: String::new(),
                run_record_id: String::new(),
                attempts: 1,
                outcome: String::new(),
            })
            .collect(),
    };
    if origin == "scheduled" && due_ms > 0 {
        if let Some(w) = store.workflow_mut(&workflow.id) {
            w.last_covered_ms = Some(due_ms);
        }
    }
    if let Some(w) = store.workflow_mut(&workflow.id) {
        w.last_run = Some(crate::model::LastRunSummary {
            run_id: run.id.clone(),
            started_ms: now_ms,
            origin: origin.to_owned(),
            outcome: "Blocked".to_owned(),
        });
    }
    store.record(&workflow.id, &workflow.name, "run_blocked", now_ms);
    store.history.insert(0, run);
    trim_history(store, history_max);
}

/// Keep the history at the named cap, dropping the
/// oldest settled runs. A running run is never dropped.
pub fn trim_history(store: &mut AutomationStore, history_max: usize) {
    if history_max == 0 {
        return;
    }
    while store.history.len() > history_max {
        let Some(pos) = store.history.iter().rposition(|r| r.state != "running") else {
            break;
        };
        store.history.remove(pos);
    }
}

/// The run prompt for the run's current step, or None
/// when the run has no step waiting to launch. The
/// prompt names the workflow and the step's place in
/// it, so the step's own run record reads as part of
/// the workflow run. A check retry's prompt carries
/// the previous attempt's outcome as feedback, the
/// original's verification loop shape.
pub fn current_step_prompt(workflow: &Workflow, run: &WorkflowRun) -> Option<String> {
    let index = run.current_step()?;
    let step = workflow.steps.get(index)?;
    let total = workflow.steps.len();
    let head = format!(
        "Scheduled workflow \"{}\", step {} of {}.",
        workflow.name,
        index + 1,
        total
    );
    let body = match step {
        Step::Prompt { text } => text.clone(),
        Step::Playbook { name, source } => format!(
            "Run the playbook named \"{name}\" (source: {source}) now, following its \
             procedure exactly. Report what you did and what you found, plainly."
        ),
        Step::Check { command, .. } => {
            let mut out = format!(
                "Verification step. Run this command and report whether it passes: {command}"
            );
            if let Some(step_run) = run.steps.get(index) {
                if step_run.attempts > 1 && !step_run.outcome.is_empty() {
                    out.push_str(&format!(
                        " The previous attempt did not pass: {}. Use that result, fix \
                         what it names if the fix is part of this workflow, and check again.",
                        step_run.outcome
                    ));
                }
            }
            out
        }
    };
    Some(format!("{head}\n\n{body}"))
}

/// Link the current step to the thread and run record
/// its agent run produced.
pub fn record_step_link(
    store: &mut AutomationStore,
    run_id: &str,
    thread_id: &str,
    run_record_id: &str,
) -> bool {
    let Some(run) = store.run_mut(run_id) else {
        return false;
    };
    let Some(index) = run.current_step() else {
        return false;
    };
    let step = &mut run.steps[index];
    step.thread_id = thread_id.to_owned();
    step.run_record_id = run_record_id.to_owned();
    true
}

/// Record the current step's outcome, read by the shell
/// from the step's ordinary run record, and advance the
/// run. `outcome` is one of the plain outcome words:
/// "Finished", "Failed", "Stopped", "Blocked", or
/// "Waiting for approval". `detail` carries the reason
/// for a Blocked outcome. Returns what the shell does
/// next. A call for a run that is not in flight, or with
/// no step current, settles nothing and answers
/// RunSettled with the run's words.
pub fn record_step_outcome(
    store: &mut AutomationStore,
    workflow: &Workflow,
    run_id: &str,
    outcome: &str,
    detail: &str,
    now_ms: i64,
    attempts_cap: u32,
) -> StepAdvance {
    let Some(run) = store.run_mut(run_id) else {
        return StepAdvance::RunSettled {
            outcome: "Blocked".to_owned(),
        };
    };
    if run.state != "running" {
        return StepAdvance::RunSettled {
            outcome: run.outcome_words(),
        };
    }
    let Some(index) = run.current_step() else {
        return StepAdvance::RunSettled {
            outcome: run.outcome_words(),
        };
    };
    if outcome == "Waiting for approval" {
        run.steps[index].state = "waiting_approval".to_owned();
        run.steps[index].outcome = "Waiting for approval".to_owned();
        return StepAdvance::WaitingApproval;
    }
    // A step that waited for approval and then settled
    // arrives here with its state still waiting_approval;
    // current_step only finds "running" steps, so treat
    // that state as current too.
    match outcome {
        "Finished" => {
            run.steps[index].state = "finished".to_owned();
            run.steps[index].outcome = "Finished".to_owned();
            advance_or_settle(store, workflow, run_id, now_ms)
        }
        "Failed" => {
            let is_check = run.steps[index].kind == "check";
            let max_attempts = match workflow.steps.get(index) {
                Some(Step::Check { max_attempts, .. }) => {
                    (*max_attempts).clamp(1, attempts_cap.max(1))
                }
                _ => 1,
            };
            if is_check && run.steps[index].attempts < max_attempts {
                run.steps[index].attempts += 1;
                run.steps[index].outcome = if detail.is_empty() {
                    "The check did not pass.".to_owned()
                } else {
                    detail.to_owned()
                };
                let run_ref = store.run(run_id).cloned();
                return match run_ref {
                    Some(r) => match current_step_prompt(workflow, &r) {
                        Some(prompt) => StepAdvance::RetryStep { index, prompt },
                        None => StepAdvance::RunSettled {
                            outcome: "Blocked".to_owned(),
                        },
                    },
                    None => StepAdvance::RunSettled {
                        outcome: "Blocked".to_owned(),
                    },
                };
            }
            run.steps[index].state = "failed".to_owned();
            run.steps[index].outcome = "Failed".to_owned();
            settle(store, run_id, "finished_with_failure", now_ms)
        }
        "Stopped" => {
            run.steps[index].state = "blocked".to_owned();
            run.steps[index].outcome = "Stopped".to_owned();
            settle(store, run_id, "stopped", now_ms)
        }
        _ => {
            // "Blocked", and any word this module does not
            // know, ends the run as blocked with the
            // reason kept. A run is never left hanging on
            // an outcome nobody recorded.
            run.steps[index].state = "blocked".to_owned();
            run.steps[index].outcome = "Blocked".to_owned();
            let reason = if detail.is_empty() {
                "The step's run could not start or was refused.".to_owned()
            } else {
                detail.to_owned()
            };
            settle_blocked(store, run_id, &reason, now_ms)
        }
    }
}

/// Move to the next pending step, or settle the run as
/// finished when none is left.
fn advance_or_settle(
    store: &mut AutomationStore,
    workflow: &Workflow,
    run_id: &str,
    now_ms: i64,
) -> StepAdvance {
    let next = {
        let Some(run) = store.run_mut(run_id) else {
            return StepAdvance::RunSettled {
                outcome: "Blocked".to_owned(),
            };
        };
        let next = run.steps.iter().position(|s| s.state == "pending");
        if let Some(n) = next {
            run.steps[n].state = "running".to_owned();
        }
        next
    };
    match next {
        Some(index) => {
            let run_ref = store.run(run_id).cloned();
            match run_ref {
                Some(r) => match current_step_prompt(workflow, &r) {
                    Some(prompt) => StepAdvance::NextStep { index, prompt },
                    None => StepAdvance::RunSettled {
                        outcome: "Blocked".to_owned(),
                    },
                },
                None => StepAdvance::RunSettled {
                    outcome: "Blocked".to_owned(),
                },
            }
        }
        None => settle(store, run_id, "finished", now_ms),
    }
}

/// Settle a run: mark the remaining pending steps
/// skipped, stamp the finish, and refresh the
/// workflow's last run summary.
fn settle(store: &mut AutomationStore, run_id: &str, state: &str, now_ms: i64) -> StepAdvance {
    let Some(run) = store.run_mut(run_id) else {
        return StepAdvance::RunSettled {
            outcome: "Blocked".to_owned(),
        };
    };
    for step in run.steps.iter_mut() {
        if step.state == "pending" {
            step.state = "skipped".to_owned();
        }
    }
    run.state = state.to_owned();
    run.finished_ms = now_ms;
    let outcome = run.outcome_words();
    let workflow_id = run.workflow_id.clone();
    let summary = crate::model::LastRunSummary {
        run_id: run.id.clone(),
        started_ms: run.started_ms,
        origin: run.origin.clone(),
        outcome: outcome.clone(),
    };
    if let Some(w) = store.workflow_mut(&workflow_id) {
        w.last_run = Some(summary);
    }
    StepAdvance::RunSettled { outcome }
}

/// Settle a run as blocked, keeping the reason on the
/// run record.
fn settle_blocked(
    store: &mut AutomationStore,
    run_id: &str,
    reason: &str,
    now_ms: i64,
) -> StepAdvance {
    if let Some(run) = store.run_mut(run_id) {
        run.blocked_reason = reason.to_owned();
    }
    settle(store, run_id, "blocked", now_ms)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{AutoSchedule, Step};

    fn workflow() -> Workflow {
        Workflow {
            id: "wf-1".to_owned(),
            name: "Morning pass".to_owned(),
            steps: vec![
                Step::Prompt {
                    text: "Check the inbox".to_owned(),
                },
                Step::Playbook {
                    name: "week-check".to_owned(),
                    source: "user".to_owned(),
                },
                Step::Check {
                    command: "test -f /tmp/ok".to_owned(),
                    max_attempts: 2,
                },
            ],
            schedule: AutoSchedule::Manual,
            enabled: true,
            created_ms: 1000,
            armed_from_ms: 1000,
            last_covered_ms: None,
            last_run: None,
        }
    }

    fn store_with_run() -> (AutomationStore, Workflow, String) {
        let wf = workflow();
        let mut store = AutomationStore::default();
        store.workflows.push(wf.clone());
        let run = begin_run(&mut store, "wf-1", "manual", 0, false, 2000, 200).expect("begin");
        (store, wf, run.id)
    }

    #[test]
    fn run_walks_steps_in_order() {
        let (mut store, wf, run_id) = store_with_run();
        let run = store.run(&run_id).expect("run").clone();
        let prompt = current_step_prompt(&wf, &run).expect("prompt");
        assert!(prompt.contains("step 1 of 3"), "{prompt}");
        assert!(prompt.contains("Check the inbox"), "{prompt}");
        let adv = record_step_outcome(&mut store, &wf, &run_id, "Finished", "", 3000, 20);
        match adv {
            StepAdvance::NextStep { index, prompt } => {
                assert_eq!(index, 1);
                assert!(prompt.contains("week-check"), "{prompt}");
            }
            other => panic!("expected next step, got {other:?}"),
        }
        let adv = record_step_outcome(&mut store, &wf, &run_id, "Finished", "", 4000, 20);
        assert!(matches!(adv, StepAdvance::NextStep { index: 2, .. }));
        let adv = record_step_outcome(&mut store, &wf, &run_id, "Finished", "", 5000, 20);
        assert_eq!(
            adv,
            StepAdvance::RunSettled {
                outcome: "Finished".to_owned()
            }
        );
        let run = store.run(&run_id).expect("run");
        assert_eq!(run.state, "finished");
        assert!(run.steps.iter().all(|s| s.state == "finished"));
        assert_eq!(
            store
                .workflow("wf-1")
                .expect("wf")
                .last_run
                .as_ref()
                .expect("summary")
                .outcome,
            "Finished"
        );
    }

    #[test]
    fn one_run_at_a_time() {
        let (mut store, _wf, _run_id) = store_with_run();
        let again = begin_run(&mut store, "wf-1", "manual", 0, false, 3000, 200);
        assert!(again.is_err());
    }

    #[test]
    fn check_step_retries_then_settles_failed() {
        let (mut store, wf, run_id) = store_with_run();
        record_step_outcome(&mut store, &wf, &run_id, "Finished", "", 3000, 20);
        record_step_outcome(&mut store, &wf, &run_id, "Finished", "", 4000, 20);
        let adv = record_step_outcome(
            &mut store,
            &wf,
            &run_id,
            "Failed",
            "the file is missing",
            5000,
            20,
        );
        match adv {
            StepAdvance::RetryStep { index, prompt } => {
                assert_eq!(index, 2);
                assert!(prompt.contains("the file is missing"), "{prompt}");
            }
            other => panic!("expected retry, got {other:?}"),
        }
        let adv = record_step_outcome(&mut store, &wf, &run_id, "Failed", "", 6000, 20);
        assert_eq!(
            adv,
            StepAdvance::RunSettled {
                outcome: "Finished with a failed step".to_owned()
            }
        );
        let run = store.run(&run_id).expect("run");
        assert_eq!(run.steps[2].attempts, 2);
        assert_eq!(run.steps[2].state, "failed");
    }

    #[test]
    fn failed_step_skips_the_rest() {
        let (mut store, wf, run_id) = store_with_run();
        let adv = record_step_outcome(&mut store, &wf, &run_id, "Failed", "", 3000, 20);
        assert!(matches!(adv, StepAdvance::RunSettled { .. }));
        let run = store.run(&run_id).expect("run");
        assert_eq!(run.steps[0].state, "failed");
        assert_eq!(run.steps[1].state, "skipped");
        assert_eq!(run.steps[2].state, "skipped");
    }

    #[test]
    fn waiting_for_approval_holds_the_run_open() {
        let (mut store, wf, run_id) = store_with_run();
        let adv = record_step_outcome(
            &mut store,
            &wf,
            &run_id,
            "Waiting for approval",
            "",
            3000,
            20,
        );
        assert_eq!(adv, StepAdvance::WaitingApproval);
        let run = store.run(&run_id).expect("run");
        assert_eq!(run.state, "running");
        assert_eq!(run.steps[0].state, "waiting_approval");
    }

    #[test]
    fn blocked_start_is_recorded_not_dropped() {
        let wf = workflow();
        let mut store = AutomationStore::default();
        store.workflows.push(wf.clone());
        record_blocked_start(
            &mut store,
            &wf,
            "scheduled",
            9000,
            "No model is picked.",
            9500,
            200,
        );
        let run = &store.history[0];
        assert_eq!(run.state, "blocked");
        assert_eq!(run.blocked_reason, "No model is picked.");
        assert!(run.steps.iter().all(|s| s.state == "skipped"));
        assert_eq!(
            store.workflow("wf-1").expect("wf").last_covered_ms,
            Some(9000)
        );
    }
}
