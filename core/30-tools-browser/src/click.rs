//! browser_click: click an interactive element by its
//! numeric id or a CSS selector. The selector wins when
//! both are given (see `targets::resolve_element_target`)
//! and the result says so, as the original's does.

use serde_json::Value;

use crate::config::BrowserConfig;
use crate::format::format_browser_state;
use crate::host::BrowserHost;
use crate::targets::{resolve_element_target, selector_overrode_id};
use crate::tools::{arg_i64, arg_str, BrowserToolOutcome};

/// Runs browser_click.
pub fn run(
    config: &BrowserConfig,
    host: &dyn BrowserHost,
    arguments: &Value,
) -> BrowserToolOutcome {
    let id = arg_i64(arguments, "id");
    let selector = arg_str(arguments, "selector");
    let Some(target) = resolve_element_target(id, selector) else {
        return BrowserToolOutcome::refused(
            "Provide either 'id' (integer) or 'selector' (string) to click an element.",
        );
    };
    let overrode = selector_overrode_id(id, selector);
    match host.click(&target, config) {
        Ok(mut state) => {
            if overrode {
                let note = format!("selector used; id {} ignored", id.unwrap_or(0));
                state.error = Some(match state.error {
                    Some(existing) => format!("{existing}; {note}"),
                    None => note,
                });
            }
            BrowserToolOutcome::ok(format_browser_state(config, &state))
        }
        Err(error) => BrowserToolOutcome::error(format!("Failed to click element: {error}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::FakeHost;
    use serde_json::json;

    #[test]
    fn neither_id_nor_selector_is_refused() {
        let host = FakeHost::default();
        let out = run(&BrowserConfig::default(), &host, &json!({}));
        assert_eq!(out.proof, "refused");
        assert!(host.calls.borrow().is_empty());
    }

    #[test]
    fn a_selector_click_says_the_id_was_ignored() {
        let host = FakeHost::default();
        let out = run(
            &BrowserConfig::default(),
            &host,
            &json!({"id": 3, "selector": "#go"}),
        );
        assert!(!out.is_error);
        assert!(out.text.contains("selector used; id 3 ignored"));
        assert_eq!(host.calls.borrow()[0], "click Element matching '#go'");
    }
}
