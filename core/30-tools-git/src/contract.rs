//! The git tools contract table: one entry per tool,
//! naming the tool, its plain title for the toggle sheet,
//! its class, its model facing description, and its one
//! line plain description for the toggle sheet. This
//! table is the single place the family is listed; every
//! other file reads it. Names, classes, and descriptions
//! follow the original's GitTools.kt one for one.

/// The tool family name the registry loads this crate under.
pub const TOOL_FAMILY: &str = "git_tools";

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

/// Every tool in the family, in the original's order.
pub const TOOL_SPECS: &[ToolSpec] = &[
    ToolSpec {
        name: "git_status",
        title: "Git status",
        class: "read_only",
        description: "Show git status for the workspace repository (branch + changed files). Use before committing or to answer 'what changed'.",
        line: "Show the workspace repository's git status.",
    },
    ToolSpec {
        name: "git_diff",
        title: "Git diff",
        class: "read_only",
        description: "Show the git diff of unstaged (or staged) changes in the workspace repository, optionally limited to one path.",
        line: "Show what changed in the workspace repository.",
    },
    ToolSpec {
        name: "git_commit",
        title: "Git commit",
        class: "world_acting",
        description: "Stage all changes in the workspace repository and commit them with the given message. Runtime artifacts under .harness/ are never staged. Runs as a modifying operation, so the user approves it first.",
        line: "Stage and commit the workspace repository's changes.",
    },
    ToolSpec {
        name: "git_log",
        title: "Git log",
        class: "read_only",
        description: "Show recent commit history of the workspace repository (short hash, date, author, subject), optionally limited to one path. Use it to answer 'what happened recently', to find a commit hash for git_show, or to check whether a file was touched before.",
        line: "Show the workspace repository's recent commits.",
    },
    ToolSpec {
        name: "git_show",
        title: "Git show",
        class: "read_only",
        description: "Show one commit: message, per-file stats and the patch. Defaults to HEAD. Use after git_log to inspect a specific change. Pass no_patch=true for just the message and stats.",
        line: "Show one commit in the workspace repository.",
    },
    ToolSpec {
        name: "git_branch",
        title: "Git branch list",
        class: "read_only",
        description: "List git branches of the workspace repository, current one marked with *. With all=true also lists remote-tracking branches.",
        line: "List the workspace repository's branches.",
    },
    ToolSpec {
        name: "git_branch_manage",
        title: "Git branch create or delete",
        class: "world_acting",
        description: "Create or delete a git branch in the workspace repository. action='create' makes a new branch pointing at HEAD (does not switch to it; use git_checkout); action='delete' removes it (-d refuses unmerged branches unless force=true). Runs as a modifying operation, so the user approves it first.",
        line: "Create or delete a branch in the workspace repository.",
    },
    ToolSpec {
        name: "git_checkout",
        title: "Git checkout",
        class: "world_acting",
        description: "Switch the workspace repository to another branch, or restore files. With branch: switches to it (create=true makes it first). With paths: discards uncommitted changes to those files (destructive). With both: restores the paths from the given branch. Runs as a modifying operation, so the user approves it first.",
        line: "Switch branches or restore files in the workspace repository.",
    },
    ToolSpec {
        name: "git_push",
        title: "Git push",
        class: "world_acting",
        description: "Push committed work to a remote (default origin; branch defaults to the current one). If a branch tracks nothing or the wrong upstream, the push is sent with -u so tracking points at the same-named remote branch. Runs as a modifying operation, so the user approves it first.",
        line: "Push the workspace repository to a remote.",
    },
    ToolSpec {
        name: "git_pull",
        title: "Git pull",
        class: "world_acting",
        description: "Pull changes from a remote (default origin) into the current branch. mode: 'ff-only' (default) refuses to create a merge commit, 'merge' allows one, 'rebase' replays local commits on top. On conflicts: resolve the marked files, then stage and commit them. Runs as a modifying operation, so the user approves it first.",
        line: "Pull a remote into the workspace repository.",
    },
];

/// True when `name` is one of this family's tools.
pub fn is_git_tool(name: &str) -> bool {
    spec_for(name).is_some()
}

/// The spec for `name`, or None when it is not a git tool.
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
    fn family_has_ten_tools_with_unique_names() {
        assert_eq!(TOOL_FAMILY, "git_tools");
        assert_eq!(TOOL_SPECS.len(), 10);
        for (i, spec) in TOOL_SPECS.iter().enumerate() {
            assert!(is_git_tool(spec.name));
            assert_eq!(spec_for(spec.name), Some(spec));
            assert!(!spec.description.is_empty(), "{}", spec.name);
            assert!(!spec.line.is_empty(), "{}", spec.name);
            for other in &TOOL_SPECS[i + 1..] {
                assert_ne!(spec.name, other.name);
            }
        }
        assert!(!is_git_tool("Bash"));
        assert_eq!(spec_for("nope"), None);
    }

    #[test]
    fn names_match_the_original_family() {
        let names: Vec<&str> = TOOL_SPECS.iter().map(|spec| spec.name).collect();
        assert_eq!(
            names,
            [
                "git_status",
                "git_diff",
                "git_commit",
                "git_log",
                "git_show",
                "git_branch",
                "git_branch_manage",
                "git_checkout",
                "git_push",
                "git_pull",
            ]
        );
    }

    #[test]
    fn classes_match_the_original() {
        let read_only: Vec<&str> = TOOL_SPECS
            .iter()
            .filter(|spec| spec.class == "read_only")
            .map(|spec| spec.name)
            .collect();
        assert_eq!(
            read_only,
            [
                "git_status",
                "git_diff",
                "git_log",
                "git_show",
                "git_branch"
            ]
        );
        assert!(class_default_on("read_only"));
        assert!(!class_default_on("world_acting"));
    }
}
