//! Running one git command end to end: the original's
//! runGit and runGitWithRetry, ported one for one.
//!
//! The flow: run through the runner in the workspace
//! folder; a 127 with a not found wording means git
//! itself is missing and gets the original's plain
//! install sentence; a dubious ownership failure gets
//! the one time global config fix and a re-run with a
//! note; an index lock failure retries with doubling
//! delays up to the configured cap.

use crate::commands::{git_cmd, is_dubious_ownership, is_index_locked};
use crate::config::GitConfig;
use crate::result::{build_git_result, ShapedResult};
use crate::runner::CommandRunner;

/// Why a run stopped before shaping: git is not
/// available on this road. The text is the user facing
/// sentence.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GitUnavailable(pub String);

/// Run one built git command and shape its result.
pub fn run_git(
    config: &GitConfig,
    runner: &dyn CommandRunner,
    command: &str,
) -> Result<ShapedResult, GitUnavailable> {
    if !config.root.is_dir() {
        return Err(GitUnavailable(
            "This workspace has no real filesystem path, so git cannot run here. \
             Switch to a device folder or the app workspace (Settings -> Workspace)."
                .to_owned(),
        ));
    }
    let mut res = runner.run(
        command,
        &config.root,
        config.timeout_ms,
        config.max_output_chars,
    );
    let full = res.combined();
    if res.exit_code == 127
        && (full.contains("not found") || full.to_lowercase().contains("no such file"))
    {
        return Err(GitUnavailable(
            "git is not available here. Install the Linux environment (Settings -> Terminal -> Install) first."
                .to_owned(),
        ));
    }
    if res.exit_code != 0 && full.to_lowercase().contains("not a git repository") {
        return Ok(build_git_result(&res, None));
    }
    // Defense in depth: the -c flags should make dubious
    // ownership impossible, but an exotic setup that still
    // hits it gets '*' persisted into the global config
    // once and a re-run. This is also what creates
    // ~/.gitconfig when none existed before.
    if res.exit_code != 0 && is_dubious_ownership(&full) {
        let fix = runner.run(
            &git_cmd(&["config --global --add safe.directory '*'"]),
            &config.root,
            config.check_timeout_ms,
            2_000,
        );
        if fix.exit_code == 0 {
            res = runner.run(
                command,
                &config.root,
                config.timeout_ms,
                config.max_output_chars,
            );
            return Ok(build_git_result(
                &res,
                Some("[note: added safe.directory '*' to the global git config; the repository was owned by another uid]"),
            ));
        }
    }
    Ok(build_git_result(&res, None))
}

/// Run one built git command with the index lock retry:
/// while the failure is a lock and attempts remain,
/// wait with a doubling delay and run again.
pub fn run_git_with_retry(
    config: &GitConfig,
    runner: &dyn CommandRunner,
    command: &str,
) -> Result<ShapedResult, GitUnavailable> {
    let mut shaped = run_git(config, runner, command)?;
    let mut attempt: u32 = 0;
    while !shaped.ok
        && !shaped.output.to_lowercase().contains("uncertain")
        && is_index_locked(&shaped.output)
        && attempt < config.lock_max_retries
    {
        attempt += 1;
        let delay = config.lock_retry_base_ms * (1u64 << (attempt - 1));
        std::thread::sleep(std::time::Duration::from_millis(delay));
        shaped = run_git(config, runner, command)?;
    }
    Ok(shaped)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runner::RunResult;
    use crate::test_support::{test_config, FakeRunner, TempRepo};

    fn canned(exit_code: i32, stdout: &str, stderr: &str) -> RunResult {
        RunResult {
            exit_code,
            stdout: stdout.to_owned(),
            stderr: stderr.to_owned(),
            timed_out: false,
        }
    }

    #[test]
    fn missing_git_gets_the_install_sentence() {
        let repo = TempRepo::new();
        let config = test_config(&repo.root);
        let runner = FakeRunner::new(vec![canned(127, "", "git: not found")]);
        let err = run_git(&config, &runner, "git status").unwrap_err();
        assert!(err.0.contains("git is not available here"), "{}", err.0);
    }

    #[test]
    fn dubious_ownership_fixes_config_and_reruns() {
        let repo = TempRepo::new();
        let config = test_config(&repo.root);
        let runner = FakeRunner::new(vec![
            canned(128, "", "fatal: detected dubious ownership in repository"),
            canned(0, "", ""),
            canned(0, "clean", ""),
        ]);
        let shaped = run_git(&config, &runner, "git status").unwrap();
        assert!(shaped.ok);
        assert!(
            shaped.output.contains("added safe.directory"),
            "{}",
            shaped.output
        );
        let calls = runner.calls();
        assert_eq!(calls.len(), 3);
        assert!(calls[1].contains("config --global --add safe.directory"));
    }

    #[test]
    fn index_lock_retries_until_success() {
        let repo = TempRepo::new();
        let mut config = test_config(&repo.root);
        config.lock_retry_base_ms = 1;
        let runner = FakeRunner::new(vec![
            canned(128, "", "fatal: Unable to create index.lock: File exists"),
            canned(0, "ok", ""),
        ]);
        let shaped = run_git_with_retry(&config, &runner, "git status").unwrap();
        assert!(shaped.ok);
        assert_eq!(runner.calls().len(), 2);
    }

    #[test]
    fn missing_workspace_is_unavailable() {
        let config = test_config(std::path::Path::new("/nonexistent-kg22"));
        let runner = FakeRunner::new(vec![]);
        let err = run_git(&config, &runner, "git status").unwrap_err();
        assert!(err.0.contains("no real filesystem path"));
    }
}
