//! The family surface: the OpenAI style tool definitions
//! and the one run_tool entry the agent loop calls.
//!
//! run_tool refuses, with a plain reason, when the name is
//! not a workspace tool, when the master switch is off, or
//! when the tool toggle is off.

use serde_json::{json, Value};

use crate::config::WorkspaceConfig;
use crate::contract::{spec_for, TOOL_SPECS};

/// The outcome of running one workspace tool.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct WorkspaceToolOutcome {
    /// Plain text the model can use.
    pub text: String,
    /// True when the call could not run or failed.
    pub is_error: bool,
    /// How the call ended: executed, refused, or error.
    pub proof: &'static str,
    /// Plain diag lines raised while the call ran, for
    /// the shell to write to the diag log. Empty for
    /// almost every call; Bash adds one line when a
    /// command is still running past the notice
    /// threshold, so a long call stays visible without
    /// being stopped.
    pub notices: Vec<String>,
}

impl WorkspaceToolOutcome {
    /// A successful run.
    pub fn ok(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            is_error: false,
            proof: "executed",
            notices: Vec::new(),
        }
    }

    /// A plain refusal: the call was not run, and the text
    /// says why.
    pub fn refused(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            is_error: true,
            proof: "refused",
            notices: Vec::new(),
        }
    }

    /// A failure while running.
    pub fn error(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            is_error: true,
            proof: "error",
            notices: Vec::new(),
        }
    }
}

fn parameters_for(name: &str) -> (Value, Vec<&'static str>) {
    let string = |description: &str| json!({"type": "string", "description": description});
    let file_path = string("The path of the file, relative to the workspace root.");
    let path_alias = string(
        "Accepted alias for file_path: the path of the file, relative to the workspace root.",
    );
    match name {
        "Glob" => (
            json!({
                "pattern": string("The glob pattern to match, such as **/*.txt. Relative to the workspace root."),
                "path": string("The folder to search in, relative to the workspace root. Optional, defaults to the workspace root.")
            }),
            vec!["pattern"],
        ),
        "Read" => (
            json!({
                "file_path": file_path,
                "path": path_alias
            }),
            vec![],
        ),
        "Write" => (
            json!({
                "file_path": file_path.clone(),
                "path": path_alias,
                "content": string("The full text content to write to the file.")
            }),
            vec!["content"],
        ),
        "Edit" => (
            json!({
                "file_path": file_path,
                "path": path_alias,
                "old_string": string("The exact string to replace. It must appear exactly once in the file."),
                "new_string": string("The string to put in its place.")
            }),
            vec!["old_string", "new_string"],
        ),
        "MultiEdit" => (
            json!({
                "file_path": file_path.clone(),
                "path": path_alias.clone(),
                "edits": {
                    "type": "array",
                    "description": "Ordered edits: each has old_string, new_string, and optional replace_all.",
                    "items": {"type": "object", "properties": {"old_string": {"type": "string"}, "new_string": {"type": "string"}, "replace_all": {"type": "boolean"}}}
                }
            }),
            vec!["edits"],
        ),
        "ApplyPatch" => (
            json!({
                "patch": string("The complete unified diff text."),
                "dry_run": {"type": "boolean", "description": "Validate only, write nothing. Optional."}
            }),
            vec!["patch"],
        ),
        "FileHistory" => (
            json!({"file_path": file_path.clone(), "path": path_alias.clone()}),
            vec![],
        ),
        "FileRestore" => (
            json!({
                "file_path": file_path,
                "path": path_alias,
                "version": string("Version id returned by FileHistory for this path."),
                "expected_sha256": string("Current file SHA-256, or missing (the default).")
            }),
            vec!["version"],
        ),
        "Bash" => (
            json!({
                "command": string("The shell command to run with the workspace as its working directory."),
                "description": string("A plain one line description of what the command does. Optional.")
            }),
            vec!["command"],
        ),
        "NoteWrite" => (
            json!({
                "content": string("Text to write."),
                "mode": string("'append' (default) adds to the file; 'replace' overwrites it."),
                "topic": string("Optional topic name (already lowercase a-z, 0-9, '-' or '_'; anything else is refused, not renamed). Writes to .harness/memory/<topic>.md instead of the core note file.")
            }),
            vec!["content"],
        ),
        "NoteRead" => (
            json!({
                "topic": string("Optional topic file (as listed by the run context or a no-argument call).")
            }),
            vec![],
        ),
        "NoteList" => (json!({}), vec![]),
        "NoteSearch" => (
            json!({
                "query": string("Text to search for (case-insensitive).")
            }),
            vec!["query"],
        ),
        "MakePdf" => (
            json!({
                "file_path": file_path,
                "path": path_alias,
                "title": string("The document title, also its first heading. Optional."),
                "author": string("The document author, written into the PDF metadata. Optional."),
                "sections": {
                    "type": "array",
                    "description": "The sections in order. Each section is an object with an optional heading, paragraphs (a list of strings), bullets (a list of strings), tables (a list of objects with a header list and rows, each row a list of cell strings), and page_break_before (true when the section starts on a new page).",
                    "items": {
                        "type": "object",
                        "properties": {
                            "heading": {"type": "string"},
                            "paragraphs": {"type": "array", "items": {"type": "string"}},
                            "bullets": {"type": "array", "items": {"type": "string"}},
                            "tables": {
                                "type": "array",
                                "items": {
                                    "type": "object",
                                    "properties": {
                                        "header": {"type": "array", "items": {"type": "string"}},
                                        "rows": {"type": "array", "items": {"type": "array", "items": {"type": "string"}}}
                                    }
                                }
                            },
                            "page_break_before": {"type": "boolean"}
                        }
                    }
                }
            }),
            vec![],
        ),
        _ => (json!({}), vec![]),
    }
}

/// The OpenAI style tools array for this family: only
/// tools whose toggle is on, and an empty array when the
/// master switch is off.
pub fn tool_definitions(config: &WorkspaceConfig) -> Value {
    if !config.master_enabled {
        return json!([]);
    }
    let tools: Vec<Value> = TOOL_SPECS
        .iter()
        .filter(|spec| config.enabled(spec.name))
        .map(|spec| {
            let (properties, required) = parameters_for(spec.name);
            json!({
                "type": "function",
                "function": {
                    "name": spec.name,
                    "description": spec.description,
                    "parameters": {
                        "type": "object",
                        "properties": properties,
                        "required": required
                    }
                }
            })
        })
        .collect();
    Value::Array(tools)
}

/// Run one workspace tool by name.
pub fn run_tool(name: &str, arguments: &Value, config: &WorkspaceConfig) -> WorkspaceToolOutcome {
    let Some(spec) = spec_for(name) else {
        return WorkspaceToolOutcome::refused(format!("Unknown workspace tool \"{name}\"."));
    };
    if !config.master_enabled || !config.enabled(name) {
        return WorkspaceToolOutcome::refused(format!("The {} tool is turned off.", spec.name));
    }
    if name.starts_with("Note") && !config.notes_enabled {
        return WorkspaceToolOutcome::refused(format!(
            "The {} tool is turned off: workspace notes are switched off.",
            spec.name
        ));
    }
    match name {
        "Glob" => crate::glob::run(config, arguments),
        "Read" => crate::read::run(config, arguments),
        "Write" => crate::write::run(config, arguments),
        "Edit" => crate::edit::run(config, arguments),
        "MultiEdit" => crate::multi_edit::run(config, arguments),
        "ApplyPatch" => crate::patch::run(config, arguments),
        "FileHistory" => crate::history_tools::run_list(config, arguments),
        "FileRestore" => crate::history_tools::run_restore(config, arguments),
        "Bash" => crate::bash::run(config, arguments),
        "NoteWrite" => crate::notes_tools::run_write(config, arguments),
        "NoteRead" => crate::notes_tools::run_read(config, arguments),
        "NoteList" => crate::notes_tools::run_list(config, arguments),
        "NoteSearch" => crate::notes_tools::run_search(config, arguments),
        "MakePdf" => crate::makepdf::run(config, arguments),
        _ => WorkspaceToolOutcome::refused(format!("Unknown workspace tool \"{name}\".")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{test_config, TempWorkspace};

    fn names_in(definitions: &Value) -> Vec<String> {
        definitions
            .as_array()
            .unwrap()
            .iter()
            .map(|tool| tool["function"]["name"].as_str().unwrap().to_string())
            .collect()
    }

    #[test]
    fn definitions_honor_toggles_and_master() {
        let ws = TempWorkspace::new();
        let config = test_config(&ws.root);
        assert_eq!(
            names_in(&tool_definitions(&config)),
            [
                "Glob",
                "Read",
                "Write",
                "Edit",
                "MultiEdit",
                "ApplyPatch",
                "FileHistory",
                "FileRestore",
                "Bash",
                "NoteWrite",
                "NoteRead",
                "NoteList",
                "NoteSearch",
                "MakePdf"
            ]
        );
        // Class defaults alone give only the read tools.
        let config = WorkspaceConfig {
            root: ws.root.clone(),
            ..WorkspaceConfig::default()
        };
        assert_eq!(
            names_in(&tool_definitions(&config)),
            [
                "Glob",
                "Read",
                "FileHistory",
                "NoteRead",
                "NoteList",
                "NoteSearch"
            ]
        );
        // One toggle off omits that tool.
        let mut config = test_config(&ws.root);
        config.enabled.insert("Bash".to_string(), false);
        assert!(!names_in(&tool_definitions(&config)).contains(&"Bash".to_string()));
        // Master off yields an empty array.
        let mut config = test_config(&ws.root);
        config.master_enabled = false;
        assert_eq!(tool_definitions(&config), json!([]));
    }

    #[test]
    fn disabled_and_unknown_tools_are_refused() {
        let ws = TempWorkspace::new();
        let mut config = test_config(&ws.root);
        config.enabled.insert("Write".to_string(), false);
        let out = run_tool(
            "Write",
            &json!({"file_path": "a.txt", "content": "x"}),
            &config,
        );
        assert_eq!(out.proof, "refused");
        assert_eq!(out.text, "The Write tool is turned off.");
        let mut config = test_config(&ws.root);
        config.master_enabled = false;
        let out = run_tool("Read", &json!({"file_path": "a.txt"}), &config);
        assert_eq!(out.text, "The Read tool is turned off.");
        let config = test_config(&ws.root);
        let out = run_tool("Nope", &json!({}), &config);
        assert_eq!(out.proof, "refused");
        assert_eq!(out.text, "Unknown workspace tool \"Nope\".");
    }

    #[test]
    fn run_tool_dispatches() {
        let ws = TempWorkspace::new();
        let config = test_config(&ws.root);
        let out = run_tool(
            "Write",
            &json!({"file_path": "a.txt", "content": "hi"}),
            &config,
        );
        assert_eq!(out.text, "Wrote 2 bytes to a.txt.");
        let out = run_tool("Read", &json!({"file_path": "a.txt"}), &config);
        assert_eq!(out.text, "hi");
        let out = run_tool("Glob", &json!({"pattern": "*.txt"}), &config);
        assert!(out.text.contains("a.txt"), "{}", out.text);
    }
}
