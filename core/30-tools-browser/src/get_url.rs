//! browser_get_url: return just the current page URL
//! and title, without re-reading the DOM. The rendering
//! is the original's, including its blank and no-title
//! words.

use crate::config::BrowserConfig;
use crate::host::BrowserHost;
use crate::tools::BrowserToolOutcome;

/// Runs browser_get_url.
pub fn run(config: &BrowserConfig, host: &dyn BrowserHost) -> BrowserToolOutcome {
    match host.get_url(config) {
        Ok((url, title)) => BrowserToolOutcome::ok(format!(
            "URL: {}\nTitle: {}",
            if url.is_empty() { "(blank)" } else { &url },
            if title.is_empty() {
                "(no title)"
            } else {
                &title
            }
        )),
        Err(error) => BrowserToolOutcome::error(format!("browser_get_url failed: {error}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::FakeHost;

    #[test]
    fn a_blank_page_reports_blank() {
        let host = FakeHost::default();
        let out = run(&BrowserConfig::default(), &host);
        assert_eq!(out.text, "URL: (blank)\nTitle: (no title)");
    }
}
