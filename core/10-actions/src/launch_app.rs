//! The launch executor: open an app by package
//! name and check that it came to the front. The
//! target package is judged through the tier book
//! before the host is ever asked: a blocked app is
//! not opened, full stop.

use pa_approvals::TierBook;
use pa_perception::{mask, Mask};
use serde_json::Value;

use crate::config::ActionsConfig;
use crate::execute::{arg_words, preflight};
use crate::guard::Watchdog;
use crate::host::ActionHost;
use crate::tools::Outcome;

/// Run one launch. `args` carries `package`: the
/// package name of the app to open.
pub fn run(
    host: &dyn ActionHost,
    book: &TierBook,
    config: &ActionsConfig,
    watchdog: &mut Watchdog,
    hands_stopped: bool,
    args: &Value,
) -> Outcome {
    if let Some(outcome) = preflight(host, config, watchdog, hands_stopped, "launch_app") {
        return outcome;
    }
    let Some(package) = arg_words(args, "package") else {
        return Outcome::refused("No app package was named, so nothing was opened.");
    };
    if let Mask::Masked(tier) = mask::verdict(book, package) {
        return Outcome::refused(format!(
            "That app is {} on the blocked floor, so it was not opened.",
            mask::masked_words(tier)
        ));
    }
    if let Err(text) = host.launch(package, config.settle_ms) {
        return Outcome::error(text);
    }
    let after = match host.current_app() {
        Ok(app) => app,
        Err(text) => return Outcome::error(text),
    };
    if after.package == package {
        watchdog.note_success();
        Outcome::ok(format!("Opened {package}: it is in front now."))
    } else {
        watchdog.note_failure(config.watchdog_max_failed_verifications);
        let other = match mask::verdict(book, &after.package) {
            Mask::Masked(tier) => mask::masked_words(tier).to_string(),
            Mask::Visible => after.package.clone(),
        };
        Outcome::ok(format!(
            "The launch was sent, but {other} is in front, not {package}."
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::FakeHost;
    use serde_json::json;

    fn book() -> TierBook {
        TierBook::new()
    }

    #[test]
    fn launching_a_floor_package_refuses_and_never_asks_the_host() {
        let host = FakeHost::new("com.example.notes", "Notes");
        let mut dog = Watchdog::new();
        let out = run(
            &host,
            &book(),
            &ActionsConfig::default(),
            &mut dog,
            false,
            &json!({"package": "com.venmo"}),
        );
        assert_eq!(out.proof, "refused");
        assert!(
            out.text.contains("a banking, authenticator, or crypto app"),
            "{}",
            out.text
        );
        assert!(out.text.contains("was not opened"), "{}", out.text);
        assert_eq!(host.launch_calls.get(), 0);
    }

    #[test]
    fn launching_a_category_package_refuses_and_never_asks_the_host() {
        let host = FakeHost::new("com.example.notes", "Notes");
        let mut dog = Watchdog::new();
        let out = run(
            &host,
            &book(),
            &ActionsConfig::default(),
            &mut dog,
            false,
            &json!({"package": "com.example.bankapp"}),
        );
        assert_eq!(out.proof, "refused");
        assert_eq!(host.launch_calls.get(), 0);
    }

    #[test]
    fn a_launch_that_lands_reports_the_app_in_front() {
        let mut host = FakeHost::new("com.example.notes", "Notes");
        host.app_after_launch = Some(pa_perception::HostApp {
            package: "com.example.settings".to_string(),
            label: "Settings".to_string(),
        });
        let mut dog = Watchdog::new();
        let out = run(
            &host,
            &book(),
            &ActionsConfig::default(),
            &mut dog,
            false,
            &json!({"package": "com.example.settings"}),
        );
        assert!(!out.is_error, "{}", out.text);
        assert_eq!(out.text, "Opened com.example.settings: it is in front now.");
        assert_eq!(host.launch_calls.get(), 1);
        assert_eq!(dog.failed_verifications, 0);
    }

    #[test]
    fn a_launch_that_does_not_land_says_so_and_notes_a_failure() {
        // The fake host keeps the notes app in front:
        // nothing was scripted to come forward.
        let host = FakeHost::new("com.example.notes", "Notes");
        let mut dog = Watchdog::new();
        let out = run(
            &host,
            &book(),
            &ActionsConfig::default(),
            &mut dog,
            false,
            &json!({"package": "com.example.settings"}),
        );
        assert!(!out.is_error, "{}", out.text);
        assert_eq!(
            out.text,
            "The launch was sent, but com.example.notes is in front, not com.example.settings."
        );
        assert_eq!(host.launch_calls.get(), 1);
        assert_eq!(dog.failed_verifications, 1);
    }

    #[test]
    fn an_empty_package_refuses() {
        let host = FakeHost::new("com.example.notes", "Notes");
        let mut dog = Watchdog::new();
        let out = run(
            &host,
            &book(),
            &ActionsConfig::default(),
            &mut dog,
            false,
            &json!({"package": " "}),
        );
        assert_eq!(out.proof, "refused");
        assert_eq!(host.launch_calls.get(), 0);
    }
}
