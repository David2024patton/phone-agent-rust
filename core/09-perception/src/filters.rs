//! Pruning one window tree down to the nodes worth
//! naming in a summary.
//!
//! The rules, in order:
//! - Invisible subtrees are dropped whole.
//! - A node past the depth cap is dropped whole.
//! - A node that carries nothing is dropped: no text,
//!   no description, not interactive, no state worth
//!   naming, and no kept children. Because children
//!   are judged first, a node whose subtree holds a
//!   password node or any text keeps its ancestors:
//!   they survive as the path to that content.
//! - A content-less container with exactly one kept
//!   child collapses into that child.
//! - The node cap is enforced last, in screen order:
//!   once the kept count reaches the cap, the rest of
//!   the tree is cut.

use crate::config::PerceptionConfig;
use crate::tree::Node;

/// What one filter pass did, for diagnostics.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct FilterStats {
    /// Nodes in the tree as handed over.
    pub seen: usize,
    /// Nodes in the tree that came back.
    pub kept: usize,
    /// Nodes removed for any reason.
    pub dropped: usize,
    /// Content-less single-child containers collapsed
    /// into their child.
    pub collapsed: usize,
}

/// True when the node itself is interactive: the person
/// could act on it.
fn is_interactive(node: &Node) -> bool {
    node.clickable || node.long_clickable || node.scrollable || node.editable || node.checkable
}

/// True when the node carries a state worth naming in
/// the summary even with no text of its own.
fn has_state(node: &Node) -> bool {
    node.checked || node.selected || node.focused
}

/// True when the node carries anything of its own:
/// text, a description, interactivity, a named state,
/// or a password field (whose presence is named, never
/// its text).
fn carries_something(node: &Node) -> bool {
    !node.text.is_empty()
        || !node.desc.is_empty()
        || node.password
        || is_interactive(node)
        || has_state(node)
}

fn count_nodes(node: &Node) -> usize {
    1 + node.children.iter().map(count_nodes).sum::<usize>()
}

/// Pass one: drop invisible and over-depth subtrees,
/// drop empty nodes, collapse empty single-child
/// containers. Returns the pruned tree, or None when
/// nothing in it is worth keeping.
fn prune(
    node: &Node,
    depth: u32,
    config: &PerceptionConfig,
    collapsed: &mut usize,
) -> Option<Node> {
    if !node.visible {
        return None;
    }
    if depth > config.max_depth {
        return None;
    }
    let children: Vec<Node> = node
        .children
        .iter()
        .filter_map(|child| prune(child, depth + 1, config, collapsed))
        .collect();
    if !carries_something(node) && children.is_empty() {
        return None;
    }
    let mut node = Node {
        children,
        ..node.clone()
    };
    // Collapse: a container carrying nothing of its own
    // with exactly one kept child is just wrapping that
    // child, so the child takes its place.
    while !carries_something(&node) && node.children.len() == 1 {
        node = node.children.into_iter().next().expect("one child");
        *collapsed += 1;
    }
    Some(node)
}

/// Pass two: enforce the node cap in screen order
/// (pre-order). Returns None once the budget is spent.
fn cap(node: Node, budget: &mut u32) -> Option<Node> {
    if *budget == 0 {
        return None;
    }
    *budget -= 1;
    let children: Vec<Node> = node
        .children
        .into_iter()
        .filter_map(|child| cap(child, budget))
        .collect();
    Some(Node { children, ..node })
}

/// Filter one window tree under the config caps.
pub fn filter_tree(root: &Node, config: &PerceptionConfig) -> (Option<Node>, FilterStats) {
    let seen = count_nodes(root);
    let mut collapsed = 0;
    let pruned = prune(root, 0, config, &mut collapsed);
    let capped = pruned.and_then(|tree| {
        let mut budget = config.max_nodes;
        cap(tree, &mut budget)
    });
    let kept = capped.as_ref().map(count_nodes).unwrap_or(0);
    let stats = FilterStats {
        seen,
        kept,
        dropped: seen - kept,
        collapsed,
    };
    (capped, stats)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tree::parse_snapshot;

    fn config() -> PerceptionConfig {
        PerceptionConfig::default()
    }

    fn root_of(json: &str) -> Node {
        let snap = parse_snapshot(json).expect("fixture parses");
        snap.windows[0].root.clone().expect("fixture root")
    }

    #[test]
    fn invisible_subtrees_are_dropped() {
        let root = root_of(
            r#"{"windows": [{"root": {
                "class": "FrameLayout",
                "children": [
                    {"class": "TextView", "text": "Shown"},
                    {"class": "LinearLayout", "visible": false, "children": [
                        {"class": "TextView", "text": "Hidden"}
                    ]}
                ]
            }}]}"#,
        );
        let (tree, stats) = filter_tree(&root, &config());
        let tree = tree.expect("something kept");
        assert_eq!(stats.seen, 4);
        assert_eq!(stats.kept, 1);
        assert_eq!(tree.text, "Shown");
    }

    #[test]
    fn empty_nodes_are_dropped_and_chains_collapse() {
        let root = root_of(
            r#"{"windows": [{"root": {
                "class": "FrameLayout",
                "children": [
                    {"class": "LinearLayout", "children": [
                        {"class": "TextView", "text": "Deep words"}
                    ]},
                    {"class": "View"}
                ]
            }}]}"#,
        );
        let (tree, stats) = filter_tree(&root, &config());
        let tree = tree.expect("something kept");
        // FrameLayout and LinearLayout both wrapped the
        // one text node and nothing else, so both
        // collapse away; the bare View carried nothing.
        assert_eq!(tree.text, "Deep words");
        assert_eq!(stats.collapsed, 2);
        assert_eq!(stats.kept, 1);
        assert_eq!(stats.dropped, 3);
    }

    #[test]
    fn a_password_node_keeps_its_ancestors() {
        let root = root_of(
            r#"{"windows": [{"root": {
                "class": "FrameLayout",
                "children": [
                    {"class": "LinearLayout", "children": [
                        {"class": "EditText", "password": true, "editable": true}
                    ]}
                ]
            }}]}"#,
        );
        let (tree, stats) = filter_tree(&root, &config());
        let tree = tree.expect("the password path is kept");
        assert!(stats.kept >= 1);
        // The containers collapse, leaving the field.
        assert!(tree.password, "kept node is the password field");
    }

    #[test]
    fn depth_cap_cuts_deep_trees() {
        let root = root_of(
            r#"{"windows": [{"root": {
                "class": "FrameLayout", "clickable": true,
                "children": [
                    {"class": "LinearLayout", "clickable": true, "children": [
                        {"class": "TextView", "text": "Too deep"}
                    ]}
                ]
            }}]}"#,
        );
        let config = PerceptionConfig {
            max_depth: 1,
            ..config()
        };
        let (tree, stats) = filter_tree(&root, &config);
        let tree = tree.expect("the shallow part is kept");
        assert_eq!(stats.kept, 2);
        assert!(tree.children[0].children.is_empty());
    }

    #[test]
    fn node_cap_cuts_in_screen_order() {
        let root = root_of(
            r#"{"windows": [{"root": {
                "class": "LinearLayout", "clickable": true,
                "children": [
                    {"class": "TextView", "text": "One"},
                    {"class": "TextView", "text": "Two"},
                    {"class": "TextView", "text": "Three"}
                ]
            }}]}"#,
        );
        let config = PerceptionConfig {
            max_nodes: 2,
            ..config()
        };
        let (tree, stats) = filter_tree(&root, &config);
        let tree = tree.expect("something kept");
        assert_eq!(stats.kept, 2);
        assert_eq!(tree.children.len(), 1);
        assert_eq!(tree.children[0].text, "One");
    }

    #[test]
    fn a_tree_of_nothing_filters_to_none() {
        let root = root_of(r#"{"windows": [{"root": {"class": "FrameLayout"}}]}"#);
        let (tree, stats) = filter_tree(&root, &config());
        assert!(tree.is_none());
        assert_eq!(stats.kept, 0);
        assert_eq!(stats.dropped, 1);
    }
}
