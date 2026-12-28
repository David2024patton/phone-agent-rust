//! The chat thread `Core` JNI exports: the native thread
//! methods declared in
//! `app-android/src/net/itak/phoneagent/Core.java`.
//!
//! Every export is a thin wire like the ones in
//! `crate::core_jni`: gather the arguments, call
//! `crate::threads` (the store that owns the behavior), and
//! hand the result back. Record fields the store owns, such as
//! the `archived` flag, ride inside the JSON both ways, so they
//! need no export of their own. The threads root is the global state's
//! files dir joined with "threads". Before setup there is no
//! state, so list answers "[]", load answers "", and save and
//! delete answer false: a missing setup is a plain empty
//! result, never a panic.

use std::path::PathBuf;

use jni::objects::{JClass, JString};
use jni::sys::{jboolean, jint, JNI_FALSE, JNI_TRUE};
use jni::JNIEnv;

use crate::json_help::{jstring_to_string, string_to_jstring};
use crate::state;
use crate::thread_fork;
use crate::threads;

/// The threads root from the global state, or `None` before
/// setup has run.
fn threads_root() -> Option<PathBuf> {
    state::with_state(|s| s.files_dir.join("threads"))
}

/// `nativeListThreads()`: summaries of every stored thread as
/// a JSON array string (see `crate::threads::list`).
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeListThreads<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
) -> JString<'local> {
    let json = threads_root()
        .map(|root| threads::list(&root))
        .unwrap_or_else(|| "[]".to_string());
    string_to_jstring(&mut env, &json)
}

/// `nativeLoadThread(String id)`: the full thread JSON, or ""
/// when the thread is missing.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeLoadThread<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    id: JString<'local>,
) -> JString<'local> {
    let id_text = jstring_to_string(&mut env, &id);
    let json = threads_root()
        .map(|root| threads::load(&root, &id_text))
        .unwrap_or_default();
    string_to_jstring(&mut env, &json)
}

/// `nativeSearchMessages(String query, boolean fuzzy,
/// String idsJson, int limit)`: message hits across the
/// threads named by `idsJson` (a JSON array of thread id
/// strings; an unparseable value reads as an empty set), as a
/// JSON array string (see `crate::threads::search`).
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeSearchMessages<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    query: JString<'local>,
    fuzzy: jboolean,
    ids_json: JString<'local>,
    limit: jint,
) -> JString<'local> {
    let query_text = jstring_to_string(&mut env, &query);
    let ids_text = jstring_to_string(&mut env, &ids_json);
    let ids: Vec<String> = serde_json::from_str::<serde_json::Value>(&ids_text)
        .ok()
        .and_then(|v| v.as_array().cloned())
        .map(|items| {
            items
                .iter()
                .filter_map(|item| item.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default();
    let limit_usize = usize::try_from(limit).unwrap_or(0);
    let json = threads_root()
        .map(|root| threads::search(&root, &query_text, fuzzy == JNI_TRUE, &ids, limit_usize))
        .unwrap_or_else(|| "[]".to_string());
    string_to_jstring(&mut env, &json)
}

/// `nativeSaveThread(String json)`: validate and store one
/// thread; true when it landed on disk.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeSaveThread(
    mut env: JNIEnv,
    _class: JClass,
    json: JString,
) -> jboolean {
    let json_text = jstring_to_string(&mut env, &json);
    match threads_root() {
        Some(root) if threads::save(&root, &json_text) => JNI_TRUE,
        _ => JNI_FALSE,
    }
}

/// `nativeDeleteThread(String id)`: remove one thread; true
/// when a file was removed.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeDeleteThread(
    mut env: JNIEnv,
    _class: JClass,
    id: JString,
) -> jboolean {
    let id_text = jstring_to_string(&mut env, &id);
    match threads_root() {
        Some(root) if threads::delete(&root, &id_text) => JNI_TRUE,
        _ => JNI_FALSE,
    }
}

/// `nativePrepareMessageEdit(String threadJson, int index,
/// String newText)`: the KG4 edit rule (see
/// `crate::message_edit`). Answers a JSON object: on success
/// `{"ok":true,"threadJson":...,"mediaJson":...,"dropped":n}`
/// with the truncated record for the shell to save before it
/// resends; on refusal `{"ok":false,"refusal":name}`. The
/// `message_edit_*` settings ride along either way so the
/// shell's sheet and dialogs read their labels and wordings
/// from the named settings, never from literals.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativePrepareMessageEdit<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    thread_json: JString<'local>,
    index: jint,
    new_text: JString<'local>,
) -> JString<'local> {
    let thread_text = jstring_to_string(&mut env, &thread_json);
    let new_text = jstring_to_string(&mut env, &new_text);
    let settings = state::settings_or_default();
    let mut out = serde_json::json!({
        "enabled": settings.message_edit_enabled,
        "label": settings.message_edit_label,
        "sheetTitle": settings.message_edit_sheet_title,
        "resendLabel": settings.message_edit_resend_label,
        "confirmTitle": settings.message_edit_confirm_title,
        "confirmText": settings.message_edit_confirm_text,
        "emptyRefusal": settings.message_edit_empty_refusal,
    });
    let parsed: serde_json::Value =
        serde_json::from_str(&thread_text).unwrap_or(serde_json::Value::Null);
    let index_usize = usize::try_from(index).unwrap_or(usize::MAX);
    match crate::message_edit::prepare_edit(
        &parsed,
        index_usize,
        &new_text,
        settings.message_edit_enabled,
    ) {
        Ok(prepared) => {
            out["ok"] = serde_json::Value::Bool(true);
            out["threadJson"] = serde_json::Value::String(prepared.thread_json);
            out["mediaJson"] = serde_json::Value::String(prepared.media_json);
            out["dropped"] = serde_json::json!(prepared.dropped);
        }
        Err(refusal) => {
            out["ok"] = serde_json::Value::Bool(false);
            out["refusal"] = serde_json::Value::String(refusal.name().to_string());
        }
    }
    string_to_jstring(&mut env, &out.to_string())
}

/// `nativeForkThread(String parentId, int targetIndex,
/// String newId, long nowMs)`: fork the parent thread at the
/// assistant message `targetIndex` into a new thread with id
/// `newId` (see `crate::thread_fork::fork_thread`). Returns
/// the new thread id, or "" when the fork was refused; the
/// reason is in the diag log. The title prefix and the fork
/// switch come from the named settings.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeForkThread<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    parent_id: JString<'local>,
    target_index: jint,
    new_id: JString<'local>,
    now_ms: jni::sys::jlong,
) -> JString<'local> {
    let parent_text = jstring_to_string(&mut env, &parent_id);
    let new_text = jstring_to_string(&mut env, &new_id);
    let settings = state::settings_or_default();
    let index = usize::try_from(target_index).unwrap_or(usize::MAX);
    let created = threads_root().and_then(|root| {
        match thread_fork::fork_thread(
            &root,
            &parent_text,
            index,
            &new_text,
            now_ms,
            &settings.thread_fork_title_prefix,
            settings.thread_fork_enabled,
        ) {
            thread_fork::ForkOutcome::Created(id) => Some(id),
            _ => None,
        }
    });
    string_to_jstring(&mut env, &created.unwrap_or_default())
}
