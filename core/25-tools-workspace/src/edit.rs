//! The Edit tool: replace one exact string in one text
//! file in the workspace.
//!
//! The old string must appear exactly once. Zero matches
//! and more than one match are both plain errors, so a
//! model can never change the wrong spot by accident. The
//! file is read with the same text rules as Read: binary
//! data is refused.

use serde_json::Value;

use crate::config::WorkspaceConfig;
use crate::paths::{file_path_arg, relative_display, resolve_in_workspace};
use crate::read::{looks_like_text, BINARY_REFUSAL};
use crate::tools::WorkspaceToolOutcome;

/// Run the Edit tool.
pub fn run(config: &WorkspaceConfig, arguments: &Value) -> WorkspaceToolOutcome {
    let Some(arg) = file_path_arg(arguments) else {
        return WorkspaceToolOutcome::refused("Edit needs a file path.");
    };
    let Some(old_string) = arguments.get("old_string").and_then(Value::as_str) else {
        return WorkspaceToolOutcome::refused("Edit needs the old string to replace.");
    };
    if old_string.is_empty() {
        return WorkspaceToolOutcome::refused("Edit needs a non-empty old string to replace.");
    }
    let Some(new_string) = arguments.get("new_string").and_then(Value::as_str) else {
        return WorkspaceToolOutcome::refused("Edit needs the new string.");
    };
    let path = match resolve_in_workspace(&config.root, arg) {
        Ok(path) => path,
        Err(reason) => return WorkspaceToolOutcome::refused(reason),
    };
    let relative = relative_display(&config.root, &path);
    if !path.exists() {
        return WorkspaceToolOutcome::error(format!("No file at {relative} in the workspace."));
    }
    if path.is_dir() {
        return WorkspaceToolOutcome::refused(format!(
            "{relative} is a folder, not a file, so Edit stopped."
        ));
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
    let content = String::from_utf8(bytes).expect("checked as UTF-8 above");
    let count = content.matches(old_string).count();
    if count == 0 {
        return WorkspaceToolOutcome::error(format!(
            "The string to replace was not found in {relative}."
        ));
    }
    if count > 1 {
        return WorkspaceToolOutcome::error(format!(
            "That string appears {count} times in {relative}; Edit needs it to appear exactly once."
        ));
    }
    if let Err(reason) = crate::history::record(config, &path, &relative, "before edit", false) {
        return WorkspaceToolOutcome::error(reason);
    }
    let updated = content.replacen(old_string, new_string, 1);
    if let Err(e) = std::fs::write(&path, updated.as_bytes()) {
        return WorkspaceToolOutcome::error(format!(
            "The file at {relative} could not be written: {e}"
        ));
    }
    WorkspaceToolOutcome::ok(format!(
        "Edited {relative}: replaced the one matching string."
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{test_config, TempWorkspace};
    use serde_json::json;

    #[test]
    fn happy_path_replaces_the_one_match() {
        let ws = TempWorkspace::new();
        std::fs::write(ws.root.join("a.txt"), "the cat sat").unwrap();
        let config = test_config(&ws.root);
        let out = run(
            &config,
            &json!({"file_path": "a.txt", "old_string": "cat", "new_string": "dog"}),
        );
        assert_eq!(out.text, "Edited a.txt: replaced the one matching string.");
        assert_eq!(
            std::fs::read_to_string(ws.root.join("a.txt")).unwrap(),
            "the dog sat"
        );
    }

    #[test]
    fn not_found_is_a_plain_error() {
        let ws = TempWorkspace::new();
        std::fs::write(ws.root.join("a.txt"), "hello").unwrap();
        let config = test_config(&ws.root);
        let out = run(
            &config,
            &json!({"file_path": "a.txt", "old_string": "bye", "new_string": "x"}),
        );
        assert_eq!(out.proof, "error");
        assert_eq!(out.text, "The string to replace was not found in a.txt.");
    }

    #[test]
    fn twice_is_refused_by_count() {
        let ws = TempWorkspace::new();
        std::fs::write(ws.root.join("a.txt"), "cat and cat").unwrap();
        let config = test_config(&ws.root);
        let out = run(
            &config,
            &json!({"file_path": "a.txt", "old_string": "cat", "new_string": "dog"}),
        );
        assert_eq!(out.proof, "error");
        assert_eq!(
            out.text,
            "That string appears 2 times in a.txt; Edit needs it to appear exactly once."
        );
        assert_eq!(
            std::fs::read_to_string(ws.root.join("a.txt")).unwrap(),
            "cat and cat"
        );
    }

    #[test]
    fn escape_is_refused() {
        let ws = TempWorkspace::new();
        let config = test_config(&ws.root);
        let out = run(
            &config,
            &json!({"file_path": "../a.txt", "old_string": "x", "new_string": "y"}),
        );
        assert_eq!(out.proof, "refused");
        assert!(out.text.contains("only work inside the workspace folder"));
    }
}
