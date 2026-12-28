//! The MultiEdit tool (KG24, the original's multi_edit):
//! several fuzzy string replacements on one file in one
//! call. Every edit is applied in order against the
//! running text; any missing or ambiguous edit fails the
//! whole call and nothing is written. A checkpoint is
//! recorded before the file changes.

use serde_json::Value;

use crate::config::WorkspaceConfig;
use crate::fuzzy::{replace, FuzzyResult, Level};
use crate::history;
use crate::paths::{file_path_arg, relative_display, resolve_in_workspace};
use crate::read::{looks_like_text, BINARY_REFUSAL};
use crate::tools::WorkspaceToolOutcome;

/// Run the MultiEdit tool.
pub fn run(config: &WorkspaceConfig, arguments: &Value) -> WorkspaceToolOutcome {
    let Some(arg) = file_path_arg(arguments) else {
        return WorkspaceToolOutcome::refused("MultiEdit needs a file path.");
    };
    let Some(edits) = arguments.get("edits").and_then(Value::as_array) else {
        return WorkspaceToolOutcome::refused("MultiEdit needs an edits list.");
    };
    if edits.is_empty() {
        return WorkspaceToolOutcome::refused("MultiEdit needs at least one edit.");
    }
    let path = match resolve_in_workspace(&config.root, arg) {
        Ok(path) => path,
        Err(reason) => return WorkspaceToolOutcome::refused(reason),
    };
    let relative = relative_display(&config.root, &path);
    if !path.is_file() {
        return WorkspaceToolOutcome::error(format!("No file at {relative} in the workspace."));
    }
    let bytes = match std::fs::read(&path) {
        Ok(bytes) => bytes,
        Err(e) => {
            return WorkspaceToolOutcome::error(format!(
                "The file at {relative} could not be read: {e}"
            ))
        }
    };
    if !looks_like_text(&bytes) {
        return WorkspaceToolOutcome::refused(BINARY_REFUSAL);
    }
    let mut text = String::from_utf8(bytes).expect("checked as UTF-8 above");
    let mut fuzzy = false;
    for (idx, edit) in edits.iter().enumerate() {
        let Some(old) = edit.get("old_string").and_then(Value::as_str) else {
            return WorkspaceToolOutcome::refused(format!(
                "MultiEdit edit {idx} needs its old_string."
            ));
        };
        let Some(new) = edit.get("new_string").and_then(Value::as_str) else {
            return WorkspaceToolOutcome::refused(format!(
                "MultiEdit edit {idx} needs its new_string."
            ));
        };
        let replace_all = edit
            .get("replace_all")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        match replace(&text, old, new, replace_all) {
            FuzzyResult::Ok {
                new_text, level, ..
            } => {
                text = new_text;
                fuzzy = fuzzy || level != Level::Exact;
            }
            FuzzyResult::Ambiguous(count) => {
                return WorkspaceToolOutcome::error(format!(
                    "Edit {idx}: old_string appears {count} times in {relative}; make it more specific or set replace_all."
                ));
            }
            FuzzyResult::NotFound(detail) => {
                return WorkspaceToolOutcome::error(format!(
                    "Edit {idx}: {detail} (in {relative})"
                ));
            }
        }
    }
    if let Err(reason) = history::record(config, &path, &relative, "before multi edit", false) {
        return WorkspaceToolOutcome::error(reason);
    }
    if let Err(e) = std::fs::write(&path, text.as_bytes()) {
        return WorkspaceToolOutcome::error(format!(
            "The file at {relative} could not be written: {e}"
        ));
    }
    let mut outcome = WorkspaceToolOutcome::ok(format!(
        "Applied {} edit(s) to {relative}{}",
        edits.len(),
        if fuzzy {
            " (some matched with whitespace tolerance)"
        } else {
            ""
        }
    ));
    outcome.notices.push(crate::diag::diag_line(
        crate::diag::EVENT_MULTI_EDIT_DONE,
        "executed",
    ));
    outcome
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{test_config, TempWorkspace};
    use serde_json::json;

    #[test]
    fn applies_in_order_and_checkpoints() {
        let ws = TempWorkspace::new();
        std::fs::write(ws.root.join("a.txt"), "one two three").unwrap();
        let config = test_config(&ws.root);
        let out = run(
            &config,
            &json!({"file_path": "a.txt", "edits": [
                {"old_string": "one", "new_string": "1"},
                {"old_string": "two", "new_string": "2"}
            ]}),
        );
        assert!(!out.is_error, "{}", out.text);
        assert_eq!(
            std::fs::read_to_string(ws.root.join("a.txt")).unwrap(),
            "1 2 three"
        );
        assert_eq!(crate::history::versions(&config, "a.txt").len(), 1);
    }

    #[test]
    fn one_bad_edit_writes_nothing() {
        let ws = TempWorkspace::new();
        std::fs::write(ws.root.join("a.txt"), "hello").unwrap();
        let config = test_config(&ws.root);
        let out = run(
            &config,
            &json!({"file_path": "a.txt", "edits": [
                {"old_string": "hello", "new_string": "hi"},
                {"old_string": "missing", "new_string": "x"}
            ]}),
        );
        assert_eq!(out.proof, "error");
        assert_eq!(
            std::fs::read_to_string(ws.root.join("a.txt")).unwrap(),
            "hello"
        );
        assert!(crate::history::versions(&config, "a.txt").is_empty());
    }
}
