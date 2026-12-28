//! git_checkout: switch the workspace repository to
//! another branch, or restore files, or both.

use serde_json::Value;

use crate::commands::git_checkout_cmd;
use crate::config::GitConfig;
use crate::result::git_quiet_success;
use crate::run::run_git_with_retry;
use crate::runner::CommandRunner;
use crate::tools::{arg_flag, arg_string, GitToolOutcome};

/// Run git_checkout.
pub fn run(config: &GitConfig, runner: &dyn CommandRunner, arguments: &Value) -> GitToolOutcome {
    let branch = arg_string(arguments, "branch");
    let create = arg_flag(arguments, "create");
    let paths: Vec<String> = arguments
        .get("paths")
        .and_then(Value::as_array)
        .map(|rows| {
            rows.iter()
                .filter_map(|row| row.as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default();
    if branch.as_deref().map(str::trim).unwrap_or("").is_empty() && paths.is_empty() {
        return GitToolOutcome::refused("checkout needs a branch, paths, or both");
    }
    let command = match git_checkout_cmd(branch.as_deref(), create, &paths) {
        Ok(command) => command,
        Err(text) => return GitToolOutcome::refused(text),
    };
    match run_git_with_retry(config, runner, &command) {
        Ok(shaped) => {
            let clean: Vec<&str> = paths
                .iter()
                .map(|path| path.trim())
                .filter(|path| !path.is_empty())
                .collect();
            if clean.is_empty() {
                GitToolOutcome::from_shaped(shaped)
            } else {
                let restored = match branch.as_deref().map(str::trim).filter(|b| !b.is_empty()) {
                    Some(branch) => {
                        format!("Restored {} path(s) from '{branch}'", clean.len())
                    }
                    None => format!("Discarded unstaged changes in {} path(s)", clean.len()),
                };
                GitToolOutcome::from_shaped(git_quiet_success(
                    shaped,
                    &format!("{restored}: {}.", clean.join(", ")),
                ))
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
    fn empty_checkout_refuses() {
        let repo = TempRepo::new();
        let config = test_config(&repo.root);
        let runner = FakeRunner::new(vec![]);
        let out = run(&config, &runner, &json!({}));
        assert_eq!(out.proof, "refused");
    }

    #[test]
    fn restore_reports_the_paths() {
        let repo = TempRepo::new();
        let config = test_config(&repo.root);
        let runner = FakeRunner::new(vec![]);
        let out = run(&config, &runner, &json!({"paths": ["a.rs", "b.rs"]}));
        assert!(!out.is_error, "{}", out.text);
        assert!(
            out.text
                .contains("Discarded unstaged changes in 2 path(s): a.rs, b.rs."),
            "{}",
            out.text
        );
    }
}
