//! The seam between this crate and a git program.
//!
//! The production runner spawns the configured git with
//! the original's fixed flags and environment: no terminal
//! prompts, literal pathspecs, safe-directory acceptance
//! for the app's own folders, and no automatic maintenance
//! rewriting the repository mid-flow. Tests drive the same
//! trait with a script, or with this runner against a real
//! local fixture.
//!
//! A spawn failure is reported as exit code 127 with the
//! operating system's words in stderr, which is the shape
//! the failure-hint mapper already reads for a missing git.

use std::path::Path;
use std::process::Command;

/// One git command's result.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GitOutput {
    /// The process exit code. 127 stands for "the program
    /// could not be started at all".
    pub code: i32,
    /// Standard output, as text.
    pub out: String,
    /// Standard error, as text.
    pub err: String,
}

/// Runs git commands inside one working folder.
pub trait GitRunner {
    /// Run `git <args>` with `dir` as the working folder.
    fn run(&self, dir: &Path, args: &[String]) -> GitOutput;
}

/// The production runner: the configured git program, run
/// as a child process.
#[derive(Debug, Clone)]
pub struct ProcessGitRunner {
    /// The git program: a name on the path or a full path.
    pub git_path: String,
    /// GIT_EXEC_PATH for the child. Empty leaves git to its
    /// own compiled-in helper folder.
    pub git_exec_path: String,
    /// Extra `-c name=value` pairs placed before the
    /// subcommand on every call (the commit identity rides
    /// here for the commit call only, built by the caller
    /// into a runner clone).
    pub extra_config: Vec<String>,
}

impl ProcessGitRunner {
    /// A runner for the git program at `git_path`.
    pub fn new(git_path: String, git_exec_path: String) -> Self {
        ProcessGitRunner {
            git_path,
            git_exec_path,
            extra_config: Vec::new(),
        }
    }

    /// A copy of this runner carrying extra `-c` config
    /// pairs, for the one call that needs them.
    pub fn with_extra_config(&self, extra_config: Vec<String>) -> Self {
        ProcessGitRunner {
            git_path: self.git_path.clone(),
            git_exec_path: self.git_exec_path.clone(),
            extra_config,
        }
    }
}

impl GitRunner for ProcessGitRunner {
    fn run(&self, dir: &Path, args: &[String]) -> GitOutput {
        let mut command = Command::new(&self.git_path);
        command
            .arg("-c")
            .arg("safe.directory=*")
            .arg("-c")
            .arg("gc.auto=0")
            .arg("-c")
            .arg("maintenance.auto=false");
        for pair in &self.extra_config {
            command.arg("-c").arg(pair);
        }
        command
            .args(args)
            .current_dir(dir)
            .env("GIT_TERMINAL_PROMPT", "0")
            .env("GIT_LITERAL_PATHSPECS", "1");
        if !self.git_exec_path.is_empty() {
            command.env("GIT_EXEC_PATH", &self.git_exec_path);
        }
        match command.output() {
            Ok(output) => GitOutput {
                code: output.status.code().unwrap_or(1),
                out: String::from_utf8_lossy(&output.stdout).into_owned(),
                err: String::from_utf8_lossy(&output.stderr).into_owned(),
            },
            Err(error) => GitOutput {
                code: 127,
                out: String::new(),
                err: format!("git: not found or could not start: {error}"),
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_git_reports_127() {
        let runner =
            ProcessGitRunner::new("/definitely/not/a/git-binary".to_string(), String::new());
        let out = runner.run(Path::new("."), &["--version".to_string()]);
        assert_eq!(out.code, 127);
        assert!(out.err.contains("not found"), "{}", out.err);
    }
}
