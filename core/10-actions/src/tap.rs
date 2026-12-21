//! The tap executor: resolve the target fresh,
//! press its center briefly, verify by change
//! detection.

use pa_approvals::TierBook;
use serde_json::Value;

use crate::config::ActionsConfig;
use crate::contract::TAP_DURATION_MS;
use crate::execute::{arg_words, judge_foreground, preflight, snapshot_or, verified_outcome};
use crate::guard::Watchdog;
use crate::host::ActionHost;
use crate::resolver::{resolve, Affordance, Resolution};
use crate::tools::Outcome;

/// Run one tap. `args` carries `target`: the words
/// naming the thing to tap.
pub fn run(
    host: &dyn ActionHost,
    book: &TierBook,
    config: &ActionsConfig,
    watchdog: &mut Watchdog,
    hands_stopped: bool,
    args: &Value,
) -> Outcome {
    if let Some(outcome) = preflight(host, config, watchdog, hands_stopped, "tap") {
        return outcome;
    }
    let Some(target_words) = arg_words(args, "target") else {
        return Outcome::refused("No target was named, so nothing was tapped.");
    };
    if let Err(outcome) = judge_foreground(host, book) {
        return outcome;
    }
    let before = match snapshot_or(host) {
        Ok(snapshot) => snapshot,
        Err(outcome) => return outcome,
    };
    let target = match resolve(&before, book, target_words, Affordance::Click) {
        Resolution::Found(target) => target,
        Resolution::Missing => {
            return Outcome::refused(format!(
                "There is nothing on the screen matching {target_words}, so nothing was tapped."
            ));
        }
        Resolution::Ambiguous(count) => {
            return Outcome::refused(format!(
                "{count} things on the screen match {target_words}. Name the one you mean more exactly; nothing was tapped."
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
    verified_outcome(
        host,
        book,
        config,
        watchdog,
        &before,
        &format!("Tapped {label}"),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{snapshot_json, FakeHost};
    use serde_json::json;

    fn book() -> TierBook {
        TierBook::new()
    }

    fn host_with(
        children_before: serde_json::Value,
        children_after: serde_json::Value,
    ) -> FakeHost {
        let mut host = FakeHost::new("com.example.notes", "Notes");
        host.snapshots = vec![
            snapshot_json("com.example.notes", "Notes", children_before),
            snapshot_json("com.example.notes", "Notes", children_after),
        ]
        .into();
        host
    }

    fn save_button() -> serde_json::Value {
        json!([
            {"class": "android.widget.Button", "text": "Save", "clickable": true, "bounds": [0, 0, 200, 80]}
        ])
    }

    #[test]
    fn tap_on_a_blocked_foreground_refuses_and_never_presses() {
        let host = FakeHost::new("com.venmo", "Venmo");
        let mut dog = Watchdog::new();
        let out = run(
            &host,
            &book(),
            &ActionsConfig::default(),
            &mut dog,
            false,
            &json!({"target": "Send"}),
        );
        assert_eq!(out.proof, "refused");
        assert!(
            out.text
                .contains("A blocked app is in front: a banking, authenticator, or crypto app."),
            "{}",
            out.text
        );
        assert!(!out.text.contains("com.venmo"), "{}", out.text);
        assert_eq!(host.press_calls.get(), 0);
    }

    #[test]
    fn tap_happy_path_reports_the_change() {
        let host = host_with(
            save_button(),
            json!([
                {"class": "android.widget.Button", "text": "Save", "clickable": true, "bounds": [0, 0, 200, 80]},
                {"class": "android.widget.TextView", "text": "Saved", "bounds": [0, 100, 200, 140]}
            ]),
        );
        let mut dog = Watchdog::new();
        let out = run(
            &host,
            &book(),
            &ActionsConfig::default(),
            &mut dog,
            false,
            &json!({"target": "Save"}),
        );
        assert!(!out.is_error, "{}", out.text);
        assert_eq!(out.proof, "executed");
        assert!(
            out.text.contains("Tapped Save. The screen changed"),
            "{}",
            out.text
        );
        assert!(out.text.contains("Saved"), "{}", out.text);
        assert_eq!(host.press_calls.get(), 1);
        let presses = host.press_args.borrow();
        assert_eq!(presses.len(), 1);
        assert_eq!(presses[0].0, 100);
        assert_eq!(presses[0].1, 40);
        assert_eq!(presses[0].2, TAP_DURATION_MS);
        assert_eq!(dog.failed_verifications, 0);
    }

    #[test]
    fn tap_with_a_missing_target_refuses_and_never_presses() {
        let host = host_with(save_button(), save_button());
        let mut dog = Watchdog::new();
        let out = run(
            &host,
            &book(),
            &ActionsConfig::default(),
            &mut dog,
            false,
            &json!({"target": "Publish"}),
        );
        assert_eq!(out.proof, "refused");
        assert!(
            out.text.contains("nothing on the screen matching Publish"),
            "{}",
            out.text
        );
        assert_eq!(host.press_calls.get(), 0);
    }

    #[test]
    fn tap_with_an_ambiguous_target_refuses_and_never_presses() {
        let two = json!([
            {"class": "android.widget.Button", "text": "Delete", "clickable": true, "bounds": [0, 0, 200, 80]},
            {"class": "android.widget.Button", "text": "Delete", "clickable": true, "bounds": [0, 100, 200, 180]}
        ]);
        let host = host_with(two.clone(), two);
        let mut dog = Watchdog::new();
        let out = run(
            &host,
            &book(),
            &ActionsConfig::default(),
            &mut dog,
            false,
            &json!({"target": "Delete"}),
        );
        assert_eq!(out.proof, "refused");
        assert!(
            out.text.contains("2 things on the screen match"),
            "{}",
            out.text
        );
        assert_eq!(host.press_calls.get(), 0);
    }

    #[test]
    fn a_no_change_tap_notes_a_watchdog_failure() {
        let host = host_with(save_button(), save_button());
        let mut dog = Watchdog::new();
        let out = run(
            &host,
            &book(),
            &ActionsConfig::default(),
            &mut dog,
            false,
            &json!({"target": "Save"}),
        );
        assert!(!out.is_error, "{}", out.text);
        assert!(
            out.text
                .contains("Tapped Save, but the screen did not change."),
            "{}",
            out.text
        );
        assert_eq!(host.press_calls.get(), 1);
        assert_eq!(dog.failed_verifications, 1);
        assert!(dog.halted().is_none());
    }

    #[test]
    fn repeated_no_change_taps_halt_the_hands() {
        let mut dog = Watchdog::new();
        let mut last = String::new();
        for _ in 0..3 {
            let host = host_with(save_button(), save_button());
            let out = run(
                &host,
                &book(),
                &ActionsConfig::default(),
                &mut dog,
                false,
                &json!({"target": "Save"}),
            );
            last = out.text;
        }
        assert!(dog.halted().is_some());
        assert!(last.contains("hands stopped for this run"), "{last}");
        // Once halted, the next call refuses in
        // preflight and never presses.
        let host = host_with(save_button(), save_button());
        let out = run(
            &host,
            &book(),
            &ActionsConfig::default(),
            &mut dog,
            false,
            &json!({"target": "Save"}),
        );
        assert_eq!(out.proof, "refused");
        assert_eq!(host.press_calls.get(), 0);
    }
}
