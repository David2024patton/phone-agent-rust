//! git_push: push committed work to a remote. When the
//! branch is not named, HEAD is resolved first so the
//! upstream check targets the checked out branch; when
//! the recorded upstream merge ref is missing or points
//! at another branch, the push goes with -u so tracking
//! self-heals (the original's on-device QA flow).

use serde_json::Value;

use crate::commands::{git_head_branch_cmd, git_push_cmd, git_upstream_check_cmd};
use crate::config::GitConfig;
use crate::result::first_output_line;
use crate::run::run_git_with_retry;
use crate::runner::CommandRunner;
use crate::tools::{arg_string, GitToolOutcome};

/// Run git_push.
pub fn run(config: &GitConfig, runner: &dyn CommandRunner, arguments: &Value) -> GitToolOutcome {
    let remote = arg_string(arguments, "remote");
    let branch_arg = arg_string(arguments, "branch")
        .map(|branch| branch.trim().to_owned())
        .unwrap_or_default();
    let branch = if branch_arg.is_empty() {
        // Resolve HEAD so the tracking check targets the
        // checked out branch instead of a literal "HEAD";
        // failure means there is no repository (or no
        // commit) to push from, so surface it.
        match run_git_with_retry(config, runner, &git_head_branch_cmd()) {
            Ok(head) => match first_output_line(&head) {
                Some(line) if head.ok => line,
                _ => return GitToolOutcome::from_shaped(head),
            },
            Err(unavailable) => return GitToolOutcome::from_run(Err(unavailable)),
        }
    } else {
        branch_arg.clone()
    };
    let merge_value = run_git_with_retry(config, runner, &git_upstream_check_cmd(&branch));
    if let Ok(shaped) = &merge_value {
        if shaped.ok
            && first_output_line(shaped).as_deref() == Some(&format!("refs/heads/{branch}")[..])
        {
            return GitToolOutcome::from_run(run_git_with_retry(
                config,
                runner,
                &git_push_cmd(
                    remote.as_deref(),
                    if branch_arg.is_empty() {
                        None
                    } else {
                        Some(branch_arg.as_str())
                    },
                    false,
                ),
            ));
        }
    }
    // Upstream missing or pointing at another branch.
    // The explicit refspec cannot fail with a no-upstream
    // error, so there is no post-hoc retry to attempt;
    // -u rewrites the tracking config even when the push
    // itself is up to date.
    match run_git_with_retry(
        config,
        runner,
        &git_push_cmd(
            remote.as_deref(),
            if branch_arg.is_empty() { None } else { Some(branch_arg.as_str()) },
            true,
        ),
    ) {
        Ok(shaped) if shaped.ok => GitToolOutcome::ok(format!(
            "[note: upstream tracking was missing or pointed at another branch; pushed with -u to fix it]\n{}",
            shaped.output
        )),
        Ok(shaped) => GitToolOutcome::from_shaped(shaped),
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
    fn correct_upstream_pushes_plain() {
        let repo = TempRepo::new();
        let config = test_config(&repo.root);
        let runner = FakeRunner::new(vec![
            canned(0, "main\n", ""),
            canned(0, "refs/heads/main\n", ""),
            canned(0, "Everything up-to-date", ""),
        ]);
        let out = run(&config, &runner, &json!({}));
        assert!(!out.is_error, "{}", out.text);
        let calls = runner.calls();
        assert_eq!(calls.len(), 3);
        assert!(calls[2].contains("push 'origin' HEAD"));
        assert!(!calls[2].contains(" -u "));
    }

    #[test]
    fn wrong_upstream_pushes_with_u_and_notes_it() {
        let repo = TempRepo::new();
        let config = test_config(&repo.root);
        let runner = FakeRunner::new(vec![
            canned(0, "feat\n", ""),
            canned(0, "refs/heads/main\n", ""),
            canned(0, "ok", ""),
        ]);
        let out = run(&config, &runner, &json!({}));
        assert!(!out.is_error, "{}", out.text);
        assert!(
            out.text.contains("pushed with -u to fix it"),
            "{}",
            out.text
        );
        assert!(runner.calls()[2].contains("push -u 'origin' HEAD"));
    }
}
