//! Plain values the shell passes in for the chat tools.
//!
//! This crate is transport free and config free: it never reads
//! 01-config itself. The shell reads the named settings there
//! and hands this struct in, so the defaults here mirror the
//! 01-config defaults for the same values.

use std::collections::HashMap;

use crate::contract::{class_default_on, TOOL_SPECS};

/// The settings the chat tools run under.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct ToolsConfig {
    /// Master switch for the whole family.
    pub master_enabled: bool,
    /// Per tool toggles by tool name. A tool with no entry
    /// falls back to its class default.
    pub enabled: HashMap<String, bool>,
    /// Host allowlist for network reads. Empty means any public
    /// host. An entry matches itself or any subdomain of it.
    pub allowed_hosts: Vec<String>,
    /// Maximum redirect hops a fetch may follow.
    pub max_redirects: u32,
    /// Timeout for one network fetch, in milliseconds.
    pub timeout_ms: u64,
    /// Cap on a fetched body, in bytes.
    pub max_bytes: u32,
    /// The search door: the endpoint web_search queries. The
    /// query string the model supplied is the only thing sent.
    pub search_endpoint: String,
    /// Cap on search results returned to the model.
    pub search_max_results: u32,
    /// The turn's search depth word ("instant", "deep",
    /// "deep_research", "max_research"), normalized by
    /// the shell from the chat's pick or the global
    /// chat_search_depth setting. The per-turn source
    /// budget is built from it.
    pub search_depth: String,
    /// Minimum pages a Deep turn must read, from the
    /// research_min_reads_deep setting.
    pub research_min_reads_deep: u32,
    /// Minimum pages a Deep Research turn must read,
    /// from the research_min_reads_deep_research
    /// setting.
    pub research_min_reads_deep_research: u32,
    /// Minimum pages a Max Research turn must read,
    /// from the research_min_reads_max_research
    /// setting.
    pub research_min_reads_max_research: u32,
    /// True when location answers are rounded coarse (one
    /// decimal place, about 11 km) instead of two.
    pub location_coarse: bool,
    /// Total wait for the foreground verification poll
    /// after open_app, in milliseconds (01-config
    /// `open_app_verify_timeout_ms`).
    pub open_app_verify_timeout_ms: u64,
    /// Gap between foreground polls, in milliseconds
    /// (01-config `open_app_verify_poll_ms`).
    pub open_app_verify_poll_ms: u64,
    /// Whether the agent takes the web fallback itself
    /// when a launch does not verify (01-config
    /// `open_app_web_fallback_enabled`).
    pub open_app_web_fallback_enabled: bool,
    /// The maps web door for a maps shaped fallback
    /// (01-config `open_app_maps_web_url`).
    pub open_app_maps_web_url: String,
    /// The generic web search door prefix for other
    /// fallbacks (01-config
    /// `open_app_generic_web_search_url`).
    pub open_app_generic_web_search_url: String,
}

impl ToolsConfig {
    /// The minimum reads the configured depth carries:
    /// the per-depth named values above, and 0 for
    /// every other depth (including instant), meaning
    /// no requirement.
    pub fn min_reads_for_depth(&self) -> u64 {
        match self.search_depth.as_str() {
            "deep" => self.research_min_reads_deep as u64,
            "deep_research" => self.research_min_reads_deep_research as u64,
            "max_research" => self.research_min_reads_max_research as u64,
            _ => 0,
        }
    }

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
}

impl Default for ToolsConfig {
    fn default() -> Self {
        let mut enabled = HashMap::new();
        for spec in TOOL_SPECS {
            enabled.insert(spec.name.to_string(), class_default_on(spec.class));
        }
        Self {
            master_enabled: true,
            enabled,
            allowed_hosts: Vec::new(),
            max_redirects: 5,
            timeout_ms: 15_000,
            max_bytes: 524_288,
            search_endpoint: "https://html.duckduckgo.com/html/".to_string(),
            search_max_results: 5,
            search_depth: "instant".to_string(),
            research_min_reads_deep: 2,
            research_min_reads_deep_research: 5,
            research_min_reads_max_research: 8,
            location_coarse: true,
            open_app_verify_timeout_ms: 3_000,
            open_app_verify_poll_ms: 250,
            open_app_web_fallback_enabled: true,
            open_app_maps_web_url: "https://www.google.com/maps".to_string(),
            open_app_generic_web_search_url: "https://duckduckgo.com/?q=".to_string(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_match_class_toggles() {
        let config = ToolsConfig::default();
        assert!(config.master_enabled);
        assert!(config.enabled("calculate"));
        assert!(config.enabled("read_url"));
        assert!(config.enabled("web_search"));
        assert!(config.enabled("draft_email"));
        assert!(config.enabled("get_time"));
        assert!(!config.enabled("set_alarm"));
        assert!(!config.enabled("set_reminder"));
        assert!(!config.enabled("open_app"));
        assert!(!config.enabled("get_location"));
        assert!(!config.enabled("unknown_tool"));
    }

    #[test]
    fn explicit_toggle_beats_class_default() {
        let mut config = ToolsConfig::default();
        config.enabled.insert("set_alarm".to_string(), true);
        config.enabled.insert("calculate".to_string(), false);
        assert!(config.enabled("set_alarm"));
        assert!(!config.enabled("calculate"));
    }

    #[test]
    fn missing_toggle_falls_back_to_class_default() {
        let mut config = ToolsConfig::default();
        config.enabled.clear();
        assert!(config.enabled("calculate"));
        assert!(!config.enabled("get_location"));
    }
}
