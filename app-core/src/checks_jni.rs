//! The run checks `Core` JNI exports (Phase 16,
//! 0.36.125): the native methods declared in
//! `app-android/src/net/itak/phoneagent/Core.java` for
//! reading and saving the built-in run check settings
//! from the Checks screen: the master switch, the
//! auto-run switch, the fail severity, and the per-pack
//! toggles.
//!
//! The exports are thin wires like the ones in
//! `crate::output_rules_jni`: reads come from the live
//! settings (`state::settings_or_default`, plain
//! defaults when setup has not run), and setters persist
//! through the same save path the output rules use
//! (`state::with_state` and `settings.save` to
//! `files_dir/settings.json`). No check logic lives
//! here; the engine is pa-run-checks and the run driver
//! reads the same settings. Setters fail closed: a
//! refused value or a failed save returns false with a
//! diag line and leaves the persisted settings as they
//! were.

use jni::objects::{JClass, JString};
use jni::sys::{jboolean, JNI_FALSE, JNI_TRUE};
use jni::JNIEnv;

use crate::json_help::{jstring_to_string, string_to_jstring};
use crate::state;

/// The severity words the fail severity setting accepts,
/// in ladder order.
const FAIL_SEVERITIES: [&str; 4] = ["low", "medium", "high", "critical"];

/// Apply one run check setting change and persist the
/// settings through the same save path the output rules
/// use, in the shape of `save_output_rule_setting` in
/// `crate::output_rules_jni`. The apply step returns
/// false to refuse the value (an unrecognized severity
/// word, an unknown pack id); a refusal returns false
/// with a diag line and leaves the persisted settings
/// untouched, as does a failed save.
fn save_check_setting(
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
            state::diag_log(&format!("run checks: {what} saved"));
            JNI_TRUE
        }
        Some(None) => {
            state::diag_log(&format!(
                "run checks: {what} refused, the value is not one this setting accepts"
            ));
            JNI_FALSE
        }
        _ => {
            state::diag_log(&format!(
                "run checks: {what} save failed, the settings could not be written"
            ));
            JNI_FALSE
        }
    }
}

/// `nativeChecksEnabled()`: the current state of the
/// run checks master switch, read from the live
/// settings (plain defaults when setup has not run), for
/// the Checks screen's switch row.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeChecksEnabled(
    _env: JNIEnv,
    _class: JClass,
) -> jboolean {
    if state::settings_or_default().checks_enabled {
        JNI_TRUE
    } else {
        JNI_FALSE
    }
}

/// `nativeSetChecksEnabled(boolean enabled)`: set the
/// run checks master switch and persist the settings.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeSetChecksEnabled(
    _env: JNIEnv,
    _class: JClass,
    enabled: jboolean,
) -> jboolean {
    let flag = enabled == JNI_TRUE;
    save_check_setting("checks_enabled", move |settings| {
        settings.checks_enabled = flag;
        true
    })
}

/// `nativeChecksAutoRun()`: the current state of the
/// run checks auto-run switch, read from the live
/// settings the same way as the master switch read.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeChecksAutoRun(
    _env: JNIEnv,
    _class: JClass,
) -> jboolean {
    if state::settings_or_default().checks_auto_run {
        JNI_TRUE
    } else {
        JNI_FALSE
    }
}

/// `nativeSetChecksAutoRun(boolean enabled)`: set the
/// run checks auto-run switch and persist the settings.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeSetChecksAutoRun(
    _env: JNIEnv,
    _class: JClass,
    enabled: jboolean,
) -> jboolean {
    let flag = enabled == JNI_TRUE;
    save_check_setting("checks_auto_run", move |settings| {
        settings.checks_auto_run = flag;
        true
    })
}

/// `nativeChecksFailSeverity()`: the stored fail
/// severity word, read from the live settings, for the
/// Checks screen's severity row.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeChecksFailSeverity<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
) -> JString<'local> {
    let severity = state::settings_or_default().checks_fail_severity;
    string_to_jstring(&mut env, &severity)
}

/// `nativeSetChecksFailSeverity(String severity)`: set
/// the fail severity and persist the settings. Only
/// "low", "medium", "high", and "critical" are accepted
/// (case-insensitive input, stored lowercase); anything
/// else refuses: false, a diag line, and the settings
/// untouched.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeSetChecksFailSeverity<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    severity: JString<'local>,
) -> jboolean {
    let word = jstring_to_string(&mut env, &severity).to_lowercase();
    save_check_setting("checks_fail_severity", move |settings| {
        if !FAIL_SEVERITIES.contains(&word.as_str()) {
            return false;
        }
        settings.checks_fail_severity = word;
        true
    })
}

/// `nativeCheckPacksJson()`: the pack list for the
/// Checks screen as one JSON array over
/// `pa_run_checks::packs::all_packs()`, each entry
/// `{ "id", "name", "blurb", "enabled" }`, where enabled
/// says the pack id is not in the settings'
/// `checks_disabled_packs` list.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeCheckPacksJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
) -> JString<'local> {
    let settings = state::settings_or_default();
    let packs: Vec<serde_json::Value> = pa_run_checks::packs::all_packs()
        .iter()
        .map(|meta| {
            serde_json::json!({
                "id": meta.id,
                "name": meta.name,
                "blurb": meta.blurb,
                "enabled": !settings.checks_disabled_packs.iter().any(|d| d == meta.id),
            })
        })
        .collect();
    string_to_jstring(&mut env, &serde_json::to_string(&packs).unwrap_or_default())
}

/// `nativeSetCheckPackEnabled(String id, boolean
/// enabled)`: set one pack's toggle and persist the
/// settings. Enabling removes the id from
/// `checks_disabled_packs`; disabling adds it if
/// absent. An unknown pack id refuses: false, a diag
/// line, and the settings untouched.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeSetCheckPackEnabled<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    id: JString<'local>,
    enabled: jboolean,
) -> jboolean {
    let pack_id = jstring_to_string(&mut env, &id);
    let flag = enabled == JNI_TRUE;
    save_check_setting("checks_disabled_packs", move |settings| {
        if pa_run_checks::packs::pack_meta(&pack_id).is_none() {
            return false;
        }
        if flag {
            settings.checks_disabled_packs.retain(|d| d != &pack_id);
        } else if !settings.checks_disabled_packs.contains(&pack_id) {
            settings.checks_disabled_packs.push(pack_id.clone());
        }
        true
    })
}
