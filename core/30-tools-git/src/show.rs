//! git_show: one commit, message, per-file stats, and
//! the patch unless no_patch is set. Defaults to HEAD.

use serde_json::Value;

use crate::commands::git_show_cmd;
use crate::config::GitConfig;
use crate::run::run_git_with_retry;
use crate::runner::CommandRunner;
use crate::tools::{arg_flag, arg_string, GitToolOutcome};

/// Run git_show.
pub fn run(config: &GitConfig, runner: &dyn CommandRunner, arguments: &Value) -> GitToolOutcome {
    let hash = arg_string(arguments, "hash")
        .map(|hash| hash.trim().to_owned())
        .filter(|hash| !hash.is_empty())
        .unwrap_or_else(|| "HEAD".to_owned());
    let no_patch = arg_flag(arguments, "no_patch");
    GitToolOutcome::from_run(run_git_with_retry(
        config,
        runner,
        &git_show_cmd(&hash, no_patch),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{test_config, FakeRunner, TempRepo};
    use serde_json::json;

    #[test]
    fn defaults_to_head_with_patch() {
        let repo = TempRepo::new();
        let config = test_config(&repo.root);
        let runner = FakeRunner::new(vec![]);
        let _ = run(&config, &runner, &json!({}));
        assert!(runner.calls()[0].contains("show --stat --patch 'HEAD'"));
    }
}
