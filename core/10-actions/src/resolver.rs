//! The target resolver: turning the model's words
//! for a thing on the screen into one node, freshly
//! read from the snapshot taken inside this call.
//!
//! Mirrors ClosePaw's TargetResolver. A target is
//! never carried between calls: the screen moves,
//! so every executor resolves against the snapshot
//! it just took, and a target that cannot be found
//! or cannot be told apart from its twins is
//! reported, never guessed at.
//!
//! Masking comes before matching, the same rule as
//! perception: a window the host marked masked, or
//! whose package the tier book masks, is skipped
//! whole, and a password node never matches.

use pa_approvals::TierBook;
use pa_perception::{mask, Mask, Node, Snapshot, Window};

use crate::host::NodeHint;

/// What the caller wants to do with the target,
/// which decides which node flag earns a bonus, and
/// for Edit which flag is required outright.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Affordance {
    /// The node should be clickable.
    Click,
    /// The node should be long clickable.
    LongClick,
    /// The node should be scrollable.
    Scroll,
    /// The node must be editable.
    Edit,
}

impl Affordance {
    /// Whether one node carries this affordance's
    /// flag.
    fn carried_by(self, node: &Node) -> bool {
        match self {
            Affordance::Click => node.clickable,
            Affordance::LongClick => node.long_clickable,
            Affordance::Scroll => node.scrollable,
            Affordance::Edit => node.editable,
        }
    }
}

/// One resolved target: everything an executor
/// needs to act on the node.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Target {
    /// The package that owns the window.
    pub package: String,
    /// The surface word of the window.
    pub surface: String,
    /// The node's screen bounds: left, top, right,
    /// bottom.
    pub bounds: [i32; 4],
    /// The center of the bounds: where a press
    /// lands.
    pub center: (i32, i32),
    /// The node's own text, when it carries any.
    pub text: String,
    /// The node's content description, when it
    /// carries one.
    pub desc: String,
    /// The plain node copy handed back to the host.
    pub hint: NodeHint,
}

impl Target {
    /// The words a person would call this target:
    /// its text, else its description, else a plain
    /// fallback.
    pub fn label(&self) -> String {
        if !self.text.is_empty() {
            self.text.clone()
        } else if !self.desc.is_empty() {
            self.desc.clone()
        } else {
            "the target".to_string()
        }
    }

    /// The area of the bounds, for tie breaking.
    fn area(&self) -> i64 {
        let width = i64::from(self.bounds[2]) - i64::from(self.bounds[0]);
        let height = i64::from(self.bounds[3]) - i64::from(self.bounds[1]);
        width.max(0) * height.max(0)
    }
}

/// How a resolution ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Resolution {
    /// Exactly one best target.
    Found(Target),
    /// Nothing on the screen matches.
    Missing,
    /// The best score is shared by this many nodes
    /// with distinct bounds, so there is no honest
    /// way to pick one.
    Ambiguous(usize),
}

/// Whether one window may be read at all: not
/// host-masked, has a root, and its package is not
/// masked by the tier book. The resolver and the
/// change detector share this rule.
pub fn window_readable(book: &TierBook, window: &Window) -> bool {
    if window.masked || window.root.is_none() {
        return false;
    }
    !matches!(mask::verdict(book, &window.package), Mask::Masked(_))
}

/// How well one node's words match the query:
/// exact equality scores 3, starts-with 2, contains
/// 1, no match 0. Both sides are trimmed and
/// compared case-insensitively. The node's text and
/// its description are each tried; the better score
/// wins.
fn match_score(node: &Node, query: &str) -> u32 {
    let query = query.trim().to_lowercase();
    if query.is_empty() {
        return 0;
    }
    let mut best = 0;
    for words in [&node.text, &node.desc] {
        let words = words.trim().to_lowercase();
        if words.is_empty() {
            continue;
        }
        let score = if words == query {
            3
        } else if words.starts_with(&query) {
            2
        } else if words.contains(&query) {
            1
        } else {
            0
        };
        best = best.max(score);
    }
    best
}

/// Walk one node tree, calling `visit` on every
/// visible node in screen order.
fn walk(node: &Node, visit: &mut impl FnMut(&Node)) {
    if node.visible {
        visit(node);
    }
    for child in &node.children {
        walk(child, visit);
    }
}

/// Build a target from a node in a window.
fn target_of(window: &Window, node: &Node) -> Target {
    Target {
        package: window.package.clone(),
        surface: window.surface.clone(),
        bounds: node.bounds,
        center: (
            (node.bounds[0] + node.bounds[2]) / 2,
            (node.bounds[1] + node.bounds[3]) / 2,
        ),
        text: node.text.clone(),
        desc: node.desc.clone(),
        hint: NodeHint {
            package: window.package.clone(),
            bounds: node.bounds,
            text: node.text.clone(),
            desc: node.desc.clone(),
        },
    }
}

/// Resolve one target by its words and the
/// affordance the caller needs.
pub fn resolve(
    snapshot: &Snapshot,
    book: &TierBook,
    query: &str,
    affordance: Affordance,
) -> Resolution {
    let mut scored: Vec<(u32, Target)> = Vec::new();
    for window in &snapshot.windows {
        if !window_readable(book, window) {
            continue;
        }
        let root = window.root.as_ref().expect("readable window has a root");
        walk(root, &mut |node| {
            if node.password {
                return;
            }
            if affordance == Affordance::Edit && !node.editable {
                return;
            }
            let base = match_score(node, query);
            if base == 0 {
                return;
            }
            let bonus = u32::from(affordance.carried_by(node));
            scored.push((base + bonus, target_of(window, node)));
        });
    }
    if scored.is_empty() {
        return Resolution::Missing;
    }
    let best = scored.iter().map(|(score, _)| *score).max().unwrap_or(0);
    let mut winners: Vec<&Target> = scored
        .iter()
        .filter(|(score, _)| *score == best)
        .map(|(_, target)| target)
        .collect();
    let distinct_bounds: Vec<[i32; 4]> = {
        let mut bounds: Vec<[i32; 4]> = winners.iter().map(|target| target.bounds).collect();
        bounds.sort_unstable();
        bounds.dedup();
        bounds
    };
    if distinct_bounds.len() > 1 {
        return Resolution::Ambiguous(winners.len());
    }
    // One bounds among the winners: the larger area
    // wins, then walk order, which the stable sort
    // keeps.
    winners.sort_by_key(|target| std::cmp::Reverse(target.area()));
    Resolution::Found(winners[0].clone())
}

/// The foreground window of a snapshot: the first
/// window owned by the foreground package, else the
/// first window, else None.
pub fn foreground_window(snapshot: &Snapshot) -> Option<&Window> {
    snapshot
        .windows
        .iter()
        .find(|window| window.package == snapshot.foreground_package)
        .or_else(|| snapshot.windows.first())
}

/// The largest scrollable node in the foreground
/// window, for a scroll with no named target.
pub fn largest_scrollable(snapshot: &Snapshot, book: &TierBook) -> Option<Target> {
    let window = foreground_window(snapshot)?;
    if !window_readable(book, window) {
        return None;
    }
    let root = window.root.as_ref()?;
    let mut best: Option<Target> = None;
    walk(root, &mut |node| {
        if !node.scrollable {
            return;
        }
        let candidate = target_of(window, node);
        let wins = match &best {
            None => true,
            Some(current) => candidate.area() > current.area(),
        };
        if wins {
            best = Some(candidate);
        }
    });
    best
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

    fn snap_of(children: serde_json::Value) -> Snapshot {
        parse_snapshot(&snapshot_json("com.example.notes", "Notes", children))
            .expect("snapshot parses")
    }

    #[test]
    fn exact_match_beats_a_contains_match() {
        let snap = snap_of(json!([
            {"class": "android.widget.TextView", "text": "Open settings now", "clickable": true, "bounds": [0, 0, 200, 50]},
            {"class": "android.widget.TextView", "text": "Settings", "bounds": [0, 60, 200, 110]}
        ]));
        // The exact node carries no clickable flag and
        // still wins: exact 3 beats contains 1 plus
        // the affordance bonus 1.
        match resolve(&snap, &book(), "settings", Affordance::Click) {
            Resolution::Found(target) => {
                assert_eq!(target.text, "Settings");
                assert_eq!(target.bounds, [0, 60, 200, 110]);
                assert_eq!(target.center, (100, 85));
                assert_eq!(target.package, "com.example.notes");
            }
            other => panic!("expected Found, got {other:?}"),
        }
    }

    #[test]
    fn matching_is_case_insensitive_and_uses_desc() {
        let snap = snap_of(json!([
            {"class": "android.widget.ImageButton", "desc": "Add note", "clickable": true, "bounds": [0, 0, 80, 80]}
        ]));
        match resolve(&snap, &book(), "ADD NOTE", Affordance::Click) {
            Resolution::Found(target) => assert_eq!(target.desc, "Add note"),
            other => panic!("expected Found, got {other:?}"),
        }
    }

    #[test]
    fn edit_requires_an_editable_node() {
        let snap = snap_of(json!([
            {"class": "android.widget.TextView", "text": "Title", "bounds": [0, 0, 200, 50]},
            {"class": "android.widget.EditText", "text": "Title", "editable": true, "bounds": [0, 60, 200, 110]}
        ]));
        match resolve(&snap, &book(), "Title", Affordance::Edit) {
            Resolution::Found(target) => assert_eq!(target.bounds, [0, 60, 200, 110]),
            other => panic!("expected Found, got {other:?}"),
        }
        // With no editable node at all, the same words
        // are Missing for Edit, not a match on the
        // read-only label.
        let snap = snap_of(json!([
            {"class": "android.widget.TextView", "text": "Title", "bounds": [0, 0, 200, 50]}
        ]));
        assert_eq!(
            resolve(&snap, &book(), "Title", Affordance::Edit),
            Resolution::Missing
        );
    }

    #[test]
    fn shared_best_score_with_distinct_bounds_is_ambiguous() {
        let snap = snap_of(json!([
            {"class": "android.widget.TextView", "text": "Delete", "clickable": true, "bounds": [0, 0, 100, 50]},
            {"class": "android.widget.TextView", "text": "Delete", "clickable": true, "bounds": [0, 60, 100, 110]}
        ]));
        assert_eq!(
            resolve(&snap, &book(), "Delete", Affordance::Click),
            Resolution::Ambiguous(2)
        );
    }

    #[test]
    fn masked_windows_are_skipped() {
        // Host-marked masked window.
        let raw = r#"{
            "foreground_package": "com.example.notes",
            "windows": [
                {"surface": "app", "package": "com.example.notes", "masked": true,
                 "root": {"class": "android.widget.FrameLayout", "children": [
                     {"class": "android.widget.TextView", "text": "Secret", "clickable": true, "bounds": [0, 0, 100, 50]}
                 ]}},
                {"surface": "app", "package": "com.example.notes",
                 "root": {"class": "android.widget.FrameLayout", "children": []}}
            ]
        }"#;
        let snap = parse_snapshot(raw).expect("parses");
        assert_eq!(
            resolve(&snap, &book(), "Secret", Affordance::Click),
            Resolution::Missing
        );
        // Tier-book masked window: a floor package.
        let raw = snapshot_json(
            "com.venmo",
            "Venmo",
            json!([
                {"class": "android.widget.TextView", "text": "Send", "clickable": true, "bounds": [0, 0, 100, 50]}
            ]),
        );
        let snap = parse_snapshot(&raw).expect("parses");
        assert_eq!(
            resolve(&snap, &book(), "Send", Affordance::Click),
            Resolution::Missing
        );
    }

    #[test]
    fn password_nodes_never_match() {
        let snap = snap_of(json!([
            {"class": "android.widget.EditText", "text": "hunter2", "password": true, "editable": true, "bounds": [0, 0, 200, 50]}
        ]));
        assert_eq!(
            resolve(&snap, &book(), "hunter2", Affordance::Edit),
            Resolution::Missing
        );
    }

    #[test]
    fn invisible_nodes_do_not_match() {
        let snap = snap_of(json!([
            {"class": "android.widget.TextView", "text": "Hidden", "visible": false, "clickable": true, "bounds": [0, 0, 100, 50]}
        ]));
        assert_eq!(
            resolve(&snap, &book(), "Hidden", Affordance::Click),
            Resolution::Missing
        );
    }

    #[test]
    fn largest_scrollable_picks_the_biggest_in_the_foreground() {
        let snap = snap_of(json!([
            {"class": "android.widget.ScrollView", "scrollable": true, "bounds": [0, 0, 100, 100]},
            {"class": "android.widget.ScrollView", "scrollable": true, "bounds": [0, 0, 1080, 2000]}
        ]));
        let target = largest_scrollable(&snap, &book()).expect("a scrollable target");
        assert_eq!(target.bounds, [0, 0, 1080, 2000]);
        let snap = snap_of(json!([
            {"class": "android.widget.TextView", "text": "Still", "bounds": [0, 0, 100, 50]}
        ]));
        assert!(largest_scrollable(&snap, &book()).is_none());
    }
}
