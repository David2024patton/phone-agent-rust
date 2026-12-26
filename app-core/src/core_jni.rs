//! The `Core` JNI exports: the static native methods declared
//! in `app-android/src/net/itak/phoneagent/Core.java`.
//!
//! Every export is a thin wire: gather the arguments, call the
//! ported crate that owns the behavior (pa-config settings,
//! pa-diagnostics, pa-telemetry, pa-model-store), and hand the
//! result back. The download and update exports live in
//! `crate::download_jni`.

use std::path::PathBuf;

use jni::objects::{JClass, JString};
use jni::sys::{jboolean, jint, jlong, JNI_FALSE, JNI_TRUE};
use jni::JNIEnv;
use pa_model_store::resolve_selection;
use pa_telemetry::Telemetry;

use crate::chooser::chooser_json;
use crate::json_help::{jstring_to_string, string_to_jstring};
use crate::poster::UreqPoster;
use crate::state;

/// `nativeSetup(String, String, String, String, int)`: full
/// idempotent init, plus crash handlers and the step path.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeSetup(
    mut env: JNIEnv,
    _class: JClass,
    files_dir: JString,
    app_version: JString,
    device: JString,
    android_release: JString,
    utc_offset_secs: jint,
) {
    let dir_text = jstring_to_string(&mut env, &files_dir);
    let version = jstring_to_string(&mut env, &app_version);
    let device_text = jstring_to_string(&mut env, &device);
    let release = jstring_to_string(&mut env, &android_release);
    let dir = PathBuf::from(&dir_text);
    state::init_full(
        dir.clone(),
        i64::from(utc_offset_secs),
        version,
        device_text,
        release,
    );
    state::install_crash_handlers();
    let step_path = dir.join(pa_diagnostics::STEP_FILE);
    state::set_step_path(&step_path.to_string_lossy());
}

/// `nativeDiag(String msg)`: append one line to the diag log.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeDiag(
    mut env: JNIEnv,
    _class: JClass,
    msg: JString,
) {
    let text = jstring_to_string(&mut env, &msg);
    state::diag_log(&text);
}

/// `nativePulse(String event)`: send one telemetry pulse on a
/// fresh background thread (pa-telemetry is synchronous; the
/// Java ran its sends on an executor the same way).
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativePulse(
    mut env: JNIEnv,
    _class: JClass,
    event: JString,
) {
    let event_text = jstring_to_string(&mut env, &event);
    let Some(parts) = state::with_state(|s| {
        (
            s.files_dir.clone(),
            s.settings.clone(),
            s.app_version.clone(),
            s.device.clone(),
            s.android_release.clone(),
        )
    }) else {
        return;
    };
    let (files_dir, settings, app_version, device, android_release) = parts;
    std::thread::spawn(move || {
        let telemetry = Telemetry::new(files_dir, settings.clone());
        let poster = UreqPoster::new(&settings);
        telemetry.send(
            &event_text,
            &app_version,
            &device,
            &android_release,
            &poster,
        );
    });
}

/// `nativePulseIsOn()`: the persisted pulse switch. Before
/// setup, the Java default applies: on.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativePulseIsOn(
    _env: JNIEnv,
    _class: JClass,
) -> jboolean {
    match state::with_state(|s| s.telemetry.is_on()) {
        Some(true) | None => JNI_TRUE,
        Some(false) => JNI_FALSE,
    }
}

/// `nativePulseSetOn(boolean on)`: persist the pulse switch.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativePulseSetOn(
    _env: JNIEnv,
    _class: JClass,
    on: jboolean,
) {
    state::with_state(|s| s.telemetry.set_on(on == JNI_TRUE));
}

/// `nativeHeartbeatMs()`: the heartbeat delay from settings.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeHeartbeatMs(
    _env: JNIEnv,
    _class: JClass,
) -> jlong {
    state::settings_or_default().heartbeat_ms as jlong
}

/// `nativeUpdateForegroundJson()`: the foreground update
/// check cadence settings as one JSON object
/// (`initialDelayMs`, `retryDelaysMs`, `successCooldownMs`,
/// `releaseBaseUrl`), read by ForegroundUpdateChecks and
/// UpdatePrompt. The values live in the named settings
/// (`update_foreground_*`, `update_release_base_url`); the
/// shell holds no literals for them.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeUpdateForegroundJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
) -> JString<'local> {
    let s = state::settings_or_default();
    let json = serde_json::json!({
        "initialDelayMs": s.update_foreground_initial_delay_ms,
        "retryDelaysMs": s.update_foreground_retry_delays_ms,
        "successCooldownMs": s.update_foreground_success_cooldown_ms,
        "releaseBaseUrl": s.update_release_base_url,
    })
    .to_string();
    string_to_jstring(&mut env, &json)
}

/// `nativeRunHeartbeatMs()`: the run heartbeat delay from
/// settings, the cadence of the shell's run timer while a
/// run is active.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeRunHeartbeatMs(
    _env: JNIEnv,
    _class: JClass,
) -> jlong {
    state::settings_or_default().run_heartbeat_ms as jlong
}

/// `nativeMaxTokens()`: the per-reply token cap from settings.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeMaxTokens(
    _env: JNIEnv,
    _class: JClass,
) -> jint {
    state::settings_or_default().max_tokens as jint
}

/// `nativeEstimateTokens(String text)`: the harness token
/// estimator (pa-agent-loop `estimate_tokens`: characters
/// divided by 4, rounding up) exposed to the shell, so the
/// Pal editor's live count beside each section cap is the
/// same estimate the context budgeting code runs on. The
/// count is a gauge for the editor; the character caps in
/// pa-pals stay the enforcing limit. An unreadable input
/// string reads as empty through `jstring_to_string`, so a
/// bad call answers 0, never a panic.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeEstimateTokens(
    mut env: JNIEnv,
    _class: JClass,
    text: JString,
) -> jlong {
    let input = jstring_to_string(&mut env, &text);
    pa_agent_loop::estimate_tokens(&input) as jlong
}

/// `nativeLastGenerateThought()`: whether the last generate
/// produced a think block.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeLastGenerateThought(
    _env: JNIEnv,
    _class: JClass,
) -> jboolean {
    match state::with_state(|s| s.last_thought) {
        Some(true) => JNI_TRUE,
        _ => JNI_FALSE,
    }
}

/// `nativeChooserJson(long totalRamBytes)`: the model chooser
/// as a JSON array string (see `crate::chooser`).
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeChooserJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    total_ram_bytes: jlong,
) -> JString<'local> {
    let settings = state::settings_or_default();
    let json = chooser_json(total_ram_bytes.max(0) as u64, &settings);
    string_to_jstring(&mut env, &json)
}

/// `nativeResolveSelection(String savedFileName)`: the file
/// name of the model to use from what is on disk, or "".
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeResolveSelection<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    saved_file_name: JString<'local>,
) -> JString<'local> {
    let saved = jstring_to_string(&mut env, &saved_file_name);
    let mut result = String::new();
    if let Some(files_dir) = state::with_state(|s| s.files_dir.clone()) {
        let mut listing: Vec<(String, u64)> = Vec::new();
        if let Ok(entries) = std::fs::read_dir(&files_dir) {
            for entry in entries.flatten() {
                let is_file = entry.file_type().map(|t| t.is_file()).unwrap_or(false);
                if !is_file {
                    continue;
                }
                let size = entry.metadata().map(|m| m.len()).unwrap_or(0);
                listing.push((entry.file_name().to_string_lossy().into_owned(), size));
            }
        }
        let saved_ref = if saved.is_empty() {
            None
        } else {
            Some(saved.as_str())
        };
        if let Some(entry) = resolve_selection(saved_ref, &listing) {
            result = entry.file_name.to_string();
        }
    }
    string_to_jstring(&mut env, &result)
}
