//! The key pool `Core` JNI exports (KG8): the native key
//! pool methods declared in
//! `app-android/src/net/itak/phoneagent/Core.java`.
//!
//! Every export is a thin wire over pa-key-pool (module
//! 30-key-pool, which owns the behavior): pool validation,
//! the per-provider rotation cursor, and the rotation
//! decision. Key values cross this seam only inside the
//! pool JSON the shell already holds from its KeyVault; no
//! export logs, stores, or echoes a value, and the
//! validation verdict names the broken rule only.

use std::sync::OnceLock;

use jni::objects::{JClass, JString};
use jni::sys::{jboolean, jint, JNI_FALSE, JNI_TRUE};
use jni::JNIEnv;

use crate::json_help::{jstring_to_string, string_to_jstring};
use crate::state;

/// The process-wide rotation cursors, one counter per
/// provider record id, as the original's companion map.
static CURSORS: OnceLock<pa_key_pool::RotationCursors> = OnceLock::new();

fn cursors() -> &'static pa_key_pool::RotationCursors {
    CURSORS.get_or_init(pa_key_pool::RotationCursors::new)
}

/// `nativeKeyPoolValidateJson(String poolJson)`: the pool's
/// validation error in plain words, or an empty string when
/// the pool is well formed. A pool that does not parse at
/// all earns the plain parse verdict. Values are never
/// echoed in the verdict.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeKeyPoolValidateJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    pool_json: JString<'local>,
) -> JString<'local> {
    let raw = jstring_to_string(&mut env, &pool_json);
    let verdict = match serde_json::from_str::<pa_key_pool::KeyPool>(&raw) {
        Ok(pool) => pool
            .error(&state::settings_or_default())
            .unwrap_or_default(),
        Err(_) => "The key pool could not be read.".to_owned(),
    };
    string_to_jstring(&mut env, &verdict)
}

/// `nativeKeyPoolStartIndex(String providerId, int
/// enabledCount, boolean rotate)`: the index of the enabled
/// key this request starts from. With rotate on, the
/// provider's cursor advances by one per call; with it off,
/// the answer is always 0.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeKeyPoolStartIndex<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    provider_id: JString<'local>,
    enabled_count: jint,
    rotate: jboolean,
) -> jint {
    let id = jstring_to_string(&mut env, &provider_id);
    let count = if enabled_count < 0 {
        0
    } else {
        enabled_count as usize
    };
    cursors().start_index(&id, count, rotate == JNI_TRUE) as jint
}

/// `nativeKeyPoolCanRotate(int status, String errorCode)`:
/// whether a failure with this HTTP status and error code
/// word may advance to the next key in the pool.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeKeyPoolCanRotate<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    status: jint,
    error_code: JString<'local>,
) -> jboolean {
    let code = jstring_to_string(&mut env, &error_code);
    let status = if status < 0 { 0 } else { status as u16 };
    if pa_key_pool::can_rotate(status, &code) {
        JNI_TRUE
    } else {
        JNI_FALSE
    }
}
