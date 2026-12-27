//! browser_forward: go forward one page in browser
//! history, after a browser_back. Same history rules as
//! back, judged by the host.

use crate::config::BrowserConfig;
use crate::format::format_browser_state;
use crate::host::BrowserHost;
use crate::tools::BrowserToolOutcome;

/// Runs browser_forward.
pub fn run(config: &BrowserConfig, host: &dyn BrowserHost) -> BrowserToolOutcome {
    match host.forward(config) {
        Ok(state) => BrowserToolOutcome::ok(format_browser_state(config, &state)),
        Err(error) => BrowserToolOutcome::error(format!("browser_forward failed: {error}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::FakeHost;

    #[test]
    fn forward_returns_the_landed_state() {
        let mut host = FakeHost::default();
        host.state.url = "https://example.com/next".to_owned();
        let out = run(&BrowserConfig::default(), &host);
        assert!(!out.is_error);
        assert!(out.text.contains("https://example.com/next"));
    }
}
