//! The command runner seam: the one road shell family
//! commands travel. The production runner spawns the
//! configured shell in the workspace folder; tests drive
//! a fake. The runner returns raw output split by
//! stream, the shape the original's ShellRunResult
//! carried.

use std::io::Read;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use crate::config::ShellToolsConfig;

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
    /// Stdout and stderr joined.
    pub fn combined(&self) -> String {
        format!("{}\n{}", self.stdout, self.stderr)
    }

    /// True when the run reads as "the program is not
    /// there": exit 127 with a not found wording.
    pub fn is_not_found(&self) -> bool {
        let full = self.combined().to_lowercase();
        self.exit_code == 127 && (full.contains("not found") || full.contains("no such file"))
    }
}

/// Runs one shell command string in a folder.
pub trait CommandRunner {
    /// Run `command` with `cwd` as the working directory,
    /// killing it after `timeout_ms`, and cap each stream
    /// at `max_output` characters.
    fn run(&self, command: &str, cwd: &Path, timeout_ms: u64, max_output: usize) -> RunResult;
}

/// The production runner: the configured shell.
pub struct ProcessRunner {
    shell_path: String,
}

impl ProcessRunner {
    /// Build the production runner from the family config.
    pub fn from_config(config: &ShellToolsConfig) -> Self {
        Self {
            shell_path: config.shell_path.clone(),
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
        let mut child = match Command::new(&self.shell_path)
            .arg("-c")
            .arg(command)
            .current_dir(cwd)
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

/// Quote one value as a single shell word, the POSIX
/// single quote shape.
pub fn shell_quote(value: &str) -> String {
    format!("'{}'", value.replace('\'', "'\\''"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn process_runner_captures_streams_and_exit_code() {
        let config = ShellToolsConfig::default();
        let runner = ProcessRunner::from_config(&config);
        let dir = std::env::temp_dir();
        let res = runner.run("echo out; echo err >&2; exit 3", &dir, 10_000, 1_000);
        assert_eq!(res.exit_code, 3);
        assert!(res.stdout.contains("out"));
        assert!(res.stderr.contains("err"));
    }

    #[test]
    fn not_found_detection() {
        let res = RunResult {
            exit_code: 127,
            stdout: String::new(),
            stderr: "logcat: not found".to_owned(),
            timed_out: false,
        };
        assert!(res.is_not_found());
    }

    #[test]
    fn quoting_escapes_single_quotes() {
        assert_eq!(shell_quote("it's"), "'it'\\''s'");
    }
}
