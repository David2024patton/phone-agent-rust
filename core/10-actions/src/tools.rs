//! The family surface: the outcome type, the one
//! dispatch entry the registry calls, and the
//! OpenAI style tool definitions.
//!
//! Every executor behind this surface runs the same
//! preflight first (switches, watchdog, emergency
//! stop, guards) and judges the screen through the
//! tier book before it acts; see `crate::execute`.

use pa_approvals::TierBook;
use serde_json::{json, Value};

use crate::config::ActionsConfig;
use crate::contract::TOOL_SPECS;
use crate::guard::Watchdog;
use crate::host::ActionHost;
use crate::{launch_app, long_press, scroll, swipe, system_button, tap, type_text};

/// The outcome of running one action tool.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Outcome {
    /// Plain text the model can use.
    pub text: String,
    /// True when the call could not run or failed.
    pub is_error: bool,
    /// How the call ended: executed, refused, or error.
    pub proof: &'static str,
}

impl Outcome {
    /// A successful run.
    pub fn ok(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            is_error: false,
            proof: "executed",
        }
    }

    /// A plain refusal: the call was not run, and the
    /// text says why.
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

/// Run one action tool by name. An unknown name is
/// an honest error; the registry only ever passes
/// names from this family's spec table, so reaching
/// that arm means the caller and the table disagree.
#[allow(clippy::too_many_arguments)]
pub fn run_action(
    host: &dyn ActionHost,
    book: &TierBook,
    config: &ActionsConfig,
    watchdog: &mut Watchdog,
    hands_stopped: bool,
    name: &str,
    args: &Value,
) -> Outcome {
    match name {
        "tap" => tap::run(host, book, config, watchdog, hands_stopped, args),
        "long_press" => long_press::run(host, book, config, watchdog, hands_stopped, args),
        "scroll" => scroll::run(host, book, config, watchdog, hands_stopped, args),
        "swipe" => swipe::run(host, book, config, watchdog, hands_stopped, args),
        "type_text" => type_text::run(host, book, config, watchdog, hands_stopped, args),
        "launch_app" => launch_app::run(host, book, config, watchdog, hands_stopped, args),
        "system_button" => system_button::run(host, book, config, watchdog, hands_stopped, args),
        _ => Outcome::error(format!("There is no hand tool named {name}.")),
    }
}

/// The OpenAI style tools array for this family:
/// only tools whose toggle is on, and an empty
/// array when the master switch is off.
pub fn tool_definitions(config: &ActionsConfig) -> Value {
    if !config.enabled {
        return json!([]);
    }
    let direction = json!({
        "type": "string",
        "enum": ["up", "down", "left", "right"],
        "description": "Which way to move."
    });
    let target = json!({
        "type": "string",
        "description": "The words on the thing: its text or its description, as a person would name it."
    });
    let tools: Vec<Value> = TOOL_SPECS
        .iter()
        .filter(|spec| config.enabled(spec.name))
        .map(|spec| {
            let (properties, required): (Value, Vec<&'static str>) = match spec.name {
                "tap" | "long_press" => (
                    json!({ "target": target }),
                    vec!["target"],
                ),
                "scroll" => (
                    json!({
                        "direction": direction,
                        "target": {
                            "type": "string",
                            "description": "Optional: the words on the scrollable thing to scroll. Without it, the largest scrollable thing on the screen scrolls."
                        }
                    }),
                    vec!["direction"],
                ),
                "swipe" => (json!({ "direction": direction }), vec!["direction"]),
                "type_text" => (
                    json!({
                        "text": {
                            "type": "string",
                            "description": "The text to type."
                        },
                        "target": {
                            "type": "string",
                            "description": "Optional: the words naming the field, its text or description. Without it, the text goes into the focused field."
                        }
                    }),
                    vec!["text"],
                ),
                "launch_app" => (
                    json!({
                        "package": {
                            "type": "string",
                            "description": "The package name of the app to open."
                        }
                    }),
                    vec!["package"],
                ),
                "system_button" => (
                    json!({
                        "button": {
                            "type": "string",
                            "enum": ["back", "home", "recents", "notifications"],
                            "description": "Which system button to press."
                        }
                    }),
                    vec!["button"],
                ),
                _ => (json!({}), vec![]),
            };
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{snapshot_json, FakeHost};
    use serde_json::json;

    fn book() -> TierBook {
        TierBook::new()
    }

    fn names_in(definitions: &Value) -> Vec<String> {
        definitions
            .as_array()
            .unwrap()
            .iter()
            .map(|tool| tool["function"]["name"].as_str().unwrap().to_string())
            .collect()
    }

    #[test]
    fn definitions_carry_all_seven_tools_by_default() {
        let names = names_in(&tool_definitions(&ActionsConfig::default()));
        assert_eq!(
            names,
            [
                "tap",
                "long_press",
                "scroll",
                "swipe",
                "type_text",
                "launch_app",
                "system_button"
            ]
        );
    }

    #[test]
    fn definitions_are_filtered_by_toggles_and_master() {
        let mut config = ActionsConfig::default();
        config.toggles.insert("tap".to_string(), false);
        config.toggles.insert("launch_app".to_string(), false);
        let names = names_in(&tool_definitions(&config));
        assert_eq!(
            names,
            [
                "long_press",
                "scroll",
                "swipe",
                "type_text",
                "system_button"
            ]
        );
        let config = ActionsConfig {
            enabled: false,
            ..config
        };
        assert_eq!(tool_definitions(&config), json!([]));
    }

    #[test]
    fn definitions_carry_the_enums_and_required_fields() {
        let definitions = tool_definitions(&ActionsConfig::default());
        let find = |name: &str| {
            definitions
                .as_array()
                .unwrap()
                .iter()
                .find(|tool| tool["function"]["name"] == name)
                .unwrap()["function"]["parameters"]
                .clone()
        };
        assert_eq!(find("tap")["required"], json!(["target"]));
        assert_eq!(
            find("scroll")["properties"]["direction"]["enum"],
            json!(["up", "down", "left", "right"])
        );
        assert_eq!(find("scroll")["required"], json!(["direction"]));
        assert_eq!(
            find("system_button")["properties"]["button"]["enum"],
            json!(["back", "home", "recents", "notifications"])
        );
        assert_eq!(find("type_text")["required"], json!(["text"]));
        assert_eq!(find("launch_app")["required"], json!(["package"]));
    }

    #[test]
    fn run_action_dispatches_and_rejects_unknown_names() {
        let mut host = FakeHost::new("com.example.notes", "Notes");
        host.snapshots = vec![
            snapshot_json(
                "com.example.notes",
                "Notes",
                json!([
                    {"class": "android.widget.Button", "text": "Save", "clickable": true, "bounds": [0, 0, 200, 80]}
                ]),
            ),
            snapshot_json(
                "com.example.notes",
                "Notes",
                json!([
                    {"class": "android.widget.TextView", "text": "Saved", "bounds": [0, 0, 200, 80]}
                ]),
            ),
        ]
        .into();
        let mut dog = Watchdog::new();
        let out = run_action(
            &host,
            &book(),
            &ActionsConfig::default(),
            &mut dog,
            false,
            "tap",
            &json!({"target": "Save"}),
        );
        assert!(!out.is_error, "{}", out.text);
        assert_eq!(host.press_calls.get(), 1);

        let out = run_action(
            &host,
            &book(),
            &ActionsConfig::default(),
            &mut dog,
            false,
            "explode",
            &json!({}),
        );
        assert_eq!(out.proof, "error");
        assert_eq!(out.text, "There is no hand tool named explode.");
    }

    #[test]
    fn the_emergency_stop_refuses_everything() {
        let mut host = FakeHost::new("com.example.notes", "Notes");
        host.snapshots = vec![snapshot_json(
            "com.example.notes",
            "Notes",
            json!([
                {"class": "android.widget.Button", "text": "Save", "clickable": true, "bounds": [0, 0, 200, 80]}
            ]),
        )]
        .into();
        let mut dog = Watchdog::new();
        for (name, args) in [
            ("tap", json!({"target": "Save"})),
            ("scroll", json!({"direction": "down"})),
            ("launch_app", json!({"package": "com.example.settings"})),
            ("system_button", json!({"button": "home"})),
        ] {
            let out = run_action(
                &host,
                &book(),
                &ActionsConfig::default(),
                &mut dog,
                true,
                name,
                &args,
            );
            assert_eq!(out.proof, "refused", "{name}");
            assert!(out.text.contains("emergency stop"), "{name}: {}", out.text);
        }
        assert_eq!(host.press_calls.get(), 0);
        assert_eq!(host.stroke_calls.get(), 0);
        assert_eq!(host.launch_calls.get(), 0);
        assert_eq!(host.global_calls.get(), 0);
        assert!(
            dog.halted().is_some(),
            "the stop latches the watchdog for the run"
        );
    }

    #[test]
    fn switched_off_family_and_tool_refuse_in_preflight() {
        let host = FakeHost::new("com.example.notes", "Notes");
        let mut dog = Watchdog::new();
        let config = ActionsConfig {
            enabled: false,
            ..ActionsConfig::default()
        };
        let out = run_action(
            &host,
            &book(),
            &config,
            &mut dog,
            false,
            "tap",
            &json!({"target": "Save"}),
        );
        assert_eq!(out.proof, "refused");
        assert!(out.text.contains("Hands are turned off"), "{}", out.text);

        let mut config = ActionsConfig::default();
        config.toggles.insert("tap".to_string(), false);
        let out = run_action(
            &host,
            &book(),
            &config,
            &mut dog,
            false,
            "tap",
            &json!({"target": "Save"}),
        );
        assert_eq!(out.proof, "refused");
        assert!(
            out.text.contains("The Tap tool is turned off"),
            "{}",
            out.text
        );
        assert_eq!(host.press_calls.get(), 0);
    }

    #[test]
    fn a_guard_pause_trips_the_watchdog_and_refuses() {
        let mut host = FakeHost::new("com.example.notes", "Notes");
        host.device_state.battery_percent = Some(10);
        let mut dog = Watchdog::new();
        let out = run_action(
            &host,
            &book(),
            &ActionsConfig::default(),
            &mut dog,
            false,
            "tap",
            &json!({"target": "Save"}),
        );
        assert_eq!(out.proof, "refused");
        assert!(
            out.text.contains("battery is at 10 percent"),
            "{}",
            out.text
        );
        assert_eq!(host.press_calls.get(), 0);
        assert!(dog.halted().is_some());
    }
}
