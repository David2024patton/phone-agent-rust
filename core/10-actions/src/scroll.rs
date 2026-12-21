//! The scroll executor: a steady stroke inside one
//! scrollable target, or inside the largest
//! scrollable thing on the screen when no target is
//! named, verified by change detection.

use pa_approvals::TierBook;
use serde_json::Value;

use crate::config::ActionsConfig;
use crate::contract::SCROLL_DURATION_MS;
use crate::execute::{arg_words, judge_foreground, preflight, snapshot_or, verified_outcome};
use crate::guard::Watchdog;
use crate::host::ActionHost;
use crate::resolver::{largest_scrollable, resolve, Affordance, Resolution, Target};
use crate::tools::Outcome;

/// The stroke for one direction inside a target's
/// bounds. The points sit at 72 and 28 percent
/// across the bounds, inside the 10 percent inset
/// a finger would keep from the edges. "down"
/// means show more below, so the stroke moves up
/// the screen; the other directions follow the
/// same content logic.
fn stroke_points(target: &Target, direction: &str) -> [(i32, i32); 2] {
    let [left, top, right, bottom] = target.bounds;
    let cx = (left + right) / 2;
    let cy = (top + bottom) / 2;
    let at_x = |percent: i32| left + (right - left) * percent / 100;
    let at_y = |percent: i32| top + (bottom - top) * percent / 100;
    match direction {
        "down" => [(cx, at_y(72)), (cx, at_y(28))],
        "up" => [(cx, at_y(28)), (cx, at_y(72))],
        "left" => [(at_x(72), cy), (at_x(28), cy)],
        _ => [(at_x(28), cy), (at_x(72), cy)],
    }
}

/// Run one scroll. `args` carries `direction` (up,
/// down, left, or right) and may carry `target`,
/// the words naming the scrollable thing.
pub fn run(
    host: &dyn ActionHost,
    book: &TierBook,
    config: &ActionsConfig,
    watchdog: &mut Watchdog,
    hands_stopped: bool,
    args: &Value,
) -> Outcome {
    if let Some(outcome) = preflight(host, config, watchdog, hands_stopped, "scroll") {
        return outcome;
    }
    let Some(direction) = arg_words(args, "direction") else {
        return Outcome::refused("No direction was named, so nothing was scrolled.");
    };
    if !matches!(direction, "up" | "down" | "left" | "right") {
        return Outcome::refused(format!(
            "Scroll direction must be up, down, left, or right; {direction} is not one of those, so nothing was scrolled."
        ));
    }
    if let Err(outcome) = judge_foreground(host, book) {
        return outcome;
    }
    let before = match snapshot_or(host) {
        Ok(snapshot) => snapshot,
        Err(outcome) => return outcome,
    };
    let target = match arg_words(args, "target") {
        Some(target_words) => match resolve(&before, book, target_words, Affordance::Scroll) {
            Resolution::Found(target) => target,
            Resolution::Missing => {
                return Outcome::refused(format!(
                    "There is nothing on the screen matching {target_words}, so nothing was scrolled."
                ));
            }
            Resolution::Ambiguous(count) => {
                return Outcome::refused(format!(
                    "{count} things on the screen match {target_words}. Name the one you mean more exactly; nothing was scrolled."
                ));
            }
        },
        None => match largest_scrollable(&before, book) {
            Some(target) => target,
            None => {
                return Outcome::refused("There is nothing scrollable on this screen.");
            }
        },
    };
    let points = stroke_points(&target, direction);
    if let Err(text) = host.stroke(&points, SCROLL_DURATION_MS, config.settle_ms) {
        return Outcome::error(text);
    }
    verified_outcome(
        host,
        book,
        config,
        watchdog,
        &before,
        &format!("Scrolled {direction}"),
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

    fn list_host() -> FakeHost {
        let mut host = FakeHost::new("com.example.notes", "Notes");
        host.snapshots = vec![
            snapshot_json(
                "com.example.notes",
                "Notes",
                json!([
                    {"class": "android.widget.ScrollView", "scrollable": true, "bounds": [0, 0, 1000, 2000], "children": [
                        {"class": "android.widget.TextView", "text": "First", "bounds": [0, 0, 200, 50]}
                    ]}
                ]),
            ),
            snapshot_json(
                "com.example.notes",
                "Notes",
                json!([
                    {"class": "android.widget.ScrollView", "scrollable": true, "bounds": [0, 0, 1000, 2000], "children": [
                        {"class": "android.widget.TextView", "text": "Later", "bounds": [0, 0, 200, 50]}
                    ]}
                ]),
            ),
        ]
        .into();
        host
    }

    #[test]
    fn scroll_down_strokes_upward_inside_the_largest_scrollable() {
        let host = list_host();
        let mut dog = Watchdog::new();
        let out = run(
            &host,
            &book(),
            &ActionsConfig::default(),
            &mut dog,
            false,
            &json!({"direction": "down"}),
        );
        assert!(!out.is_error, "{}", out.text);
        assert!(
            out.text.contains("Scrolled down. The screen changed"),
            "{}",
            out.text
        );
        let strokes = host.stroke_args.borrow();
        assert_eq!(strokes.len(), 1);
        assert_eq!(strokes[0].0, vec![(500, 1440), (500, 560)]);
        assert_eq!(strokes[0].1, SCROLL_DURATION_MS);
    }

    #[test]
    fn a_bad_direction_refuses_and_never_strokes() {
        let host = list_host();
        let mut dog = Watchdog::new();
        let out = run(
            &host,
            &book(),
            &ActionsConfig::default(),
            &mut dog,
            false,
            &json!({"direction": "sideways"}),
        );
        assert_eq!(out.proof, "refused");
        assert_eq!(host.stroke_calls.get(), 0);
    }

    #[test]
    fn nothing_scrollable_refuses_plainly() {
        let mut host = FakeHost::new("com.example.notes", "Notes");
        host.snapshots = vec![snapshot_json(
            "com.example.notes",
            "Notes",
            json!([
                {"class": "android.widget.TextView", "text": "Still", "bounds": [0, 0, 200, 50]}
            ]),
        )]
        .into();
        let mut dog = Watchdog::new();
        let out = run(
            &host,
            &book(),
            &ActionsConfig::default(),
            &mut dog,
            false,
            &json!({"direction": "down"}),
        );
        assert_eq!(out.proof, "refused");
        assert_eq!(out.text, "There is nothing scrollable on this screen.");
        assert_eq!(host.stroke_calls.get(), 0);
    }
}
