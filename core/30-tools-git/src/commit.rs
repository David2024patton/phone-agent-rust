//! git_commit: stage all changes (never the .harness
//! runtime artifacts) and commit with the given message.
//! When git has no identity, the original's flow
//! configures the named identity (repo local first, the
//! global config as the fallback) and retries once.

use serde_json::Value;

use crate::commands::{git_cmd, git_commit_cmd, is_identity_unknown};
use crate::config::GitConfig;
use crate::quote::shell_quote;
use crate::run::run_git_with_retry;
use crate::runner::CommandRunner;
use crate::tools::{arg_string, GitToolOutcome};

/// Run git_commit.
pub fn run(config: &GitConfig, runner: &dyn CommandRunner, arguments: &Value) -> GitToolOutcome {
    let Some(message) = arg_string(arguments, "message") else {
        return GitToolOutcome::refused("Missing required argument: message");
    };
    let commit_command = git_commit_cmd(&message);
    let first = match run_git_with_retry(config, runner, &commit_command) {
        Ok(shaped) => shaped,
        Err(unavailable) => return GitToolOutcome::from_run(Err(unavailable)),
    };
    if first.ok || !is_identity_unknown(&first.output) {
        return GitToolOutcome::from_shaped(first);
    }
    // No identity anywhere: configure the named identity
    // repo local, fall back to the global config, then
    // retry the commit once with the note attached.
    let name = shell_quote(&config.identity_name);
    let email = shell_quote(&config.identity_email);
    let repo_config = run_git_with_retry(
        config,
        runner,
        &git_cmd(&[
            &format!("config user.name {name}"),
            &format!("config user.email {email}"),
        ]),
    );
    let mut note = format!(
        "[note: auto-configured repository git identity '{} <{}>']",
        config.identity_name, config.identity_email
    );
    let repo_ok = matches!(&repo_config, Ok(shaped) if shaped.ok);
    if !repo_ok {
        let global_config = run_git_with_retry(
            config,
            runner,
            &git_cmd(&[
                &format!("config --global user.name {name}"),
                &format!("config --global user.email {email}"),
            ]),
        );
        if matches!(&global_config, Ok(shaped) if shaped.ok) {
            note = format!(
                "[note: auto-configured global git identity '{} <{}>' in ~/.gitconfig]",
                config.identity_name, config.identity_email
            );
        }
    }
    match run_git_with_retry(config, runner, &commit_command) {
        Ok(retry) if retry.ok => GitToolOutcome::ok(format!("{note}\n{}", retry.output)),
        Ok(retry) => GitToolOutcome::from_shaped(retry),
        Err(unavailable) => GitToolOutcome::from_run(Err(unavailable)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runner::RunResult;
    use crate::test_support::{test_config, FakeRunner, TempRepo};
    use serde_json::json;

    fn canned(exit_code: i32, stdout: &str, stderr: &str) -> RunResult {
        RunResult {
            exit_code,
            stdout: stdout.to_owned(),
            stderr: stderr.to_owned(),
            timed_out: false,
        }
    }

    #[test]
    fn missing_message_refuses() {
        let repo = TempRepo::new();
        let config = test_config(&repo.root);
        let runner = FakeRunner::new(vec![]);
        let out = run(&config, &runner, &json!({}));
        assert_eq!(out.proof, "refused");
        assert!(runner.calls().is_empty());
    }

    #[test]
    fn identity_unknown_configures_and_retries() {
        let repo = TempRepo::new();
        let config = test_config(&repo.root);
        let runner = FakeRunner::new(vec![
            canned(
                128,
                "",
                "Author identity unknown\nPlease tell me who you are",
            ),
            canned(0, "", ""),
            canned(0, "[main abc123] fix", ""),
        ]);
        let out = run(&config, &runner, &json!({"message": "fix"}));
        assert!(!out.is_error, "{}", out.text);
        assert!(
            out.text.contains("auto-configured repository git identity"),
            "{}",
            out.text
        );
        assert!(out.text.contains("[main abc123] fix"));
        let calls = runner.calls();
        assert_eq!(calls.len(), 3);
        assert!(calls[1].contains("config user.name 'Android Harness'"));
    }

    #[test]
    fn plain_success_needs_no_identity_flow() {
        let repo = TempRepo::new();
        let config = test_config(&repo.root);
        let runner = FakeRunner::new(vec![canned(0, "[main abc123] fix", "")]);
        let out = run(&config, &runner, &json!({"message": "fix"}));
        assert!(!out.is_error);
        assert_eq!(runner.calls().len(), 1);
    }
}
