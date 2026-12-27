//! The per-model local limits `Core` JNI exports (U5):
//! the native methods declared in
//! `app-android/src/net/itak/phoneagent/Core.java` for the
//! local model settings sheet.
//!
//! Every export is a thin wire like the ones in
//! `crate::multimodal_config_jni`: gather the arguments,
//! call the code that owns the behavior (pa-config's record
//! and store rules through `crate::local_limits`), and hand
//! the result back. No limits logic lives here. Saves go
//! through the same settings save path as every other
//! settings write (`files_dir/settings.json`), and every
//! refusal lands in the diagnostic log with its reason.

use jni::objects::{JClass, JString};
use jni::sys::{jboolean, jint, jlong, JNI_FALSE, JNI_TRUE};
use jni::JNIEnv;

use crate::json_help::{jstring_to_string, string_to_jstring};
use crate::local_limits::{local_limits_json, parse_local_limits};
use crate::state;

/// `nativeLocalLimitsJson(String modelId, int cores, long
/// totalRamBytes)`: the effective limits record for one
/// local model plus the sheet data around it (see
/// `crate::local_limits`).
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeLocalLimitsJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    model_id: JString<'local>,
    cores: jint,
    total_ram_bytes: jlong,
) -> JString<'local> {
    let model_id = jstring_to_string(&mut env, &model_id);
    let settings = state::settings_or_default();
    let json = local_limits_json(
        &settings,
        &model_id,
        cores.max(0) as u32,
        total_ram_bytes.max(0) as u64,
    );
    string_to_jstring(&mut env, &json)
}

/// `nativeSaveLocalLimits(String modelId, String
/// limitsJson)`: validate one model's record through the
/// core and persist it into the settings file. Returns
/// true when the settings were written. On any refusal the
/// return is false, the reason lands in the diagnostic log,
/// and `nativeLocalLimitsError()` hands the sheet the same
/// reason text to show.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeSaveLocalLimits(
    mut env: JNIEnv,
    _class: JClass,
    model_id: JString,
    limits_json: JString,
) -> jboolean {
    let model_id = jstring_to_string(&mut env, &model_id);
    let limits_text = jstring_to_string(&mut env, &limits_json);
    let limits = match parse_local_limits(&limits_text) {
        Ok(limits) => limits,
        Err(reason) => {
            state::diag_log(&format!(
                "local limits: save for {model_id} refused: {reason}"
            ));
            set_last_error(&reason);
            return JNI_FALSE;
        }
    };
    let saved =
        state::with_state(
            |state| match state.settings.set_local_limits(&model_id, limits) {
                Ok(()) => state
                    .settings
                    .save(&state.files_dir.join("settings.json"))
                    .is_ok(),
                Err(reason) => {
                    set_last_error(&reason);
                    false
                }
            },
        );
    match saved {
        Some(true) => {
            set_last_error("");
            state::diag_log(&format!("local limits: saved record for {model_id}"));
            JNI_TRUE
        }
        _ => {
            if last_error().is_empty() {
                set_last_error("The settings could not be written.");
            }
            state::diag_log(&format!(
                "local limits: save for {model_id} failed: {}",
                last_error()
            ));
            JNI_FALSE
        }
    }
}

/// `nativeLocalLimitsError()`: the reason the last save
/// refused, or "" when the last save landed (or none ran).
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeLocalLimitsError<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
) -> JString<'local> {
    let text = last_error();
    string_to_jstring(&mut env, &text)
}

/// The last save refusal text, held for the sheet to read
/// back through `nativeLocalLimitsError`. One string behind
/// a mutex, set and read only from JNI calls, the same shape
/// as the state's other slots.
static LAST_ERROR: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());

fn set_last_error(text: &str) {
    *LAST_ERROR.lock().unwrap_or_else(|e| e.into_inner()) = text.to_owned();
}

fn last_error() -> String {
    LAST_ERROR.lock().unwrap_or_else(|e| e.into_inner()).clone()
}
