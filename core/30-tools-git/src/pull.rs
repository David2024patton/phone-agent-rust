//! git_pull: pull a remote into the current branch.
//! Modes: ff-only (default), merge, rebase. A conflicted
//! pull gets the original's resolution note appended.

use serde_json::Value;

use crate::commands::git_pull_cmd;
use crate::config::GitConfig;
use crate::run::run_git_with_retry;
use crate::runner::CommandRunner;
use crate::tools::{arg_string, GitToolOutcome};

/// Run git_pull.
pub fn run(config: &GitConfig, runner: &dyn CommandRunner, arguments: &Value) -> GitToolOutcome {
    let remote = arg_string(arguments, "remote");
    let mode = arg_string(arguments, "mode");
    let command = match git_pull_cmd(remote.as_deref(), mode.as_deref()) {
        Ok(command) => command,
        Err(text) => return GitToolOutcome::refused(text),
    };
    match run_git_with_retry(config, runner, &command) {
        Ok(shaped) => {
            if !shaped.ok && shaped.output.to_lowercase().contains("conflict") {
                GitToolOutcome::error(format!(
                    "{}\n[note: merge conflicts found; edit the marked files, then stage and commit them]",
                    shaped.output
                ))
            } else {
                GitToolOutcome::from_shaped(shaped)
            }
        }
        Err(unavailable) => GitToolOutcome::from_run(Err(unavailable)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runner::RunResult;
    use crate::test_support::{test_config, FakeRunner, TempRepo};
    use serde_json::json;

    #[test]
    fn unknown_mode_refuses() {
        let repo = TempRepo::new();
        let config = test_config(&repo.root);
        let runner = FakeRunner::new(vec![]);
        let out = run(&config, &runner, &json!({"mode": "sideways"}));
        assert_eq!(out.proof, "refused");
        assert!(runner.calls().is_empty());
    }

    #[test]
    fn conflict_gets_the_resolution_note() {
        let repo = TempRepo::new();
        let config = test_config(&repo.root);
        let runner = FakeRunner::new(vec![RunResult {
            exit_code: 1,
            stdout: "CONFLICT (content): Merge conflict in a.rs".to_owned(),
            stderr: String::new(),
            timed_out: false,
        }]);
        let out = run(&config, &runner, &json!({}));
        assert!(out.is_error);
        assert!(out.text.contains("merge conflicts found"), "{}", out.text);
    }
}
