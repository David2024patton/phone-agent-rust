//! The system button executor: back, home,
//! recents, notifications. On a blocked foreground,
//! back and home are allowed because they only
//! leave the app, while recents and notifications
//! refuse: those views would show the blocked app,
//! so the hands never open them over it.

use pa_approvals::TierBook;
use pa_perception::{mask, Mask};
use serde_json::Value;

use crate::config::ActionsConfig;
use crate::execute::{arg_words, preflight, snapshot_or};
use crate::guard::Watchdog;
use crate::host::ActionHost;
use crate::tools::Outcome;

/// Run one system button press. `args` carries
/// `button`: back, home, recents, or notifications.
pub fn run(
    host: &dyn ActionHost,
    book: &TierBook,
    config: &ActionsConfig,
    watchdog: &mut Watchdog,
    hands_stopped: bool,
    args: &Value,
) -> Outcome {
    if let Some(outcome) = preflight(host, config, watchdog, hands_stopped, "system_button") {
        return outcome;
    }
    let Some(button) = arg_words(args, "button") else {
        return Outcome::refused("No button was named, so nothing was pressed.");
    };
    if !matches!(button, "back" | "home" | "recents" | "notifications") {
        return Outcome::refused(format!(
            "The button must be back, home, recents, or notifications; {button} is not one of those, so nothing was pressed."
        ));
    }
    let app = match host.current_app() {
        Ok(app) => app,
        Err(text) => return Outcome::error(text),
    };
    if let Mask::Masked(tier) = mask::verdict(book, &app.package) {
        if matches!(button, "recents" | "notifications") {
            return Outcome::refused(format!(
                "A blocked app is in front: {}. The {button} view would show it, so this call was not run.",
                mask::masked_words(tier)
            ));
        }
    }
    // A before snapshot is taken when one can be
    // read; the press is verified against it when
    // it exists, and reported plainly when it does
    // not.
    let before = snapshot_or(host).ok();
    if let Err(text) = host.global(button) {
        return Outcome::error(text);
    }
    let action_words = format!("Pressed {button}");
    match before {
        Some(before) => {
            crate::execute::verified_outcome(host, book, config, watchdog, &before, &action_words)
        }
        None => Outcome::ok(format!("{action_words}.")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{snapshot_json, FakeHost};
    use serde_json::json;

    fn book() -> TierBook {
        TierBook::new()
    }

    #[test]
    fn back_leaves_a_blocked_app_but_recents_refuses_over_it() {
        let mut host = FakeHost::new("com.venmo", "Venmo");
        host.snapshots = vec![
            snapshot_json("com.venmo", "Venmo", json!([])),
            snapshot_json("com.example.notes", "Notes", json!([])),
        ]
        .into();
        let mut dog = Watchdog::new();
        let out = run(
            &host,
            &book(),
            &ActionsConfig::default(),
            &mut dog,
            false,
            &json!({"button": "back"}),
        );
        assert!(!out.is_error, "{}", out.text);
        assert!(out.text.contains("Pressed back"), "{}", out.text);
        assert_eq!(host.global_calls.get(), 1);

        let host = FakeHost::new("com.venmo", "Venmo");
        let out = run(
            &host,
            &book(),
            &ActionsConfig::default(),
            &mut dog,
            false,
            &json!({"button": "recents"}),
        );
        assert_eq!(out.proof, "refused");
        assert!(
            out.text.contains("The recents view would show it"),
            "{}",
            out.text
        );
        assert!(!out.text.contains("com.venmo"), "{}", out.text);
        assert_eq!(host.global_calls.get(), 0);
    }

    #[test]
    fn home_on_a_plain_screen_runs_and_verifies() {
        let mut host = FakeHost::new("com.example.notes", "Notes");
        host.snapshots = vec![
            snapshot_json("com.example.notes", "Notes", json!([])),
            snapshot_json("com.example.launcher", "Home", json!([])),
        ]
        .into();
        let mut dog = Watchdog::new();
        let out = run(
            &host,
            &book(),
            &ActionsConfig::default(),
            &mut dog,
            false,
            &json!({"button": "home"}),
        );
        assert!(!out.is_error, "{}", out.text);
        assert!(
            out.text
                .contains("Pressed home. The screen changed: now in front is Home."),
            "{}",
            out.text
        );
        assert_eq!(host.global_calls.get(), 1);
    }

    #[test]
    fn an_unknown_button_refuses() {
        let host = FakeHost::new("com.example.notes", "Notes");
        let mut dog = Watchdog::new();
        let out = run(
            &host,
            &book(),
            &ActionsConfig::default(),
            &mut dog,
            false,
            &json!({"button": "power"}),
        );
        assert_eq!(out.proof, "refused");
        assert_eq!(host.global_calls.get(), 0);
    }
}
