//! The family surface: the OpenAI style tool definitions
//! and the one run_tool entry the agent loop calls.
//!
//! app_settings_find is read only. app_settings_change is
//! world acting: its class in the contract table is what
//! the approvals ladder reads, and its toggle follows the
//! established defaults pattern (world acting starts off).
//! Every applied change lands in the outcome's changes
//! list with its before and after values, and the tool
//! result text names them too, so the run record, which
//! keeps every tool call and result, holds the change
//! with both values.

use serde_json::{json, Value};

use crate::catalog::Catalog;
use crate::change::{apply_changes, Change, ChangeRequest};
use crate::config::SettingsToolsConfig;
use crate::contract::{spec_for, TOOL_SPECS};
use crate::diag;
use crate::entry::normalize;
use crate::find::find_settings;
use crate::store::SettingsStore;

/// The outcome of running one settings tool.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct SettingsToolOutcome {
    /// Plain text the model can use.
    pub text: String,
    /// True when the call could not run or failed.
    pub is_error: bool,
    /// How the call ended: executed, refused, or error.
    pub proof: &'static str,
    /// The Beacon pulse event name for this call.
    pub event: &'static str,
    /// Plain diag lines for the shell's diag log. Notes
    /// and counts only, never a value.
    pub diag: Vec<String>,
    /// Changes this call applied, with before and after
    /// values, for the run record.
    pub changes: Vec<Change>,
}

impl SettingsToolOutcome {
    fn refused(text: impl Into<String>, reason: &str) -> Self {
        Self {
            text: text.into(),
            is_error: true,
            proof: "refused",
            event: diag::EVENT_REFUSED,
            diag: vec![diag::refused_note(reason)],
            changes: Vec::new(),
        }
    }
}

fn parameters_for(name: &str) -> (Value, Vec<&'static str>) {
    let string = |description: &str| json!({"type": "string", "description": description});
    match name {
        "app_settings_find" => (
            json!({"query": string("Words describing the setting, like \"dark mode\" or \"temperature\". Empty lists every setting.")}),
            vec![],
        ),
        "app_settings_change" => (
            json!({
                "changes": {
                    "type": "array",
                    "description": "Settings to change, each with a key from app_settings_find and the new value.",
                    "items": {
                        "type": "object",
                        "properties": {
                            "key": string("Setting key from app_settings_find."),
                            "value": string("New value: true/false, a number, or one of the listed options.")
                        },
                        "required": ["key", "value"]
                    }
                }
            }),
            vec!["changes"],
        ),
        _ => (json!({}), vec![]),
    }
}

/// The OpenAI style tools array for this family: only
/// tools whose toggle is on, and an empty array when the
/// master switch is off.
pub fn tool_definitions(config: &SettingsToolsConfig) -> Value {
    if !config.master_enabled {
        return json!([]);
    }
    let tools: Vec<Value> = TOOL_SPECS
        .iter()
        .filter(|spec| config.enabled(spec.name))
        .map(|spec| {
            let (properties, required) = parameters_for(spec.name);
            json!({
                "type": "function",
                "function": {
                    "name": spec.name,
                    "description": spec.description,
                    "parameters": {
                        "type": "object",
                        "properties": properties,
                        "required": required
                    }
                }
            })
        })
        .collect();
    Value::Array(tools)
}

/// Read the change requests out of one call's arguments.
/// A value that arrives as a JSON bool or number reads as
/// its plain text form, like the original's primitive
/// content read.
pub fn change_requests(arguments: &Value) -> Vec<ChangeRequest> {
    let Some(rows) = arguments.get("changes").and_then(|value| value.as_array()) else {
        return Vec::new();
    };
    rows.iter()
        .map(|row| {
            let key = row
                .get("key")
                .and_then(|value| value.as_str())
                .unwrap_or("")
                .to_string();
            let value = row.get("value").and_then(|value| match value {
                Value::String(text) => Some(text.clone()),
                Value::Bool(flag) => Some(flag.to_string()),
                Value::Number(number) => Some(number.to_string()),
                _ => None,
            });
            ChangeRequest { key, value }
        })
        .collect()
}

/// The approval text when this call must wait for the
/// user, or None when it can run straight away. In ASK
/// mode every change waits, like the original, and the
/// preview names each planned change with its before and
/// after values. In OFF mode there is nothing to preview:
/// the call itself refuses.
pub fn approval_preview(
    arguments: &Value,
    config: &SettingsToolsConfig,
    catalog: &Catalog,
) -> Option<String> {
    if !config.access_ask() {
        return None;
    }
    let mut lines = Vec::new();
    for request in change_requests(arguments) {
        let Some(entry) = catalog.get(request.key.trim()) else {
            continue;
        };
        if entry.user_only {
            continue;
        }
        let Some(raw) = request.value.as_deref() else {
            continue;
        };
        if let Ok(after) = normalize(entry.key.as_str(), &entry.kind, raw) {
            if after != entry.value {
                lines.push(format!(
                    "{}: {} → {}",
                    entry.key,
                    crate::entry::display_value(&entry.value, 120),
                    crate::entry::display_value(&after, 120)
                ));
            }
        }
    }
    if lines.is_empty() {
        None
    } else {
        Some(lines.join("\n"))
    }
}

fn run_find(
    arguments: &Value,
    config: &SettingsToolsConfig,
    catalog: &Catalog,
) -> SettingsToolOutcome {
    let query = arguments
        .get("query")
        .and_then(|value| value.as_str())
        .unwrap_or("");
    let hits = find_settings(catalog, query, config.find_max_results);
    let text = {
        let mut lines = Vec::new();
        if hits.is_empty() {
            lines.push(format!("No changeable setting matches \"{query}\"."));
        } else {
            lines.push("Settings (key = current (allowed) · page · about):".to_string());
            for hit in &hits {
                lines.push(format!(
                    "- {}",
                    catalog.describe(hit.entry, config.value_max_chars)
                ));
            }
        }
        if config.access_off() {
            lines.push(
                "The user turned off settings changes by the agent. Explain how to change it on the page instead."
                    .to_string(),
            );
        } else if config.access_ask() {
            lines.push("The user approves every change in the chat.".to_string());
        }
        lines.join("\n")
    };
    SettingsToolOutcome {
        text,
        is_error: false,
        proof: "executed",
        event: diag::EVENT_FIND,
        diag: vec![diag::find_note(hits.len())],
        changes: Vec::new(),
    }
}

fn run_change(
    arguments: &Value,
    config: &SettingsToolsConfig,
    catalog: &Catalog,
    store: &mut dyn SettingsStore,
) -> SettingsToolOutcome {
    if config.access_off() {
        return SettingsToolOutcome::refused(
            "The user turned off settings changes by the agent (the agent_settings_access setting is OFF). Tell them where the setting is instead.",
            "agent settings access is off",
        );
    }
    let requests = change_requests(arguments);
    let set = apply_changes(store, catalog, config, &requests);
    let mut lines = Vec::new();
    if !set.applied.is_empty() {
        let named: Vec<String> = set
            .applied
            .iter()
            .map(|change| format!("{} {} → {}", change.key, change.before, change.after))
            .collect();
        lines.push(format!("Changed: {}.", named.join(", ")));
        lines
            .push("The run record holds each change with its before and after values.".to_string());
    } else if set.errors.is_empty() {
        lines.push("Nothing to change; those settings already have those values.".to_string());
    }
    for error in &set.errors {
        lines.push(format!("Not changed: {error}"));
    }
    let (is_error, proof) = if set.applied.is_empty() && !set.errors.is_empty() {
        (true, "refused")
    } else {
        (false, "executed")
    };
    SettingsToolOutcome {
        text: lines.join("\n"),
        is_error,
        proof,
        event: if set.applied.is_empty() {
            diag::EVENT_REFUSED
        } else {
            diag::EVENT_CHANGE
        },
        diag: vec![diag::change_note(set.applied.len(), set.errors.len())],
        changes: set.applied,
    }
}

/// Run one settings tool by name. The catalog must have
/// been built from the store's current settings.
pub fn run_tool(
    name: &str,
    arguments: &Value,
    config: &SettingsToolsConfig,
    catalog: &Catalog,
    store: &mut dyn SettingsStore,
) -> SettingsToolOutcome {
    if !config.master_enabled {
        return SettingsToolOutcome::refused(
            "Settings tools are turned off, so this call was not run.",
            "the master switch is off",
        );
    }
    let Some(spec) = spec_for(name) else {
        return SettingsToolOutcome::refused(
            format!("The tool {name} is not a settings tool, so this call was not run."),
            "an unknown tool name",
        );
    };
    if !config.enabled(name) {
        return SettingsToolOutcome::refused(
            format!(
                "The {} tool is turned off, so this call was not run.",
                spec.title
            ),
            "the tool toggle is off",
        );
    }
    match name {
        "app_settings_find" => run_find(arguments, config, catalog),
        "app_settings_change" => run_change(arguments, config, catalog, store),
        _ => SettingsToolOutcome::refused(
            format!("The tool {name} is not a settings tool, so this call was not run."),
            "an unknown tool name",
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::build_catalog;
    use crate::store::test_support::MemoryStore;
    use pa_config::Settings;

    fn on_config() -> SettingsToolsConfig {
        let mut config = SettingsToolsConfig::default();
        config
            .enabled
            .insert("app_settings_change".to_string(), true);
        config
    }

    #[test]
    fn definitions_follow_the_class_defaults() {
        let config = SettingsToolsConfig::default();
        let definitions = tool_definitions(&config);
        let names: Vec<&str> = definitions
            .as_array()
            .unwrap()
            .iter()
            .map(|tool| tool["function"]["name"].as_str().unwrap())
            .collect();
        assert_eq!(names, vec!["app_settings_find"]);
        let names: Vec<String> = tool_definitions(&on_config())
            .as_array()
            .unwrap()
            .iter()
            .map(|tool| tool["function"]["name"].as_str().unwrap().to_string())
            .collect();
        assert_eq!(names, vec!["app_settings_find", "app_settings_change"]);
    }

    #[test]
    fn find_by_words_returns_catalog_lines() {
        let mut store = MemoryStore::new();
        let catalog = build_catalog(&store.current(), 2000, "SETTINGS");
        let out = run_tool(
            "app_settings_find",
            &json!({"query": "temperature"}),
            &SettingsToolsConfig::default(),
            &catalog,
            &mut store,
        );
        assert!(!out.is_error);
        assert!(out.text.contains("sampler_temp"), "{}", out.text);
        assert_eq!(out.event, diag::EVENT_FIND);
    }

    #[test]
    fn find_with_no_match_uses_the_original_line() {
        let mut store = MemoryStore::new();
        let catalog = build_catalog(&store.current(), 2000, "SETTINGS");
        let out = run_tool(
            "app_settings_find",
            &json!({"query": "zzqqxxyy"}),
            &SettingsToolsConfig::default(),
            &catalog,
            &mut store,
        );
        assert_eq!(out.text, "No changeable setting matches \"zzqqxxyy\".");
    }

    #[test]
    fn change_applies_and_reports_before_and_after() {
        let mut store = MemoryStore::new();
        let catalog = build_catalog(&store.current(), 2000, "SETTINGS");
        let out = run_tool(
            "app_settings_change",
            &json!({"changes": [{"key": "max_tokens", "value": "777"}]}),
            &on_config(),
            &catalog,
            &mut store,
        );
        assert!(!out.is_error, "{}", out.text);
        assert_eq!(out.changes.len(), 1);
        assert_eq!(out.changes[0].after, "777");
        assert!(out.text.contains("max_tokens"), "{}", out.text);
        assert!(out.text.contains("→"), "{}", out.text);
        assert_eq!(store.current().max_tokens, 777);
        assert_eq!(out.event, diag::EVENT_CHANGE);
        // Diag notes never carry a value.
        assert!(!out.diag.join(" ").contains("777"));
    }

    #[test]
    fn change_toggle_off_by_default_refuses() {
        let mut store = MemoryStore::new();
        let catalog = build_catalog(&store.current(), 2000, "SETTINGS");
        let out = run_tool(
            "app_settings_change",
            &json!({"changes": [{"key": "max_tokens", "value": "777"}]}),
            &SettingsToolsConfig::default(),
            &catalog,
            &mut store,
        );
        assert!(out.is_error);
        assert!(out.text.contains("turned off"), "{}", out.text);
        assert_eq!(store.current().max_tokens, Settings::default().max_tokens);
    }

    #[test]
    fn access_off_refuses_every_change() {
        let mut store = MemoryStore::new();
        let mut config = on_config();
        config.agent_settings_access = "OFF".to_string();
        let catalog = build_catalog(&store.current(), 2000, "SETTINGS");
        let out = run_tool(
            "app_settings_change",
            &json!({"changes": [{"key": "max_tokens", "value": "777"}]}),
            &config,
            &catalog,
            &mut store,
        );
        assert!(out.is_error);
        assert!(
            out.text
                .contains("turned off settings changes by the agent"),
            "{}",
            out.text
        );
    }

    #[test]
    fn ask_mode_preview_names_before_and_after() {
        let store = MemoryStore::new();
        let mut config = on_config();
        config.agent_settings_access = "ASK".to_string();
        let catalog = build_catalog(&store.current(), 2000, "SETTINGS");
        let preview = approval_preview(
            &json!({"changes": [{"key": "max_tokens", "value": "777"}]}),
            &config,
            &catalog,
        )
        .unwrap();
        assert!(preview.contains("max_tokens"), "{preview}");
        assert!(preview.contains("777"), "{preview}");
        // ALLOWED mode has no preview.
        assert!(approval_preview(
            &json!({"changes": [{"key": "max_tokens", "value": "777"}]}),
            &on_config(),
            &catalog,
        )
        .is_none());
    }

    #[test]
    fn unknown_key_refusal_reaches_the_model_verbatim() {
        let mut store = MemoryStore::new();
        let catalog = build_catalog(&store.current(), 2000, "SETTINGS");
        let out = run_tool(
            "app_settings_change",
            &json!({"changes": [{"key": "nope_key", "value": "1"}]}),
            &on_config(),
            &catalog,
            &mut store,
        );
        assert!(out.is_error);
        assert!(
            out.text
                .contains("Unknown setting \"nope_key\". Use app_settings_find."),
            "{}",
            out.text
        );
    }
}
