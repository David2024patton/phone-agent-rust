//! The family surface: the three tool runners and the
//! OpenAI style tool definitions.
//!
//! Every runner checks the switches first, in the same
//! shape as the chat tools family: a master switch off
//! or a tool toggle off refuses with a plain sentence
//! and nothing is asked of the host. Host failures
//! arrive as plain sentences and pass through as error
//! outcomes unchanged.

use pa_approvals::{AppRef, Tier, TierBook};
use serde_json::{json, Value};

use crate::capture::{judge_capture, CaptureJudge};
use crate::config::PerceptionConfig;
use crate::contract::{spec_for, CAPTURE_FILE_MARKER, TOOL_SPECS};
use crate::host::{CaptureScope, ScreenHost};
use crate::mask::{masked_words, verdict, Mask};
use crate::summary::summarize;
use crate::tree::parse_snapshot;

/// The outcome of running one perception tool.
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

/// The switched-off outcome for one tool, or None when
/// the tool may run. Mirrors the chat tools wording:
/// the master switch names the family, a toggle names
/// the tool by its plain title.
fn off_outcome(config: &PerceptionConfig, name: &str) -> Option<Outcome> {
    if !config.enabled {
        return Some(Outcome::refused(
            "Perception is turned off, so this call was not run.",
        ));
    }
    if !config.enabled(name) {
        let title = spec_for(name).map(|spec| spec.title).unwrap_or(name);
        return Some(Outcome::refused(format!(
            "The {title} tool is turned off, so this call was not run."
        )));
    }
    None
}

/// current_app: name the app in front and what kind of
/// app it is. A masked app is named only by its kind.
pub fn run_current_app(
    host: &dyn ScreenHost,
    book: &TierBook,
    config: &PerceptionConfig,
) -> Outcome {
    if let Some(outcome) = off_outcome(config, "current_app") {
        return outcome;
    }
    let app = match host.current_app() {
        Ok(app) => app,
        Err(text) => return Outcome::error(text),
    };
    if let Mask::Masked(tier) = verdict(book, &app.package) {
        return Outcome::ok(format!(
            "A blocked app is in front: {}. I cannot look at it, and nothing about it was read.",
            masked_words(tier)
        ));
    }
    let tier_words = match book.tier_of(&AppRef::new(&app.package)) {
        Tier::Known => "a known app",
        _ => "an app I do not know yet",
    };
    if app.label.is_empty() {
        Outcome::ok(format!("In front is {}, {}.", app.package, tier_words))
    } else {
        Outcome::ok(format!(
            "In front is {} ({}), {}.",
            app.label, app.package, tier_words
        ))
    }
}

/// screen_summary: read what is on the screen as a
/// short written summary. Masking happens inside the
/// summary, per window, before any node is read.
pub fn run_screen_summary(
    host: &dyn ScreenHost,
    book: &TierBook,
    config: &PerceptionConfig,
) -> Outcome {
    if let Some(outcome) = off_outcome(config, "screen_summary") {
        return outcome;
    }
    let raw = match host.snapshot() {
        Ok(raw) => raw,
        Err(text) => return Outcome::error(text),
    };
    let snapshot = match parse_snapshot(&raw) {
        Ok(snapshot) => snapshot,
        Err(text) => return Outcome::error(text),
    };
    let summary = summarize(&snapshot, book, config);
    Outcome::ok(summary.text)
}

/// screen_capture: take a screenshot so the model can
/// look at the screen itself. The foreground app is
/// probed and judged first; a blocked verdict refuses
/// and the host is never asked to capture.
pub fn run_screen_capture(
    host: &dyn ScreenHost,
    book: &TierBook,
    config: &PerceptionConfig,
    scope: CaptureScope,
) -> Outcome {
    if let Some(outcome) = off_outcome(config, "screen_capture") {
        return outcome;
    }
    let app = match host.current_app() {
        Ok(app) => app,
        Err(text) => return Outcome::error(text),
    };
    if let CaptureJudge::Blocked(tier) = judge_capture(book, scope, &app.package) {
        return Outcome::refused(format!(
            "That screenshot was not taken: {} is in front, and screens there are never captured.",
            masked_words(tier)
        ));
    }
    match host.capture(scope) {
        Ok(capture) => {
            let sentence = match scope {
                CaptureScope::SelfScreen => "Screenshot of this app saved.",
                CaptureScope::OtherScreen => "Screenshot of the screen saved.",
            };
            Outcome::ok(format!("{sentence} {CAPTURE_FILE_MARKER}{}", capture.file))
        }
        Err(text) => Outcome::error(text),
    }
}

/// The OpenAI style tools array for this family: only
/// tools whose toggle is on, and an empty array when
/// the master switch is off.
pub fn tool_definitions(config: &PerceptionConfig) -> Value {
    if !config.enabled {
        return json!([]);
    }
    let tools: Vec<Value> = TOOL_SPECS
        .iter()
        .filter(|spec| config.enabled(spec.name))
        .map(|spec| {
            let (properties, required): (Value, Vec<&'static str>) = match spec.name {
                "screen_capture" => (
                    json!({
                        "scope": {
                            "type": "string",
                            "enum": ["self", "screen"],
                            "description": "What to capture: self for this app's own window, screen for the whole screen as it stands."
                        }
                    }),
                    vec!["scope"],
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
    use crate::test_support::FakeHost;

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
    fn definitions_carry_all_three_tools_by_default() {
        let names = names_in(&tool_definitions(&PerceptionConfig::default()));
        assert_eq!(names, ["current_app", "screen_summary", "screen_capture"]);
    }

    #[test]
    fn definitions_are_filtered_by_toggles_and_master() {
        let mut config = PerceptionConfig::default();
        config.toggles.insert("screen_capture".to_string(), false);
        let names = names_in(&tool_definitions(&config));
        assert_eq!(names, ["current_app", "screen_summary"]);
        let config = PerceptionConfig {
            enabled: false,
            ..config
        };
        assert_eq!(tool_definitions(&config), json!([]));
    }

    #[test]
    fn capture_definition_carries_the_scope_enum() {
        let definitions = tool_definitions(&PerceptionConfig::default());
        let capture = definitions
            .as_array()
            .unwrap()
            .iter()
            .find(|tool| tool["function"]["name"] == "screen_capture")
            .expect("capture definition");
        let params = &capture["function"]["parameters"];
        assert_eq!(
            params["properties"]["scope"]["enum"],
            json!(["self", "screen"])
        );
        assert_eq!(params["required"], json!(["scope"]));
        // The other two tools take no properties.
        for tool in definitions.as_array().unwrap() {
            let name = tool["function"]["name"].as_str().unwrap();
            if name != "screen_capture" {
                assert_eq!(
                    tool["function"]["parameters"]["properties"],
                    json!({}),
                    "{name}"
                );
            }
        }
    }

    #[test]
    fn current_app_names_a_visible_app_and_its_tier() {
        let host = FakeHost::new("com.spotify.music", "Spotify");
        let out = run_current_app(&host, &book(), &PerceptionConfig::default());
        assert!(!out.is_error);
        assert_eq!(out.proof, "executed");
        assert_eq!(
            out.text,
            "In front is Spotify (com.spotify.music), a known app."
        );
        let host = FakeHost::new("com.example.mystery", "");
        let out = run_current_app(&host, &book(), &PerceptionConfig::default());
        assert_eq!(
            out.text,
            "In front is com.example.mystery, an app I do not know yet."
        );
    }

    #[test]
    fn current_app_masked_wording_names_only_the_kind() {
        let host = FakeHost::new("com.venmo", "Venmo");
        let out = run_current_app(&host, &book(), &PerceptionConfig::default());
        assert!(!out.is_error, "a masked answer is still an answer");
        assert_eq!(out.proof, "executed");
        assert!(
            out.text
                .contains("A blocked app is in front: a banking, authenticator, or crypto app."),
            "{}",
            out.text
        );
        assert!(!out.text.contains("com.venmo"), "{}", out.text);
        assert!(!out.text.contains("Venmo"), "{}", out.text);
    }

    #[test]
    fn current_app_host_error_passes_through() {
        let mut host = FakeHost::new("com.example.notes", "Notes");
        host.current_app_error =
            Some("The accessibility service is off, so the screen cannot be read.".to_string());
        let out = run_current_app(&host, &book(), &PerceptionConfig::default());
        assert!(out.is_error);
        assert_eq!(out.proof, "error");
        assert!(
            out.text.contains("accessibility service is off"),
            "{}",
            out.text
        );
    }

    #[test]
    fn switched_off_tools_refuse_without_touching_the_host() {
        let host = FakeHost::new("com.example.notes", "Notes");
        let config = PerceptionConfig {
            enabled: false,
            ..PerceptionConfig::default()
        };
        let out = run_current_app(&host, &book(), &config);
        assert_eq!(out.proof, "refused");
        assert!(
            out.text.contains("Perception is turned off"),
            "{}",
            out.text
        );

        let mut config = PerceptionConfig::default();
        config.toggles.insert("screen_summary".to_string(), false);
        let out = run_screen_summary(&host, &book(), &config);
        assert_eq!(out.proof, "refused");
        assert!(out.text.contains("Read the screen"), "{}", out.text);
        assert_eq!(host.snapshot_calls.get(), 0);
    }

    #[test]
    fn screen_summary_runs_the_pipeline() {
        let mut host = FakeHost::new("com.example.notes", "Notes");
        host.snapshot_json = r#"{
            "foreground_package": "com.example.notes",
            "windows": [{
                "surface": "app",
                "package": "com.example.notes",
                "root": {
                    "class": "android.widget.FrameLayout",
                    "label": "Notes",
                    "children": [
                        {"class": "android.widget.TextView", "text": "Shopping list"}
                    ]
                }
            }]
        }"#
        .to_string();
        let out = run_screen_summary(&host, &book(), &PerceptionConfig::default());
        assert!(!out.is_error);
        assert!(out.text.contains("On screen: Notes."), "{}", out.text);
        assert!(out.text.contains("Shopping list"), "{}", out.text);
    }

    #[test]
    fn screen_summary_errors_are_plain_and_carry_no_json() {
        // The host's own failure sentence passes through.
        let mut host = FakeHost::new("com.example.notes", "Notes");
        host.snapshot_error =
            Some("The accessibility service is off, so the screen cannot be read.".to_string());
        let out = run_screen_summary(&host, &book(), &PerceptionConfig::default());
        assert_eq!(out.proof, "error");
        assert!(
            out.text.contains("accessibility service is off"),
            "{}",
            out.text
        );
        // A snapshot that does not parse is a plain
        // error, and the raw JSON is not in the text.
        let mut host = FakeHost::new("com.example.notes", "Notes");
        host.snapshot_json = "{broken snapshot".to_string();
        let out = run_screen_summary(&host, &book(), &PerceptionConfig::default());
        assert_eq!(out.proof, "error");
        assert!(out.text.contains("could not be read"), "{}", out.text);
        assert!(!out.text.contains("broken snapshot"), "{}", out.text);
    }

    #[test]
    fn capture_of_a_blocked_app_never_asks_the_host() {
        let host = FakeHost::new("com.venmo", "Venmo");
        let out = run_screen_capture(
            &host,
            &book(),
            &PerceptionConfig::default(),
            CaptureScope::OtherScreen,
        );
        assert!(out.is_error);
        assert_eq!(out.proof, "refused");
        assert!(
            out.text.contains("That screenshot was not taken: a banking, authenticator, or crypto app is in front"),
            "{}",
            out.text
        );
        assert_eq!(
            host.capture_calls.get(),
            0,
            "the host was never asked to capture"
        );
    }

    #[test]
    fn capture_of_a_category_app_never_asks_the_host() {
        let host = FakeHost::new("com.example.bankapp", "Bank");
        let out = run_screen_capture(
            &host,
            &book(),
            &PerceptionConfig::default(),
            CaptureScope::OtherScreen,
        );
        assert_eq!(out.proof, "refused");
        assert!(
            out.text
                .contains("an app that looks like banking, authentication, or crypto"),
            "{}",
            out.text
        );
        assert_eq!(host.capture_calls.get(), 0);
    }

    #[test]
    fn self_scope_capture_is_allowed_and_names_the_file() {
        let host = FakeHost::new("net.itak.alphaaide", "AlphaAide");
        let out = run_screen_capture(
            &host,
            &book(),
            &PerceptionConfig::default(),
            CaptureScope::SelfScreen,
        );
        assert!(!out.is_error);
        assert_eq!(out.proof, "executed");
        assert_eq!(
            out.text,
            "Screenshot of this app saved. Capture file: /data/captures/shot-1.png"
        );
        assert_eq!(host.capture_calls.get(), 1);
    }

    #[test]
    fn screen_scope_capture_of_a_visible_app_runs() {
        let host = FakeHost::new("com.example.notes", "Notes");
        let out = run_screen_capture(
            &host,
            &book(),
            &PerceptionConfig::default(),
            CaptureScope::OtherScreen,
        );
        assert!(!out.is_error);
        assert_eq!(
            out.text,
            "Screenshot of the screen saved. Capture file: /data/captures/shot-1.png"
        );
        assert_eq!(host.capture_calls.get(), 1);
    }

    #[test]
    fn capture_host_errors_pass_through() {
        // Not granted, as the host words it.
        let mut host = FakeHost::new("com.example.notes", "Notes");
        host.capture_error =
            Some("Screenshot permission was not granted, so no screenshot was taken.".to_string());
        let out = run_screen_capture(
            &host,
            &book(),
            &PerceptionConfig::default(),
            CaptureScope::OtherScreen,
        );
        assert_eq!(out.proof, "error");
        assert!(out.text.contains("not granted"), "{}", out.text);
        // A probe failure also passes through, and no
        // capture is attempted.
        let mut host = FakeHost::new("com.example.notes", "Notes");
        host.current_app_error =
            Some("The accessibility service is off, so the screen cannot be read.".to_string());
        let out = run_screen_capture(
            &host,
            &book(),
            &PerceptionConfig::default(),
            CaptureScope::OtherScreen,
        );
        assert_eq!(out.proof, "error");
        assert_eq!(host.capture_calls.get(), 0);
    }
}
