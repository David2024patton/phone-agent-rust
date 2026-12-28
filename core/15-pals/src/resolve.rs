//! Resolving a Pal's stored tool set string into the tool
//! families that exist in this build (Phase 6).
//!
//! The stored value is a string on the Pal record. Its
//! grammar is small and case-sensitive:
//!
//! - `"none"` (or an empty string) names no families.
//! - `"all"` names every family that exists in this build.
//! - Anything else is a comma-separated list of family ids.
//!   Ids that exist go to `families`; ids that do not exist
//!   yet go to `unknown`, kept in the saved value by the
//!   shell and doing nothing until a later build adds them.
//!
//! The known family list is data in this file, on purpose:
//! this crate does not depend on the connector crates just
//! to copy their id strings. Each forge id below was copied
//! character for character from that connector crate's
//! `TOOL_FAMILY` constant in its `contract.rs` (modules
//! 19 to 24), `chat_tools` is the chat tools family
//! from module 08-tools-chat, named in the Phase 6 plan,
//! and `perception` is the perception family from module
//! 09-perception, named in the Phase 8 plan. `workspace`
//! is the workspace tools family from pa-tools-workspace.
//! When a connector family is added or renamed, this list
//! changes in the same cycle.

use std::collections::HashSet;

/// One tool family that exists in this build: its stored
/// id and the plain words display name the shell shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KnownFamily {
    /// The family id, exactly as it appears in a stored
    /// tool set string.
    pub id: &'static str,
    /// Plain words display name for the editor.
    pub display: &'static str,
}

/// The tool families that exist in this build, in the
/// order the editor lists them and `"all"` resolves in.
pub fn known_families() -> Vec<KnownFamily> {
    vec![
        KnownFamily {
            id: "chat_tools",
            display: "Chat tools",
        },
        KnownFamily {
            id: "perception",
            display: "Perception (screen reading)",
        },
        KnownFamily {
            id: "actions",
            display: "Actions (hands that act)",
        },
        KnownFamily {
            id: "workspace",
            display: "Workspace (files and shell)",
        },
        KnownFamily {
            id: "settings_tools",
            display: "Settings tools (find and change settings)",
        },
        KnownFamily {
            id: "browser",
            display: "Browser (web pages in the in-app browser)",
        },
        KnownFamily {
            id: "mcp",
            display: "MCP servers (connected tools)",
        },
        KnownFamily {
            id: "git_tools",
            display: "Git tools (local repository)",
        },
        KnownFamily {
            id: "shell_tools",
            display: "Shell tools (background, packages, logcat, doctor)",

        },
        KnownFamily {
            id: "transfer_tools",
            display: "Transfer tools (FTP and SFTP sync, FTP sharing, remote workspaces)",
        },
        KnownFamily {
            id: "envdiag",
            display: "Environment tools (CodeGraph, LSP, plugins, doctor, env status)",
        },
        KnownFamily {
            id: "subagents",
            display: "Subagents (delegate tasks to child agents)",
        },
        KnownFamily {
            id: "memory",
            display: "Memory",
        },
        KnownFamily {
            id: "skills",
            display: "Skills",
        },
        KnownFamily {
            id: "github_read",
            display: "GitHub read tools",
        },
        KnownFamily {
            id: "gitlab_read",
            display: "GitLab read tools",
        },
        KnownFamily {
            id: "forgejo_read",
            display: "Forgejo read tools",
        },
        KnownFamily {
            id: "bitbucket_read",
            display: "Bitbucket read tools",
        },
        KnownFamily {
            id: "azuredevops_read",
            display: "Azure DevOps read tools",
        },
        KnownFamily {
            id: "sourcehut_read",
            display: "SourceHut read tools",
        },
    ]
}

/// Whether a stored tool set restricts the families a run
/// may install, and if so to which ones (U1).
///
/// The stored value speaks in three shapes:
///
/// - `"none"` or an empty string names no restriction: the
///   Pal does not speak to tools at all, and a run under it
///   selects families exactly as a run with no Pal does.
///   Every built-in Pal carries `"none"`, so the built-ins
///   stay unrestricted by design.
/// - `"all"` restricts to every family that exists, which
///   is no restriction in effect but is still a named set.
/// - Any other list restricts to the families it names
///   that exist. A list naming only ids that do not exist
///   yet restricts to no families at all: the Pal named
///   its tools, and none of them are in this build.
///
/// Returns `None` for no restriction, or `Some` with the
/// allowed family ids in stored order when the value
/// restricts. Restriction only ever removes families from
/// what a run selected; it never adds one.
pub fn restriction_for(stored: &str) -> Option<Vec<String>> {
    let trimmed = stored.trim();
    if trimmed.is_empty() || trimmed == "none" {
        return None;
    }
    Some(resolve_tool_set(trimmed).families)
}

/// A stored tool set string resolved against the families
/// that exist in this build.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ResolvedToolSet {
    /// Family ids that exist, in stored order.
    pub families: Vec<String>,
    /// Family ids that do not exist yet, in stored order.
    /// They stay in the saved value and do nothing.
    pub unknown: Vec<String>,
}

/// Resolve a stored tool set string. See the module doc
/// for the grammar. Never fails: any string resolves to
/// some split of known and unknown ids.
pub fn resolve_tool_set(stored: &str) -> ResolvedToolSet {
    let trimmed = stored.trim();
    if trimmed.is_empty() || trimmed == "none" {
        return ResolvedToolSet::default();
    }
    let known = known_families();
    if trimmed == "all" {
        return ResolvedToolSet {
            families: known.iter().map(|f| f.id.to_owned()).collect(),
            unknown: Vec::new(),
        };
    }
    let known_ids: HashSet<&str> = known.iter().map(|f| f.id).collect();
    let mut seen: HashSet<String> = HashSet::new();
    let mut resolved = ResolvedToolSet::default();
    for part in trimmed.split(',') {
        let id = part.trim();
        if id.is_empty() || !seen.insert(id.to_owned()) {
            continue;
        }
        if known_ids.contains(id) {
            resolved.families.push(id.to_owned());
        } else {
            resolved.unknown.push(id.to_owned());
        }
    }
    resolved
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids(list: &[String]) -> Vec<&str> {
        list.iter().map(String::as_str).collect()
    }

    #[test]
    fn known_families_carry_the_connector_ids() {
        let known = known_families();
        let got: Vec<&str> = known.iter().map(|f| f.id).collect();
        assert_eq!(
            got,
            vec![
                "chat_tools",
                "perception",
                "actions",
                "workspace",
                "settings_tools",
                "browser",
                "mcp",
                "git_tools",
                "shell_tools",
                "transfer_tools",
                "envdiag",
                "subagents",
                "memory",
                "skills",
                "github_read",
                "gitlab_read",
                "forgejo_read",
                "bitbucket_read",
                "azuredevops_read",
                "sourcehut_read",
            ]
        );
        for family in &known {
            assert!(!family.display.is_empty(), "{}", family.id);
        }
    }

    #[test]
    fn none_and_empty_resolve_to_no_families() {
        for stored in ["none", "", "  ", "  none  "] {
            let resolved = resolve_tool_set(stored);
            assert!(resolved.families.is_empty(), "{stored:?}");
            assert!(resolved.unknown.is_empty(), "{stored:?}");
        }
    }

    #[test]
    fn all_resolves_to_every_known_family() {
        let resolved = resolve_tool_set("all");
        let known: Vec<&str> = known_families().iter().map(|f| f.id).collect();
        assert_eq!(ids(&resolved.families), known);
        assert!(resolved.unknown.is_empty());
    }

    #[test]
    fn mixed_list_splits_known_from_unknown() {
        let resolved = resolve_tool_set("github_read, future_tools, chat_tools");
        assert_eq!(ids(&resolved.families), vec!["github_read", "chat_tools"]);
        assert_eq!(ids(&resolved.unknown), vec!["future_tools"]);
    }

    #[test]
    fn duplicates_are_dropped_and_order_is_kept() {
        let resolved = resolve_tool_set("gitlab_read, github_read, gitlab_read, github_read");
        assert_eq!(ids(&resolved.families), vec!["gitlab_read", "github_read"]);
        assert!(resolved.unknown.is_empty());
    }

    #[test]
    fn whitespace_and_empty_parts_are_ignored() {
        let resolved = resolve_tool_set("  github_read ,, gitlab_read , ");
        assert_eq!(ids(&resolved.families), vec!["github_read", "gitlab_read"]);
        assert!(resolved.unknown.is_empty());
    }

    #[test]
    fn ids_are_case_sensitive() {
        let resolved = resolve_tool_set("GitHub_Read");
        assert!(resolved.families.is_empty());
        assert_eq!(ids(&resolved.unknown), vec!["GitHub_Read"]);
    }

    #[test]
    fn none_and_empty_name_no_restriction() {
        for stored in ["none", "", "  ", "  none  "] {
            assert_eq!(restriction_for(stored), None, "{stored:?}");
        }
    }

    #[test]
    fn all_restricts_to_every_known_family() {
        let allowed = restriction_for("all").expect("all restricts");
        let known: Vec<&str> = known_families().iter().map(|f| f.id).collect();
        assert_eq!(ids(&allowed), known);
    }

    #[test]
    fn a_list_restricts_to_the_families_it_names() {
        assert_eq!(
            restriction_for("workspace"),
            Some(vec!["workspace".to_owned()])
        );
        assert_eq!(
            restriction_for("github_read, workspace"),
            Some(vec!["github_read".to_owned(), "workspace".to_owned()])
        );
    }

    #[test]
    fn a_list_of_unknown_ids_restricts_to_nothing() {
        // The Pal named its tools; none of them exist yet,
        // so the restricted set is empty rather than open.
        assert_eq!(restriction_for("future_tools"), Some(Vec::<String>::new()));
        assert_eq!(
            restriction_for("workspace, future_tools"),
            Some(vec!["workspace".to_owned()])
        );
    }
}
