//! The family surface: the OpenAI style tool definitions and
//! the one run_tool entry the agent loop calls.
//!
//! run_tool refuses, with a plain reason, when the master
//! switch is off, when the tool toggle is off, or when the
//! name is not a chat tool.

use serde_json::{json, Value};

use crate::config::ToolsConfig;
use crate::contract::{spec_for, TOOL_SPECS};
use crate::host::IntentHost;
use crate::net::Net;

/// The outcome of running one chat tool.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct ChatToolOutcome {
    /// Plain text the model can use.
    pub text: String,
    /// True when the call could not run or failed.
    pub is_error: bool,
    /// How the call ended: executed, drafted, refused, or
    /// error.
    pub proof: &'static str,
}

impl ChatToolOutcome {
    /// A successful run.
    pub fn ok(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            is_error: false,
            proof: "executed",
        }
    }

    /// A plain refusal: the call was not run, and the text
    /// says why.
    pub fn refused(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            is_error: true,
            proof: "refused",
        }
    }

    /// A failure while running.
    pub fn error(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            is_error: true,
            proof: "error",
        }
    }
}

fn source_schema() -> Value {
    json!({
        "type": "string",
        "enum": ["user_words", "context"],
        "description": "Where the target came from: user_words when the person typed it in this chat, context when it came from anything else the app read."
    })
}

fn parameters_for(name: &str) -> (Value, Vec<&'static str>) {
    let string = |description: &str| json!({"type": "string", "description": description});
    match name {
        "calculate" => (
            json!({"expression": string("The arithmetic expression to work out.")}),
            vec!["expression"],
        ),
        "datetime" => (
            json!({
                "action": {
                    "type": "string",
                    "enum": ["now", "add", "diff", "weekday"],
                    "description": "The date job to do."
                },
                "date": string("An ISO date or datetime, used by add and weekday."),
                "amount": {"type": "integer", "description": "How much to add, used by add."},
                "unit": {
                    "type": "string",
                    "enum": ["days", "hours", "minutes"],
                    "description": "The unit of the amount, used by add."
                },
                "start": string("The start ISO date or datetime, used by diff."),
                "end": string("The end ISO date or datetime, used by diff.")
            }),
            vec!["action"],
        ),
        "render_html" => (
            json!({"html": string("The block of HTML to clean for safe display.")}),
            vec!["html"],
        ),
        "read_url" => (
            json!({
                "url": string("The public web page address to fetch."),
                "source": source_schema()
            }),
            vec!["url", "source"],
        ),
        "web_search" => (
            json!({
                "query": string("The search query, in the person's own words."),
                "source": source_schema()
            }),
            vec!["query", "source"],
        ),
        "draft_email" => (
            json!({
                "to": string("The address the draft is for. Optional."),
                "subject": string("The draft subject line. Optional."),
                "body": string("The draft body text.")
            }),
            vec!["body"],
        ),
        "draft_sms" => (
            json!({
                "to": string("The number the draft is for. Optional."),
                "body": string("The draft message text.")
            }),
            vec!["body"],
        ),
        "get_time" => (json!({}), vec![]),
        "set_alarm" => (
            json!({
                "hour": {"type": "integer", "minimum": 0, "maximum": 23, "description": "The alarm hour, 0 to 23."},
                "minute": {"type": "integer", "minimum": 0, "maximum": 59, "description": "The alarm minute, 0 to 59."},
                "label": string("A label for the alarm. Optional.")
            }),
            vec!["hour", "minute"],
        ),
        "set_reminder" => (
            json!({
                "title": string("The reminder title."),
                "start_epoch_ms": {"type": "integer", "description": "When the reminder starts, in milliseconds since the Unix epoch."},
                "notes": string("Notes for the reminder. Optional.")
            }),
            vec!["title", "start_epoch_ms"],
        ),
        "open_app" => (
            json!({"target": string("An http or https URL, or an app package id.")}),
            vec!["target"],
        ),
        "get_location" => (json!({}), vec![]),
        _ => (json!({}), vec![]),
    }
}

/// The OpenAI style tools array for this family: only tools
/// whose toggle is on, and an empty array when the master
/// switch is off.
pub fn tool_definitions(config: &ToolsConfig) -> Value {
    if !config.master_enabled {
        return json!([]);
    }
    let tools: Vec<Value> = TOOL_SPECS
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
                        "required": required
                    }
                }
            })
        })
        .collect();
    Value::Array(tools)
}

/// Run one chat tool by name.
pub fn run_tool(
    name: &str,
    arguments: &Value,
    config: &ToolsConfig,
    net: &dyn Net,
    host: &dyn IntentHost,
) -> ChatToolOutcome {
    run_tool_with_budget(name, arguments, config, net, host, None)
}

/// Run one chat tool by name, sharing the turn's
/// source budget with the two tools that claim on it
/// (web_search and read_url). Every other tool runs
/// exactly as `run_tool` runs it.
pub fn run_tool_with_budget(
    name: &str,
    arguments: &Value,
    config: &ToolsConfig,
    net: &dyn Net,
    host: &dyn IntentHost,
    budget: Option<&crate::search_budget::SharedSearchBudget>,
) -> ChatToolOutcome {
    if !config.master_enabled {
        return ChatToolOutcome::refused(
            "Chat tools are turned off, so this call was not run.".to_string(),
        );
    }
    let Some(spec) = spec_for(name) else {
        return ChatToolOutcome::refused(format!(
            "The tool {name} is not a chat tool, so this call was not run."
        ));
    };
    if !config.enabled(name) {
        return ChatToolOutcome::refused(format!(
            "The {} tool is turned off, so this call was not run.",
            spec.title
        ));
    }
    match name {
        "calculate" => crate::calculate::run(arguments),
        "datetime" => crate::datetime::run(arguments, host),
        "render_html" => crate::render_html::run(arguments),
        "read_url" => crate::read_url::run_with_budget(arguments, config, net, budget),
        "web_search" => crate::web_search::run_with_budget(arguments, config, net, budget),
        "draft_email" => crate::intents::draft_email(arguments, host),
        "draft_sms" => crate::intents::draft_sms(arguments, host),
        "get_time" => crate::intents::get_time(host),
        "set_alarm" => crate::intents::set_alarm(arguments, host),
        "set_reminder" => crate::intents::set_reminder(arguments, host),
        "open_app" => crate::intents::open_app(arguments, config, host),
        "get_location" => crate::intents::get_location(config, host),
        _ => ChatToolOutcome::refused(format!(
            "The tool {name} is not a chat tool, so this call was not run."
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{FakeHost, FakeNet};

    fn names_in(definitions: &Value) -> Vec<String> {
        definitions
            .as_array()
            .unwrap()
            .iter()
            .map(|tool| tool["function"]["name"].as_str().unwrap().to_string())
            .collect()
    }

    #[test]
    fn definitions_carry_the_default_toggles() {
        let config = ToolsConfig::default();
        let names = names_in(&tool_definitions(&config));
        // On by class default: 4 read_only and phone_read tools
        // minus none, plus network and draft tools.
        assert_eq!(
            names,
            [
                "calculate",
                "datetime",
                "render_html",
                "read_url",
                "web_search",
                "draft_email",
                "draft_sms",
                "get_time",
            ]
        );
    }

    #[test]
    fn a_toggle_off_omits_that_tool() {
        let mut config = ToolsConfig::default();
        config.enabled.insert("web_search".to_string(), false);
        config.enabled.insert("set_alarm".to_string(), true);
        let names = names_in(&tool_definitions(&config));
        assert!(!names.contains(&"web_search".to_string()));
        assert!(names.contains(&"set_alarm".to_string()));
    }

    #[test]
    fn master_off_yields_an_empty_array() {
        let config = ToolsConfig {
            master_enabled: false,
            ..ToolsConfig::default()
        };
        assert_eq!(tool_definitions(&config), json!([]));
    }

    #[test]
    fn network_schemas_carry_the_source_enum() {
        let config = ToolsConfig::default();
        let definitions = tool_definitions(&config);
        for tool in definitions.as_array().unwrap() {
            let name = tool["function"]["name"].as_str().unwrap();
            if name == "read_url" || name == "web_search" {
                let params = &tool["function"]["parameters"];
                assert_eq!(
                    params["properties"]["source"]["enum"],
                    json!(["user_words", "context"]),
                    "{name}"
                );
                let required: Vec<&str> = params["required"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|v| v.as_str().unwrap())
                    .collect();
                assert!(required.contains(&"source"), "{name}: {required:?}");
            }
        }
    }

    #[test]
    fn run_tool_refusals() {
        let net = FakeNet::new();
        let host = FakeHost::new();
        // Unknown name.
        let out = run_tool("nope", &json!({}), &ToolsConfig::default(), &net, &host);
        assert_eq!(out.proof, "refused");
        // Toggle off by default.
        let out = run_tool(
            "set_alarm",
            &json!({"hour": 7, "minute": 0}),
            &ToolsConfig::default(),
            &net,
            &host,
        );
        assert_eq!(out.proof, "refused");
        assert!(out.text.contains("turned off"), "{}", out.text);
        // Master off.
        let config = ToolsConfig {
            master_enabled: false,
            ..ToolsConfig::default()
        };
        let out = run_tool(
            "calculate",
            &json!({"expression": "1+1"}),
            &config,
            &net,
            &host,
        );
        assert_eq!(out.proof, "refused");
        assert!(host.calls.borrow().is_empty());
    }

    #[test]
    fn budget_counts_searches_and_reads_distinctly() {
        use crate::net::FetchReply;
        use std::net::{IpAddr, Ipv4Addr};
        let mut config = ToolsConfig::default();
        config.search_depth = "deep_research".to_string();
        config.search_endpoint = "https://search.example/html/".to_string();
        let budget = crate::search_budget::shared_budget(&config);
        let host = FakeHost::new();
        let mut net = FakeNet::new();
        net.resolve_map.insert(
            "search.example".to_string(),
            vec![IpAddr::V4(Ipv4Addr::new(8, 8, 8, 8))],
        );
        net.resolve_map.insert(
            "example.com".to_string(),
            vec![IpAddr::V4(Ipv4Addr::new(93, 184, 216, 34))],
        );
        net.fetch_map.insert(
            "https://search.example/html/?q=alpha".to_string(),
            FetchReply {
                status: 200,
                location: None,
                content_type: "text/html".to_string(),
                body: br#"<html><body><div class="result"><a class="result__a" href="https://example.com/page">Page</a><div class="result__snippet">Snip.</div></div></body></html>"#
                    .to_vec(),
            },
        );
        net.fetch_map.insert(
            "https://example.com/page".to_string(),
            FetchReply {
                status: 200,
                location: None,
                content_type: "text/html".to_string(),
                body: b"<p>Full page text.</p>".to_vec(),
            },
        );
        let out = run_tool_with_budget(
            "web_search",
            &json!({"query": "alpha", "source": "user_words"}),
            &config,
            &net,
            &host,
            Some(&budget),
        );
        assert!(!out.is_error, "{}", out.text);
        {
            let b = budget.lock().unwrap();
            assert_eq!(b.used(), 1);
            assert_eq!(b.pages_read(), 1);
            assert_eq!(b.min_reads(), 5);
            assert!(b.owes_reading());
        }
        // Reading the same page the search already
        // claimed does not double count it.
        let out = run_tool_with_budget(
            "read_url",
            &json!({"url": "https://example.com/page", "source": "context"}),
            &config,
            &net,
            &host,
            Some(&budget),
        );
        assert!(!out.is_error, "{}", out.text);
        let b = budget.lock().unwrap();
        assert_eq!(b.used(), 1);
        assert_eq!(b.pages_read(), 1);
    }

    #[test]
    fn run_tool_dispatches() {
        let net = FakeNet::new();
        let host = FakeHost::new();
        let config = ToolsConfig::default();
        let out = run_tool(
            "calculate",
            &json!({"expression": "6 * 7"}),
            &config,
            &net,
            &host,
        );
        assert_eq!(out.text, "42");
        let out = run_tool(
            "draft_sms",
            &json!({"body": "on my way"}),
            &config,
            &net,
            &host,
        );
        assert_eq!(out.proof, "drafted");
        let out = run_tool("get_time", &json!({}), &config, &net, &host);
        assert_eq!(out.proof, "executed");
    }
}
