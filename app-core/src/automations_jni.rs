//! The scheduled automations `Core` JNI exports (parity
//! KG35): thin wires over pa-automations
//! (core/29-automations, which owns the behavior). The
//! store file lives under the app files dir, loaded and
//! saved per call, so the shell and any other reader
//! always see the same state.
//!
//! Every load note and every refusal is written to the
//! diagnostic log in plain words. Telemetry pulses carry
//! the pa-automations event names only, sent by the
//! shell through `Core.nativePulse`; no workflow name,
//! step text, or chat content ever rides a pulse or a
//! diag line from here.
//!
//! A workflow run is a sequence of ordinary agent runs:
//! this file never starts one itself. The start and step
//! outcome wires hand the shell the next step's run
//! prompt; the shell opens the step through the same
//! MainActivity path a typed message takes, so the step
//! goes through the active Pro and the approvals ladder
//! exactly like a live run.

use std::path::PathBuf;

use jni::objects::{JClass, JString};
use jni::sys::jlong;
use jni::JNIEnv;
use pa_automations as auto_;

use crate::json_help::{jstring_to_string, string_to_jstring};
use crate::state;

/// The automations store file, under the app files dir.
const AUTOMATIONS_FILE: &str = "automations.json";

/// The app files dir and the live settings, or None
/// before setup.
fn context() -> Option<(PathBuf, pa_config::Settings)> {
    state::with_state(|s| (s.files_dir.clone(), s.settings.clone()))
}

/// Load the store, writing every load note to the diag
/// log. None when setup has not run.
fn load_store() -> Option<(auto_::AutomationStore, pa_config::Settings, PathBuf)> {
    let (files_dir, settings) = context()?;
    let path = files_dir.join(AUTOMATIONS_FILE);
    let loaded = auto_::load(&path);
    for note in &loaded.notes {
        state::diag_log(note);
    }
    Some((loaded.store, settings, path))
}

/// Save the store, writing every save note to the diag
/// log. Returns whether the file landed.
fn save_store(path: &std::path::Path, store: &auto_::AutomationStore) -> bool {
    let (ok, notes) = auto_::save(path, store);
    for note in &notes {
        state::diag_log(note);
    }
    ok
}

/// The caps from the live settings.
fn caps(settings: &pa_config::Settings) -> auto_::Caps {
    auto_::Caps {
        max_workflows: settings.automations_max_workflows as usize,
        max_steps: settings.automations_max_steps as usize,
        name_max_chars: settings.automations_name_max_chars as usize,
        step_text_max_chars: settings.automations_step_text_max_chars as usize,
    }
}

fn ok_json(extra: serde_json::Value) -> String {
    let mut map = serde_json::json!({ "ok": true });
    if let (Some(obj), Some(extra_obj)) = (map.as_object_mut(), extra.as_object()) {
        for (k, v) in extra_obj {
            obj.insert(k.clone(), v.clone());
        }
    }
    map.to_string()
}

fn fail_json(reason: &str) -> String {
    state::diag_log(&format!("automations: refused: {reason}"));
    serde_json::json!({ "ok": false, "reason": reason }).to_string()
}

/// `nativeAutomationsStateJson(long nowMs, long
/// utcOffsetSecs)`: the workflows list state: every
/// workflow with its steps, its schedule in plain words,
/// its next due and last outcome, the run history with
/// per-step outcomes, the due count, and the active run
/// pointer the shell driver advances.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeAutomationsStateJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    now_ms: jlong,
    utc_offset_secs: jlong,
) -> JString<'local> {
    let json = match load_store() {
        Some((store, settings, _)) => {
            let mut value = auto_::state_json(
                &store,
                now_ms,
                utc_offset_secs,
                settings.automations_check_interval_ms as i64,
            );
            if let Some(obj) = value.as_object_mut() {
                obj.insert(
                    "enabled".to_owned(),
                    serde_json::Value::Bool(settings.automations_enabled),
                );
                obj.insert(
                    "check_interval_ms".to_owned(),
                    serde_json::json!(settings.automations_check_interval_ms),
                );
                if !settings.automations_enabled {
                    obj.insert("due_count".to_owned(), serde_json::json!(0));
                }
            }
            value.to_string()
        }
        None => serde_json::json!({
            "workflows": [], "history": [], "due_count": 0,
            "enabled": false, "active_run": null,
        })
        .to_string(),
    };
    string_to_jstring(&mut env, &json)
}

/// Parse the steps and schedule JSON the editor sends.
/// The shapes are pa-automations' own serde shapes, so
/// what the editor builds is exactly what the store
/// holds.
fn parse_parts(
    steps_json: &str,
    schedule_json: &str,
) -> Result<(Vec<auto_::Step>, auto_::AutoSchedule), String> {
    let steps: Vec<auto_::Step> =
        serde_json::from_str(steps_json).map_err(|_| "The steps could not be read.".to_owned())?;
    let schedule: auto_::AutoSchedule = serde_json::from_str(schedule_json)
        .map_err(|_| "The schedule could not be read.".to_owned())?;
    Ok((steps, schedule))
}

/// `nativeAutomationsSave(String id, String name, String
/// stepsJson, String scheduleJson, long nowMs)`: create
/// a workflow when `id` is empty, replace it when not.
/// Validation lives in pa-automations; a refusal comes
/// back in plain words.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeAutomationsSave<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    id: JString<'local>,
    name: JString<'local>,
    steps_json: JString<'local>,
    schedule_json: JString<'local>,
    now_ms: jlong,
) -> JString<'local> {
    let id = jstring_to_string(&mut env, &id);
    let name = jstring_to_string(&mut env, &name);
    let steps_json = jstring_to_string(&mut env, &steps_json);
    let schedule_json = jstring_to_string(&mut env, &schedule_json);
    let json = match load_store() {
        Some((mut store, settings, path)) => {
            if !settings.automations_enabled {
                fail_json("Scheduled automations are turned off in settings.")
            } else {
                match parse_parts(&steps_json, &schedule_json) {
                    Ok((steps, schedule)) => {
                        let caps = caps(&settings);
                        let result = if id.is_empty() {
                            auto_::create_workflow(&mut store, name, steps, schedule, now_ms, &caps)
                                .map(|w| (w, auto_::events::WORKFLOW_CREATED))
                        } else {
                            auto_::update_workflow(
                                &mut store, &id, name, steps, schedule, now_ms, &caps,
                            )
                            .map(|w| (w, auto_::events::WORKFLOW_EDITED))
                        };
                        match result {
                            Ok((workflow, event)) => {
                                if save_store(&path, &store) {
                                    state::diag_log("automations: a workflow was saved");
                                    ok_json(serde_json::json!({
                                        "id": workflow.id,
                                        "name": workflow.name,
                                        "event": event,
                                    }))
                                } else {
                                    fail_json("The workflow could not be saved.")
                                }
                            }
                            Err(reason) => fail_json(&reason),
                        }
                    }
                    Err(reason) => fail_json(&reason),
                }
            }
        }
        None => fail_json("The app is still setting up."),
    };
    string_to_jstring(&mut env, &json)
}

/// One of pause, resume, delete, shared shape: apply the
/// act in pa-automations, save, answer.
fn act_on_workflow(id: &str, now_ms: jlong, action: &str) -> String {
    match load_store() {
        Some((mut store, _settings, path)) => {
            let result = match action {
                "paused" => auto_::pause_workflow(&mut store, id, now_ms),
                "resumed" => auto_::resume_workflow(&mut store, id, now_ms),
                _ => auto_::delete_workflow(&mut store, id, now_ms),
            };
            match result {
                Ok(()) => {
                    if save_store(&path, &store) {
                        state::diag_log(&format!("automations: a workflow was {action}"));
                        let event = match action {
                            "paused" => auto_::events::WORKFLOW_PAUSED,
                            "resumed" => auto_::events::WORKFLOW_RESUMED,
                            _ => auto_::events::WORKFLOW_DELETED,
                        };
                        ok_json(serde_json::json!({ "event": event }))
                    } else {
                        fail_json("The change could not be saved.")
                    }
                }
                Err(reason) => fail_json(&reason),
            }
        }
        None => fail_json("The app is still setting up."),
    }
}

/// `nativeAutomationsPause(String id, long nowMs)`.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeAutomationsPause<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    id: JString<'local>,
    now_ms: jlong,
) -> JString<'local> {
    let id = jstring_to_string(&mut env, &id);
    string_to_jstring(&mut env, &act_on_workflow(&id, now_ms, "paused"))
}

/// `nativeAutomationsResume(String id, long nowMs)`.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeAutomationsResume<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    id: JString<'local>,
    now_ms: jlong,
) -> JString<'local> {
    let id = jstring_to_string(&mut env, &id);
    string_to_jstring(&mut env, &act_on_workflow(&id, now_ms, "resumed"))
}

/// `nativeAutomationsDelete(String id, long nowMs)`.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeAutomationsDelete<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    id: JString<'local>,
    now_ms: jlong,
) -> JString<'local> {
    let id = jstring_to_string(&mut env, &id);
    string_to_jstring(&mut env, &act_on_workflow(&id, now_ms, "deleted"))
}

/// Shared start path for the manual and due starts:
/// begin the run in the store, save, and hand the shell
/// the first step's prompt. A start that cannot happen
/// for a reason about this workflow is recorded as a
/// blocked run before the refusal is answered, so the
/// outcome exists in the history either way.
fn start_run(
    store: &mut auto_::AutomationStore,
    settings: &pa_config::Settings,
    path: &std::path::Path,
    workflow_id: &str,
    origin: &str,
    due_ms: i64,
    late: bool,
    now_ms: jlong,
) -> String {
    let Some(workflow) = store.workflow(workflow_id).cloned() else {
        return fail_json("That workflow is no longer on the list.");
    };
    if store.active_run().is_some() {
        return fail_json("Another workflow run is still going. Wait for it to finish first.");
    }
    match auto_::begin_run(
        store,
        workflow_id,
        origin,
        due_ms,
        late,
        now_ms,
        settings.automations_history_max as usize,
    ) {
        Ok(run) => {
            let prompt = auto_::current_step_prompt(&workflow, &run).unwrap_or_default();
            if save_store(path, store) {
                state::diag_log("automations: a workflow run was started");
                ok_json(serde_json::json!({
                    "run_id": run.id,
                    "workflow_id": workflow.id,
                    "name": workflow.name,
                    "step_index": 0,
                    "prompt": prompt,
                    "event": auto_::events::RUN_STARTED,
                }))
            } else {
                fail_json("The run could not be saved.")
            }
        }
        Err(reason) => {
            auto_::record_blocked_start(
                store,
                &workflow,
                origin,
                due_ms,
                &reason,
                now_ms,
                settings.automations_history_max as usize,
            );
            let _ = save_store(path, store);
            state::diag_log("automations: a workflow run was blocked at start");
            serde_json::json!({
                "ok": false,
                "reason": reason,
                "blocked_recorded": true,
                "event": auto_::events::RUN_BLOCKED,
            })
            .to_string()
        }
    }
}

/// `nativeAutomationsStartRun(String id, long nowMs)`:
/// run a workflow now, by hand. The shell opens the
/// first step from the returned prompt.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeAutomationsStartRun<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    id: JString<'local>,
    now_ms: jlong,
) -> JString<'local> {
    let id = jstring_to_string(&mut env, &id);
    let json = match load_store() {
        Some((mut store, settings, path)) => {
            if !settings.automations_enabled {
                fail_json("Scheduled automations are turned off in settings.")
            } else {
                start_run(
                    &mut store, &settings, &path, &id, "manual", 0, false, now_ms,
                )
            }
        }
        None => fail_json("The app is still setting up."),
    };
    string_to_jstring(&mut env, &json)
}

/// `nativeAutomationsLaunchDue(long nowMs, long
/// utcOffsetSecs)`: find the first due workflow, start
/// its run, and return the first step's prompt. The
/// shell starts the step through the ordinary
/// MainActivity path. Answers `due: null` when nothing
/// is due, automations are off, or a run is already in
/// flight (the due workflow stays due for the next
/// check, the original's busy-chat retry shape).
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeAutomationsLaunchDue<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    now_ms: jlong,
    utc_offset_secs: jlong,
) -> JString<'local> {
    let json = match load_store() {
        Some((mut store, settings, path)) => {
            if !settings.automations_enabled || store.active_run().is_some() {
                ok_json(serde_json::json!({ "due": serde_json::Value::Null }))
            } else {
                let interval = settings.automations_check_interval_ms as i64;
                match auto_::due_workflows(&store, now_ms, utc_offset_secs, interval)
                    .into_iter()
                    .next()
                {
                    Some((workflow_id, due_ms, late)) => {
                        let started = start_run(
                            &mut store,
                            &settings,
                            &path,
                            &workflow_id,
                            "scheduled",
                            due_ms,
                            late,
                            now_ms,
                        );
                        let value: serde_json::Value =
                            serde_json::from_str(&started).unwrap_or(serde_json::json!({}));
                        if value["ok"].as_bool() == Some(true) {
                            ok_json(serde_json::json!({
                                "due": {
                                    "workflow_id": value["workflow_id"],
                                    "run_id": value["run_id"],
                                    "name": value["name"],
                                    "late": late,
                                    "prompt": value["prompt"],
                                },
                                "event": value["event"],
                            }))
                        } else {
                            // The blocked start is already
                            // recorded in the history by
                            // start_run; the due check just
                            // moves on.
                            ok_json(serde_json::json!({
                                "due": serde_json::Value::Null,
                                "blocked": value["reason"],
                            }))
                        }
                    }
                    None => ok_json(serde_json::json!({ "due": serde_json::Value::Null })),
                }
            }
        }
        None => fail_json("The app is still setting up."),
    };
    string_to_jstring(&mut env, &json)
}

/// `nativeAutomationsRecordStepLink(String runId, String
/// threadId, String runRecordId)`: link the current
/// step to the thread and run record its run produced.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeAutomationsRecordStepLink<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    run_id: JString<'local>,
    thread_id: JString<'local>,
    run_record_id: JString<'local>,
) -> JString<'local> {
    let run_id = jstring_to_string(&mut env, &run_id);
    let thread_id = jstring_to_string(&mut env, &thread_id);
    let run_record_id = jstring_to_string(&mut env, &run_record_id);
    let json = match load_store() {
        Some((mut store, _settings, path)) => {
            if auto_::record_step_link(&mut store, &run_id, &thread_id, &run_record_id)
                && save_store(&path, &store)
            {
                ok_json(serde_json::json!({}))
            } else {
                fail_json("The step link could not be saved.")
            }
        }
        None => fail_json("The app is still setting up."),
    };
    string_to_jstring(&mut env, &json)
}

/// `nativeAutomationsStepOutcome(String runId, String
/// outcome, String detail, long nowMs)`: record the
/// current step's outcome, read by the shell from the
/// step's ordinary run record, and answer what comes
/// next: `advance` is "next" or "retry" with the step
/// prompt to launch, "waiting" while the step waits on
/// the approvals ladder, or "settled" with the run's
/// outcome words.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeAutomationsStepOutcome<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    run_id: JString<'local>,
    outcome: JString<'local>,
    detail: JString<'local>,
    now_ms: jlong,
) -> JString<'local> {
    let run_id = jstring_to_string(&mut env, &run_id);
    let outcome = jstring_to_string(&mut env, &outcome);
    let detail = jstring_to_string(&mut env, &detail);
    let json = match load_store() {
        Some((mut store, settings, path)) => {
            let workflow = store
                .run(&run_id)
                .and_then(|r| store.workflow(&r.workflow_id).cloned());
            match workflow {
                Some(workflow) => {
                    let advance = auto_::record_step_outcome(
                        &mut store,
                        &workflow,
                        &run_id,
                        &outcome,
                        &detail,
                        now_ms,
                        settings.automations_check_attempts_cap,
                    );
                    if !save_store(&path, &store) {
                        return string_to_jstring(
                            &mut env,
                            &fail_json("The step outcome could not be saved."),
                        );
                    }
                    match advance {
                        auto_::StepAdvance::NextStep { index, prompt } => {
                            ok_json(serde_json::json!({
                                "advance": "next",
                                "step_index": index,
                                "prompt": prompt,
                            }))
                        }
                        auto_::StepAdvance::RetryStep { index, prompt } => {
                            ok_json(serde_json::json!({
                                "advance": "retry",
                                "step_index": index,
                                "prompt": prompt,
                            }))
                        }
                        auto_::StepAdvance::WaitingApproval => {
                            ok_json(serde_json::json!({ "advance": "waiting" }))
                        }
                        auto_::StepAdvance::RunSettled { outcome } => {
                            let blocked = outcome == "Blocked";
                            state::diag_log("automations: a workflow run settled");
                            ok_json(serde_json::json!({
                                "advance": "settled",
                                "outcome": outcome,
                                "event": if blocked {
                                    auto_::events::RUN_BLOCKED
                                } else {
                                    auto_::events::RUN_FINISHED
                                },
                            }))
                        }
                    }
                }
                None => fail_json("That run is no longer in the history."),
            }
        }
        None => fail_json("The app is still setting up."),
    };
    string_to_jstring(&mut env, &json)
}
