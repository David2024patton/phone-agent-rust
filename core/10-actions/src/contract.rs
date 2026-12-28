//! The actions contract table: one entry per tool,
//! naming the tool, its plain title for the toggle
//! sheet, its class, and a one line plain description.
//! This table is the single place the family is
//! listed; every other file reads it.

/// The tool family name the registry loads this crate
/// under.
pub const TOOL_FAMILY: &str = "actions";

/// How long a tap press lasts, in milliseconds. This
/// is gesture physics, not policy: the time a finger
/// stays down for the shell to read the press as a
/// tap. It is a code constant for the same reason
/// perception's capture wait is one, and no setting
/// tunes it.
pub const TAP_DURATION_MS: u64 = 100;

/// How long a long press lasts, in milliseconds.
/// Gesture physics, not policy: long enough for the
/// shell to read the press as a hold.
pub const LONG_PRESS_DURATION_MS: u64 = 600;

/// How long a scroll stroke lasts, in milliseconds.
/// Gesture physics, not policy: a steady drag the
/// shell can follow without flinging.
pub const SCROLL_DURATION_MS: u64 = 300;

/// How long a swipe stroke lasts, in milliseconds.
/// Gesture physics, not policy: a quicker stroke
/// than a scroll, so pages turn and cards dismiss.
pub const SWIPE_DURATION_MS: u64 = 250;

/// One tool in the family.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
pub struct ToolSpec {
    /// The tool name the model calls.
    pub name: &'static str,
    /// Plain title shown on the toggle sheet.
    pub title: &'static str,
    /// The tool class word: world_acting for every
    /// tool in this family.
    pub class: &'static str,
    /// One line plain description for the toggle sheet.
    pub description: &'static str,
}

/// Every tool in the family, in toggle sheet order.
pub const TOOL_SPECS: &[ToolSpec] = &[
    ToolSpec {
        name: "tap",
        title: "Tap",
        class: "world_acting",
        description: "Tap the thing on the screen named by the target.",
    },
    ToolSpec {
        name: "long_press",
        title: "Long press",
        class: "world_acting",
        description: "Press and hold the thing on the screen named by the target.",
    },
    ToolSpec {
        name: "scroll",
        title: "Scroll",
        class: "world_acting",
        description: "Scroll the screen, or one named scrollable thing on it, in a direction.",
    },
    ToolSpec {
        name: "swipe",
        title: "Swipe",
        class: "world_acting",
        description: "Swipe across the screen in a direction, to turn a page or dismiss a card.",
    },
    ToolSpec {
        name: "type_text",
        title: "Type text",
        class: "world_acting",
        description: "Type text into a field on the screen, the named field or the focused one.",
    },
    ToolSpec {
        name: "launch_app",
        title: "Launch an app",
        class: "world_acting",
        description: "Open an app by its package name and check that it came to the front.",
    },
    ToolSpec {
        name: "system_button",
        title: "System button",
        class: "world_acting",
        description: "Press a system button: back, home, recents, or notifications.",
    },
];

/// True when `name` is one of this family's tools.
pub fn is_action_tool(name: &str) -> bool {
    spec_for(name).is_some()
}

/// The spec for `name`, or None when it is not an
/// action tool.
pub fn spec_for(name: &str) -> Option<&'static ToolSpec> {
    TOOL_SPECS.iter().find(|spec| spec.name == name)
}

/// The class default for a toggle, used when a tool
/// has no explicit toggle entry. The world_acting
/// class defaults on in this crate: app-core writes
/// every tool's toggle into the map from the named
/// settings, so this default is only a fallback, and
/// the approvals ladder, not the toggle, is the gate
/// on every action.
pub fn class_default_on(class: &str) -> bool {
    matches!(class, "world_acting")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn family_has_seven_tools_with_unique_names() {
        assert_eq!(TOOL_FAMILY, "actions");
        assert_eq!(TOOL_SPECS.len(), 7);
        for (i, spec) in TOOL_SPECS.iter().enumerate() {
            assert!(is_action_tool(spec.name));
            assert_eq!(spec_for(spec.name), Some(spec));
            for other in &TOOL_SPECS[i + 1..] {
                assert_ne!(spec.name, other.name);
            }
        }
        assert!(!is_action_tool("screen_summary"));
        assert_eq!(spec_for("nope"), None);
    }

    #[test]
    fn every_tool_is_world_acting() {
        for spec in TOOL_SPECS {
            assert_eq!(spec.class, "world_acting", "{}", spec.name);
        }
        assert!(class_default_on("world_acting"));
        assert!(!class_default_on("phone_read"));
    }

    #[test]
    fn gesture_durations_are_the_named_constants() {
        assert_eq!(TAP_DURATION_MS, 100);
        assert_eq!(LONG_PRESS_DURATION_MS, 600);
        assert_eq!(SCROLL_DURATION_MS, 300);
        assert_eq!(SWIPE_DURATION_MS, 250);
    }
}
