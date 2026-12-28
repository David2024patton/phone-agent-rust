//! The plain-chat compaction `Core` JNI exports (U9):
//! the native methods declared in
//! `app-android/src/net/itak/phoneagent/Core.java` that
//! let the plain-chat shell (ChatRunner, through its
//! PlainChatCompactor) drive the existing compaction
//! road in pa-agent-loop (core/07-agent-loop,
//! plain_compact module) for one plain turn.
//!
//! Every export is a thin wire like the ones in
//! `crate::agent_jni`: gather the arguments, call
//! pa-agent-loop, and hand the result back as JSON. No
//! compaction logic lives here. Plans are stateful like
//! agent sessions: a plan is created with
//! `nativePlainCompactStart`, fed summary outcomes with
//! `nativePlainCompactReport`, and dropped with
//! `nativePlainCompactEnd` or when it settles. Plans live
//! in a static map keyed by an opaque `jlong` handle the
//! shell holds. An unknown handle answers a plain failed
//! JSON, never a panic.
//!
//! The step JSON shapes:
//! - `{"kind":"not_needed","tokens":N}` from a start that
//!   needs no compaction.
//! - `{"kind":"call","handle":H,"messagesJson":"...",
//!   "outputTokens":N,"progress":"..."}`: run one summary
//!   call with these messages and this token budget.
//! - `{"kind":"done","historyJson":"...","fallback":B,
//!   "note":"...","stillOver":B,"tooLargeLine":"..."}`:
//!   the compaction landed; the history is the rebuilt
//!   model-facing history for the turn.
//! - `{"kind":"failed","reason":"..."}`: the compaction
//!   failed plainly; the history is unchanged.
//!
//! Diagnostics go to the diag channel with counts only.
//! No message text, summary text, or prompt text ever
//! rides a diag line or a telemetry pulse from here; the
//! shell pulses event names only.

use std::collections::HashMap;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Mutex, OnceLock};

use jni::objects::{JClass, JString};
use jni::sys::{jboolean, jlong, JNI_TRUE};
use jni::JNIEnv;
use pa_agent_loop::{PlainCompaction, PlainStart, PlainStep};
use serde_json::{json, Value};

use crate::json_help::{jstring_to_string, string_to_jstring};
use crate::state;

/// Live plain compaction plans by handle.
static PLANS: OnceLock<Mutex<HashMap<jlong, PlainCompaction>>> = OnceLock::new();

/// Next plan handle to hand out. Handles start at 1 so 0
/// can mean "no plan" on the Java side.
static NEXT_PLAN_ID: AtomicI64 = AtomicI64::new(1);

fn plans() -> &'static Mutex<HashMap<jlong, PlainCompaction>> {
    PLANS.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Parse one history JSON array into message values. A
/// document that does not parse, or parses to something
/// that is not an array, reads as an empty history, with
/// a diag line: the caller then sees not_needed or the
/// previous behavior, never a crash.
fn parse_history(history_json: &str) -> Vec<Value> {
    match serde_json::from_str::<Value>(history_json) {
        Ok(Value::Array(rows)) => rows,
        Ok(_) => {
            state::diag_log("plain compaction: the history document is not an array");
            Vec::new()
        }
        Err(e) => {
            state::diag_log(&format!(
                "plain compaction: the history document did not parse ({e})"
            ));
            Vec::new()
        }
    }
}

/// The wire shape of one plan step.
fn step_json(handle: jlong, step: &PlainStep) -> String {
    match step {
        PlainStep::Call {
            messages,
            output_tokens,
            progress,
        } => json!({
            "kind": "call",
            "handle": handle,
            "messagesJson": Value::Array(messages.clone()).to_string(),
            "outputTokens": output_tokens,
            "progress": progress,
        })
        .to_string(),
        PlainStep::Done {
            history,
            fallback,
            note,
            still_over,
        } => json!({
            "kind": "done",
            "historyJson": Value::Array(history.clone()).to_string(),
            "fallback": fallback,
            "note": note,
            "stillOver": still_over,
            "tooLargeLine": pa_agent_loop::PLAIN_TOO_LARGE_LINE,
        })
        .to_string(),
        PlainStep::Failed(reason) => json!({
            "kind": "failed",
            "reason": reason,
        })
        .to_string(),
    }
}

/// `nativePlainCompactStart(String historyJson, long
/// windowTokens)`: check one plain history against one
/// window. Answers not_needed when no compaction is due,
/// the first summary call when one is, and failed when a
/// due compaction cannot even start.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativePlainCompactStart<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    history_json: JString<'local>,
    window_tokens: jlong,
) -> JString<'local> {
    let input = jstring_to_string(&mut env, &history_json);
    let messages = parse_history(&input);
    let settings = state::settings_or_default();
    let window = window_tokens.max(0) as u64;
    let out = match PlainCompaction::start(&messages, window, &settings) {
        Ok(PlainStart::NotNeeded(tokens)) => {
            json!({ "kind": "not_needed", "tokens": tokens }).to_string()
        }
        Ok(PlainStart::Started(compaction)) => {
            let first = compaction.current();
            let handle = NEXT_PLAN_ID.fetch_add(1, Ordering::SeqCst);
            state::diag_log(&format!(
                "plain compaction: started, messages={} window={}",
                messages.len(),
                window
            ));
            if let Ok(mut map) = plans().lock() {
                map.insert(handle, *compaction);
            }
            step_json(handle, &first)
        }
        Err(step) => {
            state::diag_log("plain compaction: a due compaction could not start");
            step_json(0, &step)
        }
    };
    string_to_jstring(&mut env, &out)
}

/// `nativePlainCompactReport(long handle, boolean ok,
/// String text, String finishReason, boolean
/// hasToolCalls)`: report one summary call's outcome and
/// get the next step. A settled plan (done or failed) is
/// dropped from the map, so its handle dies with it.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativePlainCompactReport<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    handle: jlong,
    ok: jboolean,
    text: JString<'local>,
    finish_reason: JString<'local>,
    has_tool_calls: jboolean,
) -> JString<'local> {
    let text = jstring_to_string(&mut env, &text);
    let finish = jstring_to_string(&mut env, &finish_reason);
    let finish_ref = if finish.is_empty() {
        None
    } else {
        Some(finish.as_str())
    };
    let out = {
        let mut map = match plans().lock() {
            Ok(map) => map,
            Err(_) => {
                return string_to_jstring(
                    &mut env,
                    &json!({
                        "kind": "failed",
                        "reason": "The compaction state could not be read.",
                    })
                    .to_string(),
                );
            }
        };
        match map.get_mut(&handle) {
            Some(compaction) => {
                let step = compaction.report(
                    ok == JNI_TRUE,
                    &text,
                    finish_ref,
                    has_tool_calls == JNI_TRUE,
                );
                if matches!(step, PlainStep::Done { .. } | PlainStep::Failed(_)) {
                    map.remove(&handle);
                }
                step_json(handle, &step)
            }
            None => json!({
                "kind": "failed",
                "reason": "No compaction is in flight for this chat.",
            })
            .to_string(),
        }
    };
    string_to_jstring(&mut env, &out)
}

/// `nativePlainCompactEnd(long handle)`: drop one plan
/// without settling it, for a turn that was abandoned
/// while a summary call was in flight. A no-op for an
/// unknown handle.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativePlainCompactEnd(
    _env: JNIEnv,
    _class: JClass,
    handle: jlong,
) {
    if let Ok(mut map) = plans().lock() {
        map.remove(&handle);
    }
}

/// `nativePlainLocalPrompt(String historyJson)`: pack
/// one history for a local plain turn: every system
/// message joined as the system text, and the non-system
/// messages as one prompt (the single user message alone,
/// or a role-labeled transcript capped by the named
/// setting, with any cap drop counted, never silent).
/// Answers `{"system":"...","prompt":"...","dropped":N}`.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativePlainLocalPrompt<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    history_json: JString<'local>,
) -> JString<'local> {
    let input = jstring_to_string(&mut env, &history_json);
    let messages = parse_history(&input);
    let settings = state::settings_or_default();
    let packed = pa_agent_loop::plain_local_prompt(&messages, &settings);
    if packed.dropped > 0 {
        state::diag_log(&format!(
            "plain compaction: the local prompt cap left out {} oldest message(s) under the folded marker",
            packed.dropped
        ));
    }
    let out = json!({
        "system": packed.system,
        "prompt": packed.prompt,
        "dropped": packed.dropped,
    })
    .to_string();
    string_to_jstring(&mut env, &out)
}
