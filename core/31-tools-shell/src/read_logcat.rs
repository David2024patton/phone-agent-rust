//! read_logcat: read recent device log lines through
//! the runner road, the original's dump-and-filter shape
//! in one command: logcat -d -t <lines> with an optional
//! tag and priority filter. A missing logcat program
//! gets the plain not available sentence.

use serde_json::Value;

use crate::config::ShellToolsConfig;
use crate::runner::{shell_quote, CommandRunner};
use crate::tools::{arg_string, ShellToolOutcome};

/// The priorities logcat accepts as a filter letter.
pub const PRIORITIES: [&str; 6] = ["V", "D", "I", "W", "E", "F"];

/// Build the logcat command for one call. Err is the
/// plain refusal text for a bad priority.
pub fn logcat_cmd(
    config: &ShellToolsConfig,
    lines: u32,
    tag: Option<&str>,
    priority: Option<&str>,
) -> Result<String, String> {
    let priority = priority
        .map(|p| p.trim().to_uppercase())
        .filter(|p| !p.is_empty());
    if let Some(priority) = &priority {
        if !PRIORITIES.contains(&priority.as_str()) {
            return Err(format!(
                "Unknown priority '{priority}' (use V, D, I, W, E or F)"
            ));
        }
    }
    let mut command = format!(
        "{} -d -t {}",
        shell_quote(&config.logcat_path),
        lines.clamp(1, config.logcat_max_lines)
    );
    match (tag.map(str::trim).filter(|t| !t.is_empty()), priority) {
        (Some(tag), priority) => {
            command.push_str(&format!(
                " -s {}",
                shell_quote(&format!("{}:{}", tag, priority.as_deref().unwrap_or("*")))
            ));
        }
        (None, Some(priority)) => {
            command.push_str(&format!(" -s {}", shell_quote(&format!("*:{priority}"))));
        }
        _ => {}
    }
    Ok(command)
}

/// Run read_logcat.
pub fn run(
    config: &ShellToolsConfig,
    runner: &dyn CommandRunner,
    arguments: &Value,
) -> ShellToolOutcome {
    let lines = arguments
        .get("lines")
        .and_then(Value::as_u64)
        .and_then(|value| u32::try_from(value).ok())
        .unwrap_or(config.logcat_default_lines);
    let tag = arg_string(arguments, "tag");
    let priority = arg_string(arguments, "priority");
    let command = match logcat_cmd(config, lines, tag.as_deref(), priority.as_deref()) {
        Ok(command) => command,
        Err(text) => return ShellToolOutcome::refused(text),
    };
    let res = runner.run(
        &command,
        &config.root,
        config.logcat_timeout_ms,
        config.probe_max_output_chars.max(config.bg_log_tail_chars),
    );
    if res.is_not_found() {
        return ShellToolOutcome::error(
            "logcat is not available here. It ships with Android; if this is a workspace \
             without the Android tools, there is no device log to read.",
        );
    }
    if res.timed_out {
        return ShellToolOutcome::error("Reading the device log timed out.");
    }
    let mut text = res.stdout.trim_end().to_owned();
    if !res.stderr.trim().is_empty() {
        if !text.is_empty() {
            text.push('\n');
        }
        text.push_str(res.stderr.trim_end());
    }
    if res.exit_code != 0 {
        return ShellToolOutcome::error(if text.is_empty() {
            format!("logcat failed with exit code {}", res.exit_code)
        } else {
            text
        });
    }
    if text.is_empty() {
        return ShellToolOutcome::ok("No log lines matched.");
    }
    ShellToolOutcome::ok(text)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{canned, test_config, FakeRunner, TempRoot};
    use serde_json::json;

    #[test]
    fn command_shapes() {
        let config = ShellToolsConfig::default();
        assert_eq!(
            logcat_cmd(&config, 50, None, None).unwrap(),
            "'logcat' -d -t 50"
        );
        assert_eq!(
            logcat_cmd(&config, 50, Some("MyTag"), Some("w")).unwrap(),
            "'logcat' -d -t 50 -s 'MyTag:W'"
        );
        assert!(logcat_cmd(&config, 50, None, Some("X")).is_err());
        // The line count clamps to the configured cap.
        assert!(logcat_cmd(&config, 99_999, None, None)
            .unwrap()
            .contains("-t 5000"));
    }

    #[test]
    fn missing_logcat_reads_plainly() {
        let temp = TempRoot::new();
        let config = test_config(&temp.root);
        let runner = FakeRunner::new(vec![canned(127, "", "logcat: not found")]);
        let out = run(&config, &runner, &json!({}));
        assert!(out.is_error);
        assert!(
            out.text.contains("logcat is not available here"),
            "{}",
            out.text
        );
    }

    #[test]
    fn lines_come_back_as_the_output() {
        let temp = TempRoot::new();
        let config = test_config(&temp.root);
        let runner = FakeRunner::new(vec![canned(0, "01-01 I tag: hello", "")]);
        let out = run(&config, &runner, &json!({"lines": 10}));
        assert!(!out.is_error);
        assert!(out.text.contains("hello"));
    }
}
