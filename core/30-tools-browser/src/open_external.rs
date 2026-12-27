//! browser_open_external: ask Android to open an
//! http/https URL in the user's default browser. The
//! success text is the original's honest wording: the
//! request was dispatched; browser loading was not
//! verified.

use serde_json::Value;

use crate::config::BrowserConfig;
use crate::host::BrowserHost;
use crate::tools::{arg_str, BrowserToolOutcome};

/// Runs browser_open_external.
pub fn run(
    config: &BrowserConfig,
    host: &dyn BrowserHost,
    arguments: &Value,
) -> BrowserToolOutcome {
    let Some(url) = arg_str(arguments, "url") else {
        return BrowserToolOutcome::refused("Missing required argument: url");
    };
    match host.open_external(url, config) {
        Ok(()) => BrowserToolOutcome::ok(format!(
            "Requested Android to open {url} in the default browser or browser chooser. This confirms the request was dispatched; browser loading was not verified."
        )),
        Err(error) => {
            BrowserToolOutcome::error(format!("Failed to open {url} externally: {error}"))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::FakeHost;
    use serde_json::json;

    #[test]
    fn the_success_text_never_claims_the_browser_loaded() {
        let host = FakeHost::default();
        let out = run(
            &BrowserConfig::default(),
            &host,
            &json!({"url": "https://example.com/"}),
        );
        assert!(!out.is_error);
        assert!(out.text.contains("browser loading was not verified"));
    }
}
