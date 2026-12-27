//! browser_eval: evaluate JavaScript in the page
//! context through the host's sandboxed eval. The result
//! value and any browser notices ride the outcome; a
//! thrown error is a tool failure, as the original's is.

use serde_json::Value;

use crate::config::BrowserConfig;
use crate::host::BrowserHost;
use crate::tools::{arg_str, BrowserToolOutcome};

/// Runs browser_eval.
pub fn run(
    config: &BrowserConfig,
    host: &dyn BrowserHost,
    arguments: &Value,
) -> BrowserToolOutcome {
    let Some(code) = arg_str(arguments, "code") else {
        return BrowserToolOutcome::refused("Missing required argument: code");
    };
    match host.eval_user(code, config) {
        Ok(outcome) => {
            let notices: String = outcome
                .notices
                .iter()
                .map(|notice| format!("\nBrowser notice: {notice}"))
                .collect();
            if outcome.ok {
                BrowserToolOutcome::ok(format!(
                    "Result: {}{}",
                    outcome.value.as_deref().unwrap_or("null"),
                    notices
                ))
            } else {
                BrowserToolOutcome::error(format!(
                    "JavaScript error: {}{}",
                    outcome.error.as_deref().unwrap_or("Unknown error"),
                    notices
                ))
            }
        }
        Err(error) => BrowserToolOutcome::error(format!("Failed to execute JavaScript: {error}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::BrowserEvalOutcome;
    use crate::test_support::FakeHost;
    use serde_json::json;

    #[test]
    fn a_value_comes_back_as_the_result() {
        let mut host = FakeHost::default();
        host.eval_outcome = Some(BrowserEvalOutcome {
            ok: true,
            value: Some("Example".to_owned()),
            error: None,
            notices: Vec::new(),
        });
        let out = run(
            &BrowserConfig::default(),
            &host,
            &json!({"code": "return document.title;"}),
        );
        assert_eq!(out.text, "Result: Example");
    }

    #[test]
    fn a_throw_is_a_tool_failure() {
        let mut host = FakeHost::default();
        host.eval_outcome = Some(BrowserEvalOutcome {
            ok: false,
            value: None,
            error: Some("boom".to_owned()),
            notices: Vec::new(),
        });
        let out = run(
            &BrowserConfig::default(),
            &host,
            &json!({"code": "throw new Error('boom')"}),
        );
        assert!(out.is_error);
        assert!(out.text.contains("JavaScript error: boom"));
    }
}
