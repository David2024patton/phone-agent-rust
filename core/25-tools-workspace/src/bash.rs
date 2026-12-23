//! The Bash tool: run one shell command with the
//! workspace as its working directory and return its
//! output.
//!
//! Before anything runs, the command is scanned token by
//! token: a ".." step or an absolute path outside the
//! workspace (system folders aside) refuses the call. The
//! scan is a guard rail, not a sandbox; the command still
//! runs as a normal shell process, so the tool is world
//! acting and off by default. Output is read on helper
//! threads while the main thread waits for the command
//! to exit. No clock kills the command (David's ruling,
//! 2026-12-22): it runs until it exits or the run's own
//! stop machinery ends it. When it is still running past
//! the notice threshold in the config, one plain notice
//! line is recorded on the outcome for the shell's diag
//! log, so a long command stays visible.

use std::io::Read as _;
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use serde_json::Value;

use crate::config::WorkspaceConfig;
use crate::tools::WorkspaceToolOutcome;

/// Absolute path prefixes a command may name even though
/// they sit outside the workspace: the phone system
/// folders a shell normally needs.
const ALLOWED_OUTSIDE_PREFIXES: &[&str] = &["/system", "/vendor", "/apex", "/bin", "/sbin"];

/// Split a command into tokens on whitespace, shell
/// separators, and quotes, so quoted paths are checked as
/// whole tokens too.
fn tokens(command: &str) -> Vec<String> {
    command
        .split(|c: char| {
            c.is_whitespace()
                || matches!(
                    c,
                    '&' | '|' | ';' | '<' | '>' | '(' | ')' | '\'' | '"' | '`'
                )
        })
        .filter(|token| !token.is_empty())
        .map(|token| token.to_string())
        .collect()
}

/// Lexically normalized parts of a path, for prefix
/// checks. Returns None when a ".." climbs above the
/// filesystem root.
fn normalized_parts(path: &str) -> Vec<String> {
    let mut parts: Vec<String> = Vec::new();
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            name => parts.push(name.to_string()),
        }
    }
    parts
}

fn is_inside_workspace(config: &WorkspaceConfig, token: &str) -> bool {
    let token_parts = normalized_parts(token);
    let root_text = config.root.to_string_lossy().into_owned();
    if token_parts == normalized_parts(&root_text)
        || (token_parts.len() > normalized_parts(&root_text).len()
            && token_parts[..normalized_parts(&root_text).len()]
                == normalized_parts(&root_text)[..])
    {
        return true;
    }
    if let Ok(canonical) = config.root.canonicalize() {
        let canonical_text = canonical.to_string_lossy().into_owned();
        let root_parts = normalized_parts(&canonical_text);
        return token_parts.len() >= root_parts.len()
            && token_parts[..root_parts.len()] == root_parts[..];
    }
    false
}

/// The pre-run escape scan. Returns the refusal text when
/// the command reaches outside the workspace.
fn scan_command(config: &WorkspaceConfig, command: &str) -> Option<String> {
    for token in tokens(command) {
        if token == ".."
            || token.starts_with("../")
            || token.contains("/../")
            || token.ends_with("/..")
        {
            return Some(
                "That command reaches outside the workspace with \"..\", so Bash stopped."
                    .to_string(),
            );
        }
        if token.starts_with('/') {
            if is_inside_workspace(config, &token) {
                continue;
            }
            let allowed = ALLOWED_OUTSIDE_PREFIXES
                .iter()
                .any(|prefix| token == *prefix || token.starts_with(&format!("{prefix}/")));
            if !allowed {
                return Some(format!(
                    "That command uses {token}, which is outside the workspace, so Bash stopped."
                ));
            }
        }
    }
    None
}

/// Combine stdout and stderr the way result text carries
/// them, cap the result, and add the truncation line when
/// the cap cut it.
fn combined_output(config: &WorkspaceConfig, stdout: &[u8], stderr: &[u8]) -> String {
    let mut text = String::from_utf8_lossy(stdout).into_owned();
    if !stderr.is_empty() {
        text.push_str("\n[stderr]\n");
        text.push_str(&String::from_utf8_lossy(stderr));
    }
    let cap = config.bash_max_output_bytes as usize;
    if text.len() > cap {
        let mut cut = cap;
        while cut > 0 && !text.is_char_boundary(cut) {
            cut -= 1;
        }
        text.truncate(cut);
        if !text.ends_with('\n') {
            text.push('\n');
        }
        text.push_str(&format!("[Output stopped at {cap} bytes.]"));
    }
    text
}

fn append_line(text: &str, line: &str) -> String {
    if text.is_empty() {
        line.to_string()
    } else if text.ends_with('\n') {
        format!("{text}{line}")
    } else {
        format!("{text}\n{line}")
    }
}

/// Run the Bash tool.
pub fn run(config: &WorkspaceConfig, arguments: &Value) -> WorkspaceToolOutcome {
    let Some(command) = arguments
        .get("command")
        .and_then(Value::as_str)
        .filter(|command| !command.trim().is_empty())
    else {
        return WorkspaceToolOutcome::refused("Bash needs a command.");
    };
    if let Some(refusal) = scan_command(config, command) {
        return WorkspaceToolOutcome::refused(refusal);
    }
    // A per call "timeout" argument is not honored: it
    // used to be clamped to the old bash timeout and
    // kill the command, and that killing is gone. The
    // argument is ignored when a caller still sends it.
    if let Err(e) = std::fs::create_dir_all(&config.root) {
        return WorkspaceToolOutcome::error(format!(
            "The workspace folder could not be created: {e}"
        ));
    }
    let mut child = match Command::new(&config.shell_path)
        .arg("-c")
        .arg(command)
        .current_dir(&config.root)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
    {
        Ok(child) => child,
        Err(e) => {
            return WorkspaceToolOutcome::error(format!(
                "Bash could not start the shell {}: {e}",
                config.shell_path
            ))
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
    let mut notices: Vec<String> = Vec::new();
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) => {
                if config.bash_notice_ms > 0
                    && notices.is_empty()
                    && started.elapsed() >= Duration::from_millis(config.bash_notice_ms)
                {
                    notices.push(format!(
                        "bash: the command is still running after {} ms; it keeps running until it finishes or the run is stopped",
                        config.bash_notice_ms
                    ));
                }
                std::thread::sleep(Duration::from_millis(10));
            }
            Err(e) => {
                return WorkspaceToolOutcome::error(format!(
                    "Bash could not watch the command: {e}"
                ))
            }
        }
    };
    let stdout = out_rx
        .recv_timeout(Duration::from_millis(500))
        .unwrap_or_default();
    let stderr = err_rx
        .recv_timeout(Duration::from_millis(500))
        .unwrap_or_default();
    let captured = combined_output(config, &stdout, &stderr);
    let line = match status.code() {
        Some(code) => format!("[exit code {code}]"),
        None => "[killed by signal]".to_string(),
    };
    let mut outcome = WorkspaceToolOutcome::ok(append_line(&captured, &line));
    outcome.notices = notices;
    outcome
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{test_config, TempWorkspace};
    use serde_json::json;

    #[test]
    fn echo_output_and_exit_code() {
        let ws = TempWorkspace::new();
        let config = test_config(&ws.root);
        let out = run(&config, &json!({"command": "echo hello"}));
        assert!(!out.is_error, "{}", out.text);
        assert_eq!(out.proof, "executed");
        assert!(out.text.contains("hello"), "{}", out.text);
        assert!(out.text.contains("[exit code 0]"), "{}", out.text);
    }

    #[test]
    fn nonzero_exit_is_still_executed() {
        let ws = TempWorkspace::new();
        let config = test_config(&ws.root);
        let out = run(&config, &json!({"command": "exit 3"}));
        assert!(!out.is_error, "{}", out.text);
        assert_eq!(out.proof, "executed");
        assert!(out.text.contains("[exit code 3]"), "{}", out.text);
    }

    #[test]
    fn escapes_are_refused_by_the_scan() {
        let ws = TempWorkspace::new();
        let config = test_config(&ws.root);
        let out = run(&config, &json!({"command": "echo ../secret"}));
        assert_eq!(out.proof, "refused");
        assert!(out.text.contains("\"..\""), "{}", out.text);
        let out = run(&config, &json!({"command": "cat /etc/passwd"}));
        assert_eq!(out.proof, "refused");
        assert!(out.text.contains("/etc/passwd"), "{}", out.text);
        assert!(out.text.contains("outside the workspace"), "{}", out.text);
        let out = run(&config, &json!({}));
        assert_eq!(out.text, "Bash needs a command.");
    }

    #[test]
    fn long_command_runs_past_the_old_timeout_and_notices() {
        // The test config notice threshold is 200 ms. A
        // command that sleeps past it, and past a per
        // call timeout argument that used to kill it,
        // now runs to its own exit, and the still
        // running notice fires exactly once.
        let ws = TempWorkspace::new();
        let config = test_config(&ws.root);
        let out = run(
            &config,
            &json!({"command": "sleep 1 && echo done", "timeout": 50}),
        );
        assert!(!out.is_error, "{}", out.text);
        assert_eq!(out.proof, "executed");
        assert!(out.text.contains("done"), "{}", out.text);
        assert!(out.text.contains("[exit code 0]"), "{}", out.text);
        assert_eq!(out.notices.len(), 1, "{:?}", out.notices);
        assert!(
            out.notices[0].contains("still running after 200 ms"),
            "{}",
            out.notices[0]
        );
    }

    #[test]
    fn quick_command_records_no_notice() {
        let ws = TempWorkspace::new();
        let config = test_config(&ws.root);
        let out = run(&config, &json!({"command": "echo fast"}));
        assert!(!out.is_error, "{}", out.text);
        assert!(out.notices.is_empty(), "{:?}", out.notices);
    }

    #[test]
    fn working_directory_is_the_workspace() {
        let ws = TempWorkspace::new();
        let config = test_config(&ws.root);
        let out = run(&config, &json!({"command": "pwd"}));
        let folder_name = ws.root.file_name().unwrap().to_string_lossy().into_owned();
        assert!(
            out.text
                .lines()
                .next()
                .unwrap_or("")
                .ends_with(&folder_name),
            "{}",
            out.text
        );
    }
}
