//! Module 29-automations: scheduled automations as
//! saved workflows (parity KG35). A workflow is a name,
//! an ordered list of steps, and one schedule
//! attachment, stored in this module's one store. The
//! shape ports the original's automations (AutomationTask,
//! AutomationManager, AutomationRepository; repowiki 62)
//! one for one where it fits, widened from a single
//! prompt body to a step list.
//!
//! The rules this module keeps:
//!
//! - One scheduler. A workflow's schedule attachment is
//!   data in the standing jobs shape (Daily and Weekly
//!   serialize byte-identically to core/29-standing-jobs
//!   Schedule), the due rule is the standing jobs due
//!   rule, and the due check cadence is the standing
//!   jobs check interval setting. At the 0.36.53 landing
//!   join the finisher runs both stores' due checks from
//!   the same Home resume hook; this module builds no
//!   second scheduler, no timer, and no background
//!   service. Schedules decide when a run starts, never
//!   when it is killed: no run here has a time limit.
//! - One run path. A workflow run is a sequence of
//!   ordinary agent runs, one Code thread per step,
//!   opened by the shell through the same MainActivity
//!   path a typed message takes. This module starts no
//!   run itself; it owns the workflow store, the run
//!   records, and the step prompts.
//! - A workflow never widens authority. This module
//!   holds no approval state at all. A step that acts in
//!   the world rides the same approvals ladder as a live
//!   run because it IS a live run; a step whose run waits
//!   for approval shows "Waiting for approval" as its
//!   outcome, and a run that cannot start or is refused
//!   is recorded blocked with its reason, never silent.
//! - Pause, resume, and delete are the user's own acts
//!   on his own workflows: no approval, and each one is
//!   recorded in the store's act log.
//! - Every global value (the workflow cap, the step cap,
//!   the name and step text caps, the check attempts
//!   ceiling, the history cap) is a named setting in
//!   core/01-config, passed in by the caller; per-workflow
//!   values are record fields in the store.
//!
//! Diagnostics: every refusal and decision in this
//! module carries a plain words reason the caller writes
//! to the diagnostic log, and the caller pulses the
//! event names from [`events`] to the Beacon collector
//! (pulse.itak.live/pulse) with counts only, never
//! workflow names, step text, or any chat content.
//!
//! File map, one job per file:
//!
//! - `model` holds the data shapes: the workflow, the
//!   steps, the schedule attachment, the run records,
//!   and the act log.
//! - `timecalc` holds the calendar math in local time.
//! - `store` holds the JSON store file: load, save, and
//!   the drop-with-a-note rules.
//! - `schedule` holds the schedule words, the due rule,
//!   and the next-due reads.
//! - `runplan` holds the run state machine: starting a
//!   run, the step prompts, and recording step outcomes
//!   with the check step's retry loop.

pub mod model;
pub mod runplan;
pub mod schedule;
pub mod store;
pub mod timecalc;

use serde_json::{json, Value};

pub use model::{
    AutoSchedule, AutomationStore, LastRunSummary, Step, StepRun, Workflow, WorkflowEvent,
    WorkflowRun,
};
pub use runplan::{
    begin_run, current_step_prompt, record_blocked_start, record_step_link, record_step_outcome,
    StepAdvance,
};
pub use schedule::{due_at, next_due_words, schedule_words};
pub use store::{load, save, LoadedAutomations};

/// Telemetry event names for this module. Pulses carry
/// the event name and counts only, never workflow names,
/// step text, or chat content.
pub mod events {
    /// A workflow was created.
    pub const WORKFLOW_CREATED: &str = "automation_workflow_created";
    /// A workflow was edited.
    pub const WORKFLOW_EDITED: &str = "automation_workflow_edited";
    /// A workflow was deleted.
    pub const WORKFLOW_DELETED: &str = "automation_workflow_deleted";
    /// A workflow was paused.
    pub const WORKFLOW_PAUSED: &str = "automation_workflow_paused";
    /// A workflow was resumed.
    pub const WORKFLOW_RESUMED: &str = "automation_workflow_resumed";
    /// A workflow run started, by hand or by schedule.
    pub const RUN_STARTED: &str = "automation_run_started";
    /// A workflow run settled finished.
    pub const RUN_FINISHED: &str = "automation_run_finished";
    /// A workflow run settled blocked.
    pub const RUN_BLOCKED: &str = "automation_run_blocked";
    /// A creation, edit, or start was refused; the
    /// reason goes to the diagnostic log in plain words.
    pub const WORKFLOW_REFUSED: &str = "automation_workflow_refused";
}

/// The named caps the caller reads from core/01-config
/// and passes in, so no limit lives as a literal here.
#[derive(Clone, Copy, Debug)]
pub struct Caps {
    /// automations_max_workflows.
    pub max_workflows: usize,
    /// automations_max_steps.
    pub max_steps: usize,
    /// automations_name_max_chars.
    pub name_max_chars: usize,
    /// automations_step_text_max_chars.
    pub step_text_max_chars: usize,
}

/// Validate a workflow's parts the way the original's
/// save validates a task, in plain words: a blank title
/// or prompt is refused, an out-of-range time is
/// refused, a weekly schedule with no days is refused,
/// and an enabled once workflow whose time has passed
/// is refused. Weekly days are normalized (sorted,
/// deduped) by the caller-visible copy returned here.
pub fn validate(
    name: &str,
    steps: &[Step],
    schedule: &AutoSchedule,
    enabled: bool,
    now_ms: i64,
    caps: &Caps,
) -> Result<Vec<Step>, String> {
    if name.trim().is_empty() {
        return Err("The workflow needs a name.".to_owned());
    }
    if name.chars().count() > caps.name_max_chars {
        return Err(format!(
            "The workflow name is too long. Keep it to {} characters.",
            caps.name_max_chars
        ));
    }
    if steps.is_empty() {
        return Err("The workflow needs at least one step.".to_owned());
    }
    if steps.len() > caps.max_steps {
        return Err(format!(
            "A workflow can hold {} steps at most. This one has {}.",
            caps.max_steps,
            steps.len()
        ));
    }
    let mut out = Vec::with_capacity(steps.len());
    for step in steps {
        match step {
            Step::Prompt { text } => {
                if text.trim().is_empty() {
                    return Err("A prompt step needs its prompt.".to_owned());
                }
                if text.chars().count() > caps.step_text_max_chars {
                    return Err(format!(
                        "A prompt step is too long. Keep it to {} characters.",
                        caps.step_text_max_chars
                    ));
                }
            }
            Step::Playbook { name, .. } => {
                if name.trim().is_empty() {
                    return Err("A playbook step needs a playbook name.".to_owned());
                }
            }
            Step::Check {
                command,
                max_attempts,
            } => {
                if command.trim().is_empty() {
                    return Err("A check step needs its command.".to_owned());
                }
                if command.chars().count() > caps.step_text_max_chars {
                    return Err(format!(
                        "A check command is too long. Keep it to {} characters.",
                        caps.step_text_max_chars
                    ));
                }
                if *max_attempts == 0 {
                    return Err("A check step needs at least one attempt.".to_owned());
                }
            }
        }
        out.push(step.clone());
    }
    match schedule {
        AutoSchedule::Daily { minute_of_day } | AutoSchedule::Weekly { minute_of_day, .. }
            if *minute_of_day > 1439 =>
        {
            return Err("The schedule time is out of range.".to_owned());
        }
        _ => {}
    }
    if let AutoSchedule::Weekly { days, .. } = schedule {
        if days.is_empty() {
            return Err("A weekly workflow needs at least one day.".to_owned());
        }
        if days.iter().any(|d| *d > 6) {
            return Err("A weekly workflow names a day out of range.".to_owned());
        }
    }
    if let AutoSchedule::Once { at_ms } = schedule {
        if enabled && *at_ms <= now_ms {
            return Err(
                "A once workflow needs a time in the future. Pick a later time.".to_owned(),
            );
        }
    }
    Ok(out)
}

/// Normalize a schedule for storage: weekly days sorted
/// and deduped.
fn normalized(schedule: &AutoSchedule) -> AutoSchedule {
    match schedule {
        AutoSchedule::Weekly {
            minute_of_day,
            days,
        } => {
            let mut days = days.clone();
            days.sort_unstable();
            days.dedup();
            AutoSchedule::Weekly {
                minute_of_day: *minute_of_day,
                days,
            }
        }
        other => other.clone(),
    }
}

/// Create a workflow in the store, recording the
/// creation. The id is built from the creation instant
/// and the store size, so ids stay unique without a
/// random source.
pub fn create_workflow(
    store: &mut AutomationStore,
    name: String,
    steps: Vec<Step>,
    schedule: AutoSchedule,
    now_ms: i64,
    caps: &Caps,
) -> Result<Workflow, String> {
    let steps = validate(&name, &steps, &schedule, true, now_ms, caps)?;
    if store.workflows.len() >= caps.max_workflows {
        return Err(format!(
            "The workflows list is full at {} workflows. Delete one before adding another.",
            caps.max_workflows
        ));
    }
    let workflow = Workflow {
        id: format!("wf-{now_ms}-{}", store.workflows.len() + store.events.len()),
        name,
        steps,
        schedule: normalized(&schedule),
        enabled: true,
        created_ms: now_ms,
        armed_from_ms: now_ms,
        last_covered_ms: None,
        last_run: None,
    };
    store.record(&workflow.id, &workflow.name, "created", now_ms);
    store.workflows.push(workflow.clone());
    Ok(workflow)
}

/// Replace a workflow's name, steps, and schedule,
/// recording the edit. Refused while that workflow's
/// run is in flight: the original refuses edits that
/// would move a task under an active run, and ours
/// refuses the edit outright until the run settles.
/// An edit re-arms the workflow from now, so it never
/// fires for a time that passed under the old schedule.
pub fn update_workflow(
    store: &mut AutomationStore,
    id: &str,
    name: String,
    steps: Vec<Step>,
    schedule: AutoSchedule,
    now_ms: i64,
    caps: &Caps,
) -> Result<Workflow, String> {
    let Some(existing) = store.workflow(id).cloned() else {
        return Err("That workflow is no longer on the list.".to_owned());
    };
    if let Some(run) = store.active_run() {
        if run.workflow_id == id {
            return Err(
                "That workflow has a run going. Wait for it to finish before editing it."
                    .to_owned(),
            );
        }
    }
    let steps = validate(&name, &steps, &schedule, existing.enabled, now_ms, caps)?;
    let Some(w) = store.workflow_mut(id) else {
        return Err("That workflow is no longer on the list.".to_owned());
    };
    w.name = name;
    w.steps = steps;
    w.schedule = normalized(&schedule);
    w.armed_from_ms = now_ms;
    let out = w.clone();
    store.record(id, &out.name, "edited", now_ms);
    Ok(out)
}

/// Pause a workflow: it stops coming due until resumed.
/// The user's own act, no approval, recorded.
pub fn pause_workflow(store: &mut AutomationStore, id: &str, now_ms: i64) -> Result<(), String> {
    let Some(w) = store.workflow_mut(id) else {
        return Err("That workflow is no longer on the list.".to_owned());
    };
    w.enabled = false;
    let (id, name) = (w.id.clone(), w.name.clone());
    store.record(&id, &name, "paused", now_ms);
    Ok(())
}

/// Resume a workflow: it comes due again from the next
/// scheduled instant after now. A due time that passed
/// while paused does not fire. Recorded.
pub fn resume_workflow(store: &mut AutomationStore, id: &str, now_ms: i64) -> Result<(), String> {
    let Some(w) = store.workflow_mut(id) else {
        return Err("That workflow is no longer on the list.".to_owned());
    };
    w.enabled = true;
    w.armed_from_ms = now_ms;
    let (id, name) = (w.id.clone(), w.name.clone());
    store.record(&id, &name, "resumed", now_ms);
    Ok(())
}

/// Delete a workflow. The deletion is recorded in the
/// act log before the workflow leaves the list, so the
/// record of the act survives it. Refused while that
/// workflow's run is in flight. The user's own act, no
/// approval.
pub fn delete_workflow(store: &mut AutomationStore, id: &str, now_ms: i64) -> Result<(), String> {
    if let Some(run) = store.active_run() {
        if run.workflow_id == id {
            return Err(
                "That workflow has a run going. Wait for it to finish before deleting it."
                    .to_owned(),
            );
        }
    }
    let Some(pos) = store.workflows.iter().position(|w| w.id == id) else {
        return Err("That workflow is no longer on the list.".to_owned());
    };
    let w = store.workflows.remove(pos);
    store.record(&w.id, &w.name, "deleted", now_ms);
    Ok(())
}

/// Every workflow due at `now_ms`, in creation order,
/// each with its due instant and late flag. `late` uses
/// the standing jobs check interval: a run that starts
/// later than that after its due instant came due while
/// the app was closed.
pub fn due_workflows(
    store: &AutomationStore,
    now_ms: i64,
    utc_offset_secs: i64,
    check_interval_ms: i64,
) -> Vec<(String, i64, bool)> {
    store
        .workflows
        .iter()
        .filter_map(|w| {
            due_at(w, now_ms, utc_offset_secs)
                .map(|due_ms| (w.id.clone(), due_ms, now_ms - due_ms > check_interval_ms))
        })
        .collect()
}

/// The state JSON the shell reads: every workflow with
/// its schedule in plain words, its next due, and its
/// last outcome; the run history with every step's
/// outcome; the due count; and the active run's pointer
/// (run id, workflow id, current step index and thread)
/// so the shell driver can advance it.
pub fn state_json(
    store: &AutomationStore,
    now_ms: i64,
    utc_offset_secs: i64,
    check_interval_ms: i64,
) -> Value {
    let workflows: Vec<Value> = store
        .workflows
        .iter()
        .map(|w| {
            let (last_outcome, last_origin) = match &w.last_run {
                Some(l) => (l.outcome.clone(), l.origin.clone()),
                None => ("Not run yet".to_owned(), String::new()),
            };
            json!({
                "id": w.id,
                "name": w.name,
                "steps": w.steps.iter().map(|s| json!({
                    "kind": s.kind_word(),
                    "label": s.label(),
                })).collect::<Vec<Value>>(),
                "steps_json": serde_json::to_value(&w.steps).unwrap_or(json!([])),
                "schedule_json": serde_json::to_value(&w.schedule).unwrap_or(json!({})),
                "schedule_words": schedule_words(&w.schedule, utc_offset_secs),
                "enabled": w.enabled,
                "next_due_words": if w.enabled {
                    next_due_words(w, now_ms, utc_offset_secs)
                } else {
                    String::new()
                },
                "last_outcome": last_outcome,
                "last_origin": last_origin,
            })
        })
        .collect();
    let history: Vec<Value> = store
        .history
        .iter()
        .map(|r| {
            json!({
                "id": r.id,
                "workflow_id": r.workflow_id,
                "workflow_name": r.workflow_name,
                "origin": r.origin,
                "started_ms": r.started_ms,
                "finished_ms": r.finished_ms,
                "state": r.state,
                "outcome": r.outcome_words(),
                "blocked_reason": r.blocked_reason,
                "late": r.late,
                "steps": r.steps.iter().map(|s| json!({
                    "index": s.index,
                    "kind": s.kind,
                    "label": s.label,
                    "state": s.state,
                    "outcome": s.outcome,
                    "thread_id": s.thread_id,
                    "attempts": s.attempts,
                })).collect::<Vec<Value>>(),
            })
        })
        .collect();
    let active = match store.active_run() {
        Some(run) => {
            let current = run.current_step().unwrap_or(0);
            let thread = run
                .steps
                .get(current)
                .map(|s| s.thread_id.clone())
                .unwrap_or_default();
            json!({
                "run_id": run.id,
                "workflow_id": run.workflow_id,
                "current_step": current,
                "current_thread_id": thread,
            })
        }
        None => Value::Null,
    };
    json!({
        "workflows": workflows,
        "history": history,
        "due_count": due_workflows(store, now_ms, utc_offset_secs, check_interval_ms).len(),
        "active_run": active,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn caps() -> Caps {
        Caps {
            max_workflows: 50,
            max_steps: 20,
            name_max_chars: 80,
            step_text_max_chars: 2000,
        }
    }

    fn steps() -> Vec<Step> {
        vec![Step::Prompt {
            text: "Check the inbox".to_owned(),
        }]
    }

    #[test]
    fn create_pause_resume_delete_are_recorded() {
        let mut store = AutomationStore::default();
        let wf = create_workflow(
            &mut store,
            "Morning pass".to_owned(),
            steps(),
            AutoSchedule::Daily { minute_of_day: 480 },
            5000,
            &caps(),
        )
        .expect("create");
        pause_workflow(&mut store, &wf.id, 6000).expect("pause");
        assert!(!store.workflow(&wf.id).expect("wf").enabled);
        resume_workflow(&mut store, &wf.id, 7000).expect("resume");
        let resumed = store.workflow(&wf.id).expect("wf");
        assert!(resumed.enabled);
        assert_eq!(resumed.armed_from_ms, 7000);
        delete_workflow(&mut store, &wf.id, 8000).expect("delete");
        assert!(store.workflows.is_empty());
        let actions: Vec<&str> = store.events.iter().map(|e| e.action.as_str()).collect();
        assert_eq!(actions, ["created", "paused", "resumed", "deleted"]);
    }

    #[test]
    fn create_refusals_are_plain() {
        let mut store = AutomationStore::default();
        assert!(create_workflow(
            &mut store,
            " ".to_owned(),
            steps(),
            AutoSchedule::Manual,
            1,
            &caps()
        )
        .is_err());
        assert!(create_workflow(
            &mut store,
            "n".to_owned(),
            vec![],
            AutoSchedule::Manual,
            1,
            &caps()
        )
        .is_err());
        assert!(create_workflow(
            &mut store,
            "n".to_owned(),
            steps(),
            AutoSchedule::Weekly {
                minute_of_day: 1,
                days: vec![]
            },
            1,
            &caps()
        )
        .is_err());
        // An enabled once workflow in the past is refused,
        // the original's save rule.
        assert!(create_workflow(
            &mut store,
            "n".to_owned(),
            steps(),
            AutoSchedule::Once { at_ms: 500 },
            1000,
            &caps()
        )
        .is_err());
        // The cap refuses plainly.
        let small = Caps {
            max_workflows: 1,
            ..caps()
        };
        create_workflow(
            &mut store,
            "n".to_owned(),
            steps(),
            AutoSchedule::Manual,
            1,
            &small,
        )
        .expect("one");
        assert!(create_workflow(
            &mut store,
            "n".to_owned(),
            steps(),
            AutoSchedule::Manual,
            2,
            &small
        )
        .is_err());
    }

    #[test]
    fn edit_rearms_and_is_refused_during_a_run() {
        let mut store = AutomationStore::default();
        let wf = create_workflow(
            &mut store,
            "Morning pass".to_owned(),
            steps(),
            AutoSchedule::Daily { minute_of_day: 480 },
            5000,
            &caps(),
        )
        .expect("create");
        let edited = update_workflow(
            &mut store,
            &wf.id,
            "Evening pass".to_owned(),
            steps(),
            AutoSchedule::Daily {
                minute_of_day: 1200,
            },
            9000,
            &caps(),
        )
        .expect("edit");
        assert_eq!(edited.name, "Evening pass");
        assert_eq!(edited.armed_from_ms, 9000);
        begin_run(&mut store, &wf.id, "manual", 0, false, 10_000, 200).expect("run");
        assert!(update_workflow(
            &mut store,
            &wf.id,
            "X".to_owned(),
            steps(),
            AutoSchedule::Manual,
            11_000,
            &caps()
        )
        .is_err());
        assert!(delete_workflow(&mut store, &wf.id, 11_000).is_err());
    }

    #[test]
    fn state_json_carries_the_surface_shape() {
        let mut store = AutomationStore::default();
        create_workflow(
            &mut store,
            "Morning pass".to_owned(),
            steps(),
            AutoSchedule::Daily { minute_of_day: 480 },
            5000,
            &caps(),
        )
        .expect("create");
        let state = state_json(&store, 6000, -5 * 3600, 60_000);
        let wfs = state["workflows"].as_array().expect("workflows");
        assert_eq!(wfs.len(), 1);
        assert_eq!(wfs[0]["schedule_words"], "Daily at 8:00 AM");
        assert_eq!(wfs[0]["last_outcome"], "Not run yet");
        assert_eq!(state["due_count"], 0);
        assert!(state["active_run"].is_null());
    }
}
