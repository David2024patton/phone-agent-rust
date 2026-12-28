//! The family surface: the OpenAI style tool definitions
//! and the one run_tool entry the agent loop calls.
//!
//! run_tool refuses, with a plain reason, when the name
//! is not a shell tool, when the master switch is off, or
//! when the tool toggle is off. The production runner is
//! built from the config here; tests call run_tool_with
//! with a fake runner.

use serde_json::{json, Value};

use crate::config::ShellToolsConfig;
use crate::contract::{spec_for, TOOL_SPECS};
use crate::diag;
use crate::runner::{CommandRunner, ProcessRunner};

/// The outcome of running one shell tool.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct ShellToolOutcome {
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

impl ShellToolOutcome {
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
}

fn parameters_for(name: &str) -> (Value, Vec<&'static str>) {
    let string = |description: &str| json!({"type": "string", "description": description});
    match name {
        "shell_background" => (
            json!({
                "command": string("The shell command to run in the background."),
                "access": string("auto (default), shizuku, or root. This build runs background jobs as the app; shizuku and root name privileged routes that are not connected in this build and are refused plainly rather than silently falling back.")
            }),
            vec!["command"],
        ),
        "bg_list" => (
            json!({
                "scope": string("chat (default), workspace, or all. Older jobs without chat ownership are shown only in workspace/all.")
            }),
            vec![],
        ),
        "bg_kill" => (
            json!({
                "id": {"type": "integer", "description": "The process id returned by shell_background."}
            }),
            vec!["id"],
        ),
        "pkg_install" => (
            json!({
                "packages": {
                    "type": "array",
                    "items": {"type": "string", "description": "Package name to install"},
                    "description": "List of package names to install, e.g. [\"ripgrep\", \"jq\"]."
                },
                "reason": string("Short explanation of why these packages are needed for the current task.")
            }),
            vec!["packages"],
        ),
        "pkg_search" => (
            json!({
                "query": string("Keyword or package name to search for.")
            }),
            vec!["query"],
        ),
        "read_logcat" => (
            json!({
                "lines": {"type": "integer", "description": "How many recent lines to return (default from settings, capped)."},
                "tag": string("Optional log tag to filter to."),
                "priority": string("Optional minimum priority: V, D, I, W, E, or F.")
            }),
            vec![],
        ),
        "device_owner_shell" => (
            json!({
                "command": string("The shell command to run through the device owner route.")
            }),
            vec!["command"],
        ),
        "android_sdk_install" => (
            json!({
                "platform": {"type": "integer", "description": "The Android platform (API level) to install android.jar for."},
                "gradle": string("Pass \"true\" to also install the gradle package."),
                "reason": string("Short explanation of why the SDK is needed for the current task.")
            }),
            vec![],
        ),
        _ => (json!({}), vec![]),
    }
}

/// The OpenAI style tool definitions for the family,
/// filtered by the master switch and the per tool
/// toggles, in contract table order.
pub fn tool_definitions(config: &ShellToolsConfig) -> Value {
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

/// Run one shell tool through the production runner.
pub fn run_tool(name: &str, arguments: &Value, config: &ShellToolsConfig) -> ShellToolOutcome {
    let runner = ProcessRunner::from_config(config);
    run_tool_with(name, arguments, config, &runner)
}

/// Run one shell tool through the given runner (the test
/// seam). The master switch and the tool toggle gate
/// every call before any work starts.
pub fn run_tool_with(
    name: &str,
    arguments: &Value,
    config: &ShellToolsConfig,
    runner: &dyn CommandRunner,
) -> ShellToolOutcome {
    let Some(spec) = spec_for(name) else {
        return ShellToolOutcome::refused(format!("{name} is not a shell tool."));
    };
    if !config.master_enabled {
        return ShellToolOutcome::refused("The shell tools are turned off.");
    }
    if !config.enabled(name) {
        return ShellToolOutcome::refused(format!(
            "The {} tool is turned off in Settings.",
            spec.title
        ));
    }
    let mut outcome = match name {
        "shell_background" => crate::shell_background::run(config, runner, arguments),
        "bg_list" => crate::bg_list::run(config, runner, arguments),
        "bg_kill" => crate::bg_kill::run(config, runner, arguments),
        "pkg_install" => crate::pkg_install::run(config, runner, arguments),
        "pkg_search" => crate::pkg_search::run(config, runner, arguments),
        "pkg_list" => crate::pkg_list::run(config, runner, arguments),
        "read_logcat" => crate::read_logcat::run(config, runner, arguments),
        "device_owner_shell" => crate::device_owner_shell::run(config, runner, arguments),
        "android_sdk_install" => crate::android_sdk_install::run(config, runner, arguments),
        "env_status" => crate::env_status::run(config, runner, arguments),
        "doctor" => crate::doctor::run(config, runner, arguments),
        _ => ShellToolOutcome::refused(format!("{name} is not a shell tool.")),
    };
    outcome
        .notices
        .push(diag::finished_line(name, outcome.proof));
    outcome
}

/// Read a string argument in any of the shapes the
/// original accepted (string, boolean, or number).
pub(crate) fn arg_string(arguments: &Value, key: &str) -> Option<String> {
    match arguments.get(key) {
        Some(Value::String(text)) => Some(text.clone()),
        Some(Value::Bool(flag)) => Some(flag.to_string()),
        Some(Value::Number(number)) => Some(number.to_string()),
        _ => None,
    }
}

/// Read a "true" flag argument in either shape.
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
    use crate::test_support::{test_config, FakeRunner, TempRoot};

    #[test]
    fn definitions_carry_the_read_tools_by_default() {
        let config = ShellToolsConfig::default();
        let defs = tool_definitions(&config);
        let rows = defs.as_array().unwrap();
        assert_eq!(rows.len(), 6);
        let names: Vec<&str> = rows
            .iter()
            .map(|row| row["function"]["name"].as_str().unwrap())
            .collect();
        assert_eq!(
            names,
            [
                "bg_list",
                "pkg_search",
                "pkg_list",
                "read_logcat",
                "env_status",
                "doctor"
            ]
        );
    }

    #[test]
    fn master_switch_empties_definitions_and_refuses() {
        let temp = TempRoot::new();
        let mut config = test_config(&temp.root);
        config.master_enabled = false;
        assert_eq!(tool_definitions(&config), json!([]));
        let runner = FakeRunner::new(vec![]);
        let out = run_tool_with("bg_list", &json!({}), &config, &runner);
        assert_eq!(out.proof, "refused");
    }

    #[test]
    fn unknown_names_refuse() {
        let temp = TempRoot::new();
        let config = test_config(&temp.root);
        let runner = FakeRunner::new(vec![]);
        let out = run_tool_with("shell", &json!({}), &config, &runner);
        assert_eq!(out.proof, "refused");
        assert!(out.text.contains("not a shell tool"));
    }
}
