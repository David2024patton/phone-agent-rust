//! git_branch_manage: create or delete a branch in the
//! workspace repository. Create points at HEAD and does
//! not switch; delete refuses unmerged branches unless
//! force is set.

use serde_json::Value;

use crate::commands::git_cmd;
use crate::config::GitConfig;
use crate::quote::shell_quote;
use crate::result::git_quiet_success;
use crate::run::run_git_with_retry;
use crate::runner::CommandRunner;
use crate::tools::{arg_flag, arg_string, GitToolOutcome};

/// Run git_branch_manage.
pub fn run(config: &GitConfig, runner: &dyn CommandRunner, arguments: &Value) -> GitToolOutcome {
    let Some(action) = arg_string(arguments, "action")
        .map(|action| action.trim().to_lowercase())
        .filter(|action| !action.is_empty())
    else {
        return GitToolOutcome::refused("Missing required argument: action");
    };
    let Some(name) = arg_string(arguments, "name")
        .map(|name| name.trim().to_owned())
        .filter(|name| !name.is_empty())
    else {
        return GitToolOutcome::refused("Missing required argument: name");
    };
    let force = arg_flag(arguments, "force");
    let command = match action.as_str() {
        "create" => git_cmd(&[&format!("branch {}", shell_quote(&name))]),
        "delete" => git_cmd(&[&format!(
            "branch {} {}",
            if force { "-D" } else { "-d" },
            shell_quote(&name)
        )]),
        other => {
            return GitToolOutcome::refused(format!(
                "Unknown action '{other}' (use create or delete)"
            ))
        }
    };
    match run_git_with_retry(config, runner, &command) {
        Ok(shaped) => {
            if action == "create" {
                GitToolOutcome::from_shaped(git_quiet_success(
                    shaped,
                    &format!(
                        "Created branch '{name}' at HEAD. It is not checked out; use git_checkout to switch to it."
                    ),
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
    use crate::test_support::{test_config, FakeRunner, TempRepo};
    use serde_json::json;

    #[test]
    fn create_gets_the_quiet_success_sentence() {
        let repo = TempRepo::new();
        let config = test_config(&repo.root);
        let runner = FakeRunner::new(vec![]);
        let out = run(
            &config,
            &runner,
            &json!({"action": "create", "name": "feat"}),
        );
        assert!(!out.is_error, "{}", out.text);
        assert!(
            out.text.contains("Created branch 'feat' at HEAD"),
            "{}",
            out.text
        );
        assert!(runner.calls()[0].ends_with("branch 'feat'"));
    }

    #[test]
    fn unknown_action_refuses() {
        let repo = TempRepo::new();
        let config = test_config(&repo.root);
        let runner = FakeRunner::new(vec![]);
        let out = run(
            &config,
            &runner,
            &json!({"action": "rename", "name": "feat"}),
        );
        assert_eq!(out.proof, "refused");
        assert!(runner.calls().is_empty());
    }

    #[test]
    fn force_delete_uses_capital_d() {
        let repo = TempRepo::new();
        let config = test_config(&repo.root);
        let runner = FakeRunner::new(vec![]);
        let _ = run(
            &config,
            &runner,
            &json!({"action": "delete", "name": "feat", "force": "true"}),
        );
        assert!(runner.calls()[0].ends_with("branch -D 'feat'"));
    }
}
