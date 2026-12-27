//! Plain values the shell passes in for the settings tools.
//!
//! This crate never reads files itself. The shell reads the
//! named settings in 01-config and hands this struct in, so
//! the defaults here mirror the 01-config defaults for the
//! same values, and every cap the tools honor is a named
//! setting there, never a literal buried in this crate.

use std::collections::HashMap;

use crate::contract::{class_default_on, TOOL_SPECS};

/// The settings the settings tools run under.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct SettingsToolsConfig {
    /// Master switch for the whole family.
    pub master_enabled: bool,
    /// Per tool toggles by tool name. A tool with no entry
    /// falls back to its class default.
    pub enabled: HashMap<String, bool>,
    /// Whether the agent may change settings at all: the
    /// 01-config `agent_settings_access` word, OFF, ASK, or
    /// ALLOWED. Any other word reads as ALLOWED, matching
    /// the original's stored default rule.
    pub agent_settings_access: String,
    /// Cap on catalog rows one find call returns.
    pub find_max_results: u32,
    /// Cap on characters of one value a find line prints.
    pub value_max_chars: u32,
    /// Cap on changes one change call may carry.
    pub change_max_changes: u32,
    /// Cap on characters of one text value the change tool
    /// accepts.
    pub text_max_chars: u32,
    /// The page label the catalog prints for a row.
    pub page_label: String,
}

impl SettingsToolsConfig {
    /// Whether one tool may run: its own toggle when it has
    /// one, otherwise its class default.
    pub fn enabled(&self, name: &str) -> bool {
        if let Some(value) = self.enabled.get(name) {
            return *value;
        }
        match crate::contract::spec_for(name) {
            Some(spec) => class_default_on(spec.class),
            None => false,
        }
    }

    /// True when the user turned agent settings changes off.
    pub fn access_off(&self) -> bool {
        self.agent_settings_access.eq_ignore_ascii_case("OFF")
    }

    /// True when every change must wait for the user's
    /// approval in the chat. The registry wiring reads this
    /// to force the approvals ladder's asking rung for the
    /// change tool, the same way the original's ASK mode
    /// waits on every change.
    pub fn access_ask(&self) -> bool {
        self.agent_settings_access.eq_ignore_ascii_case("ASK")
    }
}

impl Default for SettingsToolsConfig {
    fn default() -> Self {
        let mut enabled = HashMap::new();
        for spec in TOOL_SPECS {
            enabled.insert(spec.name.to_string(), class_default_on(spec.class));
        }
        Self {
            master_enabled: true,
            enabled,
            agent_settings_access: "ALLOWED".to_string(),
            find_max_results: 25,
            value_max_chars: 80,
            change_max_changes: 16,
            text_max_chars: 2000,
            page_label: "SETTINGS".to_string(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_match_class_toggles() {
        let config = SettingsToolsConfig::default();
        assert!(config.master_enabled);
        assert!(config.enabled("app_settings_find"));
        assert!(!config.enabled("app_settings_change"));
        assert!(!config.enabled("unknown_tool"));
        assert!(!config.access_off());
        assert!(!config.access_ask());
    }

    #[test]
    fn explicit_toggle_beats_class_default() {
        let mut config = SettingsToolsConfig::default();
        config
            .enabled
            .insert("app_settings_change".to_string(), true);
        config
            .enabled
            .insert("app_settings_find".to_string(), false);
        assert!(config.enabled("app_settings_change"));
        assert!(!config.enabled("app_settings_find"));
    }

    #[test]
    fn access_words_read_case_insensitively() {
        let mut config = SettingsToolsConfig::default();
        config.agent_settings_access = "off".to_string();
        assert!(config.access_off());
        config.agent_settings_access = "Ask".to_string();
        assert!(config.access_ask());
        config.agent_settings_access = "anything else".to_string();
        assert!(!config.access_off());
        assert!(!config.access_ask());
    }
}
