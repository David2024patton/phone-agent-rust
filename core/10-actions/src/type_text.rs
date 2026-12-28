//! The type executor: set text into a field. With
//! a named target, the field is resolved fresh,
//! pressed once to focus it, and the text is set
//! through its node hint; without one, the text
//! goes to whatever field is focused, and the
//! shell says plainly when none is.
//!
//! The typed text itself never appears in the
//! outcome beyond what the change comparison
//! surfaces from the screen afterwards, and never
//! in any diagnostic: outcomes may quote the
//! model's own target words back, never the text
//! it typed.

use pa_approvals::TierBook;
use serde_json::Value;

use crate::config::ActionsConfig;
use crate::contract::TAP_DURATION_MS;
use crate::execute::{arg_words, judge_foreground, preflight, snapshot_or, verified_outcome};
use crate::guard::Watchdog;
use crate::host::ActionHost;
use crate::resolver::{resolve, Affordance, Resolution};
use crate::tools::Outcome;

/// Run one type. `args` carries `text` and may
/// carry `target`, the words naming the field.
pub fn run(
    host: &dyn ActionHost,
    book: &TierBook,
    config: &ActionsConfig,
    watchdog: &mut Watchdog,
    hands_stopped: bool,
    args: &Value,
) -> Outcome {
    if let Some(outcome) = preflight(host, config, watchdog, hands_stopped, "type_text") {
        return outcome;
    }
    let Some(text) = arg_words(args, "text") else {
        return Outcome::refused("No text was given, so nothing was typed.");
    };
    if let Err(outcome) = judge_foreground(host, book) {
        return outcome;
    }
    let before = match snapshot_or(host) {
        Ok(snapshot) => snapshot,
        Err(outcome) => return outcome,
    };
    let action_words = match arg_words(args, "target") {
        Some(target_words) => {
            let target = match resolve(&before, book, target_words, Affordance::Edit) {
                Resolution::Found(target) => target,
                Resolution::Missing => {
                    return Outcome::refused(format!(
                        "There is no field on the screen matching {target_words}, so nothing was typed."
                    ));
                }
                Resolution::Ambiguous(count) => {
                    return Outcome::refused(format!(
                        "{count} fields on the screen match {target_words}. Name the one you mean more exactly; nothing was typed."
                    ));
                }
            };
            let label = target.label();
            if let Err(text) = host.press(
                target.center.0,
                target.center.1,
                TAP_DURATION_MS,
                Some(&target.hint),
                config.settle_ms,
            ) {
                return Outcome::error(text);
            }
            if let Err(text) = host.set_text(text, Some(&target.hint)) {
                return Outcome::error(text);
            }
            format!("Typed into {label}")
        }
        None => {
            if let Err(text) = host.set_text(text, None) {
                return Outcome::error(text);
            }
            "Typed the text".to_string()
        }
    };
    verified_outcome(host, book, config, watchdog, &before, &action_words)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{snapshot_json, FakeHost};
    use serde_json::json;

    fn book() -> TierBook {
        TierBook::new()
    }

    fn field() -> serde_json::Value {
        json!([
            {"class": "android.widget.EditText", "text": "", "desc": "Note body", "editable": true, "bounds": [0, 0, 600, 200]}
        ])
    }

    #[test]
    fn typing_into_a_named_field_focuses_then_sets() {
        let mut host = FakeHost::new("com.example.notes", "Notes");
        host.snapshots = vec![
            snapshot_json("com.example.notes", "Notes", field()),
            snapshot_json(
                "com.example.notes",
                "Notes",
                json!([
                    {"class": "android.widget.EditText", "text": "Buy milk", "desc": "Note body", "editable": true, "bounds": [0, 0, 600, 200]}
                ]),
            ),
        ]
        .into();
        let mut dog = Watchdog::new();
        let out = run(
            &host,
            &book(),
            &ActionsConfig::default(),
            &mut dog,
            false,
            &json!({"text": "Buy milk", "target": "Note body"}),
        );
        assert!(!out.is_error, "{}", out.text);
        assert!(
            out.text
                .contains("Typed into Note body. The screen changed"),
            "{}",
            out.text
        );
        assert_eq!(host.press_calls.get(), 1);
        assert_eq!(host.set_text_calls.get(), 1);
        let sets = host.set_text_args.borrow();
        assert_eq!(sets[0].0, "Buy milk");
        assert!(sets[0].1.is_some(), "the hint rides along");
    }

    #[test]
    fn typing_without_a_target_uses_the_focused_field() {
        let mut host = FakeHost::new("com.example.notes", "Notes");
        host.snapshots = vec![
            snapshot_json("com.example.notes", "Notes", field()),
            snapshot_json(
                "com.example.notes",
                "Notes",
                json!([
                    {"class": "android.widget.EditText", "text": "Hello", "desc": "Note body", "editable": true, "bounds": [0, 0, 600, 200]}
                ]),
            ),
        ]
        .into();
        let mut dog = Watchdog::new();
        let out = run(
            &host,
            &book(),
            &ActionsConfig::default(),
            &mut dog,
            false,
            &json!({"text": "Hello"}),
        );
        assert!(!out.is_error, "{}", out.text);
        assert!(out.text.contains("Typed the text"), "{}", out.text);
        assert_eq!(host.press_calls.get(), 0, "no focus press without a target");
        let sets = host.set_text_args.borrow();
        assert!(sets[0].1.is_none());
    }

    #[test]
    fn empty_text_and_a_missing_field_both_refuse() {
        let mut host = FakeHost::new("com.example.notes", "Notes");
        host.snapshots = vec![snapshot_json("com.example.notes", "Notes", field())].into();
        let mut dog = Watchdog::new();
        let out = run(
            &host,
            &book(),
            &ActionsConfig::default(),
            &mut dog,
            false,
            &json!({"text": "  "}),
        );
        assert_eq!(out.proof, "refused");
        assert_eq!(host.set_text_calls.get(), 0);

        let mut host = FakeHost::new("com.example.notes", "Notes");
        host.snapshots = vec![snapshot_json("com.example.notes", "Notes", field())].into();
        let out = run(
            &host,
            &book(),
            &ActionsConfig::default(),
            &mut dog,
            false,
            &json!({"text": "Hello", "target": "Subject"}),
        );
        assert_eq!(out.proof, "refused");
        assert!(
            out.text.contains("no field on the screen matching Subject"),
            "{}",
            out.text
        );
        assert_eq!(host.set_text_calls.get(), 0);
        assert_eq!(host.press_calls.get(), 0);
    }

    #[test]
    fn a_host_refusal_to_set_text_passes_through() {
        let mut host = FakeHost::new("com.example.notes", "Notes");
        host.snapshots = vec![snapshot_json("com.example.notes", "Notes", field())].into();
        host.set_text_error =
            Some("No field is focused, so the text had nowhere to go.".to_string());
        let mut dog = Watchdog::new();
        let out = run(
            &host,
            &book(),
            &ActionsConfig::default(),
            &mut dog,
            false,
            &json!({"text": "Hello"}),
        );
        assert_eq!(out.proof, "error");
        assert!(out.text.contains("No field is focused"), "{}", out.text);
    }
}
