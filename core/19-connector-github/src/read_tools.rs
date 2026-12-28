//! Running the read-only GitHub tools.
//!
//! Each run builds one api.github.com URL, makes one GET
//! through the `Http` seam, and formats the JSON reply as
//! compact plain text the model can use. Raw JSON is never
//! passed through.

use serde_json::Value;

use crate::base64;
use crate::errors::plain_http_error;
use crate::http::Http;
use crate::tools::{is_github_tool, ReadToolOutcome, NOT_CONNECTED_TEXT};

/// Repositories asked for in one list call.
pub const REPOS_PER_PAGE: u32 = 30;
/// Workflow runs asked for in one list call.
pub const WORKFLOW_RUNS_PER_PAGE: u32 = 10;
/// Characters of a file kept before the truncation note.
pub const FILE_TEXT_LIMIT_CHARS: usize = 8000;
/// Characters of an issue or pull request body kept.
pub const BODY_TEXT_LIMIT_CHARS: usize = 2000;

/// Run one read tool by name.
///
/// `api_base` is the API root, for example
/// "https://api.github.com". `token` is the signed-in token.
pub fn run_read_tool(
    http: &dyn Http,
    api_base: &str,
    token: &str,
    name: &str,
    args: &Value,
) -> ReadToolOutcome {
    if !is_github_tool(name) {
        return ReadToolOutcome::error(format!(
            "Unknown GitHub tool: {name}. This connector only runs the read-only GitHub tools."
        ));
    }
    if token.trim().is_empty() {
        return ReadToolOutcome::error(NOT_CONNECTED_TEXT.to_string());
    }
    let base = api_base.trim_end_matches('/');
    let url = match build_url(base, name, args) {
        Ok(url) => url,
        Err(outcome) => return outcome,
    };
    let body = match http.get(&url, Some(token)) {
        Ok(body) => body,
        Err(err) => return ReadToolOutcome::error(plain_http_error(&err)),
    };
    let value: Value = match serde_json::from_str(&body) {
        Ok(value) => value,
        Err(_) => {
            return ReadToolOutcome::error(
                "GitHub sent a reply that could not be read.".to_string(),
            );
        }
    };
    format_reply(name, &value)
}

/// Build the URL for a tool, or say which argument is missing.
fn build_url(base: &str, name: &str, args: &Value) -> Result<String, ReadToolOutcome> {
    let owner_repo = |args: &Value| -> Result<(String, String), ReadToolOutcome> {
        Ok((need_str(args, "owner")?, need_str(args, "repo")?))
    };
    match name {
        "github_list_repos" => Ok(format!(
            "{base}/user/repos?per_page={REPOS_PER_PAGE}&sort=updated"
        )),
        "github_list_files" => {
            let (owner, repo) = owner_repo(args)?;
            let path = args
                .get("path")
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim_matches('/');
            if path.is_empty() {
                Ok(format!("{base}/repos/{owner}/{repo}/contents"))
            } else {
                Ok(format!("{base}/repos/{owner}/{repo}/contents/{path}"))
            }
        }
        "github_read_file" => {
            let (owner, repo) = owner_repo(args)?;
            let path = need_str(args, "path")?.trim_matches('/').to_string();
            Ok(format!("{base}/repos/{owner}/{repo}/contents/{path}"))
        }
        "github_list_issues" => {
            let (owner, repo) = owner_repo(args)?;
            Ok(format!("{base}/repos/{owner}/{repo}/issues?state=open"))
        }
        "github_read_issue" => {
            let (owner, repo) = owner_repo(args)?;
            let number = need_number(args)?;
            Ok(format!("{base}/repos/{owner}/{repo}/issues/{number}"))
        }
        "github_list_pull_requests" => {
            let (owner, repo) = owner_repo(args)?;
            Ok(format!("{base}/repos/{owner}/{repo}/pulls?state=open"))
        }
        "github_read_pull_request" => {
            let (owner, repo) = owner_repo(args)?;
            let number = need_number(args)?;
            Ok(format!("{base}/repos/{owner}/{repo}/pulls/{number}"))
        }
        "github_workflow_runs" => {
            let (owner, repo) = owner_repo(args)?;
            Ok(format!(
                "{base}/repos/{owner}/{repo}/actions/runs?per_page={WORKFLOW_RUNS_PER_PAGE}"
            ))
        }
        _ => Err(ReadToolOutcome::error(format!(
            "Unknown GitHub tool: {name}."
        ))),
    }
}

/// Read a required string argument, or name what is missing.
fn need_str(args: &Value, key: &str) -> Result<String, ReadToolOutcome> {
    match args.get(key).and_then(Value::as_str) {
        Some(text) if !text.trim().is_empty() => Ok(text.trim().to_string()),
        _ => Err(ReadToolOutcome::error(format!(
            "Missing argument: {key} is needed for this GitHub call."
        ))),
    }
}

/// Read the required `number` argument.
fn need_number(args: &Value) -> Result<u64, ReadToolOutcome> {
    match args.get("number").and_then(Value::as_u64) {
        Some(number) => Ok(number),
        None => Err(ReadToolOutcome::error(
            "Missing argument: number is needed for this GitHub call.".to_string(),
        )),
    }
}

/// A short field reader: the string at `key`, or a fallback.
fn text(value: &Value, key: &str) -> String {
    value
        .get(key)
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string()
}

/// The login of the user object at `key`, or an empty string.
fn login_of(value: &Value, key: &str) -> String {
    value
        .get(key)
        .and_then(|user| user.get("login"))
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string()
}

/// Format a parsed reply for the tool that asked for it.
fn format_reply(name: &str, value: &Value) -> ReadToolOutcome {
    match name {
        "github_list_repos" => list_repos(value),
        "github_list_files" => list_files(value),
        "github_read_file" => read_file(value),
        "github_list_issues" => list_issues(value),
        "github_read_issue" => read_issue(value, "Issue"),
        "github_list_pull_requests" => list_pull_requests(value),
        "github_read_pull_request" => read_issue(value, "Pull request"),
        "github_workflow_runs" => workflow_runs(value),
        _ => ReadToolOutcome::error(format!("Unknown GitHub tool: {name}.")),
    }
}

fn list_repos(value: &Value) -> ReadToolOutcome {
    let Some(items) = value.as_array() else {
        return not_a_list();
    };
    if items.is_empty() {
        return ReadToolOutcome::ok("No repositories were returned.".to_string());
    }
    let mut lines = vec![format!("Repositories ({}):", items.len())];
    for item in items {
        let mut line = format!("- {}", text(item, "full_name"));
        let description = text(item, "description");
        if !description.is_empty() {
            line.push_str(&format!(": {description}"));
        }
        let language = text(item, "language");
        if !language.is_empty() {
            line.push_str(&format!(" [{language}]"));
        }
        lines.push(line);
    }
    ReadToolOutcome::ok(lines.join("\n"))
}

fn list_files(value: &Value) -> ReadToolOutcome {
    if let Some(items) = value.as_array() {
        if items.is_empty() {
            return ReadToolOutcome::ok("This folder is empty.".to_string());
        }
        let mut lines = vec![format!("Files ({}):", items.len())];
        for item in items {
            let kind = text(item, "type");
            let size = item.get("size").and_then(Value::as_u64);
            match size {
                Some(size) if kind == "file" => {
                    lines.push(format!("- {} (file, {size} bytes)", text(item, "path")));
                }
                _ => lines.push(format!("- {} ({kind})", text(item, "path"))),
            }
        }
        return ReadToolOutcome::ok(lines.join("\n"));
    }
    if value.is_object() {
        return ReadToolOutcome::ok(format!(
            "- {} ({})",
            text(value, "path"),
            text(value, "type")
        ));
    }
    not_a_list()
}

fn read_file(value: &Value) -> ReadToolOutcome {
    let Some(encoded) = value.get("content").and_then(Value::as_str) else {
        return ReadToolOutcome::error(
            "GitHub did not send the file contents. The file may be too large to read this way."
                .to_string(),
        );
    };
    let Some(bytes) = base64::decode(encoded) else {
        return ReadToolOutcome::error("The file contents could not be decoded.".to_string());
    };
    let content = String::from_utf8_lossy(&bytes).to_string();
    let name = text(value, "name");
    let body = truncate(&content, FILE_TEXT_LIMIT_CHARS, "the file");
    ReadToolOutcome::ok(format!("File {name}:\n{body}"))
}

fn list_issues(value: &Value) -> ReadToolOutcome {
    let Some(items) = value.as_array() else {
        return not_a_list();
    };
    let issues: Vec<&Value> = items
        .iter()
        .filter(|item| item.get("pull_request").is_none())
        .collect();
    if issues.is_empty() {
        return ReadToolOutcome::ok("No open issues were returned.".to_string());
    }
    let mut lines = vec![format!("Open issues ({}):", issues.len())];
    for item in issues {
        lines.push(numbered_line(item));
    }
    ReadToolOutcome::ok(lines.join("\n"))
}

fn list_pull_requests(value: &Value) -> ReadToolOutcome {
    let Some(items) = value.as_array() else {
        return not_a_list();
    };
    if items.is_empty() {
        return ReadToolOutcome::ok("No open pull requests were returned.".to_string());
    }
    let mut lines = vec![format!("Open pull requests ({}):", items.len())];
    for item in items {
        lines.push(numbered_line(item));
    }
    ReadToolOutcome::ok(lines.join("\n"))
}

/// One "#number title (state, by login)" line.
fn numbered_line(item: &Value) -> String {
    let number = item.get("number").and_then(Value::as_u64).unwrap_or(0);
    let login = login_of(item, "user");
    if login.is_empty() {
        format!(
            "#{} {} ({})",
            number,
            text(item, "title"),
            text(item, "state")
        )
    } else {
        format!(
            "#{} {} ({}, by {})",
            number,
            text(item, "title"),
            text(item, "state"),
            login
        )
    }
}

fn read_issue(value: &Value, kind: &str) -> ReadToolOutcome {
    let number = value.get("number").and_then(Value::as_u64).unwrap_or(0);
    let mut lines = vec![format!(
        "{kind} #{number}: {} ({})",
        text(value, "title"),
        text(value, "state")
    )];
    let login = login_of(value, "user");
    if !login.is_empty() {
        lines.push(format!("Opened by {login}"));
    }
    let body = text(value, "body");
    if !body.is_empty() {
        lines.push(truncate(&body, BODY_TEXT_LIMIT_CHARS, "the text"));
    }
    ReadToolOutcome::ok(lines.join("\n"))
}

fn workflow_runs(value: &Value) -> ReadToolOutcome {
    let Some(items) = value.get("workflow_runs").and_then(Value::as_array) else {
        return not_a_list();
    };
    if items.is_empty() {
        return ReadToolOutcome::ok("No workflow runs were returned.".to_string());
    }
    let mut lines = vec![format!("Workflow runs ({}):", items.len())];
    for item in items {
        let status = text(item, "status");
        let conclusion = text(item, "conclusion");
        let result = if conclusion.is_empty() {
            status
        } else {
            format!("{status}, {conclusion}")
        };
        lines.push(format!(
            "- {} on {} ({})",
            text(item, "name"),
            text(item, "head_branch"),
            result
        ));
    }
    ReadToolOutcome::ok(lines.join("\n"))
}

fn not_a_list() -> ReadToolOutcome {
    ReadToolOutcome::error("GitHub sent a reply in a shape that was not expected.".to_string())
}

/// Keep the first `limit` characters and add a plain note
/// when anything was cut.
fn truncate(content: &str, limit: usize, what: &str) -> String {
    if content.chars().count() <= limit {
        return content.to_string();
    }
    let kept: String = content.chars().take(limit).collect();
    format!("{kept}\n[Truncated: {what} is longer than this, so only the first part is shown.]")
}
