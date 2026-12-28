//! Result shaping for git runs: the original's
//! buildGitResult and its two quiet success rewrites,
//! ported one for one. The outcome type lives in tools.rs;
//! this module shapes the text.

use crate::runner::RunResult;

/// The shaped outcome of one git run, before the family
/// outcome wraps it: whether it counts as success, and
/// the text the model reads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShapedResult {
    /// True when the run counts as success.
    pub ok: bool,
    /// The text the model reads.
    pub output: String,
}

/// Shape one raw run into the model's text, with an
/// optional note line placed above the output (the
/// original's res.note and fix note slot).
pub fn build_git_result(res: &RunResult, note: Option<&str>) -> ShapedResult {
    let full = res.combined();
    let lower = full.to_lowercase();
    if res.exit_code != 0
        && (lower.contains("not a git repository") || lower.contains("outside repository"))
    {
        return ShapedResult {
            ok: false,
            output:
                "The workspace or requested path is not in a Git repository. \
                     Select the repository workspace, or run git init in the intended folder first."
                    .to_owned(),
        };
    }
    if res.exit_code != 0 && lower.contains("does not have any commits yet") {
        let mut output = String::new();
        if let Some(note) = note {
            output.push_str(note);
            output.push('\n');
        }
        output.push_str("No commits yet (repository is empty).");
        return ShapedResult { ok: true, output };
    }
    let mut output = String::new();
    if let Some(note) = note {
        output.push_str(note);
        output.push('\n');
    }
    let text = res.stdout.trim_end();
    if !text.is_empty() {
        output.push_str("--- stdout ---\n");
        output.push_str(text);
        output.push('\n');
    }
    let err = res.stderr.trim_end();
    if !err.is_empty() {
        output.push_str("--- stderr ---\n");
        output.push_str(err);
    }
    if text.is_empty() && err.is_empty() {
        output.push_str("(no output)");
    }
    if res.timed_out {
        output.push_str("\nexit code: killed (timeout)");
    } else if res.exit_code != 0 {
        output.push_str(&format!("\nexit code: {}", res.exit_code));
    }
    ShapedResult {
        ok: !res.timed_out && res.exit_code == 0,
        output: output.trim_end().to_owned(),
    }
}

/// Replace a bare "(no output)" success with what the
/// command actually did (the original's gitQuietSuccess).
pub fn git_quiet_success(result: ShapedResult, message: &str) -> ShapedResult {
    if !result.ok || !result.output.ends_with("(no output)") {
        return result;
    }
    ShapedResult {
        ok: result.ok,
        output: format!(
            "{}{}",
            result.output.strip_suffix("(no output)").unwrap_or(""),
            message
        ),
    }
}

/// The log tool's empty history wording (the original's
/// gitLogResult): a path filter explains itself.
pub fn git_log_result(result: ShapedResult, path: Option<&str>) -> ShapedResult {
    if !result.ok || !result.output.ends_with("(no output)") {
        return result;
    }
    let message = match path {
        Some(path) if !path.trim().is_empty() => format!(
            "No commit history found for '{path}'. The path filters workspace history; it does not select a repository."
        ),
        _ => "No commit history found.".to_owned(),
    };
    ShapedResult {
        ok: result.ok,
        output: format!(
            "{}{}",
            result.output.strip_suffix("(no output)").unwrap_or(""),
            message
        ),
    }
}

/// The first non-blank stdout line of a shaped result;
/// check commands emit one value.
pub fn first_output_line(shaped: &ShapedResult) -> Option<String> {
    shaped
        .output
        .split("--- stdout ---\n")
        .nth(1)
        .unwrap_or("")
        .split("\n--- stderr ---")
        .next()
        .unwrap_or("")
        .lines()
        .find(|line| !line.trim().is_empty())
        .map(|line| line.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(exit_code: i32, stdout: &str, stderr: &str) -> RunResult {
        RunResult {
            exit_code,
            stdout: stdout.to_owned(),
            stderr: stderr.to_owned(),
            timed_out: false,
        }
    }

    #[test]
    fn success_shapes_stdout_and_stderr_sections() {
        let shaped = build_git_result(&run(0, "hello\n", "warn\n"), None);
        assert!(shaped.ok);
        assert_eq!(shaped.output, "--- stdout ---\nhello\n--- stderr ---\nwarn");
    }

    #[test]
    fn empty_success_reads_no_output() {
        let shaped = build_git_result(&run(0, "", ""), None);
        assert!(shaped.ok);
        assert_eq!(shaped.output, "(no output)");
        let quiet = git_quiet_success(shaped, "Created branch 'x' at HEAD.");
        assert_eq!(quiet.output, "Created branch 'x' at HEAD.");
    }

    #[test]
    fn failure_appends_the_exit_code() {
        let shaped = build_git_result(&run(2, "", "boom"), None);
        assert!(!shaped.ok);
        assert!(shaped.output.ends_with("exit code: 2"));
    }

    #[test]
    fn not_a_repository_gets_the_plain_sentence() {
        let shaped = build_git_result(
            &run(
                128,
                "",
                "fatal: not a git repository (or any of the parent directories): .git",
            ),
            None,
        );
        assert!(!shaped.ok);
        assert!(shaped.output.contains("not in a Git repository"));
    }

    #[test]
    fn empty_repository_reads_as_success() {
        let shaped = build_git_result(
            &run(
                128,
                "",
                "fatal: your current branch 'main' does not have any commits yet",
            ),
            None,
        );
        assert!(shaped.ok);
        assert_eq!(shaped.output, "No commits yet (repository is empty).");
    }

    #[test]
    fn log_result_and_first_line() {
        let shaped = build_git_result(&run(0, "", ""), None);
        let logged = git_log_result(shaped, Some("src"));
        assert!(logged.output.contains("No commit history found for 'src'"));
        let shaped = build_git_result(&run(0, "main\n", ""), None);
        assert_eq!(first_output_line(&shaped).as_deref(), Some("main"));
    }

    #[test]
    fn note_rides_above_the_output() {
        let shaped = build_git_result(&run(0, "done", ""), Some("[note: fixed]"));
        assert!(shaped.output.starts_with("[note: fixed]\n--- stdout ---"));
    }
}
