//! Post-action analysis: turning a change report
//! into plain sentences that say what the screen
//! did next, the job ClosePaw's PostActionAnalysis
//! does. The sentences are the outcome text the
//! model reads, so they say only what the
//! comparison proved: what is in front now, what
//! appeared, what went away, or that nothing
//! changed at all.
//!
//! Nothing from a masked window is ever named. The
//! change report already excludes masked content;
//! the foreground label read here is checked the
//! same way, and a masked foreground is named only
//! by its kind.

use pa_approvals::TierBook;
use pa_perception::{mask, Mask, Snapshot};

use crate::resolver::foreground_window;
use crate::verify::ChangeReport;

/// The name to use for the app in front after the
/// action: the masked kind words when the tier book
/// masks it, else the foreground window's root
/// label when that window may be read, else the
/// package name.
fn foreground_name(after: &Snapshot, book: &TierBook) -> String {
    if let Mask::Masked(tier) = mask::verdict(book, &after.foreground_package) {
        return mask::masked_words(tier).to_string();
    }
    if let Some(window) = foreground_window(after) {
        let readable =
            !window.masked && !matches!(mask::verdict(book, &window.package), Mask::Masked(_));
        if readable {
            if let Some(root) = &window.root {
                if !root.label.trim().is_empty() {
                    return root.label.trim().to_string();
                }
            }
        }
    }
    after.foreground_package.clone()
}

/// Join up to `cap` labels with semicolons.
fn join_labels(labels: &[String], cap: usize) -> String {
    labels
        .iter()
        .take(cap)
        .map(String::as_str)
        .collect::<Vec<_>>()
        .join("; ")
}

/// Describe what one action did, in plain
/// sentences. `action_words` is the finished verb
/// phrase ("Tapped Save"), `target_words` the
/// target's own words when the caller wants them
/// carried, `report` the change comparison, and
/// `after` the snapshot taken after the action.
pub fn describe(
    action_words: &str,
    book: &TierBook,
    _target_words: Option<&str>,
    report: &ChangeReport,
    after: &Snapshot,
) -> String {
    if report.foreground_before != report.foreground_after {
        let mut text = format!(
            "{action_words}. The screen changed: now in front is {}.",
            foreground_name(after, book)
        );
        if !report.appeared.is_empty() {
            text.push_str(&format!(
                " New on screen: {}.",
                join_labels(&report.appeared, 2)
            ));
        }
        return text;
    }
    if report.changed {
        let mut parts = Vec::new();
        if !report.appeared.is_empty() {
            parts.push(format!("appeared: {}", join_labels(&report.appeared, 2)));
        }
        if !report.gone.is_empty() {
            parts.push(format!("gone: {}", join_labels(&report.gone, 2)));
        }
        return format!("{action_words}. The screen changed: {}.", parts.join("; "));
    }
    format!("{action_words}, but the screen did not change.")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::snapshot_json;
    use pa_perception::parse_snapshot;
    use serde_json::json;

    fn book() -> TierBook {
        TierBook::new()
    }

    fn snap(package: &str, label: &str, children: serde_json::Value) -> Snapshot {
        parse_snapshot(&snapshot_json(package, label, children)).expect("parses")
    }

    #[test]
    fn no_change_says_so_plainly() {
        let before = snap("com.example.notes", "Notes", json!([]));
        let after = before.clone();
        let report = crate::verify::compare(&before, &after, &book());
        let text = describe("Tapped Save", &book(), Some("Save"), &report, &after);
        assert_eq!(text, "Tapped Save, but the screen did not change.");
    }

    #[test]
    fn label_change_names_what_appeared_and_went() {
        let before = snap(
            "com.example.notes",
            "Notes",
            json!([{"class": "android.widget.TextView", "text": "Old", "bounds": [0, 0, 100, 50]}]),
        );
        let after = snap(
            "com.example.notes",
            "Notes",
            json!([{"class": "android.widget.TextView", "text": "New", "bounds": [0, 0, 100, 50]}]),
        );
        let report = crate::verify::compare(&before, &after, &book());
        let text = describe("Tapped Save", &book(), None, &report, &after);
        assert_eq!(
            text,
            "Tapped Save. The screen changed: appeared: New; gone: Old."
        );
    }

    #[test]
    fn foreground_change_names_the_new_app_by_label() {
        let before = snap("com.example.notes", "Notes", json!([]));
        let after = snap(
            "com.example.settings",
            "Settings",
            json!([{"class": "android.widget.TextView", "text": "Wi-Fi", "bounds": [0, 0, 100, 50]}]),
        );
        let report = crate::verify::compare(&before, &after, &book());
        let text = describe("Tapped Settings", &book(), None, &report, &after);
        assert_eq!(
            text,
            "Tapped Settings. The screen changed: now in front is Settings. New on screen: Wi-Fi."
        );
    }

    #[test]
    fn a_masked_foreground_is_named_only_by_kind() {
        let before = snap("com.example.notes", "Notes", json!([]));
        let after = snap("com.venmo", "Venmo", json!([]));
        let report = crate::verify::compare(&before, &after, &book());
        let text = describe("Tapped Send", &book(), None, &report, &after);
        assert!(
            text.contains("a banking, authenticator, or crypto app"),
            "{text}"
        );
        assert!(!text.contains("Venmo"), "{text}");
        assert!(!text.contains("com.venmo"), "{text}");
    }
}
