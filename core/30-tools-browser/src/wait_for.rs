//! browser_wait_for: block until a condition holds on
//! the current page. The condition words are the
//! original's three, validated here before any host call
//! so an unknown condition is refused without touching
//! the page; the timeout is clamped by the config.

use serde_json::Value;

use crate::config::BrowserConfig;
use crate::format::format_browser_state;
use crate::host::BrowserHost;
use crate::tools::{arg_i64, arg_str, BrowserToolOutcome};

/// The condition words the family accepts.
pub const CONDITIONS: [&str; 3] = ["selector", "text", "url_contains"];

/// Runs browser_wait_for.
pub fn run(
    config: &BrowserConfig,
    host: &dyn BrowserHost,
    arguments: &Value,
) -> BrowserToolOutcome {
    let Some(condition) = arg_str(arguments, "condition") else {
        return BrowserToolOutcome::refused("Missing required argument: condition");
    };
    let Some(value) = arg_str(arguments, "value") else {
        return BrowserToolOutcome::refused("Missing required argument: value");
    };
    let condition = condition.to_lowercase();
    if !CONDITIONS.contains(&condition.as_str()) {
        return BrowserToolOutcome::refused(format!(
            "Unknown condition '{condition}'. Use selector, text, or url_contains."
        ));
    }
    let timeout_ms = config.clamp_wait_ms(
        arg_i64(arguments, "timeout_ms").and_then(|value| u64::try_from(value).ok()),
    );
    match host.wait_for(&condition, value, timeout_ms, config) {
        Ok(state) => BrowserToolOutcome::ok(format!(
            "Condition met.\n\n{}",
            format_browser_state(config, &state)
        )),
        Err(error) => BrowserToolOutcome::error(format!("browser_wait_for failed: {error}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::FakeHost;
    use serde_json::json;

    #[test]
    fn an_unknown_condition_is_refused_before_the_host() {
        let host = FakeHost::default();
        let out = run(
            &BrowserConfig::default(),
            &host,
            &json!({"condition": "vibes", "value": "x"}),
        );
        assert_eq!(out.proof, "refused");
        assert!(host.calls.borrow().is_empty());
    }

    #[test]
    fn the_timeout_is_clamped_before_the_host_sees_it() {
        let host = FakeHost::default();
        run(
            &BrowserConfig::default(),
            &host,
            &json!({"condition": "text", "value": "Done", "timeout_ms": 999999}),
        );
        assert_eq!(host.calls.borrow()[0], "wait_for text Done 30000");
    }
}
