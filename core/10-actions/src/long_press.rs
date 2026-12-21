//! The long press executor: resolve the target
//! fresh, hold its center, verify by change
//! detection.

use pa_approvals::TierBook;
use serde_json::Value;

use crate::config::ActionsConfig;
use crate::contract::LONG_PRESS_DURATION_MS;
use crate::execute::{arg_words, judge_foreground, preflight, snapshot_or, verified_outcome};
use crate::guard::Watchdog;
use crate::host::ActionHost;
use crate::resolver::{resolve, Affordance, Resolution};
use crate::tools::Outcome;

/// Run one long press. `args` carries `target`: the
/// words naming the thing to press and hold.
pub fn run(
    host: &dyn ActionHost,
    book: &TierBook,
    config: &ActionsConfig,
    watchdog: &mut Watchdog,
    hands_stopped: bool,
    args: &Value,
) -> Outcome {
    if let Some(outcome) = preflight(host, config, watchdog, hands_stopped, "long_press") {
        return outcome;
    }
    let Some(target_words) = arg_words(args, "target") else {
        return Outcome::refused("No target was named, so nothing was pressed.");
    };
    if let Err(outcome) = judge_foreground(host, book) {
        return outcome;
    }
    let before = match snapshot_or(host) {
        Ok(snapshot) => snapshot,
        Err(outcome) => return outcome,
    };
    let target = match resolve(&before, book, target_words, Affordance::LongClick) {
        Resolution::Found(target) => target,
        Resolution::Missing => {
            return Outcome::refused(format!(
                "There is nothing on the screen matching {target_words}, so nothing was pressed."
            ));
        }
        Resolution::Ambiguous(count) => {
            return Outcome::refused(format!(
                "{count} things on the screen match {target_words}. Name the one you mean more exactly; nothing was pressed."
            ));
        }
    };
    let label = target.label();
    if let Err(text) = host.press(
        target.center.0,
        target.center.1,
        LONG_PRESS_DURATION_MS,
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
        &format!("Pressed and held {label}"),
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

    #[test]
    fn long_press_holds_for_the_long_duration() {
        let mut host = FakeHost::new("com.example.notes", "Notes");
        host.snapshots = vec![
            snapshot_json(
                "com.example.notes",
                "Notes",
                json!([
                    {"class": "android.widget.TextView", "text": "Note one", "long_clickable": true, "bounds": [0, 0, 300, 80]}
                ]),
            ),
            snapshot_json(
                "com.example.notes",
                "Notes",
                json!([
                    {"class": "android.widget.TextView", "text": "Note one", "long_clickable": true, "bounds": [0, 0, 300, 80]},
                    {"class": "android.widget.TextView", "text": "Delete", "bounds": [0, 100, 200, 140]}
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
            &json!({"target": "Note one"}),
        );
        assert!(!out.is_error, "{}", out.text);
        assert!(
            out.text
                .contains("Pressed and held Note one. The screen changed"),
            "{}",
            out.text
        );
        let presses = host.press_args.borrow();
        assert_eq!(presses.len(), 1);
        assert_eq!(presses[0].2, LONG_PRESS_DURATION_MS);
    }
}
