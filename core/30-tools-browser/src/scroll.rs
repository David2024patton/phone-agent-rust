//! browser_scroll: scroll the page viewport in a
//! direction by a pixel amount. The direction words and
//! the default amount are the original's; the amount
//! default is the browser_scroll_default_px setting.

use serde_json::Value;

use crate::config::BrowserConfig;
use crate::format::format_browser_state;
use crate::host::BrowserHost;
use crate::tools::{arg_i64, arg_str, BrowserToolOutcome};

/// Runs browser_scroll.
pub fn run(
    config: &BrowserConfig,
    host: &dyn BrowserHost,
    arguments: &Value,
) -> BrowserToolOutcome {
    let direction = arg_str(arguments, "direction").unwrap_or("down");
    let amount = arg_i64(arguments, "amount").unwrap_or(config.scroll_default_px);
    let (dx, dy) = match direction.to_lowercase().as_str() {
        "up" => (0, -amount),
        "left" => (-amount, 0),
        "right" => (amount, 0),
        // "down" and anything unrecognized scroll down, as
        // the original's delta math does.
        _ => (0, amount),
    };
    match host.scroll(dx, dy, config) {
        Ok(state) => BrowserToolOutcome::ok(format_browser_state(config, &state)),
        Err(error) => BrowserToolOutcome::error(format!("Failed to scroll page: {error}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::FakeHost;
    use serde_json::json;

    #[test]
    fn the_default_scroll_is_down_by_the_configured_amount() {
        let host = FakeHost::default();
        run(&BrowserConfig::default(), &host, &json!({}));
        assert_eq!(host.calls.borrow()[0], "scroll 0,500");
    }

    #[test]
    fn up_and_left_negate_the_amount() {
        let host = FakeHost::default();
        run(
            &BrowserConfig::default(),
            &host,
            &json!({"direction": "up", "amount": 200}),
        );
        run(
            &BrowserConfig::default(),
            &host,
            &json!({"direction": "left", "amount": 200}),
        );
        assert_eq!(host.calls.borrow()[0], "scroll 0,-200");
        assert_eq!(host.calls.borrow()[1], "scroll -200,0");
    }
}
