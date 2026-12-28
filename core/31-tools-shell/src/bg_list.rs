//! bg_list: list background jobs, scoped to this chat
//! by default, or the workspace, or all. Each row names
//! the job's state, uptime, road, command preview,
//! working directory, and owner, with a tail of its log
//! (the original's BgListTool shape).

use serde_json::Value;

use crate::bgstore::{self, BgEntry};
use crate::config::ShellToolsConfig;
use crate::runner::CommandRunner;
use crate::tools::{arg_string, ShellToolOutcome};

/// Run bg_list.
pub fn run(
    config: &ShellToolsConfig,
    _runner: &dyn CommandRunner,
    arguments: &Value,
) -> ShellToolOutcome {
    let scope = arg_string(arguments, "scope").unwrap_or_else(|| "chat".to_owned());
    if !matches!(scope.as_str(), "chat" | "workspace" | "all") {
        return ShellToolOutcome::refused("scope must be chat, workspace or all");
    }
    let all = bgstore::list(config);
    let in_scope: Vec<&BgEntry> = all
        .iter()
        .filter(|entry| job_matches(config, entry, &scope))
        .collect();
    let hidden = all.len() - in_scope.len();
    if in_scope.is_empty() && hidden == 0 {
        return ShellToolOutcome::ok("No tracked background jobs.");
    }
    let mut text = String::new();
    if in_scope.is_empty() {
        text.push_str("No running or current jobs in this scope.\n");
    }
    if hidden > 0 {
        text.push_str(&format!(
            "{hidden} job(s) outside this scope; use scope=workspace or scope=all to inspect possible port conflicts.\n"
        ));
    }
    let now = bgstore::now_ms();
    for entry in in_scope {
        let alive = bgstore::is_alive(config, entry);
        let uptime = (entry
            .finished_at_ms
            .unwrap_or(now)
            .saturating_sub(entry.started_at_ms))
            / 1000;
        let state = match entry.termination.as_deref() {
            Some("unverified") => "status unknown".to_owned(),
            _ if alive => "running".to_owned(),
            _ => format!(
                "{} (exit {})",
                entry.termination.as_deref().unwrap_or("exited"),
                entry
                    .exit_code
                    .map(|code| code.to_string())
                    .unwrap_or_else(|| "unknown".to_owned())
            ),
        };
        let preview: String = entry
            .command
            .chars()
            .take(config.bg_command_preview_chars)
            .collect();
        text.push_str(&format!(
            "[{}] {} ({}s, via {}) {}\n",
            entry.id,
            state,
            uptime,
            entry.source.to_lowercase(),
            preview
        ));
        text.push_str(&format!("  cwd: {}\n", entry.cwd));
        let owner = match &entry.owner_session {
            None => "unknown (legacy job)".to_owned(),
            Some(owner) if Some(owner) == config.current_session.as_ref() => "this chat".to_owned(),
            Some(owner) => format!("another chat ({owner})"),
        };
        text.push_str(&format!("  owner: {owner}\n"));
        let log = bgstore::tail(config, entry);
        if !log.trim().is_empty() {
            text.push_str(log.trim_end());
            text.push('\n');
        }
    }
    ShellToolOutcome::ok(text.trim_end().to_owned())
}

/// The scope rule (the original's backgroundJobMatches):
/// all matches everything, workspace matches jobs whose
/// working directory is inside the workspace root, and
/// chat matches jobs this session owns.
pub fn job_matches(config: &ShellToolsConfig, entry: &BgEntry, scope: &str) -> bool {
    match scope {
        "all" => true,
        "workspace" => {
            let root = config.root.to_string_lossy().into_owned();
            entry.cwd == root || entry.cwd.starts_with(&format!("{root}/"))
        }
        _ => match (&config.current_session, &entry.owner_session) {
            (Some(current), Some(owner)) => current == owner,
            _ => false,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{test_config, FakeRunner, TempRoot};
    use serde_json::json;

    #[test]
    fn empty_store_reads_plainly() {
        let temp = TempRoot::new();
        let config = test_config(&temp.root);
        let runner = FakeRunner::new(vec![]);
        let out = run(&config, &runner, &json!({}));
        assert!(!out.is_error);
        assert_eq!(out.text, "No tracked background jobs.");
    }

    #[test]
    fn started_job_lists_in_all_scope() {
        let temp = TempRoot::new();
        let config = test_config(&temp.root);
        let runner = FakeRunner::new(vec![]);
        crate::bgstore::start(&config, "sleep 5").unwrap();
        let out = run(&config, &runner, &json!({"scope": "all"}));
        assert!(out.text.contains("[1] running"), "{}", out.text);
        assert!(crate::bgstore::kill(&config, 1));
    }

    #[test]
    fn bad_scope_refuses() {
        let temp = TempRoot::new();
        let config = test_config(&temp.root);
        let runner = FakeRunner::new(vec![]);
        let out = run(&config, &runner, &json!({"scope": "everywhere"}));
        assert_eq!(out.proof, "refused");
    }
}
