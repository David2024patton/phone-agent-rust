//! The perception contract table: one entry per tool,
//! naming the tool, its plain title for the toggle
//! sheet, its class, and a one line plain description.
//! This table is the single place the family is listed;
//! every other file reads it.

/// The tool family name the registry loads this crate
/// under.
pub const TOOL_FAMILY: &str = "perception";

/// Marker that starts the capture file path inside a
/// screen_capture outcome text. The shell reads the
/// path back out after this marker to attach the image.
pub const CAPTURE_FILE_MARKER: &str = "Capture file: ";

/// One tool in the family.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
pub struct ToolSpec {
    /// The tool name the model calls.
    pub name: &'static str,
    /// Plain title shown on the toggle sheet.
    pub title: &'static str,
    /// The tool class word: phone_read or sensitive.
    pub class: &'static str,
    /// One line plain description for the toggle sheet.
    pub description: &'static str,
}

/// Every tool in the family, in toggle sheet order.
pub const TOOL_SPECS: &[ToolSpec] = &[
    ToolSpec {
        name: "current_app",
        title: "Current app",
        class: "phone_read",
        description: "Name the app in front and what kind of app it is.",
    },
    ToolSpec {
        name: "screen_summary",
        title: "Read the screen",
        class: "phone_read",
        description: "Read what is on the screen as a short written summary.",
    },
    ToolSpec {
        name: "screen_capture",
        title: "Screenshot for the model",
        class: "sensitive",
        description: "Take a screenshot so the model can look at the screen itself.",
    },
];

/// True when `name` is one of this family's tools.
pub fn is_perception_tool(name: &str) -> bool {
    spec_for(name).is_some()
}

/// The spec for `name`, or None when it is not a
/// perception tool.
pub fn spec_for(name: &str) -> Option<&'static ToolSpec> {
    TOOL_SPECS.iter().find(|spec| spec.name == name)
}

/// The class default for a toggle, used when a tool has
/// no explicit toggle entry: phone reads start on, the
/// sensitive class starts off. The shipped
/// `PerceptionConfig` default overrides the sensitive
/// entry to on, matching 01-config; see `crate::config`.
pub fn class_default_on(class: &str) -> bool {
    matches!(class, "phone_read")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn family_has_three_tools_with_unique_names() {
        assert_eq!(TOOL_FAMILY, "perception");
        assert_eq!(TOOL_SPECS.len(), 3);
        for (i, spec) in TOOL_SPECS.iter().enumerate() {
            assert!(is_perception_tool(spec.name));
            assert_eq!(spec_for(spec.name), Some(spec));
            for other in &TOOL_SPECS[i + 1..] {
                assert_ne!(spec.name, other.name);
            }
        }
        assert!(!is_perception_tool("calculate"));
        assert_eq!(spec_for("nope"), None);
    }

    #[test]
    fn specs_carry_the_planned_classes() {
        assert_eq!(spec_for("current_app").expect("spec").class, "phone_read");
        assert_eq!(
            spec_for("screen_summary").expect("spec").class,
            "phone_read"
        );
        assert_eq!(spec_for("screen_capture").expect("spec").class, "sensitive");
        assert!(class_default_on("phone_read"));
        assert!(!class_default_on("sensitive"));
    }

    #[test]
    fn capture_file_marker_is_stable() {
        assert_eq!(CAPTURE_FILE_MARKER, "Capture file: ");
    }
}
