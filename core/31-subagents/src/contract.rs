//! The subagent tools contract table: one entry per
//! tool, naming the tool, its plain title for the toggle
//! sheet, its class, and a one line plain description.
//! This table is the single place the family is listed;
//! every other file reads it. The class words match the
//! agent loop's tool classes one for one, so the
//! approvals ladder sorts these tools exactly like the
//! other families.
//!
//! All four tools are read-only at the parent level,
//! exactly the original's shape: spawning a delegate is
//! read-only, and the tools inside the child carry their
//! own classes and gates (see child.rs). The control
//! tools only read or stop this run's own delegates.

/// The tool family name the registry loads this crate under.
pub const TOOL_FAMILY: &str = "subagents";

/// One tool in the family.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
pub struct ToolSpec {
    /// The tool name the model calls.
    pub name: &'static str,
    /// Plain title shown on the toggle sheet.
    pub title: &'static str,
    /// The tool class word: read_only for all four.
    pub class: &'static str,
    /// One line plain description for the toggle sheet.
    pub description: &'static str,
}

/// Every tool in the family, in toggle sheet order.
pub const TOOL_SPECS: &[ToolSpec] = &[
    ToolSpec {
        name: "task",
        title: "Delegate a task",
        class: "read_only",
        description: "Run a subagent with its own context and return only its final answer.",
    },
    ToolSpec {
        name: "subagent_status",
        title: "Subagent status",
        class: "read_only",
        description:
            "Check this run's subagents: names, task ids, status, latest activity, answers.",
    },
    ToolSpec {
        name: "subagent_wait",
        title: "Wait for a subagent",
        class: "read_only",
        description: "Wait a few seconds for one of this run's subagents and report its state.",
    },
    ToolSpec {
        name: "subagent_stop",
        title: "Stop a subagent",
        class: "read_only",
        description: "Stop one of this run's subagents without stopping the main agent.",
    },
];

/// The class default for a toggle: the safe read classes start
/// on, the world acting and sensitive classes start off. This
/// is the established tool defaults pattern every family uses.
pub fn class_default_on(class: &str) -> bool {
    matches!(
        class,
        "read_only" | "network_read" | "draft_intent" | "phone_read"
    )
}

/// True when `name` is one of this family's tools.
pub fn is_subagent_tool(name: &str) -> bool {
    spec_for(name).is_some()
}

/// The spec for `name`, or None when it is not a subagent tool.
pub fn spec_for(name: &str) -> Option<&'static ToolSpec> {
    TOOL_SPECS.iter().find(|spec| spec.name == name)
}

/// Tool names a child agent never receives, whatever the
/// parent holds: the subagent tools themselves (no
/// recursion), the question tool (a child cannot ask the
/// user questions), and the memory write tool the
/// original also excludes. The original's filter, kept.
pub const CHILD_EXCLUDED_TOOLS: &[&str] = &[
    "task",
    "subagent_status",
    "subagent_wait",
    "subagent_stop",
    "ask_user",
    "remember",
];

/// True when a child agent may be offered the named tool.
pub fn child_may_use(name: &str) -> bool {
    !CHILD_EXCLUDED_TOOLS.contains(&name)
}

/// The class words a child may use in its default
/// read-only shape. A tool whose class is outside this
/// set needs the action tools switch for the call.
pub const CHILD_READ_ONLY_CLASSES: &[&str] =
    &["read_only", "network_read", "draft_intent", "phone_read"];

/// True when the class word is one a read-only child may use.
pub fn class_is_child_read_only(word: &str) -> bool {
    CHILD_READ_ONLY_CLASSES.contains(&word)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn family_has_four_tools_with_unique_names() {
        assert_eq!(TOOL_FAMILY, "subagents");
        assert_eq!(TOOL_SPECS.len(), 4);
        for (i, spec) in TOOL_SPECS.iter().enumerate() {
            assert!(is_subagent_tool(spec.name));
            assert_eq!(spec_for(spec.name), Some(spec));
            assert_eq!(spec.class, "read_only");
            for other in &TOOL_SPECS[i + 1..] {
                assert_ne!(spec.name, other.name);
            }
        }
        assert!(!is_subagent_tool("calculate"));
        assert_eq!(spec_for("nope"), None);
    }

    #[test]
    fn child_exclusions_match_the_original_filter() {
        assert!(!child_may_use("task"));
        assert!(!child_may_use("subagent_status"));
        assert!(!child_may_use("ask_user"));
        assert!(!child_may_use("remember"));
        assert!(child_may_use("read_file"));
        assert!(class_is_child_read_only("read_only"));
        assert!(class_is_child_read_only("network_read"));
        assert!(!class_is_child_read_only("world_acting"));
        assert!(!class_is_child_read_only("sensitive"));
    }
}
