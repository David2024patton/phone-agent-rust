//! The virtual display `Core` JNI export (Phase 8): the
//! native virtual display method declared in
//! `app-android/src/net/itak/phoneagent/Core.java`.
//!
//! The export is a thin wire like the ones in
//! `crate::perception_jni`: gather the arguments, call
//! pa-virtual-display (module 11-virtual-display, which
//! owns the session policy), and hand the result back as
//! JSON. The logic that lives here is only what this
//! crate owns by design: the mapping from 01-config
//! settings into the crate's `VirtualDisplayConfig`, and
//! the tolerant reading of the shell's measured facts.
//!
//! Secret handling, stated once for the whole file: no
//! fact value ever reaches a diagnostic line. The only
//! line logged is the policy's own diag line, which by
//! that crate's contract carries the event and state
//! words and nothing else; the foreground package the
//! facts carry never appears in it.

use jni::objects::{JClass, JString};
use jni::JNIEnv;
use pa_config::Settings;
use pa_virtual_display::{ProbeFacts, SessionEvent, SessionState, VirtualDisplayConfig};

use crate::json_help::{jstring_to_string, string_to_jstring};
use crate::state;

/// Map the current settings into the virtual display
/// crate's own config shape. The crate never reads
/// 01-config itself; this is the one place the two meet.
fn virtual_display_config(settings: &Settings) -> VirtualDisplayConfig {
    VirtualDisplayConfig {
        enabled: settings.virtual_display_enabled,
        background_work_enabled: settings.hands_background_work_enabled,
        idle_timeout_secs: settings.vd_session_idle_timeout_secs,
    }
}

/// Read the shell's measured facts out of one JSON
/// string, tolerantly: a field that is missing or carries
/// the wrong shape takes its default, and a body that
/// does not parse as a JSON object at all yields the
/// default facts, so a broken probe still steps the
/// policy instead of wedging the session surface.
fn parse_facts(text: &str) -> ProbeFacts {
    let mut facts = ProbeFacts::default();
    let Ok(value) = serde_json::from_str::<serde_json::Value>(text) else {
        return facts;
    };
    if !value.is_object() {
        return facts;
    }
    if let Some(flag) = value
        .get("shizuku_installed")
        .and_then(|field| field.as_bool())
    {
        facts.shizuku_installed = flag;
    }
    if let Some(flag) = value.get("shizuku_alive").and_then(|field| field.as_bool()) {
        facts.shizuku_alive = flag;
    }
    if let Some(flag) = value
        .get("permission_granted")
        .and_then(|field| field.as_bool())
    {
        facts.permission_granted = flag;
    }
    if let Some(count) = value
        .get("boot_count")
        .and_then(|field| field.as_u64())
        .and_then(|count| u32::try_from(count).ok())
    {
        facts.boot_count = count;
    }
    facts.paired_boot_count = value
        .get("paired_boot_count")
        .and_then(|field| field.as_u64())
        .and_then(|count| u32::try_from(count).ok());
    if let Some(flag) = value
        .get("session_active")
        .and_then(|field| field.as_bool())
    {
        facts.session_active = flag;
    }
    facts.display_id = value
        .get("display_id")
        .and_then(|field| field.as_i64())
        .and_then(|id| i32::try_from(id).ok());
    if let Some(package) = value
        .get("foreground_package")
        .and_then(|field| field.as_str())
    {
        facts.foreground_package = package.to_owned();
    }
    facts
}

/// The answer handed back when a state or event word
/// names nothing the policy knows: the shell's own state
/// word comes back unchanged, with no input allowed and
/// no repair prompt, so the shell keeps its word and
/// nothing about the session moves.
fn refused_json(state_word: &str) -> String {
    serde_json::json!({
        "state": state_word,
        "user_line": "",
        "diag_line": "",
        "input_allowed": false,
        "prompt_repair": false,
    })
    .to_string()
}

/// `nativeVirtualDisplayStep(String stateWord, String
/// eventWord, String factsJson)`: step the virtual
/// display session policy once. The shell reports where
/// the session stands, what happened, and the facts it
/// measured; the policy answers with the new state, a
/// line for the user, a line for diagnostics, whether
/// input is allowed, and whether the user should be
/// prompted to repair the Shizuku pairing. An unknown
/// state or event word changes nothing: the input state
/// word is handed back with input off and a diag line
/// says the word was not recognized.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeVirtualDisplayStep<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    state_word: JString<'local>,
    event_word: JString<'local>,
    facts_json: JString<'local>,
) -> JString<'local> {
    let state_word = jstring_to_string(&mut env, &state_word);
    let event_word = jstring_to_string(&mut env, &event_word);
    let facts_text = jstring_to_string(&mut env, &facts_json);
    let Some(session_state) = SessionState::from_word(&state_word) else {
        state::diag_log("virtual display: step refused, the state word was not recognized");
        return string_to_jstring(&mut env, &refused_json(&state_word));
    };
    let Some(event) = SessionEvent::from_word(&event_word) else {
        state::diag_log("virtual display: step refused, the event word was not recognized");
        return string_to_jstring(&mut env, &refused_json(&state_word));
    };
    let facts = parse_facts(&facts_text);
    let settings = state::settings_or_default();
    let step = pa_virtual_display::step(
        session_state,
        event,
        &facts,
        &virtual_display_config(&settings),
    );
    state::diag_log(&step.diag_line);
    let json = serde_json::json!({
        "state": step.state.as_str(),
        "user_line": step.user_line,
        "diag_line": step.diag_line,
        "input_allowed": step.input_allowed,
        "prompt_repair": step.prompt_repair,
    })
    .to_string();
    string_to_jstring(&mut env, &json)
}
