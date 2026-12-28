//! bg_kill: kill a background shell process by its id
//! (the original's BgKillTool wording, one for one).

use serde_json::Value;

use crate::bgstore;
use crate::config::ShellToolsConfig;
use crate::runner::CommandRunner;
use crate::tools::ShellToolOutcome;

/// Run bg_kill.
pub fn run(
    config: &ShellToolsConfig,
    _runner: &dyn CommandRunner,
    arguments: &Value,
) -> ShellToolOutcome {
    let Some(id) = arguments.get("id").and_then(Value::as_u64) else {
        return ShellToolOutcome::refused("Missing required argument: id");
    };
    let entries = bgstore::list(config);
    let Some(entry) = entries.iter().find(|entry| entry.id == id) else {
        return ShellToolOutcome::error(format!("No background process with id {id}."));
    };
    if entry.finished_at_ms.is_some() {
        return ShellToolOutcome::ok(format!(
            "Background process {} already {} (exit {}).",
            id,
            entry.termination.as_deref().unwrap_or("exited"),
            entry
                .exit_code
                .map(|code| code.to_string())
                .unwrap_or_else(|| "unknown".to_owned())
        ));
    }
    if bgstore::kill(config, id) {
        ShellToolOutcome::ok(format!("Killed background process {id}."))
    } else {
        ShellToolOutcome::error(format!("Failed to kill process {id}."))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{test_config, FakeRunner, TempRoot};
    use serde_json::json;

    #[test]
    fn kill_a_running_job() {
        let temp = TempRoot::new();
        let config = test_config(&temp.root);
        let runner = FakeRunner::new(vec![]);
        crate::bgstore::start(&config, "sleep 30").unwrap();
        let out = run(&config, &runner, &json!({"id": 1}));
        assert!(!out.is_error, "{}", out.text);
        assert_eq!(out.text, "Killed background process 1.");
        let again = run(&config, &runner, &json!({"id": 1}));
        assert!(again.text.contains("already killed"), "{}", again.text);
    }

    #[test]
    fn unknown_id_is_an_error() {
        let temp = TempRoot::new();
        let config = test_config(&temp.root);
        let runner = FakeRunner::new(vec![]);
        let out = run(&config, &runner, &json!({"id": 42}));
        assert!(out.is_error);
        assert_eq!(out.text, "No background process with id 42.");
    }
}
