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
use jni::sys::{jboolean, JNI_FALSE, JNI_TRUE};
use jni::JNIEnv;

use crate::json_help::{jstring_to_string, string_to_jstring};
use crate::state;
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
