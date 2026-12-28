//! browser_type: type text into an input, textarea, or
//! contenteditable element by id or selector. The text
//! itself never reaches a notice, a diag line, or this
//! module's output beyond the state the host returns.

use serde_json::Value;

use crate::config::BrowserConfig;
use crate::format::format_browser_state;
use crate::host::BrowserHost;
use crate::targets::{resolve_element_target, selector_overrode_id};
use crate::tools::{arg_bool, arg_i64, arg_str, BrowserToolOutcome};

/// Runs browser_type.
pub fn run(
    config: &BrowserConfig,
    host: &dyn BrowserHost,
    arguments: &Value,
) -> BrowserToolOutcome {
    let Some(text) = arg_str(arguments, "text") else {
        return BrowserToolOutcome::refused("Missing required argument: text");
    };
    let id = arg_i64(arguments, "id");
    let selector = arg_str(arguments, "selector");
    let clear_first = arg_bool(arguments, "clear_first");
    let Some(target) = resolve_element_target(id, selector) else {
        return BrowserToolOutcome::refused(
            "Provide either 'id' (integer) or 'selector' (string) targeting the input element.",
        );
    };
    let overrode = selector_overrode_id(id, selector);
    match host.type_text(&target, text, clear_first, config) {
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
        Err(error) => BrowserToolOutcome::error(format!("Failed to type into element: {error}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::FakeHost;
    use serde_json::json;

    #[test]
    fn a_missing_text_is_refused() {
        let host = FakeHost::default();
        let out = run(&BrowserConfig::default(), &host, &json!({"id": 1}));
        assert_eq!(out.proof, "refused");
    }

    #[test]
    fn typing_reaches_the_host_with_its_clear_flag() {
        let host = FakeHost::default();
        let out = run(
            &BrowserConfig::default(),
            &host,
            &json!({"text": "hello", "id": 2, "clear_first": true}),
        );
        assert!(!out.is_error);
        assert_eq!(host.calls.borrow()[0], "type Element 2 clear=true");
        // The typed text is not in the call record.
        assert!(!host.calls.borrow()[0].contains("hello"));
    }
}
