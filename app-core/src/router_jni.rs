//! The provider router `Core` JNI exports: the native
//! router methods declared in
//! `app-android/src/net/itak/phoneagent/Core.java`.
//!
//! Every export is a thin wire like the ones in
//! `crate::provider_jni`: gather the arguments, call
//! pa-provider-router (module 18-provider-router, which owns
//! the behavior), and hand the result back as JSON or plain
//! text. No routing logic lives here.
//!
//! Router sessions are the one stateful piece: a session is
//! created with `nativeRouterBegin`, fed outcome reports as
//! attempts finish, and closed with `nativeRouterEnd`.
//! Sessions live in a static map keyed by an opaque `jlong`
//! handle the shell holds. An unknown handle is a plain
//! empty answer (a fail decision, or a no-op on end), never
//! a panic, exactly like a missing setup elsewhere in this
//! crate. The per-provider backoff map lives beside the
//! sessions: begin hands the router a pruned clone of it,
//! and end merges the session snapshot back into it, so a
//! provider that just failed stays parked across sessions.

use std::collections::HashMap;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

use jni::objects::{JClass, JString};
use jni::sys::{jboolean, jint, jlong, JNI_FALSE, JNI_TRUE};
use jni::JNIEnv;
use pa_provider_router::{BackoffMap, RouterSession};

use crate::json_help::{jstring_to_string, string_to_jstring};
use crate::state;

/// Live router sessions by handle.
static SESSIONS: OnceLock<Mutex<HashMap<jlong, RouterSession>>> = OnceLock::new();

/// Next router handle to hand out. Handles start at 1 so 0
/// can mean "no session" on the Java side.
static NEXT_ROUTER_ID: AtomicI64 = AtomicI64::new(1);

/// Per-provider backoff deadlines (provider id to the epoch
/// millisecond the provider is parked until), shared across
/// sessions. Begin prunes and clones it; end merges a
/// session snapshot back in.
static BACKOFF: OnceLock<Mutex<BackoffMap>> = OnceLock::new();

/// Lock the session map, building it on first use. A
/// poisoned lock still yields its contents; one bad router
/// call must not wedge the rest.
fn sessions() -> std::sync::MutexGuard<'static, HashMap<jlong, RouterSession>> {
    SESSIONS
        .get_or_init(|| Mutex::new(HashMap::new()))
        .lock()
        .unwrap_or_else(|e| e.into_inner())
}

/// Lock the backoff map, building it on first use. A
/// poisoned lock still yields its contents, same rule as
/// the session map.
fn backoff() -> std::sync::MutexGuard<'static, BackoffMap> {
    BACKOFF
        .get_or_init(|| Mutex::new(BackoffMap::new()))
        .lock()
        .unwrap_or_else(|e| e.into_inner())
}

/// Current time as epoch milliseconds, the clock the router
/// decisions and the backoff deadlines are stamped with.
fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

/// Drain a decision JSON's "trail" lines into the
/// diagnostic log, one diag line per trail entry. Returns
/// false when the decision JSON does not parse; the caller
/// then hands the raw string back unchanged.
fn log_trail(decision_json: &str) -> bool {
    let parsed: serde_json::Value = match serde_json::from_str(decision_json) {
        Ok(value) => value,
        Err(_) => {
            state::diag_log("router: decision JSON did not parse, trail not logged");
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

/// `nativeRouterConfigJson()`: the router limits and
/// backoff ladder from Settings, as the JSON
/// pa-provider-router builds for the shell.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeRouterConfigJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
) -> JString<'local> {
    let settings = state::settings_or_default();
    let json = pa_provider_router::config_json(&settings);
    string_to_jstring(&mut env, &json)
}

/// `nativeRouterChainJson()`: the user's configurable
/// fallback chain (KG11) from the live settings, as the
/// JSON pa-provider-router builds for the shell: switch,
/// targets in order, bounds, and card labels.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeRouterChainJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
) -> JString<'local> {
    let settings = state::settings_or_default();
    let json = pa_provider_router::chain_json(&settings);
    string_to_jstring(&mut env, &json)
}

/// `nativeSetRouterFallbackChain(String chainJson)`: save
/// the user's fallback chain (KG11) into the settings and
/// persist them. The chain is validated in
/// pa-provider-router before anything is written: an
/// invalid chain is refused with a diag line naming the
/// reason, and the persisted settings stay as they were.
/// Returns true when the settings were written.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeSetRouterFallbackChain(
    mut env: JNIEnv,
    _class: JClass,
    chain_json: JString,
) -> jboolean {
    let text = jstring_to_string(&mut env, &chain_json);
    let saved = state::with_state(|state| {
        match pa_provider_router::apply_chain_json(&mut state.settings, &text) {
            Ok(()) => Ok(state
                .settings
                .save(&state.files_dir.join("settings.json"))
                .is_ok()),
            Err(reason) => Err(reason),
        }
    });
    match saved {
        Some(Ok(true)) => {
            state::diag_log("router: fallback chain saved");
            JNI_TRUE
        }
        Some(Err(reason)) => {
            state::diag_log(&format!("router: fallback chain save refused ({reason})"));
            JNI_FALSE
        }
        _ => {
            state::diag_log(
                "router: fallback chain save failed, the settings could not be written",
            );
            JNI_FALSE
        }
    }
}

/// `nativeRouterBegin(String candidatesJson, long
/// estimateTokens, int localWindowTokens, String
/// warmProviderId)`: open a router session over the
/// candidate list and return `{"handle":N,"decision":..}`
/// where the decision is the router's first decision JSON
/// object. The backoff map handed in is pruned of expired
/// entries first, so a provider whose park time has passed
/// is a candidate again.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeRouterBegin<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    candidates_json: JString<'local>,
    estimate_tokens: jlong,
    local_window_tokens: jint,
    warm_provider_id: JString<'local>,
) -> JString<'local> {
    let candidates_text = jstring_to_string(&mut env, &candidates_json);
    let warm_text = jstring_to_string(&mut env, &warm_provider_id);
    let now = now_ms();
    let snapshot = {
        let mut map = backoff();
        map.retain(|_, until| *until > now);
        map.clone()
    };
    let settings = state::settings_or_default();
    let (session, decision_json) = RouterSession::begin(
        &candidates_text,
        estimate_tokens.max(0) as u64,
        local_window_tokens.max(0) as u64,
        &warm_text,
        snapshot,
        now,
        &settings,
    );
    let id = NEXT_ROUTER_ID.fetch_add(1, Ordering::Relaxed);
    sessions().insert(id, session);
    if !log_trail(&decision_json) {
        return string_to_jstring(&mut env, &decision_json);
    }
    let decision: serde_json::Value =
        serde_json::from_str(&decision_json).unwrap_or(serde_json::Value::Null);
    let json = serde_json::json!({ "handle": id, "decision": decision }).to_string();
    string_to_jstring(&mut env, &json)
}

/// `nativeRouterReport(long handle, String outcomeJson)`:
/// report one attempt's outcome and return the router's
/// next decision JSON. An unknown handle returns a fail
/// decision saying the session is gone, never a panic.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeRouterReport<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    handle: jlong,
    outcome_json: JString<'local>,
) -> JString<'local> {
    let outcome_text = jstring_to_string(&mut env, &outcome_json);
    let decision_json = {
        let mut map = sessions();
        match map.get_mut(&handle) {
            Some(session) => session.report(&outcome_text, now_ms()),
            None => {
                return string_to_jstring(
                    &mut env,
                    "{\"action\":\"fail\",\"message\":\"The router session is gone.\",\"trail\":[],\"pulses\":[]}",
                );
            }
        }
    };
    log_trail(&decision_json);
    string_to_jstring(&mut env, &decision_json)
}

/// `nativeRouterEnd(long handle)`: close the session and
/// merge its backoff snapshot into the shared backoff map,
/// overwriting per provider, then prune expired entries.
/// Ending an unknown handle is a no-op.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeRouterEnd(
    _env: JNIEnv,
    _class: JClass,
    handle: jlong,
) {
    let session = sessions().remove(&handle);
    let Some(session) = session else {
        return;
    };
    let snapshot = session.backoff_snapshot();
    let now = now_ms();
    let mut map = backoff();
    for (provider, until) in snapshot {
        map.insert(provider, until);
    }
    map.retain(|_, until| *until > now);
}
