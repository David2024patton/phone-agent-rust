//! The browser family's own config shape: the values the
//! runners and the shell host need, mapped once from
//! 01-config by app-core's browser_jni. This crate never
//! reads 01-config itself; the shell passes plain values
//! in, and passes the host caps to the Java host on every
//! call so the settings file is the one place they live.

use std::collections::HashMap;

/// Every value the browser family runs on.
#[derive(Debug, Clone, PartialEq)]
pub struct BrowserConfig {
    /// The family master switch (tools_browser_enabled).
    pub master_enabled: bool,
    /// Per-tool switches, by tool name.
    pub enabled: HashMap<String, bool>,
    /// How long navigate waits for its document to finish.
    pub navigate_timeout_ms: u64,
    /// How long an action waits to detect its navigation began.
    pub detect_ms: u64,
    /// Poll interval while waiting for a page.
    pub poll_ms: u64,
    /// How long one page JavaScript evaluation may run.
    pub eval_timeout_ms: u64,
    /// How long eval waits for a staged promise to settle.
    pub promise_timeout_ms: u64,
    /// Default wait for browser_wait_for.
    pub wait_default_ms: u64,
    /// Shortest wait browser_wait_for accepts.
    pub wait_min_ms: u64,
    /// Longest wait browser_wait_for accepts.
    pub wait_max_ms: u64,
    /// Console log ring buffer cap on the host.
    pub logs_max: u32,
    /// Action trail cap on the host.
    pub track_max: u32,
    /// Most interactive elements one DOM indexing returns.
    pub dom_max_elements: u32,
    /// Most page text characters one DOM indexing returns.
    pub dom_text_max_chars: u32,
    /// Most page text characters the formatted state shows.
    pub state_text_excerpt_chars: u32,
    /// Default character cap for browser_read.
    pub read_default_chars: u32,
    /// Lowest character cap browser_read accepts.
    pub read_min_chars: u32,
    /// Highest character cap browser_read accepts.
    pub read_max_chars: u32,
    /// Most image URLs one browser_read image scan returns.
    pub read_max_images: u32,
    /// Default scroll distance for browser_scroll, in pixels.
    pub scroll_default_px: i64,
    /// Most history step attempts before a stall is reported.
    pub history_max_attempts: u32,
    /// How long a history step waits for a load in flight.
    pub pending_load_ms: u64,
    /// How long the host waits for scroll to settle.
    pub scroll_settle_ms: u64,
    /// Workspace folder screenshots are saved under.
    pub screenshots_dir: String,
    /// Host name workspace pages are served under.
    pub workspace_host: String,
    /// Path prefix workspace pages are served under.
    pub workspace_path_prefix: String,
    /// Suffix appended to the WebView user agent.
    pub user_agent_suffix: String,
    /// Layout width of the offscreen WebView, in pixels.
    pub viewport_width_px: u32,
    /// Layout height of the offscreen WebView, in pixels.
    pub viewport_height_px: u32,
}

impl Default for BrowserConfig {
    /// The 01-config defaults, so tests and the no-settings
    /// path run on the same values the settings file ships.
    fn default() -> Self {
        Self {
            master_enabled: true,
            enabled: HashMap::new(),
            navigate_timeout_ms: 20_000,
            detect_ms: 2_500,
            poll_ms: 100,
            eval_timeout_ms: 10_000,
            promise_timeout_ms: 10_000,
            wait_default_ms: 5_000,
            wait_min_ms: 250,
            wait_max_ms: 30_000,
            logs_max: 200,
            track_max: 50,
            dom_max_elements: 120,
            dom_text_max_chars: 2_000,
            state_text_excerpt_chars: 1_500,
            read_default_chars: 20_000,
            read_min_chars: 1_000,
            read_max_chars: 60_000,
            read_max_images: 8,
            scroll_default_px: 500,
            history_max_attempts: 5,
            pending_load_ms: 8_000,
            scroll_settle_ms: 1_500,
            screenshots_dir: ".alpha83/screenshots".to_owned(),
            workspace_host: "alpha83.workspace".to_owned(),
            workspace_path_prefix: "/ws/".to_owned(),
            user_agent_suffix: "Alpha83Agent/1.0".to_owned(),
            viewport_width_px: 1080,
            viewport_height_px: 1920,
        }
    }
}

impl BrowserConfig {
    /// True when the named tool's switch is on. A tool with
    /// no entry in the map is off: the shell fills the map
    /// from the spec table, so a missing entry means the
    /// wiring forgot the tool, and off is the safe answer.
    pub fn enabled(&self, name: &str) -> bool {
        self.enabled.get(name).copied().unwrap_or(false)
    }

    /// The wait browser_wait_for runs with: the caller's
    /// value or the configured default, clamped to the
    /// configured window. The original clamps the same way
    /// (250 through 30,000 ms at its defaults).
    pub fn clamp_wait_ms(&self, requested: Option<u64>) -> u64 {
        requested
            .unwrap_or(self.wait_default_ms)
            .clamp(self.wait_min_ms, self.wait_max_ms)
    }

    /// The character cap browser_read runs with: the
    /// caller's value or the configured default, clamped
    /// to the configured window.
    pub fn clamp_read_chars(&self, requested: Option<u32>) -> u32 {
        requested
            .unwrap_or(self.read_default_chars)
            .clamp(self.read_min_chars, self.read_max_chars)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wait_clamps_to_the_configured_window() {
        let config = BrowserConfig::default();
        assert_eq!(config.clamp_wait_ms(None), 5_000);
        assert_eq!(config.clamp_wait_ms(Some(10)), 250);
        assert_eq!(config.clamp_wait_ms(Some(99_000)), 30_000);
        assert_eq!(config.clamp_wait_ms(Some(700)), 700);
    }

    #[test]
    fn read_chars_clamp_to_the_configured_window() {
        let config = BrowserConfig::default();
        assert_eq!(config.clamp_read_chars(None), 20_000);
        assert_eq!(config.clamp_read_chars(Some(5)), 1_000);
        assert_eq!(config.clamp_read_chars(Some(999_000)), 60_000);
    }

    #[test]
    fn a_tool_with_no_switch_entry_is_off() {
        let config = BrowserConfig::default();
        assert!(!config.enabled("browser_navigate"));
    }
}
