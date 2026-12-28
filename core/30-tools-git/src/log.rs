//! git_log: recent commit history of the workspace
//! repository, with the original's empty history wording.

use serde_json::Value;

use crate::commands::git_log_cmd;
use crate::config::GitConfig;
use crate::result::git_log_result;
use crate::run::run_git_with_retry;
use crate::runner::CommandRunner;
use crate::tools::{arg_flag, arg_string, GitToolOutcome};

/// Run git_log.
pub fn run(config: &GitConfig, runner: &dyn CommandRunner, arguments: &Value) -> GitToolOutcome {
    let limit = arguments
        .get("limit")
        .and_then(Value::as_u64)
        .and_then(|value| u32::try_from(value).ok())
        .unwrap_or(config.log_default_limit)
        .clamp(1, config.log_max_limit);
    let path = arg_string(arguments, "path");
    let stat = arg_flag(arguments, "stat");
    match run_git_with_retry(config, runner, &git_log_cmd(limit, path.as_deref(), stat)) {
        Ok(shaped) => GitToolOutcome::from_shaped(git_log_result(shaped, path.as_deref())),
        Err(unavailable) => GitToolOutcome::from_run(Err(unavailable)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{test_config, FakeRunner, TempRepo};
    use serde_json::json;

    #[test]
    fn limit_clamps_to_the_max() {
        let repo = TempRepo::new();
        let config = test_config(&repo.root);
        let runner = FakeRunner::new(vec![]);
        let _ = run(&config, &runner, &json!({"limit": 500}));
        assert!(runner.calls()[0].contains("log -n 100"));
    }

    #[test]
    fn empty_history_gets_the_plain_wording() {
        let repo = TempRepo::new();
        let config = test_config(&repo.root);
        let runner = FakeRunner::new(vec![]);
        let out = run(&config, &runner, &json!({}));
        assert!(!out.is_error);
        assert_eq!(out.text, "No commit history found.");
    }
}
