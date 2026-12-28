//! browser_get_logs: retrieve the host's console logs,
//! warnings, and JavaScript runtime errors, each tagged
//! with the page URL that produced it. The rendering is
//! the original's.

use serde_json::Value;

use crate::config::BrowserConfig;
use crate::host::BrowserHost;
use crate::tools::{arg_bool, arg_str, BrowserToolOutcome};

/// Runs browser_get_logs.
pub fn run(
    config: &BrowserConfig,
    host: &dyn BrowserHost,
    arguments: &Value,
) -> BrowserToolOutcome {
    let level = arg_str(arguments, "level");
    let source = arg_str(arguments, "source");
    let clear = arg_bool(arguments, "clear");
    match host.get_logs(level, source, clear, config) {
        Ok(logs) => {
            if logs.is_empty() {
                return BrowserToolOutcome::ok("No console logs captured.");
            }
            let mut out = format!("Captured Console Logs ({}):\n", logs.len());
            for log in &logs {
                out.push_str(&format!("[{}] {}", log.level, log.message));
                if !log.source.is_empty() || log.line > 0 {
                    out.push_str(&format!(" ({}:{})", log.source, log.line));
                }
                if !log.url.is_empty() {
                    let short: String = log.url.chars().take(100).collect();
                    out.push_str(&format!(" @ {short}"));
                }
                out.push('\n');
            }
            BrowserToolOutcome::ok(out.trim_end().to_owned())
        }
        Err(error) => BrowserToolOutcome::error(format!("Failed to read console logs: {error}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::BrowserConsoleLog;
    use crate::test_support::FakeHost;
    use serde_json::json;

    #[test]
    fn an_empty_buffer_says_so() {
        let host = FakeHost::default();
        let out = run(&BrowserConfig::default(), &host, &json!({}));
        assert_eq!(out.text, "No console logs captured.");
    }

    #[test]
    fn logs_render_with_level_source_and_page() {
        let mut host = FakeHost::default();
        host.logs.push(BrowserConsoleLog {
            level: "ERROR".to_owned(),
            message: "boom".to_owned(),
            source: "app.js".to_owned(),
            line: 7,
            url: "https://example.com/".to_owned(),
            timestamp: 1,
        });
        let out = run(&BrowserConfig::default(), &host, &json!({}));
        assert!(out.text.contains("Captured Console Logs (1):"));
        assert!(out
            .text
            .contains("[ERROR] boom (app.js:7) @ https://example.com/"));
    }
}
