//! The workspace tools contract table: one entry per tool,
//! naming the tool, its plain title for the toggle sheet,
//! its class, its model facing description, and its one
//! line plain description for the toggle sheet. This table
//! is the single place the family is listed; every other
//! file reads it.

/// The tool family name the registry loads this crate under.
pub const TOOL_FAMILY: &str = "workspace";

/// One tool in the family.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
pub struct ToolSpec {
    /// The tool name the model calls.
    pub name: &'static str,
    /// Plain title shown on the toggle sheet.
    pub title: &'static str,
    /// The tool class word: read_only or world_acting.
    pub class: &'static str,
    /// The description the model schema carries.
    pub description: &'static str,
    /// One line plain description for the toggle sheet.
    pub line: &'static str,
}

/// Every tool in the family, in toggle sheet order.
pub const TOOL_SPECS: &[ToolSpec] = &[
    ToolSpec {
        name: "Glob",
        title: "Glob",
        class: "read_only",
        description: "List files in the workspace matching a glob pattern such as **/*.txt. Paths are relative to the workspace root.",
        line: "List files in the workspace by pattern.",
    },
    ToolSpec {
        name: "Read",
        title: "Read",
        class: "read_only",
        description: "Read a text file in the workspace. The path is relative to the workspace root.",
        line: "Read a text file in the workspace.",
    },
    ToolSpec {
        name: "Write",
        title: "Write",
        class: "world_acting",
        description: "Create or replace a text file in the workspace. The path is relative to the workspace root.",
        line: "Create or replace a file in the workspace.",
    },
    ToolSpec {
        name: "Edit",
        title: "Edit",
        class: "world_acting",
        description: "Replace one exact string in a text file in the workspace. The string must appear exactly once in the file.",
        line: "Change part of a file in the workspace.",
    },
    ToolSpec {
        name: "Bash",
        title: "Bash",
        class: "world_acting",
        description: "Run a shell command with the workspace as its working directory and return its output. The command runs on the phone in the workspace folder only.",
        line: "Run shell commands in the workspace.",
    },
    ToolSpec {
        name: "MakePdf",
        title: "Make PDF",
        class: "world_acting",
        description: "Write a real PDF file in the workspace from structured content: a title, an author, and sections with headings, paragraphs, bullet lists, and simple tables. The path is relative to the workspace root. The PDF writing itself is the documents module's job; this tool is its workspace door.",
        line: "Write a PDF file in the workspace from structured content.",
    },
];

/// True when `name` is one of this family's tools.
pub fn is_workspace_tool(name: &str) -> bool {
    spec_for(name).is_some()
}

/// The spec for `name`, or None when it is not a workspace
/// tool.
pub fn spec_for(name: &str) -> Option<&'static ToolSpec> {
    TOOL_SPECS.iter().find(|spec| spec.name == name)
}

/// The class default for a toggle: the safe read class
/// starts on, the world acting class starts off.
pub fn class_default_on(class: &str) -> bool {
    matches!(class, "read_only")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn family_has_six_tools_with_unique_names() {
        assert_eq!(TOOL_FAMILY, "workspace");
        assert_eq!(TOOL_SPECS.len(), 6);
        for (i, spec) in TOOL_SPECS.iter().enumerate() {
            assert!(is_workspace_tool(spec.name));
            assert_eq!(spec_for(spec.name), Some(spec));
            assert!(!spec.description.is_empty(), "{}", spec.name);
            assert!(!spec.line.is_empty(), "{}", spec.name);
            for other in &TOOL_SPECS[i + 1..] {
                assert_ne!(spec.name, other.name);
            }
        }
        assert!(!is_workspace_tool("calculate"));
        assert_eq!(spec_for("nope"), None);
    }

    #[test]
    fn class_defaults_match_the_plan() {
        assert!(class_default_on("read_only"));
        assert!(!class_default_on("world_acting"));
        assert!(!class_default_on("sensitive"));
    }

    #[test]
    fn specs_are_in_the_brief_order() {
        let names: Vec<&str> = TOOL_SPECS.iter().map(|spec| spec.name).collect();
        assert_eq!(names, ["Glob", "Read", "Write", "Edit", "Bash", "MakePdf"]);
    }
}
