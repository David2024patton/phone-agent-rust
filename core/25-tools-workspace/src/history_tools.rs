//! The FileHistory and FileRestore tools (KG24, the
//! original's file_history and file_restore).
//!
//! FileHistory is read only: it lists the saved versions
//! of one workspace file, newest first, capped by the
//! configured list cap. FileRestore is world acting: it
//! rewinds one file to a saved version, missing only by
//! default, with an exact current SHA-256 required to
//! overwrite an existing file.

use serde_json::Value;

use crate::config::WorkspaceConfig;
use crate::history;
use crate::paths::{file_path_arg, relative_display, resolve_in_workspace};
use crate::tools::WorkspaceToolOutcome;

/// Run the FileHistory tool.
pub fn run_list(config: &WorkspaceConfig, arguments: &Value) -> WorkspaceToolOutcome {
    let Some(arg) = file_path_arg(arguments) else {
        return WorkspaceToolOutcome::refused("FileHistory needs a file path.");
    };
    let path = match resolve_in_workspace(&config.root, arg) {
        Ok(path) => path,
        Err(reason) => return WorkspaceToolOutcome::refused(reason),
    };
    let relative = relative_display(&config.root, &path);
    let versions = history::versions(config, &relative);
    if versions.is_empty() {
        return WorkspaceToolOutcome::ok(format!("No saved versions for {relative}."));
    }
    let lines: Vec<String> = versions
        .iter()
        .take(config.history_list_max as usize)
        .map(|v| {
            format!(
                "{} | {} | {} | SHA-256 {} | {}",
                v.id,
                v.created_at_ms,
                if v.deleted {
                    "deleted".to_string()
                } else {
                    format!("{} bytes", v.bytes)
                },
                v.sha256,
                v.reason
            )
        })
        .collect();
    WorkspaceToolOutcome::ok(lines.join("\n"))
}

/// Run the FileRestore tool: the rewind.
pub fn run_restore(config: &WorkspaceConfig, arguments: &Value) -> WorkspaceToolOutcome {
    let Some(arg) = file_path_arg(arguments) else {
        return WorkspaceToolOutcome::refused("FileRestore needs a file path.");
    };
    let Some(version) = arguments.get("version").and_then(Value::as_str) else {
        return WorkspaceToolOutcome::refused("FileRestore needs a version id.");
    };
    let expected = arguments
        .get("expected_sha256")
        .and_then(Value::as_str)
        .unwrap_or("missing");
    let path = match resolve_in_workspace(&config.root, arg) {
        Ok(path) => path,
        Err(reason) => return WorkspaceToolOutcome::refused(reason),
    };
    let relative = relative_display(&config.root, &path);
    match history::restore(config, &path, &relative, version, expected) {
        Ok(restored) => {
            let mut outcome = WorkspaceToolOutcome::ok(format!(
                "Restored {relative} ({} bytes; SHA-256 {}).",
                restored.bytes, restored.sha256
            ));
            outcome.notices.push(crate::diag::diag_line(
                crate::diag::EVENT_RESTORE_DONE,
                "executed",
            ));
            outcome
        }
        Err(reason) => WorkspaceToolOutcome::error(reason),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{test_config, TempWorkspace};
    use serde_json::json;

    #[test]
    fn history_then_restore_rewinds_the_file() {
        let ws = TempWorkspace::new();
        let file = ws.root.join("a.txt");
        std::fs::write(&file, "earlier").unwrap();
        let config = test_config(&ws.root);
        // Edit through the tool path: this checkpoints.
        let out = crate::tools::run_tool(
            "Edit",
            &json!({"file_path": "a.txt", "old_string": "earlier", "new_string": "later"}),
            &config,
        );
        assert!(!out.is_error, "{}", out.text);
        let listed = run_list(&config, &json!({"file_path": "a.txt"}));
        assert!(!listed.is_error, "{}", listed.text);
        let version_id = listed.text.split(' ').next().unwrap().to_string();
        let current = crate::history::sha256_hex(b"later");
        let out = run_restore(
            &config,
            &json!({"file_path": "a.txt", "version": version_id, "expected_sha256": current}),
        );
        assert!(!out.is_error, "{}", out.text);
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "earlier");
    }

    #[test]
    fn empty_history_is_a_plain_line() {
        let ws = TempWorkspace::new();
        let config = test_config(&ws.root);
        let out = run_list(&config, &json!({"file_path": "a.txt"}));
        assert_eq!(out.text, "No saved versions for a.txt.");
    }
}
