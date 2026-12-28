//! The chat tools contract table: one entry per tool, naming
//! the tool, its plain title for the toggle sheet, its class,
//! and a one line plain description. This table is the single
//! place the family is listed; every other file reads it.

/// The tool family name the registry loads this crate under.
pub const TOOL_FAMILY: &str = "chat_tools";

/// One tool in the family.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
pub struct ToolSpec {
    /// The tool name the model calls.
    pub name: &'static str,
    /// Plain title shown on the toggle sheet.
    pub title: &'static str,
    /// The tool class word: read_only, network_read,
    /// draft_intent, phone_read, world_acting, or sensitive.
    pub class: &'static str,
    /// One line plain description for the toggle sheet.
    pub description: &'static str,
}

/// Every tool in the family, in toggle sheet order.
pub const TOOL_SPECS: &[ToolSpec] = &[
    ToolSpec {
        name: "calculate",
        title: "Calculator",
        class: "read_only",
        description: "Work out an arithmetic expression.",
    },
    ToolSpec {
        name: "datetime",
        title: "Date and time math",
        class: "read_only",
        description: "Add, compare, and name dates and times.",
    },
    ToolSpec {
        name: "render_html",
        title: "Show web content safely",
        class: "read_only",
        description: "Clean a block of HTML so it is safe to show.",
    },
    ToolSpec {
        name: "read_url",
        title: "Read a web page",
        class: "network_read",
        description: "Fetch a public web page and return its text.",
    },
    ToolSpec {
        name: "web_search",
        title: "Search the web",
        class: "network_read",
        description: "Search the web and return the top results.",
    },
    ToolSpec {
        name: "draft_email",
        title: "Draft an email",
        class: "draft_intent",
        description: "Open a drafted email in the mail app, unsent.",
    },
    ToolSpec {
        name: "draft_sms",
        title: "Draft a text message",
        class: "draft_intent",
        description: "Open a drafted text message, unsent.",
    },
    ToolSpec {
        name: "get_time",
        title: "Current time",
        class: "phone_read",
        description: "Read the phone clock.",
    },
    ToolSpec {
        name: "set_alarm",
        title: "Set an alarm",
        class: "world_acting",
        description: "Set an alarm on the phone clock.",
    },
    ToolSpec {
        name: "set_reminder",
        title: "Set a reminder",
        class: "world_acting",
        description: "Add a reminder to the calendar.",
    },
    ToolSpec {
        name: "open_app",
        title: "Open an app or link",
        class: "world_acting",
        description: "Open a web link or an app on the phone.",
    },
    ToolSpec {
        name: "get_location",
        title: "Approximate location",
        class: "sensitive",
        description: "Read the phone approximate location.",
    },
];

/// True when `name` is one of this family's tools.
pub fn is_chat_tool(name: &str) -> bool {
    spec_for(name).is_some()
}

/// The spec for `name`, or None when it is not a chat tool.
pub fn spec_for(name: &str) -> Option<&'static ToolSpec> {
    TOOL_SPECS.iter().find(|spec| spec.name == name)
}

/// The class default for a toggle: the safe read classes start
/// on, the world acting and sensitive classes start off.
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
    fn family_has_twelve_tools_with_unique_names() {
        assert_eq!(TOOL_FAMILY, "chat_tools");
        assert_eq!(TOOL_SPECS.len(), 12);
        for (i, spec) in TOOL_SPECS.iter().enumerate() {
            assert!(is_chat_tool(spec.name));
            assert_eq!(spec_for(spec.name), Some(spec));
            for other in &TOOL_SPECS[i + 1..] {
                assert_ne!(spec.name, other.name);
            }
        }
        assert!(!is_chat_tool("github_list_repos"));
        assert_eq!(spec_for("nope"), None);
    }

    #[test]
    fn class_defaults_match_the_plan() {
        assert!(class_default_on("read_only"));
        assert!(class_default_on("network_read"));
        assert!(class_default_on("draft_intent"));
        assert!(class_default_on("phone_read"));
        assert!(!class_default_on("world_acting"));
        assert!(!class_default_on("sensitive"));
    }
}
