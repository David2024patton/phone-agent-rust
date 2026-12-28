//! browser_back: go back one page in browser history.
//! The host judges the step by its history rules and
//! returns the state it actually landed on.

use crate::config::BrowserConfig;
use crate::format::format_browser_state;
use crate::host::BrowserHost;
use crate::tools::BrowserToolOutcome;

/// Runs browser_back.
pub fn run(config: &BrowserConfig, host: &dyn BrowserHost) -> BrowserToolOutcome {
    match host.back(config) {
        Ok(state) => BrowserToolOutcome::ok(format_browser_state(config, &state)),
        Err(error) => BrowserToolOutcome::error(format!("browser_back failed: {error}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::FakeHost;

    #[test]
    fn back_returns_the_landed_state() {
        let mut host = FakeHost::default();
        host.state.url = "https://example.com/before".to_owned();
        let out = run(&BrowserConfig::default(), &host);
        assert!(!out.is_error);
        assert!(out.text.contains("https://example.com/before"));
    }
}
