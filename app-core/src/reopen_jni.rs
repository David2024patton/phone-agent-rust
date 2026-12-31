//! JNI seam for the reopen decision (0.36.114; the room
//! return of 0.36.135 rides the same doors). Three doors,
//! all thin: read the named switch
//! (`reopen_last_conversation_enabled`), save the named
//! switch (the `save_brief_setting` shape: mutate
//! `state.settings`, persist to `files_dir/settings.json`,
//! diag every outcome), and decide the route from the
//! facts the shell supplies (a remembered thread id from
//! its prefs road and its thread store check). Two
//! arrivals ask: the cold start (the one global
//! remembered id) and a room entry (that room's own
//! remembered id). The decision itself lives in
//! `crate::reopen` and is unit tested there. Diagnostics
//! carry reason names and counts only, never a thread
//! id, title, or content.

use jni::objects::{JClass, JString};
use jni::sys::{jboolean, JNI_FALSE, JNI_TRUE};
use jni::JNIEnv;
use serde_json::json;

use crate::json_help::{jstring_to_string, string_to_jstring};
use crate::reopen::{decide_start, StartRoute};
use crate::state;

/// `nativeReopenLastConversationEnabled()`: the persisted
/// reopen switch. Before setup, the setting's own default
/// applies: on (the nativePulseIsOn shape).
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeReopenLastConversationEnabled(
    _env: JNIEnv,
    _class: JClass,
) -> jboolean {
    match state::with_state(|s| s.settings.reopen_last_conversation_enabled) {
        Some(true) | None => JNI_TRUE,
        Some(false) => JNI_FALSE,
    }
}

/// `nativeSetReopenLastConversationEnabled(boolean on)`:
/// persist the reopen switch through the settings save
/// road. True only when the core says the save landed.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeSetReopenLastConversationEnabled(
    _env: JNIEnv,
    _class: JClass,
    on: jboolean,
) -> jboolean {
    let want = on == JNI_TRUE;
    let saved = state::with_state(|state| {
        state.settings.reopen_last_conversation_enabled = want;
        state
            .settings
            .save(&state.files_dir.join("settings.json"))
            .is_ok()
    });
    match saved {
        Some(true) => {
            state::diag_log(&format!(
                "reopen: switch saved {}",
                if want { "on" } else { "off" }
            ));
            JNI_TRUE
        }
        _ => {
            state::diag_log("reopen: switch save failed");
            JNI_FALSE
        }
    }
}

/// `nativeReopenDecisionJson(String lastThreadId, boolean
/// threadExists)`: the route as one JSON object,
/// `{"route":"thread","threadId":...,"reason":"remembered"}`
/// or `{"route":"home","reason":...}`. Read by the shell's
/// ReopenLast helper at cold start and on a room entry
/// (0.36.135); the facts differ per arrival, the decision
/// does not. The diag line names the reason only.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeReopenDecisionJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    last_thread_id: JString<'local>,
    thread_exists: jboolean,
) -> JString<'local> {
    let id = jstring_to_string(&mut env, &last_thread_id);
    let enabled = state::settings_or_default().reopen_last_conversation_enabled;
    let (route, reason) = decide_start(enabled, &id, thread_exists == JNI_TRUE);
    state::diag_log(&format!("reopen: decision {}", reason.name()));
    let body = match route {
        StartRoute::Thread(thread_id) => json!({
            "route": "thread",
            "threadId": thread_id,
            "reason": reason.name(),
        }),
        StartRoute::Home => json!({
            "route": "home",
            "reason": reason.name(),
        }),
    };
    string_to_jstring(&mut env, &body.to_string())
}
