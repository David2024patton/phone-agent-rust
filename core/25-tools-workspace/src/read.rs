//! The Read tool: read one text file in the workspace.
//!
//! Binary data is refused: when the bytes up to the cap
//! hold a NUL byte or are not valid UTF-8, the file is not
//! text. A file bigger than the read cap returns its first
//! cap bytes plus a plain note saying it stopped.

use serde_json::Value;

use crate::config::WorkspaceConfig;
use crate::paths::{file_path_arg, relative_display, resolve_in_workspace};
use crate::tools::WorkspaceToolOutcome;

/// The plain refusal every text reader in the family
/// shares for binary data.
pub(crate) const BINARY_REFUSAL: &str =
    "That file looks like binary data, not text, so Read stopped.";

/// True when these bytes read as text: no NUL byte and
/// valid UTF-8.
pub(crate) fn looks_like_text(bytes: &[u8]) -> bool {
    !bytes.contains(&0) && std::str::from_utf8(bytes).is_ok()
}

/// Run the Read tool.
pub fn run(config: &WorkspaceConfig, arguments: &Value) -> WorkspaceToolOutcome {
    let Some(arg) = file_path_arg(arguments) else {
        return WorkspaceToolOutcome::refused("Read needs a file path.");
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
            "{relative} is a folder, not a file, so Read stopped."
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
    let cap = config.read_max_bytes as usize;
    let truncated = bytes.len() > cap;
    let slice = if truncated { &bytes[..cap] } else { &bytes[..] };
    if !looks_like_text(slice) {
        return WorkspaceToolOutcome::refused(BINARY_REFUSAL);
    }
    let text = String::from_utf8(slice.to_vec()).expect("checked as UTF-8 above");
    if !truncated {
        return WorkspaceToolOutcome::ok(text);
    }
    let note = format!("[Read stopped at {cap} bytes; the file is bigger.]");
    if text.is_empty() {
        WorkspaceToolOutcome::ok(note)
    } else if text.ends_with('\n') {
        WorkspaceToolOutcome::ok(format!("{text}{note}"))
    } else {
        WorkspaceToolOutcome::ok(format!("{text}\n{note}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{test_config, TempWorkspace};
    use serde_json::json;

    #[test]
    fn round_trip_content() {
        let ws = TempWorkspace::new();
        std::fs::write(ws.root.join("notes.txt"), "hello\nworld\n").unwrap();
        let config = test_config(&ws.root);
        let out = run(&config, &json!({"file_path": "notes.txt"}));
        assert_eq!(out.text, "hello\nworld\n");
        assert!(!out.is_error);
        assert_eq!(out.proof, "executed");
        // The "path" alias works too.
        let out = run(&config, &json!({"path": "notes.txt"}));
        assert_eq!(out.text, "hello\nworld\n");
    }

    #[test]
    fn cap_adds_a_note() {
        let ws = TempWorkspace::new();
        std::fs::write(ws.root.join("big.txt"), "0123456789").unwrap();
        let mut config = test_config(&ws.root);
        config.read_max_bytes = 4;
        let out = run(&config, &json!({"file_path": "big.txt"}));
        assert_eq!(
            out.text,
            "0123\n[Read stopped at 4 bytes; the file is bigger.]"
        );
    }

    #[test]
    fn binary_is_refused() {
        let ws = TempWorkspace::new();
        std::fs::write(ws.root.join("blob.bin"), [0xff, 0x00, 0x01]).unwrap();
        let config = test_config(&ws.root);
        let out = run(&config, &json!({"file_path": "blob.bin"}));
        assert_eq!(out.proof, "refused");
        assert_eq!(out.text, BINARY_REFUSAL);
    }

    #[test]
    fn missing_and_escape_are_plain() {
        let ws = TempWorkspace::new();
        let config = test_config(&ws.root);
        let out = run(&config, &json!({"file_path": "nope.txt"}));
        assert_eq!(out.proof, "error");
        assert_eq!(out.text, "No file at nope.txt in the workspace.");
        let out = run(&config, &json!({"file_path": "../secret.txt"}));
        assert_eq!(out.proof, "refused");
        assert!(out.text.contains("only work inside the workspace folder"));
        let out = run(&config, &json!({}));
        assert_eq!(out.text, "Read needs a file path.");
    }
}
