//! The Write tool: create or replace one text file in
//! the workspace.
//!
//! Parent folders are created as needed. The content is
//! written to a sibling temp file first and renamed over
//! the target, so a failed write never leaves a half
//! written file behind.

use serde_json::Value;

use crate::config::WorkspaceConfig;
use crate::paths::{file_path_arg, relative_display, resolve_in_workspace};
use crate::tools::WorkspaceToolOutcome;

/// Run the Write tool.
pub fn run(config: &WorkspaceConfig, arguments: &Value) -> WorkspaceToolOutcome {
    let Some(arg) = file_path_arg(arguments) else {
        return WorkspaceToolOutcome::refused("Write needs a file path.");
    };
    let Some(content) = arguments.get("content").and_then(Value::as_str) else {
        return WorkspaceToolOutcome::refused("Write needs the file content.");
    };
    if content.len() > config.write_max_bytes as usize {
        return WorkspaceToolOutcome::refused(format!(
            "That content is {} bytes, over the {} byte limit for one file, so Write stopped.",
            content.len(),
            config.write_max_bytes
        ));
    }
    let path = match resolve_in_workspace(&config.root, arg) {
        Ok(path) => path,
        Err(reason) => return WorkspaceToolOutcome::refused(reason),
    };
    let relative = relative_display(&config.root, &path);
    if path.is_dir() {
        return WorkspaceToolOutcome::refused(format!(
            "{relative} is a folder, not a file, so Write stopped."
        ));
    }
    if let Some(parent) = path.parent() {
        if let Err(e) = std::fs::create_dir_all(parent) {
            return WorkspaceToolOutcome::error(format!(
                "The folders for {relative} could not be created: {e}"
            ));
        }
    }
    if let Err(reason) = crate::history::record(config, &path, &relative, "before write", false) {
        return WorkspaceToolOutcome::error(reason);
    }
    let Some(file_name) = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
    else {
        return WorkspaceToolOutcome::refused("Write needs a file path.");
    };
    let temp = path.with_file_name(format!(".{file_name}.tmp-{}", std::process::id()));
    if let Err(e) = std::fs::write(&temp, content.as_bytes()) {
        return WorkspaceToolOutcome::error(format!(
            "The file at {relative} could not be written: {e}"
        ));
    }
    if let Err(e) = std::fs::rename(&temp, &path) {
        let _ = std::fs::remove_file(&temp);
        return WorkspaceToolOutcome::error(format!(
            "The file at {relative} could not be written: {e}"
        ));
    }
    WorkspaceToolOutcome::ok(format!("Wrote {} bytes to {relative}.", content.len()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{test_config, TempWorkspace};
    use serde_json::json;

    #[test]
    fn create_new_and_replace_existing() {
        let ws = TempWorkspace::new();
        let config = test_config(&ws.root);
        let out = run(&config, &json!({"file_path": "a.txt", "content": "first"}));
        assert_eq!(out.text, "Wrote 5 bytes to a.txt.");
        assert_eq!(
            std::fs::read_to_string(ws.root.join("a.txt")).unwrap(),
            "first"
        );
        let out = run(
            &config,
            &json!({"file_path": "a.txt", "content": "second draft"}),
        );
        assert_eq!(out.text, "Wrote 12 bytes to a.txt.");
        assert_eq!(
            std::fs::read_to_string(ws.root.join("a.txt")).unwrap(),
            "second draft"
        );
    }

    #[test]
    fn nested_parents_are_created() {
        let ws = TempWorkspace::new();
        let config = test_config(&ws.root);
        let out = run(
            &config,
            &json!({"path": "deep/nested/a.txt", "content": "x"}),
        );
        assert_eq!(out.text, "Wrote 1 bytes to deep/nested/a.txt.");
        assert!(ws.root.join("deep/nested/a.txt").is_file());
    }

    #[test]
    fn oversize_and_escape_are_refused() {
        let ws = TempWorkspace::new();
        let mut config = test_config(&ws.root);
        config.write_max_bytes = 3;
        let out = run(&config, &json!({"file_path": "a.txt", "content": "four"}));
        assert_eq!(out.proof, "refused");
        assert!(out.text.contains("3 byte limit"), "{}", out.text);
        assert!(!ws.root.join("a.txt").exists());
        let out = run(&config, &json!({"file_path": "../a.txt", "content": "x"}));
        assert_eq!(out.proof, "refused");
        let out = run(&config, &json!({"file_path": "a.txt"}));
        assert_eq!(out.text, "Write needs the file content.");
    }
}
