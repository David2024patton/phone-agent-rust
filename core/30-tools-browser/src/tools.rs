//! The family surface: the OpenAI style tool definitions
//! and the one run_tool entry the agent loop calls.
//!
//! run_tool refuses, with a plain reason, when the name is
//! not a browser tool, when the master switch is off, or
//! when the tool toggle is off. Every outcome carries one
//! notice line with an event name and status word only,
//! never an argument value, page content, or typed text,
//! for the shell's diag log and Beacon pulse.

use serde_json::{json, Value};

use crate::config::BrowserConfig;
use crate::contract::{spec_for, TOOL_SPECS};
use crate::host::BrowserHost;

/// The outcome of running one browser tool.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct BrowserToolOutcome {
    /// Plain text the model can use.
    pub text: String,
    /// True when the call could not run or failed.
    pub is_error: bool,
    /// How the call ended: executed, refused, or error.
    pub proof: &'static str,
    /// Plain diag lines raised while the call ran, for
    /// the shell to write to the diag log and pulse to
    /// Beacon. One per call here: the tool's event name
    /// and its status word, nothing else.
    pub notices: Vec<String>,
}

impl BrowserToolOutcome {
    /// A successful run.
    pub fn ok(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            is_error: false,
            proof: "executed",
            notices: Vec::new(),
        }
    }

    /// A plain refusal: the call was not run, and the text
    /// says why.
    pub fn refused(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            is_error: true,
            proof: "refused",
            notices: Vec::new(),
        }
    }

    /// A failure while running.
    pub fn error(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            is_error: true,
            proof: "error",
            notices: Vec::new(),
        }
    }
}

/// Attaches the family's one notice line: the event name
/// (the tool name) and the outcome's status word only.
pub(crate) fn with_notice(mut outcome: BrowserToolOutcome, name: &str) -> BrowserToolOutcome {
    outcome
        .notices
        .push(format!("browser: {name} {}", outcome.proof));
    outcome
}

/// A required string argument, or the refusal text the
/// original's tools throw for a missing one.
pub(crate) fn arg_str<'a>(arguments: &'a Value, key: &str) -> Option<&'a str> {
    arguments.get(key).and_then(|value| value.as_str())
}

/// An optional integer argument. The original reads ids
/// and amounts through the JSON primitive's int view, so
/// a number carried as a string still counts.
pub(crate) fn arg_i64(arguments: &Value, key: &str) -> Option<i64> {
    let value = arguments.get(key)?;
    value
        .as_i64()
        .or_else(|| value.as_str().and_then(|text| text.parse::<i64>().ok()))
}

/// An optional boolean argument.
pub(crate) fn arg_bool(arguments: &Value, key: &str) -> bool {
    arguments
        .get(key)
        .and_then(|value| value.as_bool())
        .unwrap_or(false)
}

fn parameters_for(name: &str) -> (Value, Vec<&'static str>) {
    let string = |description: &str| json!({"type": "string", "description": description});
    let integer = |description: &str| json!({"type": "integer", "description": description});
    let boolean = |description: &str| json!({"type": "boolean", "description": description});
    let id = integer(
        "The numeric element id from previous DOM indexing. Ignored when 'selector' is supplied.",
    );
    let selector = string("Optional CSS selector. Takes precedence over 'id'.");
    match name {
        "browser_navigate" => (
            json!({"url": string("The target URL (e.g. 'https://example.com', 'http://localhost:5173', or 'index.html').")}),
            vec!["url"],
        ),
        "browser_click" => (
            json!({
                "id": integer("The numeric element id from previous DOM indexing (e.g. 3). Ignored when 'selector' is supplied."),
                "selector": string("Optional CSS selector (e.g. '#submit-btn', 'button.primary'). Takes precedence over 'id'.")
            }),
            vec![],
        ),
        "browser_type" => (
            json!({
                "text": string("The text to type into the element."),
                "id": id,
                "selector": selector,
                "clear_first": boolean("Whether to clear existing text before typing (default false).")
            }),
            vec!["text"],
        ),
        "browser_scroll" => (
            json!({
                "direction": string("Scroll direction: 'down' (default), 'up', 'left', or 'right'."),
                "amount": integer("Scroll distance in pixels (default from the browser_scroll_default_px setting).")
            }),
            vec![],
        ),
        "browser_read" => (
            json!({
                "url": string("The http(s) URL to render."),
                "max_chars": integer("Maximum characters to return (default and caps from the browser_read settings)."),
                "images": boolean("Also return direct image URLs rendered on the page (default false)."),
                "screenshot": string("Optional: none (default), viewport, or full_page. Captures rendered HTML/CSS, not just image assets. Full pages are capped by the host's capture limits; the result says when a capture is truncated.")
            }),
            vec!["url"],
        ),
        "browser_eval" => (
            json!({"code": string("JavaScript to run, e.g. `return document.title;` or `await fetch('/api').then(r => r.json())`.")}),
            vec!["code"],
        ),
        "browser_get_logs" => (
            json!({
                "level": string("Filter by level: 'ERROR', 'WARN', 'LOG', 'DEBUG', or leave empty for all."),
                "source": string("Only logs whose page URL or script source contains this substring."),
                "clear": boolean("Whether to clear the log buffer after reading (default false).")
            }),
            vec![],
        ),
        "browser_wait_for" => (
            json!({
                "condition": string("selector | text | url_contains"),
                "value": string("The CSS selector, text, or URL substring to wait for."),
                "timeout_ms": integer("Max wait in milliseconds (default and caps from the browser_wait settings).")
            }),
            vec!["condition", "value"],
        ),
        "browser_open_external" => (
            json!({"url": string("Absolute http or https URL, including localhost URLs.")}),
            vec!["url"],
        ),
        // browser_get_dom, browser_screenshot, browser_back,
        // browser_forward, browser_refresh, browser_get_url
        // take no arguments.
        _ => (json!({}), vec![]),
    }
}

/// The OpenAI style tool definitions for the family,
/// filtered by the master switch and the per-tool
/// toggles, in spec table order.
pub fn tool_definitions(config: &BrowserConfig) -> Value {
    if !config.master_enabled {
        return json!([]);
    }
    let rows: Vec<Value> = TOOL_SPECS
        .iter()
        .filter(|spec| config.enabled(spec.name))
        .map(|spec| {
            let (properties, required) = parameters_for(spec.name);
            json!({
                "type": "function",
                "function": {
                    "name": spec.name,
                    "description": spec.description,
                    "parameters": {
                        "type": "object",
                        "properties": properties,
                        "required": required,
                    }
                }
            })
        })
        .collect();
    Value::Array(rows)
}

/// Runs one browser tool by name over the host seam. The
/// registry in app-core calls this; the refusal order is
/// the workspace family's: unknown name, master switch,
/// per-tool toggle, then the runner.
pub fn run_tool(
    name: &str,
    arguments: &Value,
    config: &BrowserConfig,
    host: &dyn BrowserHost,
) -> BrowserToolOutcome {
    let Some(spec) = spec_for(name) else {
        return BrowserToolOutcome::refused(format!("Unknown browser tool: {name}"));
    };
    if !config.master_enabled {
        return with_notice(
            BrowserToolOutcome::refused(
                "The browser tools are turned off in settings, so this call did not run.",
            ),
            name,
        );
    }
    if !config.enabled(name) {
        return with_notice(
            BrowserToolOutcome::refused(format!(
                "The {} tool is turned off in settings, so this call did not run.",
                spec.title
            )),
            name,
        );
    }
    let outcome = match name {
        "browser_navigate" => crate::navigate::run(config, host, arguments),
        "browser_click" => crate::click::run(config, host, arguments),
        "browser_type" => crate::type_tool::run(config, host, arguments),
        "browser_scroll" => crate::scroll::run(config, host, arguments),
        "browser_get_dom" => crate::get_dom::run(config, host),
        "browser_read" => crate::read::run(config, host, arguments),
        "browser_eval" => crate::eval::run(config, host, arguments),
        "browser_screenshot" => crate::screenshot::run(config, host),
        "browser_get_logs" => crate::get_logs::run(config, host, arguments),
        "browser_wait_for" => crate::wait_for::run(config, host, arguments),
        "browser_back" => crate::back::run(config, host),
        "browser_forward" => crate::forward::run(config, host),
        "browser_refresh" => crate::refresh::run(config, host),
        "browser_get_url" => crate::get_url::run(config, host),
        "browser_open_external" => crate::open_external::run(config, host, arguments),
        _ => BrowserToolOutcome::refused(format!("Unknown browser tool: {name}")),
    };
    with_notice(outcome, name)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::FakeHost;

    fn config_with_all_on() -> BrowserConfig {
        let mut config = BrowserConfig::default();
        for spec in TOOL_SPECS {
            config.enabled.insert(spec.name.to_owned(), true);
        }
        config
    }

    #[test]
    fn definitions_carry_all_fifteen_when_all_switches_are_on() {
        let defs = tool_definitions(&config_with_all_on());
        let rows = defs.as_array().expect("array");
        assert_eq!(rows.len(), 15);
        assert_eq!(rows[0]["function"]["name"], "browser_navigate");
        assert_eq!(rows[14]["function"]["name"], "browser_open_external");
    }

    #[test]
    fn definitions_are_empty_when_the_master_switch_is_off() {
        let mut config = config_with_all_on();
        config.master_enabled = false;
        assert_eq!(tool_definitions(&config), json!([]));
    }

    #[test]
    fn an_unknown_name_is_refused_before_any_switch() {
        let host = FakeHost::default();
        let out = run_tool("browser_fly", &json!({}), &config_with_all_on(), &host);
        assert!(out.is_error);
        assert_eq!(out.proof, "refused");
    }

    #[test]
    fn a_toggled_off_tool_is_refused_and_names_itself() {
        let host = FakeHost::default();
        let mut config = config_with_all_on();
        config.enabled.insert("browser_click".to_owned(), false);
        let out = run_tool("browser_click", &json!({"id": 1}), &config, &host);
        assert!(out.is_error);
        assert!(out.text.contains("Browser click"));
        assert_eq!(out.notices, ["browser: browser_click refused"]);
    }
}
