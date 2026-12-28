//! git_branch: list the workspace repository's
//! branches, the current one marked with *.

use serde_json::Value;

use crate::commands::git_cmd;
use crate::config::GitConfig;
use crate::run::run_git_with_retry;
use crate::runner::CommandRunner;
use crate::tools::{arg_flag, GitToolOutcome};

/// Run git_branch.
pub fn run(config: &GitConfig, runner: &dyn CommandRunner, arguments: &Value) -> GitToolOutcome {
    let all = arg_flag(arguments, "all");
    GitToolOutcome::from_run(run_git_with_retry(
        config,
        runner,
        &git_cmd(&[if all { "branch -a -v" } else { "branch -v" }]),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{test_config, FakeRunner, TempRepo};
    use serde_json::json;

    #[test]
    fn all_includes_remote_tracking() {
        let repo = TempRepo::new();
        let config = test_config(&repo.root);
        let runner = FakeRunner::new(vec![]);
        let _ = run(&config, &runner, &json!({"all": true}));
        assert!(runner.calls()[0].ends_with("branch -a -v"));
    }
}
