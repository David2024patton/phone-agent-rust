//! Running the read-only Forgejo family tools.
//!
//! Each run builds one `{instance}/api/v1` URL, makes one
//! GET through the `Http` seam, and formats the JSON reply
//! as compact plain text the model can use. Raw JSON is
//! never passed through.
//!
//! Forgejo, Gitea, and Codeberg quirks handled here:
//! - The issue list mixes pull requests in; entries carrying
//!   a `pull_request` field are dropped from the issue list.
//! - File contents arrive base64 encoded, like GitHub.
//! - Actions run state is not offered by every instance. A
//!   404 from the runs endpoint is answered in plain words,
//!   never with made-up rows.

use serde_json::Value;

use crate::base64;
use crate::contract::api_base;
use crate::errors::plain_http_error;
use crate::http::Http;
use crate::tools::{is_forgejo_tool, ReadToolOutcome, NOT_CONNECTED_TEXT};

/// Repositories asked for in one list call.
pub const REPOS_LIMIT: u32 = 30;
/// Characters of a file kept before the truncation note.
pub const FILE_TEXT_LIMIT_CHARS: usize = 8000;
/// Characters of an issue or pull request body kept.
pub const BODY_TEXT_LIMIT_CHARS: usize = 2000;
/// Said when the runs endpoint answers 404: the instance
/// does not offer workflow run state.
pub const RUNS_NOT_OFFERED_TEXT: &str = "This instance does not offer workflow run state, so no runs can be shown for this repository. The repository itself may still be fine; this server simply does not expose its Actions runs through the API.";

/// Run one read tool by name.
///
/// `instance_url` is the instance address, for example
/// "https://forgejo.example.invalid". `token` is the signed-in token.
pub fn run_read_tool(
    http: &dyn Http,
    instance_url: &str,
    token: &str,
    name: &str,
    args: &Value,
) -> ReadToolOutcome {
    if !is_forgejo_tool(name) {
        return ReadToolOutcome::error(format!(
            "Unknown Forgejo tool: {name}. This connector only runs the read-only Forgejo tools."
        ));
    }
    if token.trim().is_empty() {
        return ReadToolOutcome::error(NOT_CONNECTED_TEXT.to_string());
    }
    let base = api_base(instance_url);
    let url = match build_url(&base, name, args) {
        Ok(url) => url,
        Err(outcome) => return outcome,
    };
    let body = match http.get(&url, Some(token)) {
        Ok(body) => body,
        Err(err) => {
            if name == "forgejo_list_workflow_runs" && err.contains("404") {
                return ReadToolOutcome::ok(RUNS_NOT_OFFERED_TEXT.to_string());
            }
            return ReadToolOutcome::error(plain_http_error(&err));
        }
    };
    let value: Value = match serde_json::from_str(&body) {
        Ok(value) => value,
        Err(_) => {
            return ReadToolOutcome::error(
                "The instance sent a reply that could not be read.".to_string(),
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
        "forgejo_list_repos" => Ok(format!("{base}/user/repos?limit={REPOS_LIMIT}")),
        "forgejo_list_files" => {
            let (owner, repo) = owner_repo(args)?;
            let path = args
                .get("path")
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim_matches('/');
            let root = if path.is_empty() {
                format!("{base}/repos/{owner}/{repo}/contents")
            } else {
                format!("{base}/repos/{owner}/{repo}/contents/{path}")
            };
            Ok(with_ref(root, args))
        }
        "forgejo_read_file" => {
            let (owner, repo) = owner_repo(args)?;
            let path = need_str(args, "path")?.trim_matches('/').to_string();
            Ok(with_ref(
                format!("{base}/repos/{owner}/{repo}/contents/{path}"),
                args,
            ))
        }
        "forgejo_list_issues" => {
            let (owner, repo) = owner_repo(args)?;
            Ok(format!("{base}/repos/{owner}/{repo}/issues?state=open"))
        }
        "forgejo_read_issue" => {
            let (owner, repo) = owner_repo(args)?;
            let index = need_index(args)?;
            Ok(format!("{base}/repos/{owner}/{repo}/issues/{index}"))
        }
        "forgejo_list_pull_requests" => {
            let (owner, repo) = owner_repo(args)?;
            Ok(format!("{base}/repos/{owner}/{repo}/pulls?state=open"))
        }
        "forgejo_read_pull_request" => {
            let (owner, repo) = owner_repo(args)?;
            let index = need_index(args)?;
            Ok(format!("{base}/repos/{owner}/{repo}/pulls/{index}"))
        }
        "forgejo_list_workflow_runs" => {
            let (owner, repo) = owner_repo(args)?;
            Ok(format!("{base}/repos/{owner}/{repo}/actions/runs"))
        }
        _ => Err(ReadToolOutcome::error(format!(
            "Unknown Forgejo tool: {name}."
        ))),
    }
}

/// Append `?ref=` when the caller named a ref. When no ref is
/// named the parameter is left off and the instance serves
/// its default branch, which is what "the default branch"
/// means on this family.
fn with_ref(url: String, args: &Value) -> String {
    match args.get("ref").and_then(Value::as_str) {
        Some(reference) if !reference.trim().is_empty() => {
            format!("{url}?ref={}", reference.trim())
        }
        _ => url,
    }
}

/// Read a required string argument, or name what is missing.
fn need_str(args: &Value, key: &str) -> Result<String, ReadToolOutcome> {
    match args.get(key).and_then(Value::as_str) {
        Some(text) if !text.trim().is_empty() => Ok(text.trim().to_string()),
        _ => Err(ReadToolOutcome::error(format!(
            "Missing argument: {key} is needed for this Forgejo call."
        ))),
    }
}

/// Read the required `index` argument (the GitHub tools call
/// the same value `number`; `number` is accepted too so a
/// caller using the GitHub habit still works).
fn need_index(args: &Value) -> Result<u64, ReadToolOutcome> {
    match args
        .get("index")
        .and_then(Value::as_u64)
        .or_else(|| args.get("number").and_then(Value::as_u64))
    {
        Some(index) => Ok(index),
        None => Err(ReadToolOutcome::error(
            "Missing argument: index is needed for this Forgejo call.".to_string(),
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
        "forgejo_list_repos" => list_repos(value),
        "forgejo_list_files" => list_files(value),
        "forgejo_read_file" => read_file(value),
        "forgejo_list_issues" => list_issues(value),
        "forgejo_read_issue" => read_issue(value, "Issue"),
        "forgejo_list_pull_requests" => list_pull_requests(value),
        "forgejo_read_pull_request" => read_issue(value, "Pull request"),
        "forgejo_list_workflow_runs" => workflow_runs(value),
        _ => ReadToolOutcome::error(format!("Unknown Forgejo tool: {name}.")),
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
        let branch = text(item, "default_branch");
        if !branch.is_empty() {
            line.push_str(&format!(" (default branch: {branch})"));
        }
        let description = text(item, "description");
        if !description.is_empty() {
            line.push_str(&format!(": {description}"));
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
                    lines.push(format!("- {} (file, {size} bytes)", text(item, "name")));
                }
                _ => lines.push(format!("- {} ({kind})", text(item, "name"))),
            }
        }
        return ReadToolOutcome::ok(lines.join("\n"));
    }
    if value.is_object() {
        return ReadToolOutcome::ok(format!(
            "- {} ({})",
            text(value, "name"),
            text(value, "type")
        ));
    }
    not_a_list()
}

fn read_file(value: &Value) -> ReadToolOutcome {
    let Some(encoded) = value.get("content").and_then(Value::as_str) else {
        return ReadToolOutcome::error(
            "The instance did not send the file contents. The file may be too large to read this way."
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

/// One "#index title (state, by login)" line. This family
/// calls the issue or pull request number its index.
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
    ReadToolOutcome::error(
        "The instance sent a reply in a shape that was not expected.".to_string(),
    )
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
