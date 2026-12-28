//! Plain values the shell passes in for perception.
//!
//! This crate is transport free and config free: it
//! never reads 01-config itself. The shell reads the
//! named settings there and hands this struct in, so
//! the defaults here mirror the 01-config defaults for
//! the same values.

use std::collections::HashMap;

use crate::contract::{class_default_on, TOOL_SPECS};

/// The settings the perception tools run under.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct PerceptionConfig {
    /// Master switch for the whole family.
    pub enabled: bool,
    /// Cap on one screen summary, in estimated tokens.
    /// Whole lines are kept until the next line would
    /// pass this cap.
    pub summary_token_cap: u64,
    /// Cap on nodes kept from one screen tree after
    /// filtering.
    pub max_nodes: u32,
    /// Cap on the depth of the screen tree the filter
    /// walks.
    pub max_depth: u32,
    /// How many screenshot files the capture store
    /// keeps; older captures are dropped past this
    /// count. The host owns the store; the value rides
    /// here so the shell passes one struct.
    pub capture_keep: u32,
    /// Per tool toggles by tool name. A tool with no
    /// entry falls back to its class default.
    pub toggles: HashMap<String, bool>,
}

impl PerceptionConfig {
    /// Whether one tool may run: its own toggle when it
    /// has one, otherwise its class default.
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

impl Default for PerceptionConfig {
    fn default() -> Self {
        // The shipped toggles mirror the 01-config
        // defaults: all three tools on. The sensitive
        // capture tool ships on here even though its
        // class default is off, because the approvals
        // fence, not the toggle, is what guards it:
        // every screenshot asks through the non-waivable
        // screenshot ask before it can run.
        let mut toggles = HashMap::new();
        for spec in TOOL_SPECS {
            toggles.insert(spec.name.to_string(), true);
        }
        Self {
            enabled: true,
            summary_token_cap: 600,
            max_nodes: 400,
            max_depth: 12,
            capture_keep: 20,
            toggles,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_mirror_the_config_settings() {
        let config = PerceptionConfig::default();
        assert!(config.enabled);
        assert_eq!(config.summary_token_cap, 600);
        assert_eq!(config.max_nodes, 400);
        assert_eq!(config.max_depth, 12);
        assert_eq!(config.capture_keep, 20);
        assert!(config.enabled("current_app"));
        assert!(config.enabled("screen_summary"));
        assert!(config.enabled("screen_capture"));
        assert!(!config.enabled("unknown_tool"));
    }

    #[test]
    fn explicit_toggle_beats_the_default() {
        let mut config = PerceptionConfig::default();
        config.toggles.insert("screen_capture".to_string(), false);
        config.toggles.insert("current_app".to_string(), false);
        assert!(!config.enabled("screen_capture"));
        assert!(!config.enabled("current_app"));
        assert!(config.enabled("screen_summary"));
    }

    #[test]
    fn missing_toggle_falls_back_to_class_default() {
        let mut config = PerceptionConfig::default();
        config.toggles.clear();
        assert!(config.enabled("current_app"));
        assert!(config.enabled("screen_summary"));
        assert!(!config.enabled("screen_capture"));
    }
}
