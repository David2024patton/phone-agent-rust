//! Turning a snapshot into the short written summary
//! the model reads.
//!
//! The order of operations is the safety story:
//! masking is judged per window before anything in
//! that window is read, the surviving trees are
//! filtered, and only the filtered nodes are rendered
//! as lines. The raw tree never reaches the model. A
//! masked window renders exactly one placeholder line
//! naming only the kind of app, and none of its nodes
//! are read at all.
//!
//! Rendering: the first line names what is in front.
//! Each kept node that carries something renders as one
//! indented line: a plain role word from its class
//! name, its text or description in double quotes, and
//! state markers in brackets. A password node's own
//! text is never rendered. Lines are kept whole until
//! the next line would pass the token cap; the rest
//! are dropped and the summary says how many.

use pa_approvals::{Tier, TierBook};

use crate::config::PerceptionConfig;
use crate::filters::filter_tree;
use crate::mask::{masked_words, verdict, Mask};
use crate::tree::{Node, Snapshot, Window};

/// One finished summary and how it was made.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Summary {
    /// The summary text the model reads.
    pub text: String,
    /// Counts from making it, for diagnostics.
    pub stats: SummaryStats,
}

/// Counts from making one summary.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SummaryStats {
    /// Windows in the snapshot.
    pub windows_seen: usize,
    /// Windows masked off and never read.
    pub windows_masked: usize,
    /// Lines in the summary, not counting the closing
    /// truncation line when one is present.
    pub lines_kept: usize,
    /// Lines dropped by the token cap.
    pub lines_dropped: usize,
    /// The summary's size estimate, in tokens: chars
    /// divided by four, rounding up.
    pub tokens_estimate: u64,
}

/// How one window is masked, if it is.
enum WindowMask {
    /// The window may be read.
    Visible,
    /// The window is never read. Some(tier) when the
    /// tier book masked it, None when the host marked
    /// it masked itself.
    Masked(Option<Tier>),
}

fn window_mask(book: &TierBook, window: &Window) -> WindowMask {
    if let Mask::Masked(tier) = verdict(book, &window.package) {
        return WindowMask::Masked(Some(tier));
    }
    if window.masked {
        return WindowMask::Masked(None);
    }
    WindowMask::Visible
}

/// The one line a masked foreground window renders.
fn foreground_masked_line(mask: &WindowMask) -> String {
    match mask {
        WindowMask::Masked(Some(tier)) => {
            format!(
                "On screen: {}. Nothing about it was read.",
                masked_words(*tier)
            )
        }
        _ => "On screen: an app the host marked as private. Nothing about it was read.".to_string(),
    }
}

/// The one line a masked non-foreground window
/// renders.
fn other_masked_line(window: &Window, mask: &WindowMask) -> String {
    match mask {
        WindowMask::Masked(Some(tier)) => format!(
            "Also visible ({}): {}. Nothing about it was read.",
            window.surface,
            masked_words(*tier)
        ),
        _ => format!(
            "Also visible ({}): an app the host marked as private. Nothing about it was read.",
            window.surface
        ),
    }
}

/// The plain role word for a view class name.
fn role_word(class: &str) -> String {
    let tail = class.rsplit('.').next().unwrap_or(class);
    if tail.ends_with("ImageButton") {
        "image button".to_string()
    } else if tail.ends_with("RadioButton") {
        "radio button".to_string()
    } else if tail.ends_with("Button") {
        "button".to_string()
    } else if tail.ends_with("EditText") {
        "edit field".to_string()
    } else if tail.ends_with("TextView") {
        "text".to_string()
    } else if tail.ends_with("ImageView") {
        "image".to_string()
    } else if tail.ends_with("Switch") {
        "switch".to_string()
    } else if tail.ends_with("CheckBox") {
        "check box".to_string()
    } else if tail.ends_with("ListView") || tail.ends_with("RecyclerView") {
        "list".to_string()
    } else if tail.ends_with("TabWidget") {
        "tabs".to_string()
    } else if tail.ends_with("WebView") {
        "web page".to_string()
    } else {
        tail.to_lowercase()
    }
}

/// True when a kept node renders a line of its own.
/// Containers that only hold other nodes render no
/// line; they only add indent depth.
fn renders_a_line(node: &Node) -> bool {
    !node.text.is_empty()
        || !node.desc.is_empty()
        || node.password
        || node.clickable
        || node.long_clickable
        || node.scrollable
        || node.editable
        || node.checkable
        || node.checked
        || node.selected
        || node.focused
}

fn render_lines(node: &Node, depth: usize, out: &mut Vec<String>) {
    if renders_a_line(node) {
        let mut line = "  ".repeat(depth);
        line.push_str(&role_word(&node.class));
        if node.password {
            // A password node's own text is never
            // rendered, only the fact that it is one.
        } else if !node.text.is_empty() {
            line.push_str(&format!(" \"{}\"", node.text));
        } else if !node.desc.is_empty() {
            line.push_str(&format!(" \"{}\"", node.desc));
        }
        if node.checkable {
            line.push_str(if node.checked {
                " [checked]"
            } else {
                " [not checked]"
            });
        }
        if node.selected {
            line.push_str(" [selected]");
        }
        if node.password {
            line.push_str(" [password field]");
        }
        if !node.enabled {
            line.push_str(" [off]");
        }
        out.push(line);
    }
    for child in &node.children {
        render_lines(child, depth + 1, out);
    }
}

/// The node lines for one visible window, after
/// filtering. Empty when nothing in the window is
/// worth naming.
fn window_lines(window: &Window, config: &PerceptionConfig) -> Vec<String> {
    let Some(root) = &window.root else {
        return Vec::new();
    };
    let (tree, _stats) = filter_tree(root, config);
    let Some(tree) = tree else {
        return Vec::new();
    };
    let mut lines = Vec::new();
    render_lines(&tree, 0, &mut lines);
    lines
}

/// Summarize one snapshot under the tier book and the
/// config caps.
pub fn summarize(snapshot: &Snapshot, book: &TierBook, config: &PerceptionConfig) -> Summary {
    let mut stats = SummaryStats {
        windows_seen: snapshot.windows.len(),
        ..SummaryStats::default()
    };
    if snapshot.windows.is_empty() {
        let text = "On screen: nothing is showing.".to_string();
        stats.tokens_estimate = text.chars().count().div_ceil(4) as u64;
        return Summary { text, stats };
    }

    // The foreground window goes first: the window
    // whose package matches the foreground package, or
    // the first window when none matches.
    let foreground_idx = snapshot
        .windows
        .iter()
        .position(|w| w.package == snapshot.foreground_package)
        .unwrap_or(0);
    let mut order: Vec<usize> = vec![foreground_idx];
    order.extend((0..snapshot.windows.len()).filter(|i| *i != foreground_idx));

    let mut all_lines: Vec<String> = Vec::new();
    for (position, idx) in order.iter().enumerate() {
        let window = &snapshot.windows[*idx];
        let mask = window_mask(book, window);
        if let WindowMask::Masked(_) = mask {
            stats.windows_masked += 1;
            if position == 0 {
                all_lines.push(foreground_masked_line(&mask));
            } else {
                all_lines.push(other_masked_line(window, &mask));
            }
            continue;
        }
        let lines = window_lines(window, config);
        if position == 0 {
            let label = window
                .root
                .as_ref()
                .map(|root| root.label.as_str())
                .filter(|label| !label.is_empty())
                .unwrap_or(window.package.as_str());
            all_lines.push(format!("On screen: {label}."));
            all_lines.extend(lines);
        } else if !lines.is_empty() {
            all_lines.push(format!("Also visible ({}):", window.surface));
            all_lines.extend(lines);
        }
    }

    // Truncation: keep whole lines until the next line
    // would pass the token cap, then drop the rest and
    // say how many were left out.
    let mut kept: Vec<String> = Vec::new();
    let mut chars = 0usize;
    let mut dropped = 0usize;
    for (i, line) in all_lines.iter().enumerate() {
        let extra = line.chars().count() + usize::from(!kept.is_empty());
        let estimate = (chars + extra).div_ceil(4) as u64;
        if i == 0 || estimate <= config.summary_token_cap {
            kept.push(line.clone());
            chars += extra;
        } else {
            dropped = all_lines.len() - i;
            break;
        }
    }
    stats.lines_kept = kept.len();
    stats.lines_dropped = dropped;
    if dropped > 0 {
        kept.push(format!(
            "The rest of the screen was left out to fit the size limit ({dropped} more lines)."
        ));
    }
    let text = kept.join("\n");
    stats.tokens_estimate = text.chars().count().div_ceil(4) as u64;
    Summary { text, stats }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tree::parse_snapshot;

    fn config() -> PerceptionConfig {
        PerceptionConfig::default()
    }

    const VENMO: &str = r#"{
        "foreground_package": "com.venmo",
        "windows": [{
            "surface": "app",
            "package": "com.venmo",
            "root": {
                "class": "android.widget.FrameLayout",
                "label": "Venmo",
                "children": [
                    {"class": "android.widget.TextView", "text": "Your balance is $1,234.56"},
                    {"class": "android.widget.Button", "text": "Pay or request", "clickable": true}
                ]
            }
        }]
    }"#;

    #[test]
    fn a_floor_app_summary_is_only_the_placeholder() {
        let snap = parse_snapshot(VENMO).expect("fixture parses");
        let summary = summarize(&snap, &TierBook::new(), &config());
        assert_eq!(summary.stats.windows_seen, 1);
        assert_eq!(summary.stats.windows_masked, 1);
        assert!(
            summary
                .text
                .contains("a banking, authenticator, or crypto app"),
            "{}",
            summary.text
        );
        // None of the app's own words survive: no
        // balance, no amount, no button label, not even
        // the package.
        for leaked in ["balance", "1,234", "Pay or request", "com.venmo"] {
            assert!(
                !summary.text.contains(leaked),
                "leaked {leaked}: {}",
                summary.text
            );
        }
    }

    #[test]
    fn a_category_app_is_masked_the_same_way() {
        let snap = parse_snapshot(
            r#"{
                "foreground_package": "com.example.bankapp",
                "windows": [{
                    "surface": "app",
                    "package": "com.example.bankapp",
                    "root": {
                        "class": "android.widget.FrameLayout",
                        "children": [
                            {"class": "android.widget.TextView", "text": "Account total 9999"}
                        ]
                    }
                }]
            }"#,
        )
        .expect("fixture parses");
        let summary = summarize(&snap, &TierBook::new(), &config());
        assert_eq!(summary.stats.windows_masked, 1);
        assert!(
            summary
                .text
                .contains("an app that looks like banking, authentication, or crypto"),
            "{}",
            summary.text
        );
        assert!(!summary.text.contains("9999"), "{}", summary.text);
        assert!(!summary.text.contains("Account total"), "{}", summary.text);
    }

    #[test]
    fn a_host_marked_window_is_never_read() {
        let snap = parse_snapshot(
            r#"{
                "foreground_package": "com.spotify.music",
                "windows": [{
                    "surface": "app",
                    "package": "com.spotify.music",
                    "masked": true,
                    "root": {
                        "class": "android.widget.FrameLayout",
                        "children": [
                            {"class": "android.widget.TextView", "text": "Now playing secrets"}
                        ]
                    }
                }]
            }"#,
        )
        .expect("fixture parses");
        let summary = summarize(&snap, &TierBook::new(), &config());
        assert_eq!(summary.stats.windows_masked, 1);
        assert!(
            summary.text.contains("marked as private"),
            "{}",
            summary.text
        );
        assert!(
            !summary.text.contains("Now playing secrets"),
            "{}",
            summary.text
        );
    }

    const NOTES: &str = r#"{
        "foreground_package": "com.example.notes",
        "windows": [{
            "surface": "app",
            "package": "com.example.notes",
            "root": {
                "class": "android.widget.FrameLayout",
                "label": "Notes",
                "children": [
                    {"class": "android.widget.TextView", "text": "Shopping list"},
                    {"class": "android.widget.Button", "text": "Add item", "clickable": true},
                    {"class": "android.widget.EditText", "password": true, "editable": true, "text": "hunter2secret"},
                    {"class": "android.widget.CheckBox", "checkable": true, "checked": true, "text": "Milk"},
                    {"class": "android.widget.Switch", "checkable": true, "checked": false, "enabled": false, "text": "Sync"}
                ]
            }
        }]
    }"#;

    #[test]
    fn a_visible_screen_renders_roles_text_and_states() {
        let snap = parse_snapshot(NOTES).expect("fixture parses");
        let summary = summarize(&snap, &TierBook::new(), &config());
        assert_eq!(summary.stats.windows_masked, 0);
        assert!(
            summary.text.starts_with("On screen: Notes."),
            "{}",
            summary.text
        );
        assert!(
            summary.text.contains("text \"Shopping list\""),
            "{}",
            summary.text
        );
        assert!(
            summary.text.contains("button \"Add item\""),
            "{}",
            summary.text
        );
        assert!(
            summary.text.contains("check box \"Milk\" [checked]"),
            "{}",
            summary.text
        );
        assert!(
            summary.text.contains("switch \"Sync\" [not checked] [off]"),
            "{}",
            summary.text
        );
        assert!(summary.stats.tokens_estimate > 0);
        assert_eq!(summary.stats.lines_dropped, 0);
    }

    #[test]
    fn a_password_nodes_text_never_appears() {
        let snap = parse_snapshot(NOTES).expect("fixture parses");
        let summary = summarize(&snap, &TierBook::new(), &config());
        assert!(
            summary.text.contains("[password field]"),
            "{}",
            summary.text
        );
        assert!(!summary.text.contains("hunter2secret"), "{}", summary.text);
    }

    #[test]
    fn truncation_closes_with_the_left_out_line() {
        let mut children = String::new();
        for i in 0..30 {
            children.push_str(&format!(
                r#"{{"class": "android.widget.TextView", "text": "Line number {i} with some extra words"}},"#
            ));
        }
        children.pop();
        let json = format!(
            r#"{{"foreground_package": "com.example.notes", "windows": [{{"surface": "app", "package": "com.example.notes", "root": {{"class": "android.widget.FrameLayout", "children": [{children}]}}}}]}}"#
        );
        let snap = parse_snapshot(&json).expect("fixture parses");
        let config = PerceptionConfig {
            summary_token_cap: 40,
            ..config()
        };
        let summary = summarize(&snap, &TierBook::new(), &config);
        assert!(summary.stats.lines_dropped > 0, "{:?}", summary.stats);
        assert!(summary.stats.lines_kept > 0);
        assert!(
            summary
                .text
                .contains("The rest of the screen was left out to fit the size limit ("),
            "{}",
            summary.text
        );
        assert!(
            summary
                .text
                .contains(&format!("({} more lines).", summary.stats.lines_dropped)),
            "{}",
            summary.text
        );
    }

    #[test]
    fn other_windows_render_after_the_foreground() {
        let snap = parse_snapshot(
            r#"{
                "foreground_package": "com.example.notes",
                "windows": [
                    {"surface": "dialog", "package": "com.example.alerts", "root": {
                        "class": "android.widget.FrameLayout",
                        "children": [
                            {"class": "android.widget.Button", "text": "OK", "clickable": true}
                        ]
                    }},
                    {"surface": "app", "package": "com.example.notes", "root": {
                        "class": "android.widget.FrameLayout",
                        "label": "Notes",
                        "children": [
                            {"class": "android.widget.TextView", "text": "Body words"}
                        ]
                    }}
                ]
            }"#,
        )
        .expect("fixture parses");
        let summary = summarize(&snap, &TierBook::new(), &config());
        let on_screen = summary.text.find("On screen: Notes.").expect("first line");
        let dialog = summary
            .text
            .find("Also visible (dialog):")
            .expect("section");
        assert!(on_screen < dialog, "{}", summary.text);
        assert!(summary.text.contains("button \"OK\""), "{}", summary.text);
        assert_eq!(summary.stats.windows_seen, 2);
    }

    #[test]
    fn an_empty_snapshot_says_nothing_is_showing() {
        let snap = parse_snapshot("{}").expect("parses");
        let summary = summarize(&snap, &TierBook::new(), &config());
        assert_eq!(summary.text, "On screen: nothing is showing.");
        assert_eq!(summary.stats.windows_seen, 0);
    }
}
