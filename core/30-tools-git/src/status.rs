//! git_status: the workspace repository's branch and
//! changed files, the original's `status --short --branch`.

use serde_json::Value;

use crate::commands::git_cmd;
use crate::config::GitConfig;
use crate::run::run_git_with_retry;
use crate::runner::CommandRunner;
use crate::tools::GitToolOutcome;

/// Run git_status.
pub fn run(config: &GitConfig, runner: &dyn CommandRunner, _arguments: &Value) -> GitToolOutcome {
    GitToolOutcome::from_run(run_git_with_retry(
        config,
        runner,
        &git_cmd(&["status --short --branch"]),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runner::RunResult;
    use crate::test_support::{test_config, FakeRunner, TempRepo};
    use serde_json::json;

    #[test]
    fn status_builds_the_short_branch_command() {
        let repo = TempRepo::new();
        let config = test_config(&repo.root);
        let runner = FakeRunner::new(vec![RunResult {
            exit_code: 0,
            stdout: "## main\n M a.rs\n".to_owned(),
            stderr: String::new(),
            timed_out: false,
        }]);
        let out = run(&config, &runner, &json!({}));
        assert!(!out.is_error, "{}", out.text);
        assert!(out.text.contains("## main"));
        assert!(runner.calls()[0].ends_with("status --short --branch"));
    }
}
