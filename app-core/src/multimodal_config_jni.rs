//! The multimodal `Core` JNI exports (0.20.0): the native
//! methods declared in
//! `app-android/src/net/itak/phoneagent/Core.java` for the
//! multimodal settings, the companion pairing rule, and the
//! model library rows.
//!
//! Every export is a thin wire like the ones in
//! `crate::catalog_jni`: gather the arguments, call the crate
//! that owns the behavior (pa-config settings through
//! `crate::multimodal_config`, pa-model-store's pairing rule,
//! and `crate::library` for the rows), and hand the result
//! back. No multimodal logic lives here.

use jni::objects::{JClass, JObjectArray, JString};
use jni::sys::{jboolean, jlong, JNI_FALSE, JNI_TRUE};
use jni::JNIEnv;

use crate::json_help::{jstring_to_string, string_to_jstring};
use crate::library::library_json;
use crate::multimodal_config::multimodal_config_json;
use crate::state;

/// Read a Java string array into owned Rust strings. A null
/// array, a null element, or an unreadable element contributes
/// nothing the pairing rule could match, so those are skipped
/// rather than failing the call.
fn jstring_array_to_strings(env: &mut JNIEnv, array: &JObjectArray) -> Vec<String> {
    let Ok(len) = env.get_array_length(array) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for i in 0..len {
        let Ok(element) = env.get_object_array_element(array, i) else {
            continue;
        };
        if element.is_null() {
            continue;
        }
        out.push(jstring_to_string(env, &JString::from(element)));
    }
    out
}

/// `nativeMultimodalConfigJson()`: the multimodal settings
/// from the live settings as one JSON object (see
/// `crate::multimodal_config`).
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeMultimodalConfigJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
) -> JString<'local> {
    let settings = state::settings_or_default();
    let json = multimodal_config_json(&settings);
    string_to_jstring(&mut env, &json)
}

/// `nativeSetMultimodalEnabled(boolean enabled)`: set the
/// multimodal master switch in the current settings and
/// persist them through the same save path the tool
/// settings use (`files_dir/settings.json`). Returns true
/// when the settings were written; any failure returns
/// false with a diag line and leaves the switch as it was
/// in the persisted settings.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeSetMultimodalEnabled(
    _env: JNIEnv,
    _class: JClass,
    enabled: jboolean,
) -> jboolean {
    let flag = enabled == JNI_TRUE;
    let saved = state::with_state(|state| {
        state.settings.multimodal_enabled = flag;
        state
            .settings
            .save(&state.files_dir.join("settings.json"))
            .is_ok()
    });
    match saved {
        Some(true) => {
            state::diag_log("multimodal: multimodal_enabled saved");
            JNI_TRUE
        }
        _ => {
            state::diag_log(
                "multimodal: multimodal_enabled save failed, the settings could not be written",
            );
            JNI_FALSE
        }
    }
}

/// `nativeCompanionFor(String fileName, String[]
/// existingFileNames)`: the model file name the given
/// companion file pairs with, per pa-model-store's pairing
/// rule, or "" when there is no pair.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeCompanionFor<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    file_name: JString<'local>,
    existing_file_names: JObjectArray<'local>,
) -> JString<'local> {
    let name = jstring_to_string(&mut env, &file_name);
    let existing = jstring_array_to_strings(&mut env, &existing_file_names);
    let result = pa_model_store::companion_for(&name, &existing).unwrap_or_default();
    string_to_jstring(&mut env, &result)
}

/// `nativeLibraryJson(long totalRamBytes)`: every local
/// library row (the chooser tiers plus the library-only
/// extras) as a JSON object string (see `crate::library`).
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeLibraryJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    total_ram_bytes: jlong,
) -> JString<'local> {
    let settings = state::settings_or_default();
    let json = library_json(total_ram_bytes.max(0) as u64, &settings);
    string_to_jstring(&mut env, &json)
}
