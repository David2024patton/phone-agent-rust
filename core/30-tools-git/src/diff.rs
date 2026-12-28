//! git_diff: unstaged (or staged) changes in the
//! workspace repository, optionally limited to one path.

use serde_json::Value;

use crate::commands::git_diff_cmd;
use crate::config::GitConfig;
use crate::run::run_git_with_retry;
use crate::runner::CommandRunner;
use crate::tools::{arg_flag, arg_string, GitToolOutcome};

/// Run git_diff.
pub fn run(config: &GitConfig, runner: &dyn CommandRunner, arguments: &Value) -> GitToolOutcome {
    let path = arg_string(arguments, "path");
    let staged = arg_flag(arguments, "staged");
    GitToolOutcome::from_run(run_git_with_retry(
        config,
        runner,
        &git_diff_cmd(path.as_deref(), staged),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{test_config, FakeRunner, TempRepo};
    use serde_json::json;

    #[test]
    fn staged_path_diff_reaches_the_command() {
        let repo = TempRepo::new();
        let config = test_config(&repo.root);
        let runner = FakeRunner::new(vec![]);
        let out = run(&config, &runner, &json!({"path": "a.rs", "staged": "true"}));
        assert!(!out.is_error);
        assert!(runner.calls()[0].contains("diff --staged -- 'a.rs'"));
    }
}
