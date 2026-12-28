//! The first-run `Core` JNI exports (KG42): the
//! PowerUps checklist wire and the first-run step
//! settings accessors.
//!
//! The wire is thin, like `crate::brief_jni`: the shell
//! gathers the capability facts live off the device
//! (permission grants, the battery exemption, the
//! Shizuku shim state) and passes them in as one JSON
//! document; the checklist itself is built in
//! pa-first-run (core/30-first-run) from those facts
//! only, so a row never claims a capability the build
//! does not have.
//!
//! Input document shape: the `CapabilityFacts` JSON
//! (`notifications_granted`, `all_files_granted`,
//! `microphone_granted`, `battery_exempt`, `shizuku`).
//! Output shape: `{"rows":[{id,title,body,done,verb}],
//! "doneCount":N,"rowCount":M}`. The wire fails closed
//! and quiet: bad input answers an empty row list with
//! a plain words reason on the diag channel.

use jni::objects::{JClass, JString};
use jni::sys::{jboolean, jlong, JNI_FALSE, JNI_TRUE};
use jni::JNIEnv;
use pa_first_run::{build_checklist, CapabilityFacts};
use serde_json::json;

use crate::json_help::{jstring_to_string, string_to_jstring};
use crate::state;

/// Build the checklist response JSON from the facts
/// document the shell passed in.
fn checklist_response(input: &str) -> String {
    let facts: CapabilityFacts = match serde_json::from_str(input) {
        Ok(f) => f,
        Err(e) => {
            state::diag_log(&pa_first_run::diag::note(&format!(
                "checklist facts could not be read ({e}), answering no rows"
            )));
            return json!({"rows": [], "doneCount": 0, "rowCount": 0}).to_string();
        }
    };
    let rows = build_checklist(&facts);
    let done_count = rows.iter().filter(|r| r.done).count();
    let value = json!({
        "rows": rows,
        "doneCount": done_count,
        "rowCount": rows.len(),
    });
    value.to_string()
}

/// `nativeFirstRunChecklistJson(String factsJson)`:
/// the PowerUps checklist rows for the live facts.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeFirstRunChecklistJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    facts_json: JString<'local>,
) -> JString<'local> {
    let input = jstring_to_string(&mut env, &facts_json);
    string_to_jstring(&mut env, &checklist_response(&input))
}

/// `nativeFirstRunStepEnabled(String step)`: whether
/// the named first-run step ("storage", "restore",
/// "powerups") is switched on in the named settings.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeFirstRunStepEnabled<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    step: JString<'local>,
) -> jboolean {
    let step = jstring_to_string(&mut env, &step);
    let settings = state::settings_or_default();
    let on = match step.as_str() {
        "storage" => settings.first_run_storage_step_enabled,
        "restore" => settings.first_run_restore_step_enabled,
        "powerups" => settings.first_run_powerups_step_enabled,
        _ => {
            state::diag_log(&pa_first_run::diag::note(&format!(
                "step switch asked for an unknown step ({step}), answering off"
            )));
            false
        }
    };
    if on {
        JNI_TRUE
    } else {
        JNI_FALSE
    }
}

/// `nativeFirstRunRestoreNameMaxChars()`: the named
/// cap on a picked backup file's display name.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeFirstRunRestoreNameMaxChars<'local>(
    _env: JNIEnv<'local>,
    _class: JClass<'local>,
) -> jlong {
    state::settings_or_default().first_run_restore_name_max_chars as jlong
}

/// `nativeFirstRunStorageAdvanceDelayMs()`: the named
/// beat before the storage step advances on its own
/// after the all-files grant lands.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeFirstRunStorageAdvanceDelayMs<'local>(
    _env: JNIEnv<'local>,
    _class: JClass<'local>,
) -> jlong {
    state::settings_or_default().first_run_storage_advance_delay_ms as jlong
}
