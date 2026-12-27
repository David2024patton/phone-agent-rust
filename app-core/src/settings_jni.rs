//! The settings tools `Core` JNI exports and the per-run
//! registry for the agent settings tools family (NG32):
//! the native methods declared in
//! `app-android/src/net/itak/phoneagent/Core.java`.
//!
//! Every export is a thin wire like the ones in
//! `crate::workspace_jni`: gather the arguments, call
//! pa-tools-settings (module 29-tools-settings, which owns
//! the behavior), and hand the result back as JSON. The
//! logic that lives here is only what this crate owns by
//! design: the mapping from 01-config settings into the
//! crate's `SettingsToolsConfig`, and the live settings
//! store over app-core's state, whose save writes
//! `files_dir/settings.json` the way every other settings
//! save in this crate does.
//!
//! Secret handling, stated once for the whole file: no
//! setting value ever reaches a diagnostic line, a pulse,
//! or any string built for logging. Diagnostics here carry
//! only a tool name, an event name, a count, or a
//! plain-words sentence with no values from a call in it.
//! The catalog itself never prints a credential shaped
//! value (the crate marks those rows hidden), and the
//! change receipts in tool results are the run record's
//! business, not the log's.

use std::collections::HashMap;

use jni::objects::{JClass, JString};
use jni::sys::{jboolean, JNI_FALSE, JNI_TRUE};
use jni::JNIEnv;
use pa_agent_loop::{ToolClass, ToolInfo, ToolOutcome, ToolRegistry};
use pa_config::Settings;
use pa_tools_settings::SettingsStore;

use crate::json_help::{jstring_to_string, string_to_jstring};
use crate::state;

/// The settings toggle for one settings tool, by tool name,
/// or `None` when the name is not one of the two tools with
/// a named switch in 01-config.
fn tool_toggle(settings: &Settings, name: &str) -> Option<bool> {
    match name {
        "app_settings_find" => Some(settings.tool_app_settings_find_enabled),
        "app_settings_change" => Some(settings.tool_app_settings_change_enabled),
        _ => None,
    }
}

/// Write one settings tool toggle back onto the settings,
/// by tool name. Returns false when the name has no switch.
fn set_tool_toggle(settings: &mut Settings, name: &str, value: bool) -> bool {
    match name {
        "app_settings_find" => settings.tool_app_settings_find_enabled = value,
        "app_settings_change" => settings.tool_app_settings_change_enabled = value,
        _ => return false,
    }
    true
}

/// Map the current settings into the settings tools
/// crate's own config shape. The crate never reads
/// 01-config itself; this is the one place the two meet.
pub(crate) fn settings_tools_config(settings: &Settings) -> pa_tools_settings::SettingsToolsConfig {
    let mut enabled: HashMap<String, bool> = HashMap::new();
    for spec in pa_tools_settings::TOOL_SPECS {
        if let Some(value) = tool_toggle(settings, spec.name) {
            enabled.insert(spec.name.to_owned(), value);
        }
    }
    pa_tools_settings::SettingsToolsConfig {
        master_enabled: settings.tools_settings_enabled,
        enabled,
        agent_settings_access: settings.agent_settings_access.clone(),
        find_max_results: settings.settings_tools_find_max_results,
        value_max_chars: settings.settings_tools_value_max_chars,
        change_max_changes: settings.settings_tools_change_max_changes,
        text_max_chars: settings.settings_tools_text_max_chars,
        page_label: settings.settings_tools_page_label.clone(),
    }
}

/// The agent loop class for one spec class word. Copied
/// from `crate::tools_jni` (the house pattern for this
/// tiny mapper): an unknown word falls back to the safest
/// class, read only.
fn class_from_word(word: &str) -> ToolClass {
    match word {
        "network_read" => ToolClass::NetworkRead,
        "draft_intent" => ToolClass::DraftIntent,
        "phone_read" => ToolClass::PhoneRead,
        "world_acting" => ToolClass::WorldActing,
        "sensitive" => ToolClass::Sensitive,
        _ => ToolClass::ReadOnly,
    }
}

// ----------------------------------------------------------------
// The live settings store
// ----------------------------------------------------------------

/// The production `SettingsStore`: reads ride app-core's
/// current settings, and a save replaces them in state and
/// writes the settings file, the same write every other
/// settings save in this crate makes. Registered rows are
/// the NG31 custom sections, joined at the 0.36.48 landing
/// against the landed pa-config surface: reads and writes
/// go through `Settings::custom_setting_get` and
/// `custom_setting_set` on `Settings.custom_sections`.
/// A registered key names an entry key inside a section;
/// the first section holding the key answers, the same
/// first row wins order the catalog builder registers in.
struct LiveSettingsStore;

impl SettingsStore for LiveSettingsStore {
    fn current(&self) -> Settings {
        state::settings_or_default()
    }

    fn save(&mut self, settings: &Settings) -> Result<(), String> {
        let next = settings.clone();
        match state::with_state(|state| {
            state.settings = next;
            state.settings.save(&state.files_dir.join("settings.json"))
        }) {
            Some(Ok(())) => Ok(()),
            _ => Err("the settings could not be written".to_string()),
        }
    }

    fn registered_value(&self, key: &str) -> Option<serde_json::Value> {
        let settings = state::settings_or_default();
        settings.custom_sections.iter().find_map(|section| {
            settings
                .custom_setting_get(&section.id, key)
                .map(|value| serde_json::Value::String(value.to_string()))
        })
    }

    fn set_registered(
        &mut self,
        key: &str,
        value: &serde_json::Value,
    ) -> Result<serde_json::Value, String> {
        let Some(text) = value.as_str() else {
            return Err(format!("{key} holds text, so it was not changed."));
        };
        let text = text.to_string();
        let applied = state::with_state(|state| {
            let section_id = state
                .settings
                .custom_sections
                .iter()
                .find(|section| {
                    state
                        .settings
                        .custom_setting_get(&section.id, key)
                        .is_some()
                })
                .map(|section| section.id.clone())?;
            let before = state
                .settings
                .custom_setting_get(&section_id, key)?
                .to_string();
            state
                .settings
                .custom_setting_set(&section_id, key, &text)
                .ok()?;
            state
                .settings
                .save(&state.files_dir.join("settings.json"))
                .ok()?;
            Some(before)
        });
        match applied {
            Some(Some(before)) => Ok(serde_json::Value::String(before)),
            _ => Err(format!(
                "{key} belongs to a section that is not available here, so it was not changed."
            )),
        }
    }
}

/// Build the catalog for one settings value with the
/// NG31 custom sections joined by registration: every
/// keyed value in every user section registers one text
/// row under its section's display name, keyed by the
/// entry key and carrying its current value, beside the
/// registry rows. The row kind is text capped by the
/// landed `custom_sections_max_value_chars` named
/// setting, because the landed surface stores keyed
/// string values. Registration is first row wins (the
/// builder's rule), so a key that names a registry
/// setting or an earlier section's entry keeps the
/// earlier row, and the store's registered path above
/// resolves the key in the same order.
fn catalog_with_sections(
    settings: &Settings,
    config: &pa_tools_settings::SettingsToolsConfig,
) -> pa_tools_settings::Catalog {
    let mut builder = pa_tools_settings::CatalogBuilder::from_settings(
        settings,
        config.text_max_chars,
        &config.page_label,
    );
    for section in &settings.custom_sections {
        for entry in &section.entries {
            builder = builder.register(
                &entry.key,
                pa_tools_settings::SettingKind::Text {
                    max_chars: settings.custom_sections_max_value_chars,
                },
                &format!("A value you keep in your {} section.", section.name),
                &format!("custom {}", section.name),
                &section.name,
                serde_json::Value::String(entry.value.clone()),
            );
        }
    }
    builder.build()
}

// ----------------------------------------------------------------
// The per-run registry
// ----------------------------------------------------------------

/// The settings tools registry installed on an agent run
/// that asked for this family: names the settings crate
/// owns run through it over the live store, with the
/// catalog rebuilt from the settings in effect at the
/// moment of the call, so a change the model just made is
/// the value the next find in the same run reads. Every
/// other name falls through to the empty registry's
/// answer.
pub(crate) struct SettingsToolsRegistry {
    config: pa_tools_settings::SettingsToolsConfig,
}

impl SettingsToolsRegistry {
    /// Build the registry from the current settings.
    pub(crate) fn new(settings: &Settings) -> Self {
        Self {
            config: settings_tools_config(settings),
        }
    }
}

impl ToolRegistry for SettingsToolsRegistry {
    fn lookup(&self, name: &str, arguments: &serde_json::Value) -> ToolOutcome {
        if !pa_tools_settings::is_settings_tool(name) {
            return pa_agent_loop::EmptyRegistry.lookup(name, arguments);
        }
        // The config the run began with can be stale about
        // the access word (the model may have just changed
        // it), so the access word and the catalog are read
        // fresh from the live settings for every call.
        let live = state::settings_or_default();
        let mut config = self.config.clone();
        config.agent_settings_access = live.agent_settings_access.clone();
        let catalog = catalog_with_sections(&live, &config);
        let mut store = LiveSettingsStore;
        let outcome = pa_tools_settings::run_tool(name, arguments, &config, &catalog, &mut store);
        for line in &outcome.diag {
            state::diag_log(line);
        }
        state::diag_log(&format!("settings tools: pulse event {}", outcome.event));
        let base = if outcome.is_error {
            ToolOutcome::error(outcome.text)
        } else {
            ToolOutcome::ok(outcome.text)
        };
        base.with_proof(outcome.proof)
    }

    fn tool_schemas(&self) -> serde_json::Value {
        pa_tools_settings::tool_definitions(&self.config)
    }

    fn tool_info(&self, name: &str) -> Option<ToolInfo> {
        pa_tools_settings::spec_for(name).map(|spec| ToolInfo {
            family: pa_tools_settings::TOOL_FAMILY.to_owned(),
            class: class_from_word(spec.class),
        })
    }
}

// ----------------------------------------------------------------
// JNI exports
// ----------------------------------------------------------------

/// `nativeSettingsToolsJson()`: the toggle-filtered tool
/// definitions array from the current settings, as a JSON
/// string. "[]" when the master switch is off.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeSettingsToolsJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
) -> JString<'local> {
    let settings = state::settings_or_default();
    if !settings.tools_settings_enabled {
        return string_to_jstring(&mut env, "[]");
    }
    let json = pa_tools_settings::tool_definitions(&settings_tools_config(&settings)).to_string();
    string_to_jstring(&mut env, &json)
}

/// `nativeSettingsCatalogJson()`: the agent settings
/// catalog as one JSON object: every row with its key,
/// kind word, about text, user only and hidden marks, and
/// current value (credential shaped values are carried as
/// null, never as their value). The shell's settings
/// screens and the proof harnesses read the catalog
/// through this one door.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeSettingsCatalogJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
) -> JString<'local> {
    let settings = state::settings_or_default();
    let config = settings_tools_config(&settings);
    let catalog = catalog_with_sections(&settings, &config);
    let rows: Vec<serde_json::Value> = catalog
        .entries
        .iter()
        .map(|entry| {
            serde_json::json!({
                "key": entry.key,
                "kind": format!("{:?}", entry.kind),
                "about": entry.about,
                "keywords": entry.keywords,
                "user_only": entry.user_only,
                "value_hidden": entry.value_hidden,
                "section": entry.section,
                "value": if entry.value_hidden { serde_json::Value::Null } else { entry.value.clone() },
            })
        })
        .collect();
    let json = serde_json::json!({
        "page_label": catalog.page_label,
        "rows": rows,
    })
    .to_string();
    string_to_jstring(&mut env, &json)
}

/// `nativeSettingsToolsSettingsJson()`: the settings
/// tools settings sheet as one JSON object: the master
/// switch, one row per tool in spec table order with its
/// live toggle, and the access word, all from the current
/// settings.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeSettingsToolsSettingsJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
) -> JString<'local> {
    let settings = state::settings_or_default();
    let config = settings_tools_config(&settings);
    let tools: Vec<serde_json::Value> = pa_tools_settings::TOOL_SPECS
        .iter()
        .map(|spec| {
            serde_json::json!({
                "name": spec.name,
                "title": spec.title,
                "description": spec.description,
                "class": spec.class,
                "enabled": config.enabled(spec.name),
            })
        })
        .collect();
    let json = serde_json::json!({
        "master_enabled": settings.tools_settings_enabled,
        "tools": tools,
        "agent_settings_access": settings.agent_settings_access,
    })
    .to_string();
    string_to_jstring(&mut env, &json)
}

/// `nativeSaveSettingsToolsSettings(String json)`: apply
/// one settings tools settings object (the
/// `nativeSettingsToolsSettingsJson` shape) to the
/// current settings and persist them. Only the recognized
/// fields are touched: the master switch, the per-tool
/// toggles by name, and the access word (OFF, ASK, or
/// ALLOWED). An unknown tool name, a bad access word, or
/// bad JSON returns false with a diag line and changes
/// nothing.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeSaveSettingsToolsSettings<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    json: JString<'local>,
) -> jboolean {
    let text = jstring_to_string(&mut env, &json);
    let parsed: serde_json::Value = match serde_json::from_str::<serde_json::Value>(&text) {
        Ok(value) if value.is_object() => value,
        _ => {
            state::diag_log("settings tools: settings save refused, the JSON did not parse");
            return JNI_FALSE;
        }
    };
    let mut master: Option<bool> = None;
    if let Some(value) = parsed.get("master_enabled") {
        match value.as_bool() {
            Some(flag) => master = Some(flag),
            None => {
                state::diag_log(
                    "settings tools: settings save refused, master_enabled was not a bool",
                );
                return JNI_FALSE;
            }
        }
    }
    let mut toggles: Vec<(String, bool)> = Vec::new();
    if let Some(tools) = parsed.get("tools") {
        let Some(rows) = tools.as_array() else {
            state::diag_log("settings tools: settings save refused, tools was not an array");
            return JNI_FALSE;
        };
        for row in rows {
            let name = row.get("name").and_then(|value| value.as_str());
            let enabled = row.get("enabled").and_then(|value| value.as_bool());
            let (Some(name), Some(enabled)) = (name, enabled) else {
                state::diag_log(
                    "settings tools: settings save refused, a tool row was missing its name or toggle",
                );
                return JNI_FALSE;
            };
            if pa_tools_settings::spec_for(name).is_none()
                || tool_toggle(&state::settings_or_default(), name).is_none()
            {
                state::diag_log(
                    "settings tools: settings save refused, an unknown tool name was named",
                );
                return JNI_FALSE;
            }
            toggles.push((name.to_owned(), enabled));
        }
    }
    let mut access: Option<String> = None;
    if let Some(value) = parsed.get("agent_settings_access") {
        match value.as_str() {
            Some(word) if ["OFF", "ASK", "ALLOWED"].contains(&word) => {
                access = Some(word.to_owned());
            }
            _ => {
                state::diag_log(
                    "settings tools: settings save refused, the access word was not OFF, ASK, or ALLOWED",
                );
                return JNI_FALSE;
            }
        }
    }
    let saved = state::with_state(|state| {
        if let Some(flag) = master {
            state.settings.tools_settings_enabled = flag;
        }
        for (name, value) in &toggles {
            set_tool_toggle(&mut state.settings, name, *value);
        }
        if let Some(word) = access {
            state.settings.agent_settings_access = word;
        }
        state
            .settings
            .save(&state.files_dir.join("settings.json"))
            .is_ok()
    });
    match saved {
        Some(true) => {
            state::diag_log("settings tools: settings saved");
            JNI_TRUE
        }
        _ => {
            state::diag_log(
                "settings tools: settings save failed, the settings could not be written",
            );
            JNI_FALSE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_mapping_reads_the_named_settings() {
        let settings = Settings::default();
        let config = settings_tools_config(&settings);
        assert!(config.master_enabled);
        assert!(config.enabled("app_settings_find"));
        assert!(!config.enabled("app_settings_change"));
        assert_eq!(config.agent_settings_access, "ALLOWED");
        assert_eq!(config.find_max_results, 25);
        assert_eq!(config.change_max_changes, 16);
    }

    #[test]
    fn custom_sections_join_the_catalog_by_registration() {
        let mut settings = Settings::default();
        let id = settings
            .create_custom_section("Field notes", "STAR")
            .unwrap();
        settings
            .custom_setting_set(&id, "gate_code", "4821")
            .unwrap();
        let config = settings_tools_config(&settings);
        let catalog = catalog_with_sections(&settings, &config);
        let row = catalog.get("gate_code").expect("registered row present");
        assert_eq!(row.section.as_deref(), Some("Field notes"));
        assert_eq!(row.value, serde_json::Value::String("4821".to_string()));
        assert!(matches!(
            row.kind,
            pa_tools_settings::SettingKind::Text { .. }
        ));
        // The registry rows are still there beside it.
        assert!(catalog.get("max_tokens").is_some());
    }

    #[test]
    fn registered_key_keeps_the_registry_row_on_collision() {
        let mut settings = Settings::default();
        let id = settings
            .create_custom_section("Field notes", "STAR")
            .unwrap();
        settings.custom_setting_set(&id, "max_tokens", "5").unwrap();
        let config = settings_tools_config(&settings);
        let catalog = catalog_with_sections(&settings, &config);
        let row = catalog.get("max_tokens").expect("registry row present");
        assert_eq!(row.section, None);
    }

    #[test]
    fn toggles_round_trip_by_name() {
        let mut settings = Settings::default();
        assert!(set_tool_toggle(&mut settings, "app_settings_change", true));
        assert_eq!(tool_toggle(&settings, "app_settings_change"), Some(true));
        assert!(!set_tool_toggle(&mut settings, "nope", true));
        assert_eq!(tool_toggle(&settings, "nope"), None);
    }
}
