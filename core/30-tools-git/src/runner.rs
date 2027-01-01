//! The command runner seam: the one road git commands
//! travel. The production runner spawns the configured
//! shell in the workspace folder; tests drive a fake.
//! The runner returns raw output split by stream, the
//! shape the original's ShellRunResult carried.

use std::io::Read;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use crate::config::GitConfig;

/// The raw result of one command run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunResult {
    /// Process exit code, or -1 when the process was
    /// killed or never started.
    pub exit_code: i32,
    /// Captured stdout, untrimmed.
    pub stdout: String,
    /// Captured stderr, untrimmed.
    pub stderr: String,
    /// True when the run hit its timeout and was killed.
    pub timed_out: bool,
}

impl RunResult {
    /// Stdout and stderr joined the way the original's
    /// checks read them.
    pub fn combined(&self) -> String {
        format!("{}\n{}", self.stdout, self.stderr)
    }
}

/// Runs one shell command string in a folder.
pub trait CommandRunner {
    /// Run `command` with `cwd` as the working directory,
    /// killing it after `timeout_ms`, and cap each stream
    /// at `max_output` characters.
    fn run(&self, command: &str, cwd: &Path, timeout_ms: u64, max_output: usize) -> RunResult;
}

/// The production runner: the configured shell, with the
/// provisioned git and gh config exports (NG29) applied
/// exactly as the workspace Bash tool applies them.
/// Since part B (0.36.142), when the environment is
/// provisioned the command runs inside it through the
/// environment core's invocation instead, and the NG29
/// exports are applied on top of its map (after the
/// NG29 reconciliation they name the same files the
/// map already carries).
pub struct ProcessRunner {
    shell_path: String,
    git_config_global: Option<std::path::PathBuf>,
    gh_config_dir: Option<std::path::PathBuf>,
    linux_env: Option<pa_linux_env::LinuxEnvConfig>,
}

impl ProcessRunner {
    /// Build the production runner from the family config.
    pub fn from_config(config: &GitConfig) -> Self {
        Self {
            shell_path: config.shell_path.clone(),
            git_config_global: config.git_config_global.clone(),
            gh_config_dir: config.gh_config_dir.clone(),
            linux_env: config.linux_env.clone().filter(|env| env.enabled),
        }
    }
}

fn truncate(text: String, max_output: usize) -> String {
    if text.chars().count() <= max_output {
        return text;
    }
    let kept: String = text.chars().take(max_output).collect();
    format!("{kept}\n[truncated]")
}

impl CommandRunner for ProcessRunner {
    fn run(&self, command: &str, cwd: &Path, timeout_ms: u64, max_output: usize) -> RunResult {
        let mut builder = match self
            .linux_env
            .as_ref()
            .and_then(|env| pa_linux_env::exec::invocation_for(env, command))
        {
            Some(invocation) => {
                let mut cmd = Command::new(&invocation.program);
                cmd.args(&invocation.args);
                cmd.envs(invocation.env.iter().cloned());
                cmd
            }
            None => {
                let mut cmd = Command::new(&self.shell_path);
                cmd.arg("-c").arg(command);
                cmd
            }
        };
        builder.current_dir(cwd);
        if let Some(gitconfig) = &self.git_config_global {
            builder.env("GIT_CONFIG_GLOBAL", gitconfig);
            builder.env("GIT_CONFIG_NOSYSTEM", "1");
        }
        if let Some(gh_dir) = &self.gh_config_dir {
            builder.env("GH_CONFIG_DIR", gh_dir);
        }
        let mut child = match builder
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
        {
            Ok(child) => child,
            Err(error) => {
                return RunResult {
                    exit_code: -1,
                    stdout: String::new(),
                    stderr: format!("could not start the shell {}: {error}", self.shell_path),
                    timed_out: false,
                }
            }
        };
        let (out_tx, out_rx) = mpsc::channel::<Vec<u8>>();
        let (err_tx, err_rx) = mpsc::channel::<Vec<u8>>();
        if let Some(mut pipe) = child.stdout.take() {
            std::thread::spawn(move || {
                let mut buf = Vec::new();
                let _ = pipe.read_to_end(&mut buf);
                let _ = out_tx.send(buf);
            });
        }
        if let Some(mut pipe) = child.stderr.take() {
            std::thread::spawn(move || {
                let mut buf = Vec::new();
                let _ = pipe.read_to_end(&mut buf);
                let _ = err_tx.send(buf);
            });
        }
        let started = Instant::now();
        let (exit_code, timed_out) = loop {
            match child.try_wait() {
                Ok(Some(status)) => break (status.code().unwrap_or(-1), false),
                Ok(None) => {
                    if timeout_ms > 0 && started.elapsed() >= Duration::from_millis(timeout_ms) {
                        let _ = child.kill();
                        let _ = child.wait();
                        break (-1, true);
                    }
                    std::thread::sleep(Duration::from_millis(10));
                }
                Err(_) => break (-1, false),
            }
        };
        let stdout = out_rx
            .recv_timeout(Duration::from_millis(500))
            .unwrap_or_default();
        let stderr = err_rx
            .recv_timeout(Duration::from_millis(500))
            .unwrap_or_default();
        RunResult {
            exit_code,
            stdout: truncate(String::from_utf8_lossy(&stdout).into_owned(), max_output),
            stderr: truncate(String::from_utf8_lossy(&stderr).into_owned(), max_output),
            timed_out,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn process_runner_captures_streams_and_exit_code() {
        let config = GitConfig {
            shell_path: "/bin/sh".to_owned(),
            ..GitConfig::default()
        };
        let runner = ProcessRunner::from_config(&config);
        let dir = std::env::temp_dir();
        let res = runner.run("echo out; echo err >&2; exit 3", &dir, 10_000, 1_000);
        assert_eq!(res.exit_code, 3);
        assert!(res.stdout.contains("out"));
        assert!(res.stderr.contains("err"));
        assert!(!res.timed_out);
    }

    #[test]
    fn process_runner_kills_on_timeout() {
        let config = GitConfig {
            shell_path: "/bin/sh".to_owned(),
            ..GitConfig::default()
        };
        let runner = ProcessRunner::from_config(&config);
        let dir = std::env::temp_dir();
        let res = runner.run("sleep 5", &dir, 100, 1_000);
        assert!(res.timed_out);
        assert_eq!(res.exit_code, -1);
    }

    #[test]
    fn missing_shell_reports_in_stderr() {
        let config = GitConfig {
            shell_path: "/nonexistent/sh".to_owned(),
            ..GitConfig::default()
        };
        let runner = ProcessRunner::from_config(&config);
        let dir = std::env::temp_dir();
        let res = runner.run("echo hi", &dir, 1_000, 1_000);
        assert_eq!(res.exit_code, -1);
        assert!(res.stderr.contains("could not start the shell"));
    }
}
