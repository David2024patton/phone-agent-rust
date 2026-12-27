//! The settings tools contract table: one entry per tool,
//! naming the tool, its plain title for the toggle sheet,
//! its class, and a one line plain description. This table
//! is the single place the family is listed; every other
//! file reads it. The class words match the agent loop's
//! tool classes one for one, so the approvals ladder sorts
//! these tools exactly like the other families.

/// The tool family name the registry loads this crate under.
pub const TOOL_FAMILY: &str = "settings_tools";

/// One tool in the family.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
pub struct ToolSpec {
    /// The tool name the model calls.
    pub name: &'static str,
    /// Plain title shown on the toggle sheet.
    pub title: &'static str,
    /// The tool class word: read_only or world_acting.
    pub class: &'static str,
    /// One line plain description for the toggle sheet.
    pub description: &'static str,
}

/// Every tool in the family, in toggle sheet order.
pub const TOOL_SPECS: &[ToolSpec] = &[
    ToolSpec {
        name: "app_settings_find",
        title: "Find a setting",
        class: "read_only",
        description: "Look up app settings by plain words: key, type, and current value.",
    },
    ToolSpec {
        name: "app_settings_change",
        title: "Change a setting",
        class: "world_acting",
        description: "Change a keyed app setting by key, with the approvals ladder deciding.",
    },
];

/// True when `name` is one of this family's tools.
pub fn is_settings_tool(name: &str) -> bool {
    spec_for(name).is_some()
}

/// The spec for `name`, or None when it is not a settings tool.
pub fn spec_for(name: &str) -> Option<&'static ToolSpec> {
    TOOL_SPECS.iter().find(|spec| spec.name == name)
}

/// The class default for a toggle: the safe read classes start
/// on, the world acting and sensitive classes start off. This
/// is the established tool defaults pattern every family uses.
pub fn class_default_on(class: &str) -> bool {
    matches!(
        class,
        "read_only" | "network_read" | "draft_intent" | "phone_read"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn family_has_two_tools_with_unique_names() {
        assert_eq!(TOOL_FAMILY, "settings_tools");
        assert_eq!(TOOL_SPECS.len(), 2);
        for (i, spec) in TOOL_SPECS.iter().enumerate() {
            assert!(is_settings_tool(spec.name));
            assert_eq!(spec_for(spec.name), Some(spec));
            for other in &TOOL_SPECS[i + 1..] {
                assert_ne!(spec.name, other.name);
            }
        }
        assert!(!is_settings_tool("calculate"));
        assert_eq!(spec_for("nope"), None);
    }

    #[test]
    fn class_defaults_match_the_established_pattern() {
        assert!(class_default_on("read_only"));
        assert!(!class_default_on("world_acting"));
        assert!(!class_default_on("sensitive"));
        let find = spec_for("app_settings_find").unwrap();
        let change = spec_for("app_settings_change").unwrap();
        assert_eq!(find.class, "read_only");
        assert_eq!(change.class, "world_acting");
    }
}
