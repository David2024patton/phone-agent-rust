//! The wire model of the host screen snapshot.
//!
//! The host (the accessibility service in the shell)
//! hands over one snapshot as a JSON string: the
//! foreground package and one entry per window, each
//! window carrying a tree of nodes. This file is only
//! the shape and the parse. Filtering, masking, and
//! summarizing live in their own files, and the raw
//! tree never reaches the model.

use serde::{Deserialize, Serialize};

fn default_true() -> bool {
    true
}

/// One snapshot of the screen, as the host reports it.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Snapshot {
    /// The package of the app in front.
    #[serde(default)]
    pub foreground_package: String,
    /// The windows on screen, in host order.
    #[serde(default)]
    pub windows: Vec<Window>,
}

/// One window in a snapshot.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Window {
    /// The surface word the host names this window by
    /// ("app", "dialog", "keyboard", and so on).
    #[serde(default)]
    pub surface: String,
    /// The package that owns this window.
    #[serde(default)]
    pub package: String,
    /// True when the host already knows this window is
    /// private and marked it masked itself. A masked
    /// window is never read, whatever the tier book
    /// says about its package.
    #[serde(default)]
    pub masked: bool,
    /// The root of the window's node tree, when the
    /// host could read one.
    #[serde(default)]
    pub root: Option<Node>,
}

/// One node in a window's tree.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Node {
    /// The Android view class name, full or short.
    #[serde(default)]
    pub class: String,
    /// The node's own text, when it carries any.
    #[serde(default)]
    pub text: String,
    /// The node's content description, when it carries
    /// one.
    #[serde(default)]
    pub desc: String,
    /// The app label the host may carry on a window
    /// root. Only read on roots; empty elsewhere.
    #[serde(default)]
    pub label: String,
    /// The node's screen bounds: left, top, right,
    /// bottom.
    #[serde(default)]
    pub bounds: [i32; 4],
    /// Whether the node is visible on screen.
    #[serde(default = "default_true")]
    pub visible: bool,
    /// Whether the node can be clicked.
    #[serde(default)]
    pub clickable: bool,
    /// Whether the node can be long clicked.
    #[serde(default)]
    pub long_clickable: bool,
    /// Whether the node can scroll.
    #[serde(default)]
    pub scrollable: bool,
    /// Whether the node accepts text input.
    #[serde(default)]
    pub editable: bool,
    /// Whether the node is a password field. A password
    /// node's own text is never rendered anywhere.
    #[serde(default)]
    pub password: bool,
    /// Whether the node can hold a checked state.
    #[serde(default)]
    pub checkable: bool,
    /// Whether the node is currently checked.
    #[serde(default)]
    pub checked: bool,
    /// Whether the node is currently selected.
    #[serde(default)]
    pub selected: bool,
    /// Whether the node currently holds focus.
    #[serde(default)]
    pub focused: bool,
    /// Whether the node is enabled.
    #[serde(default = "default_true")]
    pub enabled: bool,
    /// The node's children, in screen order.
    #[serde(default)]
    pub children: Vec<Node>,
}

impl Default for Node {
    fn default() -> Self {
        Self {
            class: String::new(),
            text: String::new(),
            desc: String::new(),
            label: String::new(),
            bounds: [0, 0, 0, 0],
            visible: true,
            clickable: false,
            long_clickable: false,
            scrollable: false,
            editable: false,
            password: false,
            checkable: false,
            checked: false,
            selected: false,
            focused: false,
            enabled: true,
            children: Vec::new(),
        }
    }
}

/// Parse one snapshot JSON string. The error is plain
/// words a person can act on; the raw JSON is never
/// echoed back.
pub fn parse_snapshot(json: &str) -> Result<Snapshot, String> {
    serde_json::from_str(json).map_err(|err| {
        format!("The screen snapshot could not be read, so nothing on the screen was used. The reader said: {err}")
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_a_full_snapshot() {
        let snap = parse_snapshot(
            r#"{
                "foreground_package": "com.example.notes",
                "windows": [{
                    "surface": "app",
                    "package": "com.example.notes",
                    "root": {
                        "class": "android.widget.FrameLayout",
                        "label": "Notes",
                        "children": [
                            {"class": "android.widget.TextView", "text": "Hello"},
                            {"class": "android.widget.EditText", "password": true, "text": "secret"}
                        ]
                    }
                }]
            }"#,
        )
        .expect("parses");
        assert_eq!(snap.foreground_package, "com.example.notes");
        assert_eq!(snap.windows.len(), 1);
        let window = &snap.windows[0];
        assert_eq!(window.surface, "app");
        assert!(!window.masked);
        let root = window.root.as_ref().expect("root");
        assert_eq!(root.label, "Notes");
        assert!(root.visible);
        assert!(root.enabled);
        assert_eq!(root.bounds, [0, 0, 0, 0]);
        assert_eq!(root.children.len(), 2);
        assert!(root.children[1].password);
        assert!(!root.children[0].clickable);
    }

    #[test]
    fn missing_fields_take_the_wire_defaults() {
        let snap = parse_snapshot("{}").expect("empty object parses");
        assert_eq!(snap.foreground_package, "");
        assert!(snap.windows.is_empty());
        let snap = parse_snapshot(r#"{"windows": [{"root": {}}]}"#).expect("parses");
        let window = &snap.windows[0];
        assert_eq!(window.surface, "");
        assert!(!window.masked);
        let root = window.root.as_ref().expect("root");
        assert!(root.visible, "visible defaults to true");
        assert!(root.enabled, "enabled defaults to true");
        assert_eq!(root.text, "");
        assert!(root.children.is_empty());
    }

    #[test]
    fn bad_json_is_a_plain_error_with_no_json_echo() {
        let err = parse_snapshot("{not json at all").expect_err("must fail");
        assert!(err.contains("could not be read"), "{err}");
        assert!(!err.contains("not json at all"), "{err}");
    }
}
