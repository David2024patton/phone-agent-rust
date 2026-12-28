//! Plain values the shell passes in for actions.
//!
//! This crate is transport free and config free: it
//! never reads 01-config itself. The shell reads the
//! named settings there and hands this struct in, so
//! the defaults here mirror the 01-config defaults
//! for the same values.

use std::collections::HashMap;

use crate::contract::{class_default_on, TOOL_SPECS};

/// The settings the action tools run under.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct ActionsConfig {
    /// Master switch for the whole family.
    pub enabled: bool,
    /// Per tool toggles by tool name. A tool with no
    /// entry falls back to its class default.
    pub toggles: HashMap<String, bool>,
    /// How long the shell waits after a gesture for
    /// the screen to settle before the after snapshot
    /// is read, in milliseconds.
    pub settle_ms: u64,
    /// How many failed verifications in a row trip
    /// the watchdog and halt the hands for the run.
    pub watchdog_max_failed_verifications: u32,
    /// The battery floor, in percent: at or below it,
    /// while not charging, the hands pause.
    pub battery_floor_percent: u32,
    /// The heat pause point, in tenths of a degree
    /// Celsius: at or above it, the hands pause.
    pub heat_pause_tenths_celsius: i32,
    /// Whether background work on a virtual display
    /// is allowed at all. The virtual display lands
    /// in its own module; the value rides here so
    /// the shell passes one struct.
    pub background_work_enabled: bool,
    /// Whether the emergency stop is armed. It ships
    /// on; the stop itself is a shell surface (a
    /// hardware key and a notification action) that
    /// hands its state into every call.
    pub emergency_stop_enabled: bool,
    /// Whether launch_app takes the web fallback
    /// itself when a launch does not verify
    /// (01-config `open_app_web_fallback_enabled`).
    pub web_fallback_enabled: bool,
    /// The maps web door for a maps fallback
    /// (01-config `open_app_maps_web_url`).
    pub maps_web_url: String,
    /// The generic web search door prefix for other
    /// fallbacks (01-config
    /// `open_app_generic_web_search_url`).
    pub generic_web_search_url: String,
}

impl ActionsConfig {
    /// Whether one tool may run: its own toggle when
    /// it has one, otherwise its class default.
    pub fn enabled(&self, name: &str) -> bool {
        if let Some(value) = self.toggles.get(name) {
            return *value;
        }
        match crate::contract::spec_for(name) {
            Some(spec) => class_default_on(spec.class),
            None => false,
        }
    }
}

impl Default for ActionsConfig {
    fn default() -> Self {
        // The shipped toggles mirror the 01-config
        // defaults: all seven tools on, because the
        // approvals ladder is the gate on every
        // action, not the toggle.
        let mut toggles = HashMap::new();
        for spec in TOOL_SPECS {
            toggles.insert(spec.name.to_string(), true);
        }
        Self {
            enabled: true,
            toggles,
            settle_ms: 700,
            watchdog_max_failed_verifications: 3,
            battery_floor_percent: 20,
            heat_pause_tenths_celsius: 450,
            background_work_enabled: false,
            emergency_stop_enabled: true,
            web_fallback_enabled: true,
            maps_web_url: "https://www.google.com/maps".to_string(),
            generic_web_search_url: "https://duckduckgo.com/?q=".to_string(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_mirror_the_config_settings() {
        let config = ActionsConfig::default();
        assert!(config.enabled);
        assert_eq!(config.settle_ms, 700);
        assert_eq!(config.watchdog_max_failed_verifications, 3);
        assert_eq!(config.battery_floor_percent, 20);
        assert_eq!(config.heat_pause_tenths_celsius, 450);
        assert!(!config.background_work_enabled);
        assert!(config.emergency_stop_enabled);
        for spec in TOOL_SPECS {
            assert!(config.enabled(spec.name), "{}", spec.name);
        }
        assert!(!config.enabled("unknown_tool"));
    }

    #[test]
    fn explicit_toggle_beats_the_default() {
        let mut config = ActionsConfig::default();
        config.toggles.insert("tap".to_string(), false);
        assert!(!config.enabled("tap"));
        assert!(config.enabled("swipe"));
    }

    #[test]
    fn missing_toggle_falls_back_to_class_default() {
        let mut config = ActionsConfig::default();
        config.toggles.clear();
        // The world_acting class default is on in this
        // crate; the ladder is the gate.
        assert!(config.enabled("tap"));
        assert!(!config.enabled("unknown_tool"));
    }
}
