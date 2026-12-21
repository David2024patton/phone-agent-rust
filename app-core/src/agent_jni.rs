//! The agent loop `Core` JNI exports: the native agent
//! methods declared in
//! `app-android/src/net/itak/phoneagent/Core.java`.
//!
//! Every export is a thin wire like the ones in
//! `crate::router_jni`: gather the arguments, call
//! pa-agent-loop (module 07-agent-loop, which owns the
//! behavior), and hand the result back as JSON. No agent
//! logic lives here.
//!
//! Agent sessions are stateful like router sessions: a
//! session is created with `nativeAgentBegin`, fed outcome
//! reports as steps finish, steered with commands, and
//! closed with `nativeAgentEnd`. Sessions live in a static
//! map keyed by an opaque `jlong` handle the shell holds.
//! An unknown handle is a plain fail action JSON (or "{}"
//! for the assembly read, or a no-op on end), never a
//! panic, exactly like a missing setup elsewhere in this
//! crate.

use std::collections::HashMap;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Mutex, OnceLock};

use jni::objects::{JClass, JString};
use jni::sys::jlong;
use jni::JNIEnv;
use pa_agent_loop::AgentSession;

use crate::github_jni::GithubToolRegistry;
use crate::json_help::{jstring_to_string, string_to_jstring};
use crate::state;

/// Live agent sessions by handle.
static SESSIONS: OnceLock<Mutex<HashMap<jlong, AgentSession>>> = OnceLock::new();

/// Next agent handle to hand out. Handles start at 1 so 0
/// can mean "no session" on the Java side.
static NEXT_AGENT_ID: AtomicI64 = AtomicI64::new(1);

/// The fail action handed back when a call names a handle
/// whose session is gone (ended, or never begun).
const GONE_ACTION: &str = "{\"action\":\"failed\",\"state\":\"failed\",\"class\":\"failure\",\"message\":\"The agent session is gone.\",\"trail\":[],\"pulses\":[]}";

/// Lock the session map, building it on first use. A
/// poisoned lock still yields its contents; one bad agent
/// call must not wedge the rest.
fn sessions() -> std::sync::MutexGuard<'static, HashMap<jlong, AgentSession>> {
    SESSIONS
        .get_or_init(|| Mutex::new(HashMap::new()))
        .lock()
        .unwrap_or_else(|e| e.into_inner())
}

/// Drain an action JSON's "trail" lines into the
/// diagnostic log, one diag line per trail entry. Returns
/// false when the action JSON does not parse; the caller
/// then hands the raw string back unchanged.
fn log_trail(action_json: &str) -> bool {
    let parsed: serde_json::Value = match serde_json::from_str(action_json) {
        Ok(value) => value,
        Err(_) => {
            state::diag_log("agent: action JSON did not parse, trail not logged");
            return false;
        }
    };
    if let Some(trail) = parsed.get("trail").and_then(|t| t.as_array()) {
        for line in trail.iter().filter_map(|t| t.as_str()) {
            state::diag_log(line);
        }
    }
    true
}

/// Run one step call (`report`, `report_compaction`, or
/// `command`) against the session under `handle` and
/// return its next action JSON, trail drained to the diag
/// log. An unknown handle returns the plain fail action
/// saying the session is gone, never a panic.
fn next_action(handle: jlong, input: &str, call: fn(&mut AgentSession, &str) -> String) -> String {
    let action_json = {
        let mut map = sessions();
        match map.get_mut(&handle) {
            Some(session) => call(session, input),
            None => return GONE_ACTION.to_string(),
        }
    };
    log_trail(&action_json);
    action_json
}

/// `nativeAgentBegin(String beginJson)`: open an agent
/// session from the begin JSON and return `{"handle":N,
/// "action":..}` where the action is the loop's first
/// action JSON object. If that action JSON does not parse,
/// it is handed back raw, the router begin pattern.
///
/// The begin JSON may also carry `"github_tools"` (bool)
/// and `"github_token"` (string, may be absent). When
/// `github_tools` is true and the GitHub connector is
/// switched on in settings, a composite registry is
/// installed on the session before the first action is
/// handed back: GitHub tool names run through
/// pa-connector-github, and every other name falls
/// through to the empty registry's answer. The token
/// lives only in that registry's memory for the run; it
/// is never logged and never put in an action JSON or a
/// trail line. When `github_tools` is absent or false,
/// behavior is exactly as before.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeAgentBegin<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    begin_json: JString<'local>,
) -> JString<'local> {
    let begin_text = jstring_to_string(&mut env, &begin_json);
    let settings = state::settings_or_default();
    let begin_value: serde_json::Value =
        serde_json::from_str(&begin_text).unwrap_or(serde_json::Value::Null);
    let github_tools = begin_value
        .get("github_tools")
        .and_then(|flag| flag.as_bool())
        .unwrap_or(false);
    let github_token = begin_value
        .get("github_token")
        .and_then(|token| token.as_str())
        .map(str::to_owned);
    let (mut session, action_json) = AgentSession::begin(&begin_text, &settings);
    if github_tools && settings.github_enabled {
        session.set_registry(Box::new(GithubToolRegistry::new(&settings, github_token)));
        state::diag_log("agent: github tool family installed for this run");
    } else if github_tools {
        state::diag_log(
            "agent: github tools were asked for but github_enabled is false, so no github registry was installed",
        );
    }
    let id = NEXT_AGENT_ID.fetch_add(1, Ordering::Relaxed);
    sessions().insert(id, session);
    if !log_trail(&action_json) {
        return string_to_jstring(&mut env, &action_json);
    }
    let action: serde_json::Value =
        serde_json::from_str(&action_json).unwrap_or(serde_json::Value::Null);
    let json = serde_json::json!({ "handle": id, "action": action }).to_string();
    string_to_jstring(&mut env, &json)
}

/// `nativeAgentReport(long handle, String outcomeJson)`:
/// report one step's outcome and return the loop's next
/// action JSON. An unknown handle returns a fail action
/// saying the session is gone, never a panic.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeAgentReport<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    handle: jlong,
    outcome_json: JString<'local>,
) -> JString<'local> {
    let outcome_text = jstring_to_string(&mut env, &outcome_json);
    let action_json = next_action(handle, &outcome_text, AgentSession::report);
    string_to_jstring(&mut env, &action_json)
}

/// `nativeAgentReportCompaction(long handle, String
/// outcomeJson)`: report a compaction outcome and return
/// the loop's next action JSON. An unknown handle returns
/// a fail action saying the session is gone, never a
/// panic.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeAgentReportCompaction<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    handle: jlong,
    outcome_json: JString<'local>,
) -> JString<'local> {
    let outcome_text = jstring_to_string(&mut env, &outcome_json);
    let action_json = next_action(handle, &outcome_text, AgentSession::report_compaction);
    string_to_jstring(&mut env, &action_json)
}

/// `nativeAgentCommand(long handle, String commandJson)`:
/// send one command (pause, resume, approve or reject the
/// plan, and the rest) and return the loop's next action
/// JSON. An unknown handle returns a fail action saying
/// the session is gone, never a panic.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeAgentCommand<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    handle: jlong,
    command_json: JString<'local>,
) -> JString<'local> {
    let command_text = jstring_to_string(&mut env, &command_json);
    let action_json = next_action(handle, &command_text, AgentSession::command);
    string_to_jstring(&mut env, &action_json)
}

/// `nativeAgentAssembly(long handle)`: the context
/// assembly report from begin, as a JSON string. "{}" for
/// an unknown handle or a session with no assembly yet.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeAgentAssembly<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    handle: jlong,
) -> JString<'local> {
    let json = sessions()
        .get(&handle)
        .and_then(|session| session.last_assembly())
        .map(|assembly| assembly.to_string())
        .unwrap_or_else(|| "{}".to_string());
    string_to_jstring(&mut env, &json)
}

/// `nativeAgentConfigJson()`: the agent loop's standing
/// settings from the Rust config, as one JSON object. No
/// session handle: these are the loaded settings the
/// Context sheet's Recovery tab reads its compaction rule
/// rows from, not one run's state.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeAgentConfigJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
) -> JString<'local> {
    let settings = state::settings_or_default();
    let json = serde_json::json!({
        "agent_loop_enabled": settings.agent_loop_enabled,
        "plan_mode_enabled": settings.plan_mode_enabled,
        "dual_planning_enabled": settings.dual_planning_enabled,
        "chat_tool_call_grouping": settings.chat_tool_call_grouping,
        "compaction_enabled": settings.compaction_enabled,
        "agent_max_steps": settings.agent_max_steps,
        "agent_turn_token_budget": settings.agent_turn_token_budget,
        "compaction_trigger_fraction": settings.compaction_trigger_fraction,
        "compaction_summary_max_tokens": settings.compaction_summary_max_tokens,
        "compaction_keep_recent_messages": settings.compaction_keep_recent_messages,
        "github_family_token_estimate": settings.github_family_token_estimate,
    })
    .to_string();
    string_to_jstring(&mut env, &json)
}

/// `nativeAgentEnd(long handle)`: close the session.
/// Ending an unknown handle is a no-op.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeAgentEnd(
    _env: JNIEnv,
    _class: JClass,
    handle: jlong,
) {
    sessions().remove(&handle);
}
