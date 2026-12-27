//! The ApplyPatch tool (KG24, the original's
//! apply_patch): a unified diff applied atomically.
//!
//! The whole patch is validated first against current
//! file contents; if any hunk or file section fails,
//! nothing is written and every failure is reported.
//! Sections can patch, create (--- /dev/null), or delete
//! (+++ /dev/null) a file. dry_run validates only. Every
//! file the patch changes is checkpointed before the
//! commit. Hunk positions tolerate line ending drift and
//! a search window around the stated line, as the
//! original does.

use serde_json::Value;

use crate::config::WorkspaceConfig;
use crate::fuzzy::{line_equals, Level};
use crate::history;
use crate::paths::{relative_display, resolve_in_workspace};
use crate::tools::WorkspaceToolOutcome;

#[derive(Debug, Clone)]
struct Hunk {
    old_start: usize,
    lines: Vec<(char, String)>,
}

#[derive(Debug, Clone)]
struct FilePatch {
    path: String,
    is_new: bool,
    is_delete: bool,
    hunks: Vec<Hunk>,
    new_file_has_newline: bool,
}

fn split_lines(text: &str) -> Vec<String> {
    text.lines().map(|s| s.to_string()).collect()
}

fn normalize_path(raw: &str) -> String {
    let trimmed = raw.trim().split('\t').next().unwrap_or("").trim();
    if trimmed == "/dev/null" {
        return trimmed.to_string();
    }
    trimmed
        .strip_prefix("a/")
        .or_else(|| trimmed.strip_prefix("b/"))
        .unwrap_or(trimmed)
        .to_string()
}

fn parse_patch(patch: &str) -> Result<Vec<FilePatch>, String> {
    let lines = split_lines(patch);
    let mut files = Vec::new();
    let mut i = 0;
    while i < lines.len() {
        if !lines[i].starts_with("--- ") {
            i += 1;
            continue;
        }
        let old_path = normalize_path(&lines[i][4..]);
        let mut new_path: Option<String> = None;
        if i + 1 < lines.len() && lines[i + 1].starts_with("+++ ") {
            new_path = Some(normalize_path(&lines[i + 1][4..]));
            i += 2;
        } else {
            i += 1;
        }
        let mut hunks = Vec::new();
        let mut pending_no_newline = false;
        let mut new_file_has_newline = true;
        while i < lines.len() && lines[i].starts_with("@@") {
            let header = lines[i].clone();
            let re_parts: Vec<&str> = header.split(' ').collect();
            // Header shape: @@ -a[,b] +c[,d] @@
            let parse_range = |token: &str| -> Result<(usize, usize), String> {
                let body = token[1..].to_string();
                let mut parts = body.split(',');
                let start: usize = parts
                    .next()
                    .and_then(|v| v.parse().ok())
                    .ok_or_else(|| format!("Invalid hunk header: {header}"))?;
                let count: usize = match parts.next() {
                    Some(v) => v
                        .parse()
                        .map_err(|_| format!("Invalid hunk range: {header}"))?,
                    None => 1,
                };
                Ok((start, count))
            };
            if re_parts.len() < 4 {
                return Err(format!("Invalid hunk header: {header}"));
            }
            let (old_start, old_count) = parse_range(re_parts[1])?;
            let (_new_start, new_count) = parse_range(re_parts[2])?;
            i += 1;
            let mut hunk_lines: Vec<(char, String)> = Vec::new();
            while i < lines.len() {
                let line = &lines[i];
                if line.starts_with("@@") || line.starts_with("--- ") {
                    break;
                }
                if let Some(rest) = line.strip_prefix('+') {
                    hunk_lines.push(('+', rest.to_string()));
                    pending_no_newline = false;
                } else if let Some(rest) = line.strip_prefix('-') {
                    hunk_lines.push(('-', rest.to_string()));
                    pending_no_newline = false;
                } else if let Some(rest) = line.strip_prefix(' ') {
                    hunk_lines.push((' ', rest.to_string()));
                    pending_no_newline = false;
                } else if line.starts_with('\\') {
                    pending_no_newline = true;
                } else {
                    hunk_lines.push((' ', line.clone()));
                    pending_no_newline = false;
                }
                i += 1;
            }
            let actual_old = hunk_lines.iter().filter(|(m, _)| *m != '+').count();
            let actual_new = hunk_lines.iter().filter(|(m, _)| *m != '-').count();
            if actual_old != old_count || actual_new != new_count {
                return Err(format!(
                    "Hunk {header} declares {old_count} old and {new_count} new lines but its body has {actual_old} old and {actual_new} new; fix the counts or the body"
                ));
            }
            hunks.push(Hunk {
                old_start,
                lines: hunk_lines,
            });
        }
        if pending_no_newline {
            if let Some(last) = hunks.last() {
                if last.lines.last().is_some_and(|(m, _)| *m == '+') {
                    new_file_has_newline = false;
                }
            }
        }
        let is_new = old_path == "/dev/null";
        let is_delete = new_path.as_deref() == Some("/dev/null");
        let path = if is_new {
            new_path.ok_or("New-file patch is missing the +++ b/path header")?
        } else if is_delete {
            old_path.clone()
        } else {
            new_path.unwrap_or(old_path)
        };
        files.push(FilePatch {
            path,
            is_new,
            is_delete,
            hunks,
            new_file_has_newline,
        });
    }
    Ok(files)
}

fn find_position(
    lines: &[String],
    expected: &[String],
    around: usize,
    window: usize,
) -> Option<usize> {
    if expected.is_empty() {
        return Some(around.min(lines.len()));
    }
    for level in [Level::Exact, Level::LineEndings] {
        for offset in 0..=window {
            for dir in [-1i64, 1i64] {
                if offset == 0 && dir == -1 {
                    continue;
                }
                let start = around as i64 + offset as i64 * dir;
                if start < 0 || start as usize + expected.len() > lines.len() {
                    continue;
                }
                let start = start as usize;
                if expected
                    .iter()
                    .enumerate()
                    .all(|(j, want)| line_equals(&lines[start + j], want, level))
                {
                    return Some(start);
                }
                if offset == 0 {
                    break;
                }
            }
        }
    }
    None
}

fn apply_hunks(text: &str, hunks: &[Hunk], path: &str, window: u32) -> Result<String, String> {
    let newline = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let trailing = if text.ends_with("\r\n") {
        "\r\n"
    } else if text.ends_with('\n') {
        "\n"
    } else {
        ""
    };
    let mut current = split_lines(text);
    struct Resolved {
        lines: Vec<(char, String)>,
        expected_old: Vec<String>,
        position: usize,
    }
    let mut resolved = Vec::new();
    let mut failures = Vec::new();
    for (idx, hunk) in hunks.iter().enumerate() {
        let expected: Vec<String> = hunk
            .lines
            .iter()
            .filter(|(m, _)| *m != '+')
            .map(|(_, s)| s.clone())
            .collect();
        let around = hunk.old_start.saturating_sub(1);
        match find_position(&current, &expected, around, window as usize) {
            Some(position) => resolved.push(Resolved {
                lines: hunk.lines.clone(),
                expected_old: expected,
                position,
            }),
            None => failures.push(format!(
                "Hunk {} of {path} does not match the file contents (context mismatch near line {}). Re-read the file and rebuild the patch.",
                idx + 1,
                hunk.old_start
            )),
        }
    }
    if !failures.is_empty() {
        return Err(format!(
            "Patch NOT applied to {path} ({} hunk(s), {} failed; no hunk was written):\n{}",
            hunks.len(),
            failures.len(),
            failures.join("\n")
        ));
    }
    resolved.sort_by_key(|r| std::cmp::Reverse(r.position));
    for r in &resolved {
        let mut region = Vec::new();
        let mut cursor = r.position;
        for (mark, line) in &r.lines {
            match mark {
                ' ' => {
                    region.push(current[cursor].clone());
                    cursor += 1;
                }
                '-' => cursor += 1,
                '+' => region.push(line.clone()),
                _ => {}
            }
        }
        let end = r.position + r.expected_old.len();
        current.splice(r.position..end, region);
    }
    if current.is_empty() {
        return Ok(String::new());
    }
    Ok(format!("{}{trailing}", current.join(newline)))
}

/// Run the ApplyPatch tool.
pub fn run(config: &WorkspaceConfig, arguments: &Value) -> WorkspaceToolOutcome {
    let Some(patch) = arguments.get("patch").and_then(Value::as_str) else {
        return WorkspaceToolOutcome::refused("ApplyPatch needs the patch text.");
    };
    let dry_run = arguments
        .get("dry_run")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let files = match parse_patch(patch) {
        Ok(files) => files,
        Err(reason) => return WorkspaceToolOutcome::error(reason),
    };
    if files.is_empty() {
        return WorkspaceToolOutcome::error(
            "No file sections found in the patch. Did you use --- a/path and +++ b/path headers?",
        );
    }
    // Repeated sections for one file are refused, as the original does.
    {
        let mut seen: Vec<String> = Vec::new();
        for f in &files {
            if seen.contains(&f.path) {
                return WorkspaceToolOutcome::error(format!(
                    "Patch NOT applied: repeated file sections for {}. Combine each file's changes into one section.",
                    f.path
                ));
            }
            seen.push(f.path.clone());
        }
    }
    #[derive(Clone)]
    struct Plan {
        path: String,
        relative: String,
        resolved: std::path::PathBuf,
        op: &'static str,
        content: Option<String>,
        hunks: usize,
    }
    let mut plans: Vec<Plan> = Vec::new();
    let mut failures: Vec<String> = Vec::new();
    for fp in &files {
        let resolved = match resolve_in_workspace(&config.root, &fp.path) {
            Ok(p) => p,
            Err(reason) => {
                failures.push(reason);
                continue;
            }
        };
        let relative = relative_display(&config.root, &resolved);
        if fp.is_new {
            if resolved.exists() {
                failures.push(format!(
                    "{}: cannot create, it already exists (patch it instead or delete it first)",
                    fp.path
                ));
            } else {
                let newline = if patch.contains("\r\n") { "\r\n" } else { "\n" };
                let added: Vec<String> = fp
                    .hunks
                    .iter()
                    .flat_map(|h| {
                        h.lines
                            .iter()
                            .filter(|(m, _)| *m == '+')
                            .map(|(_, s)| s.clone())
                    })
                    .collect();
                let mut content = added.join(newline);
                if !content.is_empty() && fp.new_file_has_newline {
                    content.push_str(newline);
                }
                plans.push(Plan {
                    path: fp.path.clone(),
                    relative,
                    resolved,
                    op: "create",
                    content: Some(content),
                    hunks: 0,
                });
            }
        } else if fp.is_delete {
            if !resolved.exists() {
                failures.push(format!("{}: does not exist (cannot delete)", fp.path));
            } else if resolved.is_dir() {
                failures.push(format!(
                    "{}: is a directory; delete it with a file tool instead",
                    fp.path
                ));
            } else {
                plans.push(Plan {
                    path: fp.path.clone(),
                    relative,
                    resolved,
                    op: "delete",
                    content: None,
                    hunks: 0,
                });
            }
        } else {
            if !resolved.is_file() {
                failures.push(format!(
                    "{}: does not exist (create it first or use --- /dev/null)",
                    fp.path
                ));
                continue;
            }
            let text = match std::fs::read_to_string(&resolved) {
                Ok(t) => t,
                Err(e) => {
                    failures.push(format!("{}: could not be read: {e}", fp.path));
                    continue;
                }
            };
            match apply_hunks(&text, &fp.hunks, &fp.path, config.patch_search_window) {
                Ok(applied) => plans.push(Plan {
                    path: fp.path.clone(),
                    relative,
                    resolved,
                    op: "patch",
                    content: Some(applied),
                    hunks: fp.hunks.len(),
                }),
                Err(reason) => failures.push(reason),
            }
        }
    }
    if !failures.is_empty() {
        return WorkspaceToolOutcome::error(format!(
            "Patch NOT applied (atomic: no file was modified). {} of {} file section(s) failed:\n{}",
            failures.len(),
            files.len(),
            failures
                .iter()
                .map(|f| format!("- {f}"))
                .collect::<Vec<_>>()
                .join("\n")
        ));
    }
    let mut results = Vec::new();
    if !dry_run {
        for plan in &plans {
            if let Err(reason) = history::record(
                config,
                &plan.resolved,
                &plan.relative,
                "before patch",
                plan.op == "delete",
            ) {
                return WorkspaceToolOutcome::error(reason);
            }
        }
        for plan in &plans {
            let result = match plan.op {
                "create" | "patch" => {
                    if let Some(parent) = plan.resolved.parent() {
                        let _ = std::fs::create_dir_all(parent);
                    }
                    std::fs::write(&plan.resolved, plan.content.as_deref().unwrap_or(""))
                }
                _ => std::fs::remove_file(&plan.resolved),
            };
            if let Err(e) = result {
                return WorkspaceToolOutcome::error(format!(
                    "The file at {} could not be written: {e}",
                    plan.relative
                ));
            }
        }
    }
    for plan in &plans {
        results.push(match plan.op {
            "create" => format!("created {}", plan.path),
            "delete" => format!("deleted {}", plan.path),
            _ => format!("patched {} ({} hunk(s) applied)", plan.path, plan.hunks),
        });
    }
    let mut outcome = WorkspaceToolOutcome::ok(format!(
        "{}{}",
        if dry_run {
            "[dry run: validated, nothing written] "
        } else {
            ""
        },
        results.join("; ")
    ));
    outcome.notices.push(crate::diag::diag_line(
        crate::diag::EVENT_APPLY_PATCH_DONE,
        "executed",
    ));
    outcome
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{test_config, TempWorkspace};
    use serde_json::json;

    const PATCH: &str = "--- a/a.txt\n+++ b/a.txt\n@@ -1,3 +1,3 @@\n one\n-two\n+TWO\n three\n";

    #[test]
    fn patch_applies_and_checkpoints() {
        let ws = TempWorkspace::new();
        std::fs::write(ws.root.join("a.txt"), "one\ntwo\nthree\n").unwrap();
        let config = test_config(&ws.root);
        let out = run(&config, &json!({"patch": PATCH}));
        assert!(!out.is_error, "{}", out.text);
        assert_eq!(
            std::fs::read_to_string(ws.root.join("a.txt")).unwrap(),
            "one\nTWO\nthree\n"
        );
        assert_eq!(crate::history::versions(&config, "a.txt").len(), 1);
    }

    #[test]
    fn dry_run_and_bad_hunk_write_nothing() {
        let ws = TempWorkspace::new();
        std::fs::write(ws.root.join("a.txt"), "one\ntwo\nthree\n").unwrap();
        let config = test_config(&ws.root);
        let out = run(&config, &json!({"patch": PATCH, "dry_run": true}));
        assert!(!out.is_error, "{}", out.text);
        assert_eq!(
            std::fs::read_to_string(ws.root.join("a.txt")).unwrap(),
            "one\ntwo\nthree\n"
        );
        let bad = "--- a/a.txt\n+++ b/a.txt\n@@ -1,1 +1,1 @@\n-nope\n+x\n";
        let out = run(&config, &json!({"patch": bad}));
        assert_eq!(out.proof, "error");
        assert!(out.text.contains("NOT applied"), "{}", out.text);
    }

    #[test]
    fn create_and_delete_sections() {
        let ws = TempWorkspace::new();
        let config = test_config(&ws.root);
        let create = "--- /dev/null\n+++ b/new.txt\n@@ -0,0 +1,2 @@\n+hello\n+world\n";
        let out = run(&config, &json!({"patch": create}));
        assert!(!out.is_error, "{}", out.text);
        assert_eq!(
            std::fs::read_to_string(ws.root.join("new.txt")).unwrap(),
            "hello\nworld\n"
        );
        let delete = "--- a/new.txt\n+++ /dev/null\n@@ -1,2 +0,0 @@\n-hello\n-world\n";
        let out = run(&config, &json!({"patch": delete}));
        assert!(!out.is_error, "{}", out.text);
        assert!(!ws.root.join("new.txt").exists());
    }
}
