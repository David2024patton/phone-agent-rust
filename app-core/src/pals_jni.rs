//! The Pals JNI exports: the state exports are declared
//! on `Core` in
//! `app-android/src/net/itak/phoneagent/Core.java`, and
//! the tool set resolver export is declared on the `Pals`
//! class itself (see `nativeResolveToolSet` below).
//!
//! The Pal logic, built-in Pal data, validation, and the
//! user-Pal store all live in the pa-pals crate (module
//! 15-pals); this file is only the wire between the Java
//! face and that crate. The state JSON shape is:
//!
//! ```json
//! {"builtins": [Pal], "user": [Pal], "activeId": "..."}
//! ```
//!
//! where a Pal is `{"id": "...", "name": "...",
//! "providerId": "...", "modelId": "...",
//! "systemPrompt": "...", "toolSet": "...",
//! "strictness": 0}`. `nativePalsData` answers the full
//! state (built-ins merged from crate data, user Pals and
//! the active id from the store file), with each Pal also
//! carrying `effectiveStrictness`, computed by the crate
//! from the ladder rung the shell passes in. `nativeSavePalsData`
//! accepts the same shape and persists only the user Pals
//! and the active id; built-ins always come from the crate.
//!
//! The store file is the global state's files dir joined
//! with "pals.json", rooted here the way `crate::threads_jni`
//! roots its store. Before setup there is no state, so data
//! answers "" and save answers false: a missing setup is a
//! plain empty result, never a panic. The whole feature sits
//! behind the `pals_enabled` setting (01-config, named
//! opt-out, default on): when the switch is off, data answers
//! "" and save answers false, with the reason logged. Every
//! note the crate returns (rejections, store problems) is
//! logged here through the app diag channel.

use std::path::PathBuf;

use jni::objects::{JClass, JString};
use jni::sys::{jboolean, jint, JNI_FALSE, JNI_TRUE};
use jni::JNIEnv;

use crate::json_help::{jstring_to_string, string_to_jstring};
use crate::state;

/// The Pals store file from the global state, or `None`
/// before setup has run.
fn pals_path() -> Option<PathBuf> {
    state::with_state(|s| s.files_dir.join("pals.json"))
}

/// Whether the Pals switch is on in the loaded settings.
/// Before setup there is no state, and this answers false
/// alongside the empty results below.
fn pals_enabled() -> bool {
    state::with_state(|s| s.settings.pals_enabled).unwrap_or(false)
}

/// `nativePalsData(int ladderRung)`: the full Pals state
/// JSON (see the module doc), or "" when setup has not run
/// or the Pals switch is off.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativePalsData<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    ladder_rung: jint,
) -> JString<'local> {
    let json = match pals_path() {
        Some(path) if pals_enabled() => {
            let (text, notes) = pa_pals::state_json(&path, i64::from(ladder_rung));
            for note in &notes {
                state::diag_log(note);
            }
            text
        }
        Some(_) => {
            state::diag_log("pals: data refused, the pals_enabled switch is off");
            String::new()
        }
        None => String::new(),
    };
    string_to_jstring(&mut env, &json)
}

/// `Pals.nativeResolveToolSet(String stored)`: resolve one
/// stored tool set string against the families that exist
/// in this build. This export lives on the `Pals` Java
/// class, not `Core`, so its JNI name carries the Pals
/// class name; JNI resolves by class, so the shell declares
/// the native on Pals itself. Answers JSON of the shape
/// `{"families": [...ids], "unknown": [...ids],
/// "known": [{"id": "...", "display": "..."}]}`.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Pals_nativeResolveToolSet<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    stored: JString<'local>,
) -> JString<'local> {
    let stored_text = jstring_to_string(&mut env, &stored);
    let resolved = pa_pals::resolve_tool_set(&stored_text);
    let known: Vec<serde_json::Value> = pa_pals::known_families()
        .iter()
        .map(|f| serde_json::json!({ "id": f.id, "display": f.display }))
        .collect();
    let json = serde_json::json!({
        "families": resolved.families,
        "unknown": resolved.unknown,
        "known": known,
    })
    .to_string();
    string_to_jstring(&mut env, &json)
}

/// `nativeSavePalsData(String json)`: persist the user Pals
/// and the active Pal id from a full state JSON; true when
/// the store landed on disk.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeSavePalsData(
    mut env: JNIEnv,
    _class: JClass,
    json: JString,
) -> jboolean {
    let json_text = jstring_to_string(&mut env, &json);
    match pals_path() {
        Some(path) if pals_enabled() => {
            let (ok, notes) = pa_pals::save(&path, &json_text);
            for note in &notes {
                state::diag_log(note);
            }
            if ok {
                JNI_TRUE
            } else {
                JNI_FALSE
            }
        }
        Some(_) => {
            state::diag_log("pals: save refused, the pals_enabled switch is off");
            JNI_FALSE
        }
        None => JNI_FALSE,
    }
}
