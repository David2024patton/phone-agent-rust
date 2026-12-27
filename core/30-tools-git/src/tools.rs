//! The family surface: the OpenAI style tool definitions
//! and the one run_tool entry the agent loop calls.
//!
//! run_tool refuses, with a plain reason, when the name
//! is not a git tool, when the master switch is off, or
//! when the tool toggle is off. The production runner is
//! built from the config here; tests call run_tool_with
//! with a fake runner.

use serde_json::{json, Value};

use crate::config::GitConfig;
use crate::contract::{spec_for, TOOL_SPECS};
use crate::diag;
use crate::result::ShapedResult;
use crate::run::GitUnavailable;
use crate::runner::{CommandRunner, ProcessRunner};

/// The outcome of running one git tool.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct GitToolOutcome {
    /// Plain text the model can use.
    pub text: String,
    /// True when the call could not run or failed.
    pub is_error: bool,
    /// How the call ended: executed, refused, or error.
    pub proof: &'static str,
    /// Plain diag lines raised while the call ran, for
    /// the shell to write to the diag log. Event names
    /// and proof words only, never a value from a call.
    pub notices: Vec<String>,
}

impl GitToolOutcome {
    /// A successful run.
    pub fn ok(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            is_error: false,
            proof: "executed",
            notices: Vec::new(),
        }
    }

    /// A plain refusal: the call was not run, and the
    /// text says why.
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

    /// Wrap a shaped git result: success stays a success,
    /// a shaped failure is an error outcome carrying the
    /// shaped text (which ends with its exit code line).
    pub fn from_shaped(shaped: ShapedResult) -> Self {
        if shaped.ok {
            Self::ok(shaped.output)
        } else {
            Self::error(shaped.output)
        }
    }

    /// Wrap a run result: the unavailable answer is an
    /// error outcome carrying the plain sentence, with
    /// the unavailable diag line attached.
    pub fn from_run(result: Result<ShapedResult, GitUnavailable>) -> Self {
        match result {
            Ok(shaped) => Self::from_shaped(shaped),
            Err(unavailable) => {
                let mut outcome = Self::error(unavailable.0);
                outcome.notices.push(diag::unavailable_line());
                outcome
            }
        }
    }
}

fn parameters_for(name: &str) -> (Value, Vec<&'static str>) {
    let string = |description: &str| json!({"type": "string", "description": description});
    match name {
        "git_diff" => (
            json!({
                "path": string("Optional file path to limit the diff to."),
                "staged": string("Pass \"true\" to diff staged changes instead of unstaged.")
            }),
            vec![],
        ),
        "git_commit" => (
            json!({
                "message": string("The commit message.")
            }),
            vec!["message"],
        ),
        "git_log" => (
            json!({
                "limit": {"type": "integer", "description": "Maximum number of commits (default 20, max 100)."},
                "path": string("Optional file or directory filter within the workspace repository; does not select another repository."),
                "stat": string("Pass \"true\" to append a per-commit change summary (--stat).")
            }),
            vec![],
        ),
        "git_show" => (
            json!({
                "hash": string("Commit hash or ref (default HEAD)."),
                "no_patch": string("Pass \"true\" to omit the diff and show message + stats only.")
            }),
            vec![],
        ),
        "git_branch" => (
            json!({
                "all": string("Pass \"true\" to include remote-tracking branches.")
            }),
            vec![],
        ),
        "git_branch_manage" => (
            json!({
                "action": string("create | delete (required)."),
                "name": string("The branch name (required)."),
                "force": string("delete only: pass \"true\" to delete even if unmerged (-D).")
            }),
            vec!["action", "name"],
        ),
        "git_checkout" => (
            json!({
                "branch": string("Branch to switch to (or to restore paths from)."),
                "create": string("Pass \"true\" to create the branch before switching (-b)."),
                "paths": {
                    "type": "array",
                    "items": {"type": "string", "description": "File path to restore."},
                    "description": "Paths to restore from the branch (or to reset if no branch is given). Discards uncommitted changes to them."
                }
            }),
            vec![],
        ),
        "git_push" => (
            json!({
                "remote": string("Remote name (default origin)."),
                "branch": string("Branch to push (default: the current branch).")
            }),
            vec![],
        ),
        "git_pull" => (
            json!({
                "remote": string("Remote name (default origin)."),
                "mode": string("ff-only (default) | merge | rebase.")
            }),
            vec![],
        ),
        _ => (json!({}), vec![]),
    }
}

/// The OpenAI style tool definitions for the family,
/// filtered by the master switch and the per tool
/// toggles, in contract table order.
pub fn tool_definitions(config: &GitConfig) -> Value {
    if !config.master_enabled {
        return json!([]);
    }
    let rows: Vec<Value> = TOOL_SPECS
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
                        "required": required,
                    },
                },
            })
        })
        .collect();
    Value::Array(rows)
}

/// Run one git tool through the production runner.
pub fn run_tool(name: &str, arguments: &Value, config: &GitConfig) -> GitToolOutcome {
    let runner = ProcessRunner::from_config(config);
    run_tool_with(name, arguments, config, &runner)
}

/// Run one git tool through the given runner (the test
/// seam). The master switch and the tool toggle gate
/// every call before any command is built.
pub fn run_tool_with(
    name: &str,
    arguments: &Value,
    config: &GitConfig,
    runner: &dyn CommandRunner,
) -> GitToolOutcome {
    let Some(spec) = spec_for(name) else {
        return GitToolOutcome::refused(format!("{name} is not a git tool."));
    };
    if !config.master_enabled {
        return GitToolOutcome::refused("The git tools are turned off.");
    }
    if !config.enabled(name) {
        return GitToolOutcome::refused(format!(
            "The {} tool is turned off in Settings.",
            spec.title
        ));
    }
    let mut outcome = match name {
        "git_status" => crate::status::run(config, runner, arguments),
        "git_diff" => crate::diff::run(config, runner, arguments),
        "git_commit" => crate::commit::run(config, runner, arguments),
        "git_log" => crate::log::run(config, runner, arguments),
        "git_show" => crate::show::run(config, runner, arguments),
        "git_branch" => crate::branch::run(config, runner, arguments),
        "git_branch_manage" => crate::branch_manage::run(config, runner, arguments),
        "git_checkout" => crate::checkout::run(config, runner, arguments),
        "git_push" => crate::push::run(config, runner, arguments),
        "git_pull" => crate::pull::run(config, runner, arguments),
        _ => GitToolOutcome::refused(format!("{name} is not a git tool.")),
    };
    outcome
        .notices
        .push(diag::finished_line(name, outcome.proof));
    outcome
}

/// Read a string argument the original read as a plain
/// content value (its tools took booleans as the string
/// "true" as well as real booleans).
pub(crate) fn arg_string(arguments: &Value, key: &str) -> Option<String> {
    match arguments.get(key) {
        Some(Value::String(text)) => Some(text.clone()),
        Some(Value::Bool(flag)) => Some(flag.to_string()),
        Some(Value::Number(number)) => Some(number.to_string()),
        _ => None,
    }
}

/// Read a "true" flag argument in either of the shapes
/// the original accepted.
pub(crate) fn arg_flag(arguments: &Value, key: &str) -> bool {
    match arguments.get(key) {
        Some(Value::Bool(flag)) => *flag,
        Some(Value::String(text)) => text.eq_ignore_ascii_case("true"),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{test_config, FakeRunner, TempRepo};

    #[test]
    fn definitions_carry_the_read_tools_by_default() {
        let config = GitConfig::default();
        let defs = tool_definitions(&config);
        let rows = defs.as_array().unwrap();
        assert_eq!(rows.len(), 5);
        let names: Vec<&str> = rows
            .iter()
            .map(|row| row["function"]["name"].as_str().unwrap())
            .collect();
        assert_eq!(
            names,
            [
                "git_status",
                "git_diff",
                "git_log",
                "git_show",
                "git_branch"
            ]
        );
    }

    #[test]
    fn master_switch_empties_definitions_and_refuses() {
        let repo = TempRepo::new();
        let mut config = test_config(&repo.root);
        config.master_enabled = false;
        assert_eq!(tool_definitions(&config), json!([]));
        let runner = FakeRunner::new(vec![]);
        let out = run_tool_with("git_status", &json!({}), &config, &runner);
        assert_eq!(out.proof, "refused");
        assert!(runner.calls().is_empty());
    }

    #[test]
    fn unknown_names_refuse() {
        let repo = TempRepo::new();
        let config = test_config(&repo.root);
        let runner = FakeRunner::new(vec![]);
        let out = run_tool_with("git_clone", &json!({}), &config, &runner);
        assert_eq!(out.proof, "refused");
        assert!(out.text.contains("not a git tool"));
    }
}
