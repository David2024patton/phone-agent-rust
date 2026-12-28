//! The answer-versions `Core` JNI exports (KG3, 0.36.65),
//! declared in `app-android/src/net/itak/phoneagent/Core.java`.
//!
//! Thin wires like `crate::saved_jni`: gather the arguments,
//! call `crate::versions`, hand the result back. The versions
//! root is the global state's files dir joined with
//! "versions". Before setup there is no state, so list
//! answers "[]", the config answers the built-in defaults,
//! and writes answer false: a missing setup is a plain empty
//! result, never a panic.

use std::path::PathBuf;

use jni::objects::{JClass, JString};
use jni::sys::{jboolean, jlong, JNI_FALSE, JNI_TRUE};
use jni::JNIEnv;

use crate::json_help::{jstring_to_string, string_to_jstring};
use crate::state;
use crate::versions;

/// The versions root from the global state, or `None`
/// before setup has run.
fn versions_root() -> Option<PathBuf> {
    state::with_state(|s| s.files_dir.join("versions"))
}

/// `nativeListAnswerVersions(String threadId, long groupKey)`:
/// one turn's version records as a JSON array string, oldest
/// first, the current version flagged (see
/// `crate::versions::list`).
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeListAnswerVersions<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    thread_id: JString<'local>,
    group_key: jlong,
) -> JString<'local> {
    let thread = jstring_to_string(&mut env, &thread_id);
    let json = versions_root()
        .map(|root| versions::list(&root, &thread, group_key))
        .unwrap_or_else(|| "[]".to_string());
    string_to_jstring(&mut env, &json)
}

/// `nativeSaveAnswerVersion(String json)`: validate and
/// store one version record; true when it landed on disk.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeSaveAnswerVersion(
    mut env: JNIEnv,
    _class: JClass,
    json: JString,
) -> jboolean {
    let json_text = jstring_to_string(&mut env, &json);
    match versions_root() {
        Some(root) if versions::save(&root, &json_text) => JNI_TRUE,
        _ => JNI_FALSE,
    }
}

/// `nativeArchiveAnswerVersion(String json)`: store one
/// replaced answer as an archived (non-current) record and
/// prune its group to the `answer_versions_max_per_turn`
/// setting, the current version included in the count.
/// True when the record landed on disk.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeArchiveAnswerVersion(
    mut env: JNIEnv,
    _class: JClass,
    json: JString,
) -> jboolean {
    let json_text = jstring_to_string(&mut env, &json);
    let max = state::settings_or_default().answer_versions_max_per_turn;
    match versions_root() {
        Some(root) if versions::archive(&root, &json_text, max) => JNI_TRUE,
        _ => JNI_FALSE,
    }
}

/// `nativeSetCurrentAnswerVersion(String id)`: mark one
/// stored version as its group's current version (the
/// switcher picked it); true when the record exists.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeSetCurrentAnswerVersion(
    mut env: JNIEnv,
    _class: JClass,
    id: JString,
) -> jboolean {
    let id_text = jstring_to_string(&mut env, &id);
    match versions_root() {
        Some(root) if versions::set_current(&root, &id_text) => JNI_TRUE,
        _ => JNI_FALSE,
    }
}

/// `nativeDeleteAnswerVersions(String threadId)`: remove
/// every version record of one thread (the thread itself
/// was deleted); true when at least the call ran against
/// a live store.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeDeleteAnswerVersions(
    mut env: JNIEnv,
    _class: JClass,
    thread_id: JString,
) -> jboolean {
    let thread = jstring_to_string(&mut env, &thread_id);
    match versions_root() {
        Some(root) => {
            versions::delete_thread(&root, &thread);
            JNI_TRUE
        }
        None => JNI_FALSE,
    }
}

/// `nativeAnswerVersionsConfigJson()`: the KG3 named
/// settings (switch, cap, labels) as one JSON object, so
/// the shell reads every value from the one config source
/// and hard codes none of them. Before setup the built-in
/// defaults answer.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeAnswerVersionsConfigJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
) -> JString<'local> {
    let settings = state::settings_or_default();
    let json = serde_json::json!({
        "enabled": settings.answer_versions_enabled,
        "maxPerTurn": settings.answer_versions_max_per_turn,
        "regenerateLabel": settings.answer_versions_regenerate_label,
        "retryModelLabel": settings.answer_versions_retry_model_label,
        "countFormat": settings.answer_versions_count_format,
        "previousLabel": settings.answer_versions_previous_label,
        "nextLabel": settings.answer_versions_next_label,
    })
    .to_string();
    string_to_jstring(&mut env, &json)
}
