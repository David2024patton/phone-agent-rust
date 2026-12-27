//! browser_refresh: reload the current page in place.
//! Console logs are preserved by the host, as the
//! original's refresh preserves them.

use crate::config::BrowserConfig;
use crate::format::format_browser_state;
use crate::host::BrowserHost;
use crate::tools::BrowserToolOutcome;

/// Runs browser_refresh.
pub fn run(config: &BrowserConfig, host: &dyn BrowserHost) -> BrowserToolOutcome {
    match host.refresh(config) {
        Ok(state) => BrowserToolOutcome::ok(format_browser_state(config, &state)),
        Err(error) => BrowserToolOutcome::error(format!("browser_refresh failed: {error}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::FakeHost;

    #[test]
    fn refresh_returns_the_reloaded_state() {
        let host = FakeHost::default();
        let out = run(&BrowserConfig::default(), &host);
        assert!(!out.is_error);
        assert_eq!(host.calls.borrow()[0], "refresh");
    }
}
