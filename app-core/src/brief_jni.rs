//! The morning brief `Core` JNI exports (Phase 21
//! step 2): the native methods declared in
//! `app-android/src/net/itak/phoneagent/Core.java` for
//! assembling the once a day brief on the Assistant
//! home, for the named reassembly action, and for
//! reading and saving the brief's named settings.
//!
//! The wire is thin, like `crate::output_rules_jni`:
//! the shell gathers the facts (the run records from
//! its RunStore, the active Pro's name and starters
//! from the pals state, the playbook names from the
//! catalog) and passes them in as one JSON document;
//! the assembly itself lives in pa-brief
//! (core/29-brief). The brief store file
//! (`files_dir/brief.json`) is read and written here,
//! through the crate's store functions, because this is
//! the layer that knows the files dir.
//!
//! Input document shape:
//! `{nowMs, date, minutesOfDay, palName, starters,
//! records, playbooks}` where `records` is the run
//! records array exactly as the shell's store holds it
//! and `playbooks` is an array of playbook names.
//! Waiting approvals are read out of the records here:
//! a record parked in the waiting state is an open ask
//! from core/12-approvals, and its kind and tool ride
//! the `waitingKind` and `waitingTool` fields the shell
//! stamps when the ask is parked.
//!
//! The wire fails closed and quiet: bad input, a
//! disabled switch, or a brief time not yet reached all
//! answer `{"show":false,...}` with a plain words
//! reason, and every problem lands on the diag channel.
//! No brief text ever rides a telemetry pulse; the
//! shell pulses event names only.

use jni::objects::{JClass, JString};
use jni::sys::{jboolean, JNI_FALSE, JNI_TRUE};
use jni::JNIEnv;
use pa_brief::{
    assemble, brief_due, parse_brief_time, BriefConfig, BriefInputs, PlaybookSchedule, RunFact,
    WaitingAsk,
};
use serde_json::{json, Value};

use crate::json_help::{jstring_to_string, string_to_jstring};
use crate::state;

/// The brief store file name under the files dir.
const BRIEF_STORE_FILE: &str = "brief.json";

/// The brief's slice of the live settings.
fn brief_config() -> BriefConfig {
    let settings = state::settings_or_default();
    BriefConfig {
        enabled: settings.assistant_brief_enabled,
        brief_time: settings.assistant_brief_time.clone(),
        max_runs: settings.assistant_brief_max_runs,
        max_approval_kinds: settings.assistant_brief_max_approval_kinds,
    }
}

/// One string field of the input document, or empty.
fn field_str(doc: &Value, name: &str) -> String {
    doc.get(name)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned()
}

/// One integer field of the input document, or 0.
fn field_i64(doc: &Value, name: &str) -> i64 {
    doc.get(name).and_then(Value::as_i64).unwrap_or(0)
}

/// One string array field of the input document.
fn field_strings(doc: &Value, name: &str) -> Vec<String> {
    doc.get(name)
        .and_then(Value::as_array)
        .map(|rows| {
            rows.iter()
                .filter_map(|row| row.as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default()
}

/// Turn the input document into the crate's inputs: run
/// facts and waiting asks out of the run records, the
/// rest read straight across.
fn inputs_from(doc: &Value) -> BriefInputs {
    let mut runs: Vec<RunFact> = Vec::new();
    let mut waiting: Vec<WaitingAsk> = Vec::new();
    if let Some(records) = doc.get("records").and_then(Value::as_array) {
        for record in records {
            let state_word = record
                .get("state")
                .and_then(Value::as_str)
                .unwrap_or_default();
            if state_word == "waiting_approval" {
                waiting.push(WaitingAsk {
                    kind: record
                        .get("waitingKind")
                        .and_then(Value::as_str)
                        .unwrap_or_default()
                        .to_owned(),
                    tool: record
                        .get("waitingTool")
                        .and_then(Value::as_str)
                        .unwrap_or_default()
                        .to_owned(),
                });
                continue;
            }
            let last_step = record
                .get("lastStep")
                .and_then(Value::as_i64)
                .filter(|step| *step > 0)
                .unwrap_or_else(|| {
                    record
                        .get("currentStep")
                        .and_then(Value::as_i64)
                        .unwrap_or(0)
                });
            runs.push(RunFact {
                run_id: record
                    .get("runId")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_owned(),
                state: state_word.to_owned(),
                ended_ms: record.get("endedMs").and_then(Value::as_i64).unwrap_or(0),
                last_step,
                interrupted_note: record
                    .get("interruptedNote")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_owned(),
            });
        }
    }
    BriefInputs {
        pal_name: field_str(doc, "palName"),
        starters: field_strings(doc, "starters"),
        runs,
        waiting,
        playbooks: field_strings(doc, "playbooks"),
    }
}

/// The wire shape of one assembled brief.
fn brief_json(brief: &pa_brief::Brief) -> String {
    json!({
        "show": true,
        "date": brief.date,
        "palName": brief.pal_name,
        "lines": brief.lines,
        "speechText": brief.speech_text,
        "starters": brief.starters,
        "empty": brief.empty,
    })
    .to_string()
}

/// The wire shape of a brief that is not shown.
fn hidden_json(reason: &str) -> String {
    json!({ "show": false, "reason": reason }).to_string()
}

/// Shared body of the show and rebuild exports. With
/// `force` set (the named reassembly action) the brief
/// is assembled fresh even when today's is stored;
/// without it, a stored brief for today is served as
/// stored, and a new one is assembled only when due.
fn brief_response(input_json: &str, force: bool) -> String {
    let doc: Value = match serde_json::from_str(input_json) {
        Ok(doc) => doc,
        Err(e) => {
            state::diag_log(&format!("brief: the input document did not parse ({e})"));
            return hidden_json("The brief could not be read today.");
        }
    };
    let today = field_str(&doc, "date");
    if today.is_empty() {
        state::diag_log("brief: the input document carries no date");
        return hidden_json("The brief could not be read today.");
    }
    let config = brief_config();
    if !config.enabled {
        return hidden_json("The morning brief is off.");
    }
    let log = |line: &str| state::diag_log(line);
    let Some(files_dir) = state::with_state(|s| s.files_dir.clone()) else {
        return hidden_json("The brief could not be read today.");
    };
    let store_path = files_dir.join(BRIEF_STORE_FILE);
    let store = pa_brief::load_store(&store_path, &log);
    if !force {
        if let Some(stored) = store.brief_for(&today) {
            return brief_json(stored);
        }
    }
    let minutes_of_day = field_i64(&doc, "minutesOfDay").clamp(0, 1439) as u32;
    if !brief_due(&config, minutes_of_day, &log) {
        return hidden_json("The brief is not due yet today.");
    }
    let inputs = inputs_from(&doc);
    // Standing jobs come from the schedule store when it
    // can be read (Phase 21 step 3 filled the interface
    // this brief shipped with); the playbook-only source
    // remains the fallback before setup has run.
    let playbook_source = PlaybookSchedule {
        playbook_names: inputs.playbooks.clone(),
    };
    let store_source = crate::jobs_jni::brief_source();
    let jobs: &dyn pa_brief::StandingJobs = match &store_source {
        Some(source) => source,
        None => &playbook_source,
    };
    let brief = assemble(
        &inputs,
        jobs,
        &config,
        &today,
        field_i64(&doc, "nowMs"),
        store.watermark_ms(),
        &log,
    );
    let next = pa_brief::BriefStore {
        last: Some(brief.clone()),
    };
    if !pa_brief::save_store(&store_path, &next, &log) {
        state::diag_log("brief: the assembled brief was not saved");
    }
    brief_json(&brief)
}

/// `nativeBriefJson(String inputJson)`: today's brief
/// for the Assistant home: the stored brief when one was
/// already assembled today, a fresh assembly when the
/// brief time has been crossed, and `show:false` before
/// the time, when the switch is off, or when the input
/// cannot be read.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeBriefJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    input_json: JString<'local>,
) -> JString<'local> {
    let input = jstring_to_string(&mut env, &input_json);
    string_to_jstring(&mut env, &brief_response(&input, false))
}

/// `nativeBriefRebuildJson(String inputJson)`: the
/// named reassembly action. Assembles a fresh brief from
/// the current stores and saves it over today's, even
/// when one is already stored. Still gated by the
/// switch and the brief time: a rebuild is a refresh of
/// today's brief, not a way to pull tomorrow's early.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeBriefRebuildJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    input_json: JString<'local>,
) -> JString<'local> {
    let input = jstring_to_string(&mut env, &input_json);
    string_to_jstring(&mut env, &brief_response(&input, true))
}

/// Apply one brief setting change and persist the
/// settings, in the shape of `save_output_rule_setting`
/// in `crate::output_rules_jni`.
fn save_brief_setting(
    what: &str,
    apply: impl FnOnce(&mut pa_config::Settings) -> bool,
) -> jboolean {
    let saved = state::with_state(|state| {
        if !apply(&mut state.settings) {
            return None;
        }
        Some(
            state
                .settings
                .save(&state.files_dir.join("settings.json"))
                .is_ok(),
        )
    });
    match saved {
        Some(Some(true)) => {
            state::diag_log(&format!("brief: {what} saved"));
            JNI_TRUE
        }
        Some(None) => {
            state::diag_log(&format!(
                "brief: {what} refused, the value is not one this setting accepts"
            ));
            JNI_FALSE
        }
        _ => {
            state::diag_log(&format!(
                "brief: {what} save failed, the settings could not be written"
            ));
            JNI_FALSE
        }
    }
}

/// `nativeSetAssistantBriefEnabled(boolean enabled)`:
/// set the brief switch and persist the settings.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeSetAssistantBriefEnabled(
    _env: JNIEnv,
    _class: JClass,
    enabled: jboolean,
) -> jboolean {
    let flag = enabled == JNI_TRUE;
    save_brief_setting("assistant_brief_enabled", move |settings| {
        settings.assistant_brief_enabled = flag;
        true
    })
}

/// `nativeAssistantBriefEnabled()`: the current state of
/// the brief switch, for the settings screen's row.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeAssistantBriefEnabled(
    _env: JNIEnv,
    _class: JClass,
) -> jboolean {
    if state::settings_or_default().assistant_brief_enabled {
        JNI_TRUE
    } else {
        JNI_FALSE
    }
}

/// `nativeAssistantBriefTime()`: the current brief time
/// setting, as its stored "HH:MM" text.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeAssistantBriefTime<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
) -> JString<'local> {
    let time = state::settings_or_default().assistant_brief_time;
    string_to_jstring(&mut env, &time)
}

/// `nativeSetAssistantBriefTime(String time)`: set the
/// brief time and persist the settings. A value that
/// does not parse as "HH:MM" is refused whole.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeSetAssistantBriefTime<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    time: JString<'local>,
) -> jboolean {
    let text = jstring_to_string(&mut env, &time);
    save_brief_setting("assistant_brief_time", move |settings| {
        if parse_brief_time(&text).is_none() {
            return false;
        }
        settings.assistant_brief_time = text.trim().to_owned();
        true
    })
}
