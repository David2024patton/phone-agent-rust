//! Workspace notes: the workspace's own memory system,
//! distinct from the saved memory store in core/14-memory.
//! This is a port of the original AndroidHarness shape
//! (MemoryNotes.kt, MemoryTopics.kt, ProjectMemory.kt):
//! notes live as plain files inside the workspace itself,
//! where the user can see and edit them. The core note
//! file sits at `<notes_dir>/memory.md` under the
//! workspace root and is recalled into every run that
//! works in that workspace. Longer notes live as topic
//! files at `<notes_dir>/memory/<topic>.md`; topic files
//! are listed by name in the recall block only, so they
//! can grow without inflating context, and the note tools
//! retrieve them. Notes are rooted at one workspace:
//! every path here resolves inside the config root, so
//! notes from one workspace can never leak into another.
//!
//! Debugging and telemetry from birth: every runner
//! returns a notice line carrying only an event name and
//! a status word (never note content), which the shell
//! writes to its diag log and pulses to the Beacon
//! collector. Lint gates cover this file like every
//! other module in the crate.

use std::path::PathBuf;

use crate::config::WorkspaceConfig;
use crate::paths::resolve_in_workspace;

/// Sanitize a topic into its canonical file stem:
/// lowercase, only a-z, 0-9, '-' and '_', runs of other
/// characters folded to one '-', edge dashes trimmed,
/// at most 48 chars. None when nothing survives. Reads
/// stay lenient through this, like the original.
pub fn sanitize_topic(topic: &str) -> Option<String> {
    let mut out = String::new();
    let mut last_dash = false;
    for ch in topic.trim().to_lowercase().chars() {
        if ch.is_ascii_alphanumeric() || ch == '_' {
            out.push(ch);
            last_dash = false;
        } else if !last_dash {
            out.push('-');
            last_dash = true;
        }
    }
    let trimmed = out.trim_matches('-').to_string();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.chars().take(48).collect())
    }
}

/// The strict topic path for writes: the topic must
/// already be in canonical form. Anything else is
/// refused, never silently renamed, like the original.
pub fn strict_topic_rel(config: &WorkspaceConfig, topic: &str) -> Option<String> {
    let canonical = sanitize_topic(topic)?;
    if topic.trim() == canonical {
        Some(format!(
            "{}/{}/{}.md",
            config.notes_dir, config.notes_topics_dir, canonical
        ))
    } else {
        None
    }
}

/// The lenient topic path for reads.
pub fn topic_rel(config: &WorkspaceConfig, topic: &str) -> Option<String> {
    sanitize_topic(topic).map(|stem| {
        format!(
            "{}/{}/{}.md",
            config.notes_dir, config.notes_topics_dir, stem
        )
    })
}

/// The core note file's workspace relative path.
pub fn core_rel(config: &WorkspaceConfig) -> String {
    format!("{}/{}", config.notes_dir, config.notes_core_file)
}

fn resolve(config: &WorkspaceConfig, rel: &str) -> Result<PathBuf, String> {
    resolve_in_workspace(&config.root, rel)
}

fn read_rel(config: &WorkspaceConfig, rel: &str) -> Option<String> {
    let path = resolve(config, rel).ok()?;
    if path.is_file() {
        std::fs::read_to_string(path).ok()
    } else {
        None
    }
}

/// Load the core notes for the prompt, the original's
/// MemoryNotes.load: trimmed, empty becomes None, and
/// over the cap the head and tail are kept around a
/// plain truncation marker naming the dropped count.
pub fn load_core(raw: Option<&str>, max_chars: usize) -> Option<String> {
    let text = raw.map(|r| r.trim()).unwrap_or("");
    if text.is_empty() {
        return None;
    }
    let count = text.chars().count();
    if count <= max_chars {
        return Some(text.to_string());
    }
    let marker = format!("\n\n[truncated {} chars of memory]\n\n", count - max_chars);
    let keep = (max_chars.saturating_sub(marker.chars().count()) / 2).max(64);
    let head: String = text.chars().take(keep).collect();
    let tail: String = text.chars().skip(count - keep).collect();
    Some(format!("{head}{marker}{tail}"))
}

/// The original's write arithmetic: replace overwrites,
/// anything else appends under a blank line. Over the
/// cap the tail is kept, because the newest notes live
/// at the end.
pub fn write_text(existing: &str, content: &str, mode: &str, max_chars: usize) -> String {
    let next = if mode == "replace" {
        format!("{}\n", content.trim_end())
    } else {
        let base = existing.trim_end();
        if base.is_empty() {
            format!("{}\n", content.trim_end())
        } else {
            format!("{base}\n\n{}\n", content.trim_end())
        }
    };
    let count = next.chars().count();
    if count <= max_chars {
        next
    } else {
        next.chars().skip(count - max_chars).collect()
    }
}

/// Write one note (core or topic) and return the next
/// full file text that was written.
pub fn write_note(
    config: &WorkspaceConfig,
    topic: Option<&str>,
    content: &str,
    mode: &str,
) -> Result<(String, String), String> {
    let (rel, max_chars) = match topic {
        None => (core_rel(config), config.notes_core_max_chars as usize),
        Some(topic) => (
            strict_topic_rel(config, topic).ok_or_else(|| {
                format!(
                    "Invalid topic '{topic}'. Topics must already be 1-48 chars of lowercase letters, digits, '-' or '_'; invalid names are refused, not renamed. Omit the topic argument to write the core notes."
                )
            })?,
            config.notes_topic_max_chars as usize,
        ),
    };
    let path = resolve(config, &rel)?;
    let existing = read_rel(config, &rel).unwrap_or_default();
    let mut next = write_text(&existing, content, mode, max_chars);
    if topic.is_none() {
        // The original also caps the core file by lines
        // on write when a project config is present; the
        // line cap is a named setting here and always
        // applies, keeping the tail lines.
        let lines: Vec<&str> = next.trim_end().lines().collect();
        if lines.len() > config.notes_core_max_lines as usize {
            next = format!(
                "{}\n",
                lines[lines.len() - config.notes_core_max_lines as usize..].join("\n")
            );
        }
    }
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("The notes folder could not be created: {e}"))?;
    }
    std::fs::write(&path, &next).map_err(|e| format!("The note could not be written: {e}"))?;
    Ok((rel, next))
}

/// Read one note in full, without truncation. None when
/// the file does not exist.
pub fn read_note(config: &WorkspaceConfig, topic: Option<&str>) -> Result<Option<String>, String> {
    let rel = match topic {
        None => core_rel(config),
        Some(topic) => topic_rel(config, topic).ok_or_else(|| {
            format!("Invalid topic '{topic}'. Use letters, digits, '-' or '_' (max 48 chars).")
        })?,
    };
    Ok(read_rel(config, &rel))
}

/// The topic stems on disk, sorted, without the .md
/// suffix. Empty when the topics folder does not exist.
pub fn list_topics(config: &WorkspaceConfig) -> Vec<String> {
    let rel = format!("{}/{}", config.notes_dir, config.notes_topics_dir);
    let Ok(dir) = resolve(config, &rel) else {
        return Vec::new();
    };
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut names: Vec<String> = entries
        .flatten()
        .filter(|e| e.path().is_file())
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            name.strip_suffix(".md").map(|s| s.to_string())
        })
        .collect();
    names.sort();
    names
}

/// Case-insensitive substring search across the core
/// notes and every topic file. Returns `path:line: text`
/// matches, lines trimmed to 300 chars, capped at the
/// configured result count.
pub fn search_notes(config: &WorkspaceConfig, query: &str) -> Vec<(String, usize, String)> {
    let needle = query.to_lowercase();
    let mut files: Vec<(String, String)> = vec![(
        core_rel(config),
        read_rel(config, &core_rel(config)).unwrap_or_default(),
    )];
    for topic in list_topics(config) {
        if let Some(rel) = topic_rel(config, &topic) {
            files.push((rel.clone(), read_rel(config, &rel).unwrap_or_default()));
        }
    }
    let mut out = Vec::new();
    for (path, content) in files {
        for (index, line) in content.lines().enumerate() {
            if line.to_lowercase().contains(&needle) {
                out.push((
                    path.clone(),
                    index + 1,
                    line.trim().chars().take(300).collect(),
                ));
                if out.len() >= config.notes_search_max_results as usize {
                    return out;
                }
            }
        }
    }
    out
}

/// Every note file's relative path and full text, core
/// first then topics in sorted order. Used by the search
/// runner to count matches past the display cap.
pub fn all_note_files(config: &WorkspaceConfig) -> Vec<(String, String)> {
    let mut files = vec![(
        core_rel(config),
        read_rel(config, &core_rel(config)).unwrap_or_default(),
    )];
    for topic in list_topics(config) {
        if let Some(rel) = topic_rel(config, &topic) {
            files.push((rel.clone(), read_rel(config, &rel).unwrap_or_default()));
        }
    }
    files
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{test_config, TempWorkspace};

    fn notes_config(ws: &TempWorkspace) -> WorkspaceConfig {
        test_config(&ws.root)
    }

    #[test]
    fn sanitize_matches_the_original() {
        assert_eq!(
            sanitize_topic("Deploy Notes!").as_deref(),
            Some("deploy-notes")
        );
        assert_eq!(sanitize_topic("a/b").as_deref(), Some("a-b"));
        assert_eq!(sanitize_topic("  ").as_deref(), None);
        assert_eq!(sanitize_topic("!!!").as_deref(), None);
        assert_eq!(sanitize_topic("ok_name-1").as_deref(), Some("ok_name-1"));
        assert_eq!(sanitize_topic(&"x".repeat(60)).unwrap().len(), 48);
    }

    #[test]
    fn strict_write_refuses_noncanonical_topics() {
        let ws = TempWorkspace::new();
        let config = notes_config(&ws);
        assert!(strict_topic_rel(&config, "Deploy Notes").is_none());
        assert!(strict_topic_rel(&config, "../../etc").is_none());
        assert_eq!(
            strict_topic_rel(&config, "deploy-notes").as_deref(),
            Some(".harness/memory/deploy-notes.md")
        );
        assert_eq!(
            topic_rel(&config, "Deploy Notes").as_deref(),
            Some(".harness/memory/deploy-notes.md")
        );
    }

    #[test]
    fn load_core_truncates_head_and_tail() {
        assert_eq!(load_core(None, 8000), None);
        assert_eq!(load_core(Some("  \n"), 8000), None);
        assert_eq!(load_core(Some(" hi "), 8000).as_deref(), Some("hi"));
        let big = "a".repeat(500) + &"b".repeat(500);
        let loaded = load_core(Some(&big), 400).unwrap();
        assert!(loaded.contains("[truncated 600 chars of memory]"));
        assert!(loaded.starts_with('a'));
        assert!(loaded.ends_with('b'));
    }

    #[test]
    fn write_appends_replaces_and_keeps_the_tail_over_cap() {
        let one = write_text("", "first", "append", 8000);
        assert_eq!(one, "first\n");
        let two = write_text(&one, "second", "append", 8000);
        assert_eq!(two, "first\n\nsecond\n");
        assert_eq!(write_text(&two, "only", "replace", 8000), "only\n");
        let capped = write_text("", &"x".repeat(100), "append", 40);
        assert_eq!(capped.chars().count(), 40);
    }

    #[test]
    fn write_read_list_search_round_trip_on_disk() {
        let ws = TempWorkspace::new();
        let config = notes_config(&ws);
        let (rel, _) = write_note(
            &config,
            None,
            "The deploy key rotates on Fridays.",
            "append",
        )
        .unwrap();
        assert_eq!(rel, ".harness/memory.md");
        assert!(ws.root.join(".harness/memory.md").is_file());
        write_note(
            &config,
            Some("deploys"),
            "Friday deploys use the blue slot.",
            "append",
        )
        .unwrap();
        assert_eq!(list_topics(&config), vec!["deploys".to_string()]);
        let core = read_note(&config, None).unwrap().unwrap();
        assert!(core.contains("rotates on Fridays"));
        let topic = read_note(&config, Some("Deploys")).unwrap().unwrap();
        assert!(topic.contains("blue slot"));
        let hits = search_notes(&config, "friday");
        assert_eq!(hits.len(), 2);
        assert!(hits[0].0.ends_with("memory.md"));
        assert!(read_note(&config, Some("missing")).unwrap().is_none());
    }

    #[test]
    fn notes_never_escape_the_workspace() {
        let ws = TempWorkspace::new();
        let other = TempWorkspace::new();
        let config = notes_config(&ws);
        write_note(&config, None, "only in this workspace", "append").unwrap();
        let other_config = test_config(&other.root);
        assert!(read_note(&other_config, None).unwrap().is_none());
        assert!(search_notes(&other_config, "only in this").is_empty());
    }
}
