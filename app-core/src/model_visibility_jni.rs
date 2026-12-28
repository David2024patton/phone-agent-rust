//! Model visibility (KG10) `Core` JNI exports.
//!
//! Thin wires over pa-config model_visibility: the whole
//! state as JSON for the picker shell, one provider's save,
//! one provider's reset, and the ensure-visible call the
//! custom model add path uses. Every edit persists the
//! full settings file, diag logs a plain note carrying
//! counts only, and the telemetry event names live in
//! pa-config model_visibility (EVENT_SAVED, EVENT_REMOVED):
//! event names only, never a provider id or a model id.

use std::collections::BTreeSet;

use jni::objects::{JClass, JString};
use jni::sys::{jboolean, JNI_FALSE, JNI_TRUE};
use jni::JNIEnv;
use pa_config::model_visibility;
use pa_config::Settings;

use crate::json_help::{jstring_to_string, string_to_jstring};
use crate::state;

fn visibility_json(settings: &Settings) -> String {
    serde_json::json!({
        "enabled": settings.model_visibility_enabled,
        "title": settings.model_visibility_title,
        "subtitle": settings.model_visibility_subtitle,
        "note": settings.model_visibility_note,
        "save_label": settings.model_visibility_save_label,
        "search_label": settings.model_visibility_search_label,
        "empty_label": settings.model_visibility_empty_label,
        "local_label": settings.model_visibility_local_label,
        "local_provider_id": model_visibility::LOCAL_PROVIDER_ID,
        "selected": settings.model_visibility_selected,
    })
    .to_string()
}

fn persist(mutate: impl FnOnce(&mut Settings) -> Result<&'static str, String>) -> jboolean {
    let outcome = state::with_state(|s| {
        let event = mutate(&mut s.settings)?;
        if s.settings.save(&s.files_dir.join("settings.json")).is_ok() {
            Ok(event)
        } else {
            Err("settings file could not be written".to_owned())
        }
    });
    match outcome {
        Some(Ok(event)) => {
            state::diag_log(&format!("model visibility: {event}"));
            JNI_TRUE
        }
        Some(Err(reason)) => {
            state::diag_log(&format!("model visibility: refused, {reason}"));
            JNI_FALSE
        }
        None => JNI_FALSE,
    }
}

fn parse_ids(text: &str) -> Result<BTreeSet<String>, String> {
    let value: serde_json::Value =
        serde_json::from_str(text).map_err(|_| "model list JSON did not parse".to_owned())?;
    let arr = value
        .as_array()
        .ok_or_else(|| "model list is not an array".to_owned())?;
    let mut out = BTreeSet::new();
    for item in arr {
        let id = item
            .as_str()
            .ok_or_else(|| "model list holds a non string entry".to_owned())?;
        if !id.is_empty() {
            out.insert(id.to_owned());
        }
    }
    Ok(out)
}

/// `nativeModelVisibilityJson()`: labels, the switch, and
/// the per provider visible sets.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeModelVisibilityJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
) -> JString<'local> {
    let settings = state::settings_or_default();
    string_to_jstring(&mut env, &visibility_json(&settings))
}

/// `nativeModelVisibilitySave(String providerId, String
/// modelIdsJson)`: replace one provider's visible set with
/// the JSON array of model ids.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeModelVisibilitySave<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    provider_id: JString<'local>,
    model_ids_json: JString<'local>,
) -> jboolean {
    let provider_id = jstring_to_string(&mut env, &provider_id);
    let text = jstring_to_string(&mut env, &model_ids_json);
    let ids = match parse_ids(&text) {
        Ok(v) => v,
        Err(reason) => {
            state::diag_log(&format!("model visibility: refused, {reason}"));
            return JNI_FALSE;
        }
    };
    let count = ids.len();
    let ok = persist(move |s| {
        s.save_model_visibility(&provider_id, ids)?;
        Ok(model_visibility::EVENT_SAVED)
    });
    if ok == JNI_TRUE {
        state::diag_log(&format!("model visibility: saved {count} visible models"));
    }
    ok
}

/// `nativeModelVisibilityRemove(String providerId)`: drop
/// one provider's customization.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeModelVisibilityRemove<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    provider_id: JString<'local>,
) -> jboolean {
    let provider_id = jstring_to_string(&mut env, &provider_id);
    persist(move |s| {
        s.remove_model_visibility(&provider_id)?;
        Ok(model_visibility::EVENT_REMOVED)
    })
}

/// `nativeModelVisibilityEnsure(String providerId, String
/// modelId)`: add one model to a customized provider's
/// visible set; a no-op success for an uncustomized one.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeModelVisibilityEnsure<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    provider_id: JString<'local>,
    model_id: JString<'local>,
) -> jboolean {
    let provider_id = jstring_to_string(&mut env, &provider_id);
    let model_id = jstring_to_string(&mut env, &model_id);
    persist(move |s| {
        s.ensure_model_visible(&provider_id, &model_id);
        Ok(model_visibility::EVENT_SAVED)
    })
}
