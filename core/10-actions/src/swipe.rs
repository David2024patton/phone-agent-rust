//! The swipe executor: one quick stroke across the
//! foreground window, to turn a page or dismiss a
//! card, verified by change detection.

use pa_approvals::TierBook;
use serde_json::Value;

use crate::config::ActionsConfig;
use crate::contract::SWIPE_DURATION_MS;
use crate::execute::{arg_words, judge_foreground, preflight, snapshot_or, verified_outcome};
use crate::guard::Watchdog;
use crate::host::ActionHost;
use crate::resolver::foreground_window;
use crate::tools::Outcome;

/// The stroke for one direction across the given
/// bounds: from 88 percent to 12 percent across for
/// left, 82 to 18 percent down for up, and the
/// reverses for right and down.
fn stroke_points(bounds: [i32; 4], direction: &str) -> [(i32, i32); 2] {
    let [left, top, right, bottom] = bounds;
    let cx = (left + right) / 2;
    let cy = (top + bottom) / 2;
    let at_x = |percent: i32| left + (right - left) * percent / 100;
    let at_y = |percent: i32| top + (bottom - top) * percent / 100;
    match direction {
        "left" => [(at_x(88), cy), (at_x(12), cy)],
        "right" => [(at_x(12), cy), (at_x(88), cy)],
        "up" => [(cx, at_y(82)), (cx, at_y(18))],
        _ => [(cx, at_y(18)), (cx, at_y(82))],
    }
}

/// Run one swipe. `args` carries `direction` (up,
/// down, left, or right).
pub fn run(
    host: &dyn ActionHost,
    book: &TierBook,
    config: &ActionsConfig,
    watchdog: &mut Watchdog,
    hands_stopped: bool,
    args: &Value,
) -> Outcome {
    if let Some(outcome) = preflight(host, config, watchdog, hands_stopped, "swipe") {
        return outcome;
    }
    let Some(direction) = arg_words(args, "direction") else {
        return Outcome::refused("No direction was named, so nothing was swiped.");
    };
    if !matches!(direction, "up" | "down" | "left" | "right") {
        return Outcome::refused(format!(
            "Swipe direction must be up, down, left, or right; {direction} is not one of those, so nothing was swiped."
        ));
    }
    if let Err(outcome) = judge_foreground(host, book) {
        return outcome;
    }
    let before = match snapshot_or(host) {
        Ok(snapshot) => snapshot,
        Err(outcome) => return outcome,
    };
    let bounds = foreground_window(&before)
        .and_then(|window| window.root.as_ref())
        .map(|root| root.bounds);
    let Some(bounds) = bounds else {
        return Outcome::refused("The screen could not be read, so nothing was swiped.");
    };
    let points = stroke_points(bounds, direction);
    if let Err(text) = host.stroke(&points, SWIPE_DURATION_MS, config.settle_ms) {
        return Outcome::error(text);
    }
    verified_outcome(
        host,
        book,
        config,
        watchdog,
        &before,
        &format!("Swiped {direction}"),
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
    fn swipe_left_strokes_across_the_foreground_root() {
        let mut host = FakeHost::new("com.example.photos", "Photos");
        host.snapshots = vec![
            snapshot_json(
                "com.example.photos",
                "Photos",
                json!([
                    {"class": "android.widget.TextView", "text": "Photo one", "bounds": [0, 0, 400, 50]}
                ]),
            ),
            snapshot_json(
                "com.example.photos",
                "Photos",
                json!([
                    {"class": "android.widget.TextView", "text": "Photo two", "bounds": [0, 0, 400, 50]}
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
            &json!({"direction": "left"}),
        );
        assert!(!out.is_error, "{}", out.text);
        assert!(
            out.text.contains("Swiped left. The screen changed"),
            "{}",
            out.text
        );
        let strokes = host.stroke_args.borrow();
        assert_eq!(strokes.len(), 1);
        // The test root bounds are 0,0 to 1080,2400.
        assert_eq!(strokes[0].0, vec![(950, 1200), (129, 1200)]);
        assert_eq!(strokes[0].1, SWIPE_DURATION_MS);
    }

    #[test]
    fn swipe_with_no_readable_root_refuses() {
        let mut host = FakeHost::new("com.example.photos", "Photos");
        host.snapshots = vec!["{}".to_string()].into();
        let mut dog = Watchdog::new();
        let out = run(
            &host,
            &book(),
            &ActionsConfig::default(),
            &mut dog,
            false,
            &json!({"direction": "left"}),
        );
        assert_eq!(out.proof, "refused");
        assert_eq!(
            out.text,
            "The screen could not be read, so nothing was swiped."
        );
        assert_eq!(host.stroke_calls.get(), 0);
    }
}
