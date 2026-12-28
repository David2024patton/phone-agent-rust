//! browser_get_dom: re-extract the interactive elements
//! and text from the active page without re-navigating.

use crate::config::BrowserConfig;
use crate::format::format_browser_state;
use crate::host::BrowserHost;
use crate::tools::BrowserToolOutcome;

/// Runs browser_get_dom.
pub fn run(config: &BrowserConfig, host: &dyn BrowserHost) -> BrowserToolOutcome {
    match host.extract_state(config) {
        Ok(state) => BrowserToolOutcome::ok(format_browser_state(config, &state)),
        Err(error) => BrowserToolOutcome::error(format!("Failed to extract DOM state: {error}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::FakeHost;

    #[test]
    fn get_dom_returns_the_formatted_state() {
        let mut host = FakeHost::default();
        host.state.url = "https://example.com/".to_owned();
        let out = run(&BrowserConfig::default(), &host);
        assert!(!out.is_error);
        assert!(out.text.contains("URL: https://example.com/"));
    }
}
