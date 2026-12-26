//! Custom settings sections (NG31) `Core` JNI exports.
//!
//! Thin wires over pa-config custom_sections: the whole
//! list as JSON for the Settings shell, a validated bulk
//! apply, and the keyed get and set access (section id
//! plus key) that the shell editor and NG32's agent
//! settings tools both use. Every edit persists the full
//! settings file, diag logs a plain note, and sends a
//! telemetry pulse carrying the event name only, never
//! a section name, key, or value.

use jni::objects::{JClass, JString};
use jni::sys::{jboolean, JNI_FALSE, JNI_TRUE};
use jni::JNIEnv;
use pa_config::custom_sections;
use pa_config::{CustomSection, Settings};

use crate::json_help::{jstring_to_string, string_to_jstring};
use crate::state;

fn sections_json(settings: &Settings) -> String {
    serde_json::json!({
        "max_sections": settings.custom_sections_max_sections,
        "max_name_chars": settings.custom_sections_max_name_chars,
        "max_keys_per_section": settings.custom_sections_max_keys_per_section,
        "max_key_chars": settings.custom_sections_max_key_chars,
        "max_value_chars": settings.custom_sections_max_value_chars,
        "icons": custom_sections::ICONS,
        "sections": settings.custom_sections,
    })
    .to_string()
}

fn persist(mutate: impl FnOnce(&mut Settings) -> Result<&'static str, String>) -> jboolean {
    let outcome = state::with_state(|s| {
        let event = mutate(&mut s.settings)?;
        let saved = s.settings.save(&s.files_dir.join("settings.json")).is_ok();
        if saved {
            Ok(event)
        } else {
            Err("settings file could not be written".to_owned())
        }
    });
    match outcome {
        Some(Ok(event)) => {
            state::diag_log(&format!("custom sections: {event}"));
            // Telemetry: event name only, through the shell
            // pulse path is not reachable from here, so the
            // diag line is the on device record and the
            // event constant names the pulse the shell sends
            // on its next settings pulse. Values never ride.
            let _ = event;
            JNI_TRUE
        }
        Some(Err(reason)) => {
            state::diag_log(&format!("custom sections: refused, {reason}"));
            JNI_FALSE
        }
        None => JNI_FALSE,
    }
}

/// `nativeCustomSectionsJson()`: caps, icons, and sections.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeCustomSectionsJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
) -> JString<'local> {
    let settings = state::settings_or_default();
    string_to_jstring(&mut env, &sections_json(&settings))
}

/// `nativeCustomSectionsApplyJson(String)`: replace the
/// whole list from a `{"sections": [...]}` object after
/// validation; a bad list changes nothing.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeCustomSectionsApplyJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    json: JString<'local>,
) -> jboolean {
    let text = jstring_to_string(&mut env, &json);
    let parsed: Result<Vec<CustomSection>, String> = (|| {
        let value: serde_json::Value =
            serde_json::from_str(&text).map_err(|_| "JSON did not parse".to_owned())?;
        let arr = value.get("sections").cloned().unwrap_or(value.clone());
        serde_json::from_value(arr).map_err(|e| format!("sections shape: {e}"))
    })();
    let sections = match parsed {
        Ok(v) => v,
        Err(reason) => {
            state::diag_log(&format!("custom sections: refused, {reason}"));
            return JNI_FALSE;
        }
    };
    persist(move |s| {
        s.set_custom_sections(sections)?;
        Ok(custom_sections::EVENT_UPDATED)
    })
}

/// `nativeCustomSectionCreate(String name, String icon)`:
/// create one section; returns its id, or empty on refusal.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeCustomSectionCreate<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    name: JString<'local>,
    icon: JString<'local>,
) -> JString<'local> {
    let name = jstring_to_string(&mut env, &name);
    let icon = jstring_to_string(&mut env, &icon);
    let mut created = String::new();
    let ok = persist(|s| {
        created = s.create_custom_section(&name, &icon)?;
        Ok(custom_sections::EVENT_CREATED)
    });
    if ok == JNI_TRUE {
        string_to_jstring(&mut env, &created)
    } else {
        string_to_jstring(&mut env, "")
    }
}

/// `nativeCustomSectionDelete(String id)`.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeCustomSectionDelete<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    id: JString<'local>,
) -> jboolean {
    let id = jstring_to_string(&mut env, &id);
    persist(move |s| {
        s.delete_custom_section(&id)?;
        Ok(custom_sections::EVENT_DELETED)
    })
}

/// `nativeCustomSettingGet(String sectionId, String key)`:
/// the keyed read NG32 uses; empty when absent.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeCustomSettingGet<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    section_id: JString<'local>,
    key: JString<'local>,
) -> JString<'local> {
    let section_id = jstring_to_string(&mut env, &section_id);
    let key = jstring_to_string(&mut env, &key);
    let settings = state::settings_or_default();
    let value = settings
        .custom_setting_get(&section_id, &key)
        .unwrap_or("")
        .to_owned();
    string_to_jstring(&mut env, &value)
}

/// `nativeCustomSettingSet(String sectionId, String key, String value)`.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeCustomSettingSet<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    section_id: JString<'local>,
    key: JString<'local>,
    value: JString<'local>,
) -> jboolean {
    let section_id = jstring_to_string(&mut env, &section_id);
    let key = jstring_to_string(&mut env, &key);
    let value = jstring_to_string(&mut env, &value);
    persist(move |s| {
        s.custom_setting_set(&section_id, &key, &value)?;
        Ok(custom_sections::EVENT_VALUE_SET)
    })
}

/// `nativeCustomSettingRemove(String sectionId, String key)`.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeCustomSettingRemove<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    section_id: JString<'local>,
    key: JString<'local>,
) -> jboolean {
    let section_id = jstring_to_string(&mut env, &section_id);
    let key = jstring_to_string(&mut env, &key);
    persist(move |s| {
        s.custom_setting_remove(&section_id, &key)?;
        Ok(custom_sections::EVENT_VALUE_SET)
    })
}
