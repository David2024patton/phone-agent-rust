//! browser_screenshot: capture the current page through
//! the offscreen host and report what was saved. The
//! host fails in plain words rather than returning a
//! blank image when the page cannot be drawn.

use crate::config::BrowserConfig;
use crate::host::BrowserHost;
use crate::tools::BrowserToolOutcome;

/// Runs browser_screenshot.
pub fn run(config: &BrowserConfig, host: &dyn BrowserHost) -> BrowserToolOutcome {
    match host.screenshot(config) {
        Ok(result) => BrowserToolOutcome::ok(format!(
            "Screenshot captured: {} ({} bytes). Saved to workspace.",
            result.rel_path, result.size_bytes
        )),
        Err(error) => BrowserToolOutcome::error(format!("Failed to capture screenshot: {error}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::FakeHost;

    #[test]
    fn a_capture_reports_its_path_and_size() {
        let host = FakeHost::default();
        let out = run(&BrowserConfig::default(), &host);
        assert!(!out.is_error);
        assert!(out
            .text
            .contains(".alpha83/screenshots/20261227_010203.jpg"));
        assert!(out.text.contains("12345 bytes"));
    }
}
