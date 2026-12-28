//! The Glob tool: list files in the workspace whose
//! workspace relative path matches a glob pattern.
//!
//! Patterns are relative and split on '/'. A "**" segment
//! matches zero or more whole segments, "*" matches any
//! run of non '/' characters, "?" matches exactly one non
//! '/' character, and every other character is literal,
//! '[' included. The leading segments before the first
//! wildcard segment form the base directory, so the walk
//! only visits that subtree.

use std::path::PathBuf;

use serde_json::Value;

use crate::config::WorkspaceConfig;
use crate::paths::{relative_display, resolve_in_workspace};
use crate::tools::WorkspaceToolOutcome;

/// Hard cap on directory entries one Glob walk may visit,
/// so a huge tree cannot keep the tool busy forever.
pub const WALK_ENTRY_CAP: u32 = 20_000;

fn has_wildcard(segment: &str) -> bool {
    segment.contains(['*', '?', '['])
}

/// Match one path segment against one pattern segment.
fn segment_matches(pattern: &str, text: &str) -> bool {
    let pattern: Vec<char> = pattern.chars().collect();
    let text: Vec<char> = text.chars().collect();
    // Classic two row wildcard match over characters.
    let mut prev: Vec<bool> = vec![false; text.len() + 1];
    prev[0] = true;
    for &p in &pattern {
        let mut cur: Vec<bool> = vec![false; text.len() + 1];
        match p {
            '*' => {
                for j in 0..=text.len() {
                    cur[j] = prev[j] || (j > 0 && cur[j - 1]);
                }
            }
            '?' => {
                cur[1..=text.len()].copy_from_slice(&prev[..text.len()]);
            }
            literal => {
                for j in 1..=text.len() {
                    cur[j] = prev[j - 1] && text[j - 1] == literal;
                }
            }
        }
        prev = cur;
    }
    prev[text.len()]
}

/// Match a whole workspace relative path against the
/// pattern, segment by segment.
fn path_matches(pattern: &[&str], path: &[&str]) -> bool {
    if pattern.is_empty() {
        return path.is_empty();
    }
    if pattern[0] == "**" {
        // "**" matches zero or more whole segments.
        for skip in 0..=path.len() {
            if path_matches(&pattern[1..], &path[skip..]) {
                return true;
            }
        }
        return false;
    }
    if path.is_empty() {
        return false;
    }
    segment_matches(pattern[0], path[0]) && path_matches(&pattern[1..], &path[1..])
}

/// Run the Glob tool.
pub fn run(config: &WorkspaceConfig, arguments: &Value) -> WorkspaceToolOutcome {
    let Some(pattern) = arguments
        .get("pattern")
        .and_then(Value::as_str)
        .filter(|pattern| !pattern.trim().is_empty())
    else {
        return WorkspaceToolOutcome::refused("Glob needs a pattern.");
    };
    if pattern.starts_with('/') {
        return WorkspaceToolOutcome::refused(
            "Glob patterns are relative to the workspace, so a pattern starting with \"/\" was not run.",
        );
    }
    let segments: Vec<&str> = pattern.split('/').collect();
    if segments.contains(&"..") {
        return WorkspaceToolOutcome::refused(format!(
            "The pattern \"{pattern}\" reaches outside the workspace with \"..\", so Glob stopped."
        ));
    }
    let search_path = arguments
        .get("path")
        .and_then(Value::as_str)
        .filter(|path| !path.trim().is_empty())
        .unwrap_or(".");
    // The static prefix is the base directory: the search
    // path plus the leading segments before the first
    // wildcard segment.
    let static_count = segments
        .iter()
        .position(|segment| has_wildcard(segment))
        .unwrap_or(segments.len());
    let mut base_arg = search_path.to_string();
    for segment in &segments[..static_count] {
        if *segment == "." || segment.is_empty() {
            continue;
        }
        if base_arg == "." {
            base_arg = (*segment).to_string();
        } else {
            base_arg = format!("{base_arg}/{segment}");
        }
    }
    let base = match resolve_in_workspace(&config.root, &base_arg) {
        Ok(base) => base,
        Err(reason) => return WorkspaceToolOutcome::refused(reason),
    };
    let cap = config.glob_max_results as usize;
    let mut results: Vec<String> = Vec::new();
    let mut truncated = false;
    if base.is_file() {
        let relative = relative_display(&config.root, &base);
        let parts: Vec<&str> = relative.split('/').collect();
        if path_matches(&segments, &parts) {
            results.push(relative);
        }
    } else if base.is_dir() {
        let mut visited: u32 = 0;
        let mut stack: Vec<PathBuf> = vec![base];
        'walk: while let Some(dir) = stack.pop() {
            let Ok(entries) = std::fs::read_dir(&dir) else {
                continue;
            };
            let mut entries: Vec<PathBuf> = entries
                .filter_map(|entry| entry.ok().map(|e| e.path()))
                .collect();
            entries.sort();
            for entry in entries {
                visited += 1;
                if visited > WALK_ENTRY_CAP {
                    break 'walk;
                }
                if entry.is_dir() {
                    stack.push(entry);
                } else if entry.is_file() {
                    let relative = relative_display(&config.root, &entry);
                    let parts: Vec<&str> = relative.split('/').collect();
                    if path_matches(&segments, &parts) {
                        if results.len() >= cap {
                            truncated = true;
                            break 'walk;
                        }
                        results.push(relative);
                    }
                }
            }
        }
    }
    results.sort();
    if results.is_empty() {
        return WorkspaceToolOutcome::ok(format!("No files in the workspace match \"{pattern}\"."));
    }
    let mut text = format!(
        "{} file(s) in the workspace match \"{pattern}\":",
        results.len()
    );
    for relative in &results {
        text.push('\n');
        text.push_str(relative);
    }
    if truncated {
        text.push_str(&format!(
            "\nStopped at {} results; there may be more.",
            config.glob_max_results
        ));
    }
    WorkspaceToolOutcome::ok(text)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{test_config, TempWorkspace};
    use serde_json::json;

    fn tree() -> (TempWorkspace, WorkspaceConfig) {
        let ws = TempWorkspace::new();
        std::fs::create_dir_all(ws.root.join("a/b")).unwrap();
        std::fs::write(ws.root.join("top.txt"), "t").unwrap();
        std::fs::write(ws.root.join("a/one.txt"), "1").unwrap();
        std::fs::write(ws.root.join("a/b/two.txt"), "2").unwrap();
        std::fs::write(ws.root.join("a/b/skip.md"), "m").unwrap();
        let config = test_config(&ws.root);
        (ws, config)
    }

    #[test]
    fn double_star_crosses_directories() {
        let (_ws, config) = tree();
        let out = run(&config, &json!({"pattern": "**/*.txt"}));
        assert!(!out.is_error, "{}", out.text);
        assert!(out.text.contains("top.txt"), "{}", out.text);
        assert!(out.text.contains("a/one.txt"), "{}", out.text);
        assert!(out.text.contains("a/b/two.txt"), "{}", out.text);
        assert!(!out.text.contains("skip.md"), "{}", out.text);
    }

    #[test]
    fn single_star_does_not_cross_directories() {
        let (_ws, config) = tree();
        let out = run(&config, &json!({"pattern": "*.txt"}));
        assert!(out.text.contains("top.txt"), "{}", out.text);
        assert!(!out.text.contains("one.txt"), "{}", out.text);
        let out = run(&config, &json!({"pattern": "a/*.txt"}));
        assert!(out.text.contains("a/one.txt"), "{}", out.text);
        assert!(!out.text.contains("two.txt"), "{}", out.text);
    }

    #[test]
    fn cap_notes_truncation() {
        let (ws, mut config) = tree();
        config.glob_max_results = 2;
        let out = run(&config, &json!({"pattern": "**/*.txt"}));
        assert!(
            out.text
                .contains("Stopped at 2 results; there may be more."),
            "{}",
            out.text
        );
        let _ = ws;
    }

    #[test]
    fn dotdot_and_missing_patterns_are_refused() {
        let (_ws, config) = tree();
        let out = run(&config, &json!({"pattern": "../*.txt"}));
        assert_eq!(out.proof, "refused");
        let out = run(&config, &json!({}));
        assert_eq!(out.text, "Glob needs a pattern.");
        assert_eq!(out.proof, "refused");
        let out = run(&config, &json!({"pattern": "**/*.rs"}));
        assert_eq!(out.text, "No files in the workspace match \"**/*.rs\".");
    }
}
