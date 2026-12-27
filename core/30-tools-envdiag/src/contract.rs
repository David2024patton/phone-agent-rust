//! The envdiag contract table: one entry per tool.

/// The tool family name the registry loads this crate under.
pub const TOOL_FAMILY: &str = "envdiag_tools";

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
pub struct ToolSpec {
    pub name: &'static str,
    pub title: &'static str,
    pub class: &'static str,
    pub description: &'static str,
    pub line: &'static str,
}

pub const TOOL_SPECS: &[ToolSpec] = &[
    ToolSpec { name: "codegraph_explore", title: "CodeGraph explore", class: "read_only",
        description: "Explore the workspace code index: relevant symbols with their source lines plus caller and callee paths. Prefer this before broad file reads when the index exists.",
        line: "Explore the workspace code index by symbol, file, or question." },
    ToolSpec { name: "codegraph_node", title: "CodeGraph node", class: "read_only",
        description: "Read one indexed symbol with its callers and callees, or one indexed file with line numbers and dependents.",
        line: "Read one indexed symbol or file from the code index." },
    ToolSpec { name: "codegraph_impact", title: "CodeGraph impact", class: "read_only",
        description: "Analyze what indexed code is affected by changing a symbol, walking dependents up to a depth.",
        line: "Show what changing a symbol would affect." },
    ToolSpec { name: "codegraph_affected", title: "CodeGraph affected tests", class: "read_only",
        description: "Find tests affected by one or more changed source files using the code index dependency graph.",
        line: "Find tests affected by changed files." },
    ToolSpec { name: "codegraph_sync", title: "CodeGraph sync", class: "read_only",
        description: "Sync the workspace code index with the files on disk and report the symbol and edge counts.",
        line: "Rebuild the workspace code index from the files on disk." },
    ToolSpec { name: "lsp", title: "Language server", class: "read_only",
        description: "Ask about code in one file: diagnostics, definition, references, hover, or symbols. Line and column are 1-based. Served by the built-in index language server.",
        line: "Diagnostics, definition, references, hover, and symbols for one file." },
    ToolSpec { name: "app_plugins", title: "Plugins", class: "world_acting",
        description: "Manage plugins (bundles of skills, instructions, hooks, and servers): list, search the local catalog, inspect, install, enable, disable, auto_update, uninstall. Always inspect before installing. Installing, enabling, turning auto-update on, and uninstalling ride the approvals ladder.",
        line: "List, inspect, install, and switch plugins." },
    ToolSpec { name: "doctor", title: "Doctor", class: "read_only",
        description: "Run GitHub self-diagnostics: verify the configured token against the API (login, account type, plan, granted scopes with missing-scope warnings), check the token file permissions, verify git transport, and probe whether branch protection is available or paywalled on private repos.",
        line: "Run GitHub self-diagnostics and report what works." },
    ToolSpec { name: "env_status", title: "Environment status", class: "read_only",
        description: "Report the live state of the environment: workspace and code index, installed plugins, headline tools, GitHub token state, and what the user must do to unlock more. Call this instead of probing the filesystem yourself.",
        line: "Report the live environment state in plain words." },
];

pub fn is_envdiag_tool(name: &str) -> bool {
    spec_for(name).is_some()
}
pub fn spec_for(name: &str) -> Option<&'static ToolSpec> {
    TOOL_SPECS.iter().find(|s| s.name == name)
}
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
    fn nine_tools_unique() {
        assert_eq!(TOOL_SPECS.len(), 9);
        for (i, s) in TOOL_SPECS.iter().enumerate() {
            assert!(is_envdiag_tool(s.name));
            for o in &TOOL_SPECS[i + 1..] {
                assert_ne!(s.name, o.name);
            }
        }
        assert!(!is_envdiag_tool("app_settings_find"));
        assert_eq!(spec_for("app_plugins").unwrap().class, "world_acting");
        assert_eq!(spec_for("doctor").unwrap().class, "read_only");
    }
}
