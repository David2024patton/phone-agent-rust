//! The saved-answers `Core` JNI exports, declared in
//! `app-android/src/net/itak/phoneagent/Core.java`.
//!
//! Thin wires like `crate::threads_jni`: gather the
//! arguments, call `crate::saved`, hand the result back. The
//! saved root is the global state's files dir joined with
//! "saved". Before setup there is no state, so list answers
//! "[]", and save and delete answer false: a missing setup is
//! a plain empty result, never a panic.

use std::path::PathBuf;

use jni::objects::{JClass, JString};
use jni::sys::{jboolean, JNI_FALSE, JNI_TRUE};
use jni::JNIEnv;

use crate::json_help::{jstring_to_string, string_to_jstring};
use crate::saved;
use crate::state;

/// The saved-answers root from the global state, or `None`
/// before setup has run.
fn saved_root() -> Option<PathBuf> {
    state::with_state(|s| s.files_dir.join("saved"))
}

/// `nativeListSaved()`: every saved answer as a JSON array
/// string (see `crate::saved::list`).
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeListSaved<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
) -> JString<'local> {
    let json = saved_root()
        .map(|root| saved::list(&root))
        .unwrap_or_else(|| "[]".to_string());
    string_to_jstring(&mut env, &json)
}

/// `nativeSaveSaved(String json)`: validate and store one
/// saved answer; true when it landed on disk.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeSaveSaved(
    mut env: JNIEnv,
    _class: JClass,
    json: JString,
) -> jboolean {
    let json_text = jstring_to_string(&mut env, &json);
    match saved_root() {
        Some(root) if saved::save(&root, &json_text) => JNI_TRUE,
        _ => JNI_FALSE,
    }
}

/// `nativeDeleteSaved(String id)`: remove one saved answer;
/// true when a file was removed.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeDeleteSaved(
    mut env: JNIEnv,
    _class: JClass,
    id: JString,
) -> jboolean {
    let id_text = jstring_to_string(&mut env, &id);
    match saved_root() {
        Some(root) if saved::delete(&root, &id_text) => JNI_TRUE,
        _ => JNI_FALSE,
    }
}
