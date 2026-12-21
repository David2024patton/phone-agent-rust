//! UI change detection: comparing the snapshot
//! taken before an action with the one taken after,
//! the way ClosePaw's UiChangeDetector compares
//! fingerprints, except the report here is words,
//! because the analysis and the model both read it.
//!
//! The comparison set for one snapshot is the
//! foreground package plus, for each readable
//! window, the multiset of visible node labels in
//! that window. Masked windows contribute nothing,
//! and a password node's text never enters the set.

use std::collections::BTreeMap;

use pa_approvals::TierBook;
use pa_perception::{Node, Snapshot};

use crate::resolver::window_readable;

/// How many appeared or gone labels a report
/// carries at most, so a busy screen cannot flood
/// the outcome.
const MAX_LABELS: usize = 5;

/// What changed between two snapshots.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChangeReport {
    /// True when the foreground package differs or
    /// the label sets differ.
    pub changed: bool,
    /// The foreground package before.
    pub foreground_before: String,
    /// The foreground package after.
    pub foreground_after: String,
    /// Labels present after that were not there, or
    /// not there as many times, before. Sorted,
    /// capped.
    pub appeared: Vec<String>,
    /// Labels present before that are gone, or
    /// fewer, after. Sorted, capped.
    pub gone: Vec<String>,
}

/// The label one node contributes to the set: its
/// text when it has any, else its description. A
/// password node's text is excluded, so its label
/// falls to its description like any textless node.
fn node_label(node: &Node) -> Option<String> {
    let text = if node.password {
        ""
    } else {
        node.text.as_str()
    };
    if !text.trim().is_empty() {
        Some(text.trim().to_string())
    } else if !node.desc.trim().is_empty() {
        Some(node.desc.trim().to_string())
    } else {
        None
    }
}

/// Collect the label multiset for one snapshot.
fn label_counts(snapshot: &Snapshot, book: &TierBook) -> BTreeMap<String, usize> {
    fn collect(node: &Node, counts: &mut BTreeMap<String, usize>) {
        if node.visible {
            if let Some(label) = node_label(node) {
                *counts.entry(label).or_insert(0) += 1;
            }
        }
        for child in &node.children {
            collect(child, counts);
        }
    }
    let mut counts = BTreeMap::new();
    for window in &snapshot.windows {
        if !window_readable(book, window) {
            continue;
        }
        if let Some(root) = &window.root {
            collect(root, &mut counts);
        }
    }
    counts
}

/// The labels in `mine` beyond their count in
/// `other`, each repeated by the extra count,
/// sorted, capped.
fn difference(mine: &BTreeMap<String, usize>, other: &BTreeMap<String, usize>) -> Vec<String> {
    let mut out = Vec::new();
    for (label, count) in mine {
        let extra = count.saturating_sub(other.get(label).copied().unwrap_or(0));
        for _ in 0..extra {
            out.push(label.clone());
        }
    }
    out.sort();
    out.truncate(MAX_LABELS);
    out
}

/// Compare a before and an after snapshot.
pub fn compare(before: &Snapshot, after: &Snapshot, book: &TierBook) -> ChangeReport {
    let before_counts = label_counts(before, book);
    let after_counts = label_counts(after, book);
    let appeared = difference(&after_counts, &before_counts);
    let gone = difference(&before_counts, &after_counts);
    let changed =
        before.foreground_package != after.foreground_package || before_counts != after_counts;
    ChangeReport {
        changed,
        foreground_before: before.foreground_package.clone(),
        foreground_after: after.foreground_package.clone(),
        appeared,
        gone,
    }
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

    fn snap(package: &str, children: serde_json::Value) -> Snapshot {
        parse_snapshot(&snapshot_json(package, "App", children)).expect("parses")
    }

    #[test]
    fn identical_snapshots_report_no_change() {
        let children = json!([
            {"class": "android.widget.TextView", "text": "Hello", "bounds": [0, 0, 100, 50]}
        ]);
        let before = snap("com.example.notes", children.clone());
        let after = snap("com.example.notes", children);
        let report = compare(&before, &after, &book());
        assert!(!report.changed);
        assert!(report.appeared.is_empty());
        assert!(report.gone.is_empty());
        assert_eq!(report.foreground_before, "com.example.notes");
        assert_eq!(report.foreground_after, "com.example.notes");
    }

    #[test]
    fn appeared_and_gone_labels_are_reported() {
        let before = snap(
            "com.example.notes",
            json!([
                {"class": "android.widget.TextView", "text": "List", "bounds": [0, 0, 100, 50]},
                {"class": "android.widget.TextView", "text": "Old note", "bounds": [0, 60, 100, 110]}
            ]),
        );
        let after = snap(
            "com.example.notes",
            json!([
                {"class": "android.widget.TextView", "text": "List", "bounds": [0, 0, 100, 50]},
                {"class": "android.widget.TextView", "text": "New note", "bounds": [0, 60, 100, 110]}
            ]),
        );
        let report = compare(&before, &after, &book());
        assert!(report.changed);
        assert_eq!(report.appeared, ["New note"]);
        assert_eq!(report.gone, ["Old note"]);
    }

    #[test]
    fn a_foreground_change_is_a_change_on_its_own() {
        let before = snap("com.example.notes", json!([]));
        let after = snap("com.example.settings", json!([]));
        let report = compare(&before, &after, &book());
        assert!(report.changed);
        assert_eq!(report.foreground_after, "com.example.settings");
    }

    #[test]
    fn masked_windows_and_password_text_never_enter_the_set() {
        let children = json!([
            {"class": "android.widget.EditText", "text": "hunter2", "password": true, "bounds": [0, 0, 100, 50]},
            {"class": "android.widget.TextView", "text": "Shown", "bounds": [0, 60, 100, 110]}
        ]);
        let before = snap("com.example.notes", json!([]));
        let after = snap("com.example.notes", children);
        let report = compare(&before, &after, &book());
        assert_eq!(report.appeared, ["Shown"]);
        // A floor package window contributes nothing.
        let raw = r#"{
            "foreground_package": "com.example.notes",
            "windows": [{
                "surface": "app", "package": "com.venmo",
                "root": {"class": "android.widget.FrameLayout", "label": "Venmo", "children": [
                    {"class": "android.widget.TextView", "text": "Balance", "bounds": [0, 0, 100, 50]}
                ]}
            }]
        }"#;
        let masked_snap = parse_snapshot(raw).expect("parses");
        let empty = snap("com.example.notes", json!([]));
        let report = compare(&empty, &masked_snap, &book());
        assert!(!report.changed, "masked content is not a change");
        assert!(report.appeared.is_empty());
    }

    #[test]
    fn label_lists_are_capped_at_five() {
        let children: Vec<serde_json::Value> = (0..8)
            .map(|i| {
                json!({"class": "android.widget.TextView", "text": format!("Item {i}"), "bounds": [0, 0, 100, 50]})
            })
            .collect();
        let before = snap("com.example.notes", json!([]));
        let after = snap("com.example.notes", serde_json::Value::Array(children));
        let report = compare(&before, &after, &book());
        assert_eq!(report.appeared.len(), 5);
    }
}
