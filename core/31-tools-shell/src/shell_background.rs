//! shell_background: start a long-running shell command
//! in the background. The job runs as an app child in
//! the workspace folder through the file store; its
//! output goes to its log file. A pinned privileged
//! access (shizuku or root) never silently falls back:
//! those routes are not connected in this build, so the
//! call refuses plainly, the original's pin rule.

use serde_json::Value;

use crate::bgstore;
use crate::config::ShellToolsConfig;
use crate::diag;
use crate::runner::CommandRunner;
use crate::tools::{arg_string, ShellToolOutcome};

/// Run shell_background.
pub fn run(
    config: &ShellToolsConfig,
    _runner: &dyn CommandRunner,
    arguments: &Value,
) -> ShellToolOutcome {
    let Some(command) =
        arg_string(arguments, "command").filter(|command| !command.trim().is_empty())
    else {
        return ShellToolOutcome::refused("Missing required argument: command");
    };
    let access = arg_string(arguments, "access");
    match access.as_deref() {
        None | Some("") | Some("auto") => {}
        Some("shizuku") | Some("root") => {
            return ShellToolOutcome::refused(format!(
                "access={} pins a privileged shell, and no privileged shell is connected \
                 in this build, so the command did not run. It is never silently run \
                 as the app instead; use access=auto to run it as the app.",
                access.as_deref().unwrap_or("")
            ));
        }
        Some(other) => {
            return ShellToolOutcome::refused(format!(
                "access must be auto, shizuku or root, not '{other}'"
            ));
        }
    }
    match bgstore::start(config, &command) {
        Ok(entry) => {
            let preview: String = command
                .chars()
                .take(config.bg_start_preview_chars)
                .collect();
            let mut outcome = ShellToolOutcome::ok(format!(
                "Started background process {}: {}\nLog: {}",
                entry.id, preview, entry.log_path
            ));
            outcome.notices.push(diag::bg_started_line(entry.id));
            outcome
        }
        Err(text) => ShellToolOutcome::error(text),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{test_config, FakeRunner, TempRoot};
    use serde_json::json;

    #[test]
    fn starts_a_job_and_reports_its_id() {
        let temp = TempRoot::new();
        let config = test_config(&temp.root);
        let runner = FakeRunner::new(vec![]);
        let out = run(&config, &runner, &json!({"command": "sleep 5"}));
        assert!(!out.is_error, "{}", out.text);
        assert!(
            out.text.contains("Started background process 1"),
            "{}",
            out.text
        );
        assert!(crate::bgstore::kill(&config, 1));
    }

    #[test]
    fn pinned_privileged_access_refuses() {
        let temp = TempRoot::new();
        let config = test_config(&temp.root);
        let runner = FakeRunner::new(vec![]);
        let out = run(
            &config,
            &runner,
            &json!({"command": "id", "access": "shizuku"}),
        );
        assert_eq!(out.proof, "refused");
        assert!(
            out.text.contains("never silently run as the app"),
            "{}",
            out.text
        );
        assert!(crate::bgstore::list(&config).is_empty());
    }

    #[test]
    fn missing_command_refuses() {
        let temp = TempRoot::new();
        let config = test_config(&temp.root);
        let runner = FakeRunner::new(vec![]);
        let out = run(&config, &runner, &json!({}));
        assert_eq!(out.proof, "refused");
    }
}
