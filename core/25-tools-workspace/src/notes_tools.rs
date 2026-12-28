//! The four workspace note tool runners: NoteWrite,
//! NoteRead, NoteList, NoteSearch. They ride the
//! workspace family: same config, same outcome shape,
//! same approvals classes (write is world acting, the
//! readers are read only). Descriptions follow the
//! original's memory_write, memory_read, and
//! memory_search wording, kept distinct from the saved
//! memory store: these notes live in the workspace.
//!
//! Every outcome carries one notice line with an event
//! name and status word only, never note content, for
//! the shell's diag log and Beacon pulse.

use serde_json::Value;

use crate::config::WorkspaceConfig;
use crate::notes::{list_topics, read_note, search_notes, write_note};
use crate::tools::WorkspaceToolOutcome;

fn with_notice(mut outcome: WorkspaceToolOutcome, event: &str) -> WorkspaceToolOutcome {
    outcome
        .notices
        .push(format!("workspace_notes: {event} {}", outcome.proof));
    outcome
}

fn arg_str(arguments: &Value, key: &str) -> Option<String> {
    arguments
        .get(key)
        .and_then(|v| v.as_str())
        .map(|s| s.to_string())
}

/// NoteWrite: append or replace the core notes, or one
/// topic file when a canonical topic is named.
pub fn run_write(config: &WorkspaceConfig, arguments: &Value) -> WorkspaceToolOutcome {
    let out = (|| {
        let Some(content) = arg_str(arguments, "content") else {
            return WorkspaceToolOutcome::refused("Missing required argument: content".to_string());
        };
        let mode = arg_str(arguments, "mode").unwrap_or_else(|| "append".to_string());
        let topic = arg_str(arguments, "topic")
            .map(|t| t.trim().to_string())
            .filter(|t| !t.is_empty());
        match write_note(config, topic.as_deref(), &content, &mode) {
            Ok((rel, _)) => WorkspaceToolOutcome::ok(format!(
                "Notes {} ({rel}).",
                if mode == "replace" {
                    "replaced"
                } else {
                    "updated"
                }
            )),
            Err(message) => WorkspaceToolOutcome::error(message),
        }
    })();
    with_notice(out, "note_write")
}

/// NoteRead: the core notes plus a topic index with no
/// arguments, or one topic file in full.
pub fn run_read(config: &WorkspaceConfig, arguments: &Value) -> WorkspaceToolOutcome {
    let out = (|| {
        let topic = arg_str(arguments, "topic")
            .map(|t| t.trim().to_string())
            .filter(|t| !t.is_empty());
        if let Some(topic) = topic {
            return match read_note(config, Some(&topic)) {
                Ok(Some(content)) => WorkspaceToolOutcome::ok(content),
                Ok(None) => WorkspaceToolOutcome::error(format!(
                    "No notes recorded for topic '{topic}' yet. Topics on disk: {}. This only searched the workspace's notes; use recall for the user's saved memories.",
                    list_topics(config).join(", ").if_empty_none()
                )),
                Err(message) => WorkspaceToolOutcome::error(message),
            };
        }
        let core = read_note(config, None).unwrap_or(None);
        let topics = list_topics(config);
        let mut text = format!("# Core notes ({})\n", crate::notes::core_rel(config));
        text.push_str(
            core.as_deref()
                .filter(|c| !c.trim().is_empty())
                .unwrap_or("(empty)"),
        );
        text.push_str(&format!(
            "\n\n# Topic files ({}/{}/)\n",
            config.notes_dir, config.notes_topics_dir
        ));
        if topics.is_empty() {
            text.push_str("(none)");
        } else {
            for topic in &topics {
                text.push_str(&format!("- {topic}.md\n"));
            }
        }
        WorkspaceToolOutcome::ok(text)
    })();
    with_notice(out, "note_read")
}

/// NoteList: the note files in this workspace, core
/// first, then topic names, with byte sizes.
pub fn run_list(config: &WorkspaceConfig, _arguments: &Value) -> WorkspaceToolOutcome {
    let out = (|| {
        let files = crate::notes::all_note_files(config);
        let mut lines: Vec<String> = Vec::new();
        for (rel, text) in &files {
            if rel.ends_with(&config.notes_core_file) && text.is_empty() && lines.is_empty() {
                lines.push(format!("{rel} (no core notes yet)"));
                continue;
            }
            if text.is_empty() {
                continue;
            }
            lines.push(format!("{rel} ({} bytes)", text.len()));
        }
        if lines.len() == 1 && lines[0].contains("no core notes") {
            WorkspaceToolOutcome::ok(format!("Note files in this workspace:\n{}", lines[0]))
        } else {
            WorkspaceToolOutcome::ok(format!(
                "Note files in this workspace:\n{}",
                lines.join("\n")
            ))
        }
    })();
    with_notice(out, "note_list")
}

/// NoteSearch: case-insensitive substring search across
/// the core notes and every topic file, returning
/// path:line matches.
pub fn run_search(config: &WorkspaceConfig, arguments: &Value) -> WorkspaceToolOutcome {
    let out = (|| {
        let Some(query) = arg_str(arguments, "query") else {
            return WorkspaceToolOutcome::refused("Missing required argument: query".to_string());
        };
        let total: usize = crate::notes::all_note_files(config)
            .iter()
            .map(|(_, text)| {
                text.lines()
                    .filter(|line| line.to_lowercase().contains(&query.to_lowercase()))
                    .count()
            })
            .sum();
        if total == 0 {
            return WorkspaceToolOutcome::error(format!(
                "No note matches '{}'. Topics on disk: {}. This only searched the workspace's notes; use recall for the user's saved memories.",
                query.chars().take(80).collect::<String>(),
                list_topics(config).join(", ").if_empty_none()
            ));
        }
        let hits = search_notes(config, &query);
        let mut text = format!("{total} match(es):\n");
        for (path, line_no, line) in &hits {
            text.push_str(&format!("{path}:{line_no}: {line}\n"));
        }
        if total > hits.len() {
            text.push_str(&format!(
                "[showing the first {} of {total} matches]\n",
                hits.len()
            ));
        }
        WorkspaceToolOutcome::ok(text.trim_end().to_string())
    })();
    with_notice(out, "note_search")
}

/// Small helper: an empty join reads as "none", like the
/// original's empty topic list wording.
trait IfEmptyNone {
    fn if_empty_none(self) -> String;
}

impl IfEmptyNone for String {
    fn if_empty_none(self) -> String {
        if self.is_empty() {
            "none".to_string()
        } else {
            self
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{test_config, TempWorkspace};
    use serde_json::json;

    #[test]
    fn write_then_read_list_search() {
        let ws = TempWorkspace::new();
        let config = test_config(&ws.root);
        let out = run_write(
            &config,
            &json!({"content": "Remember the Friday rotation.", "topic": "deploys"}),
        );
        assert_eq!(out.proof, "executed");
        assert!(out.text.contains(".harness/memory/deploys.md"));
        assert_eq!(out.notices, ["workspace_notes: note_write executed"]);
        let listed = run_list(&config, &json!({}));
        assert!(listed.text.contains("deploys.md"));
        let read = run_read(&config, &json!({"topic": "deploys"}));
        assert!(read.text.contains("Friday rotation"));
        let search = run_search(&config, &json!({"query": "friday"}));
        assert!(search.text.contains("1 match(es)"));
        assert!(search.text.contains("deploys.md:1:"));
    }

    #[test]
    fn write_refuses_a_noncanonical_topic_and_missing_content() {
        let ws = TempWorkspace::new();
        let config = test_config(&ws.root);
        let out = run_write(&config, &json!({"content": "x", "topic": "Bad Topic"}));
        assert_eq!(out.proof, "error");
        assert!(out.text.contains("refused, not renamed"));
        let out = run_write(&config, &json!({}));
        assert_eq!(out.proof, "refused");
    }

    #[test]
    fn read_of_a_missing_topic_names_the_topics_on_disk() {
        let ws = TempWorkspace::new();
        let config = test_config(&ws.root);
        let out = run_read(&config, &json!({"topic": "nope"}));
        assert_eq!(out.proof, "error");
        assert!(out.text.contains("Topics on disk: none"));
        let out = run_search(&config, &json!({"query": "zzz"}));
        assert!(out.text.contains("No note matches 'zzz'"));
    }
}
