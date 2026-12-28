//! The output rules `Core` JNI exports (Phase 17): the
//! native methods declared in
//! `app-android/src/net/itak/phoneagent/Core.java` for
//! filtering one completed assistant text through the
//! harness output rules before it renders, for saving
//! the two output rule switches from the settings
//! screen, and for reading their current state back.
//!
//! The export is a thin wire like the ones in
//! `crate::voice_config_jni`: read the live settings,
//! hand the two output rule switches and the text to
//! the crate that owns the transform
//! (pa-output-rules), and hand the result back. No
//! filter logic lives here. The wire fails open: the
//! settings come from `state::settings_or_default`,
//! which yields plain defaults when setup has not run,
//! and an unreadable input string reads as empty
//! through `jstring_to_string`, so a bad call can never
//! take the app down or lose a reply that exists.

use jni::objects::{JClass, JString};
use jni::sys::{jboolean, JNI_FALSE, JNI_TRUE};
use jni::JNIEnv;
use pa_output_rules::{filter_assistant_text_with_log, OutputRules};

use crate::json_help::{jstring_to_string, string_to_jstring};
use crate::state;

/// `nativeFilterAssistantText(String text)`: the text
/// filtered through the output rules read from the
/// live settings: the master switch
/// `output_rules_enabled` and the dash rule switch
/// `output_rule_no_em_dash`. When either switch is
/// off, the crate returns the input unchanged, byte
/// for byte. A rewrite is recorded in the diagnostic
/// log by the crate's log callback, never the text
/// itself.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeFilterAssistantText<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    text: JString<'local>,
) -> JString<'local> {
    let input = jstring_to_string(&mut env, &text);
    let settings = state::settings_or_default();
    let rules = OutputRules {
        output_rules_enabled: settings.output_rules_enabled,
        output_rule_no_em_dash: settings.output_rule_no_em_dash,
    };
    let filtered = filter_assistant_text_with_log(&input, &rules, &|line| {
        state::diag_log(line);
    });
    string_to_jstring(&mut env, &filtered)
}

/// Apply one output rule setting change and persist the
/// settings through the same save path the voice settings
/// use (`files_dir/settings.json`), in the shape of
/// `save_voice_setting` in `crate::voice_config_jni`.
/// Returns true when the settings were written; any
/// failure returns false with a diag line and leaves the
/// persisted settings as they were.
fn save_output_rule_setting(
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
            state::diag_log(&format!("output rules: {what} saved"));
            JNI_TRUE
        }
        Some(None) => {
            state::diag_log(&format!(
                "output rules: {what} refused, the value is not one this setting accepts"
            ));
            JNI_FALSE
        }
        _ => {
            state::diag_log(&format!(
                "output rules: {what} save failed, the settings could not be written"
            ));
            JNI_FALSE
        }
    }
}

/// `nativeSetOutputRulesEnabled(boolean enabled)`: set
/// the output rules master switch and persist the
/// settings.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeSetOutputRulesEnabled(
    _env: JNIEnv,
    _class: JClass,
    enabled: jboolean,
) -> jboolean {
    let flag = enabled == JNI_TRUE;
    save_output_rule_setting("output_rules_enabled", move |settings| {
        settings.output_rules_enabled = flag;
        true
    })
}

/// `nativeSetOutputRuleNoEmDash(boolean enabled)`: set
/// the no em dash rule switch and persist the settings.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeSetOutputRuleNoEmDash(
    _env: JNIEnv,
    _class: JClass,
    enabled: jboolean,
) -> jboolean {
    let flag = enabled == JNI_TRUE;
    save_output_rule_setting("output_rule_no_em_dash", move |settings| {
        settings.output_rule_no_em_dash = flag;
        true
    })
}

/// `nativeOutputRulesEnabled()`: the current state of
/// the output rules master switch, read from the live
/// settings (plain defaults when setup has not run), for
/// the settings screen's switch row.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeOutputRulesEnabled(
    _env: JNIEnv,
    _class: JClass,
) -> jboolean {
    if state::settings_or_default().output_rules_enabled {
        JNI_TRUE
    } else {
        JNI_FALSE
    }
}

/// `nativeOutputRuleNoEmDash()`: the current state of
/// the no em dash rule switch, read from the live
/// settings the same way as the master switch read.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeOutputRuleNoEmDash(
    _env: JNIEnv,
    _class: JClass,
) -> jboolean {
    if state::settings_or_default().output_rule_no_em_dash {
        JNI_TRUE
    } else {
        JNI_FALSE
    }
}
