//! Running the read-only Bitbucket tools.
//!
//! Each run builds one api.bitbucket.org URL, makes one GET
//! through the `Http` seam with HTTP Basic (account email
//! plus API token), and formats the reply as compact plain
//! text the model can use. Raw JSON is never passed through.
//!
//! Bitbucket list replies come in the 2.0 envelope:
//! `{values: [...], pagelen, page, size}`. The formatters
//! read `values` out of that envelope.
//!
//! One tool is different: `bitbucket_read_file` gets the
//! file's raw text back from the API, not JSON, so its body
//! is never parsed.

use serde_json::Value;

use crate::errors::plain_http_error;
use crate::http::Http;
use crate::tools::{is_bitbucket_tool, ReadToolOutcome, NOT_CONNECTED_TEXT};

/// Page size asked for on every list call, sent as the
/// `pagelen` parameter. One page is all a tool run reads; the
/// count in the heading says how many came back.
pub const PAGE_LEN: u32 = 30;
/// Branch read when a tool call leaves `revision` out. The
/// connector does not spend a second call asking the repo
/// for its main branch name; `main` is the stated default,
/// and a caller that needs another branch passes `revision`.
pub const DEFAULT_REVISION: &str = "main";
/// Characters of a file kept before the truncation note.
pub const FILE_TEXT_LIMIT_CHARS: usize = 8000;
/// Characters of an issue or pull request body kept.
pub const BODY_TEXT_LIMIT_CHARS: usize = 2000;

/// Run one read tool by name.
///
/// `api_base` is the API root, for example
/// "https://api.bitbucket.org/2.0". `email` and `token` are
/// the signed-in credential pair, used only as the HTTP Basic
/// user and password for this one call.
pub fn run_read_tool(
    http: &dyn Http,
    api_base: &str,
    email: &str,
    token: &str,
    name: &str,
    args: &Value,
) -> ReadToolOutcome {
    if !is_bitbucket_tool(name) {
        return ReadToolOutcome::error(format!(
            "Unknown Bitbucket tool: {name}. This connector only runs the read-only Bitbucket tools."
        ));
    }
    if email.trim().is_empty() || token.trim().is_empty() {
        return ReadToolOutcome::error(NOT_CONNECTED_TEXT.to_string());
    }
    let base = api_base.trim_end_matches('/');
    let url = match build_url(base, name, args) {
        Ok(url) => url,
        Err(outcome) => return outcome,
    };
    let body = match http.get_basic(&url, email, token) {
        Ok(body) => body,
        Err(err) => return ReadToolOutcome::error(plain_http_error(&err)),
    };
    if name == "bitbucket_read_file" {
        // The src endpoint answers with the file's own text,
        // not JSON. Hand it back as text.
        return read_file(&body);
    }
    let value: Value = match serde_json::from_str(&body) {
        Ok(value) => value,
        Err(_) => {
            return ReadToolOutcome::error(
                "Bitbucket sent a reply that could not be read.".to_string(),
            );
        }
    };
    if let Some(message) = api_error_message(&value) {
        return api_error_outcome(name, &message);
    }
    format_reply(name, &value)
}

/// Build the URL for a tool, or say which argument is missing.
fn build_url(base: &str, name: &str, args: &Value) -> Result<String, ReadToolOutcome> {
    let workspace_repo = |args: &Value| -> Result<(String, String), ReadToolOutcome> {
        Ok((need_str(args, "workspace")?, need_str(args, "repo")?))
    };
    let revision = |args: &Value| -> String {
        args.get("revision")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|text| !text.is_empty())
            .unwrap_or(DEFAULT_REVISION)
            .to_string()
    };
    match name {
        "bitbucket_list_repos" => Ok(format!(
            "{base}/repositories?role=member&pagelen={PAGE_LEN}"
        )),
        "bitbucket_list_files" => {
            let (workspace, repo) = workspace_repo(args)?;
            let revision = revision(args);
            let path = args
                .get("path")
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim_matches('/');
            if path.is_empty() {
                Ok(format!(
                    "{base}/repositories/{workspace}/{repo}/src/{revision}/"
                ))
            } else {
                Ok(format!(
                    "{base}/repositories/{workspace}/{repo}/src/{revision}/{path}"
                ))
            }
        }
        "bitbucket_read_file" => {
            let (workspace, repo) = workspace_repo(args)?;
            let revision = revision(args);
            let path = need_str(args, "path")?.trim_matches('/').to_string();
            Ok(format!(
                "{base}/repositories/{workspace}/{repo}/src/{revision}/{path}"
            ))
        }
        "bitbucket_list_issues" => {
            let (workspace, repo) = workspace_repo(args)?;
            Ok(format!(
                "{base}/repositories/{workspace}/{repo}/issues?pagelen={PAGE_LEN}"
            ))
        }
        "bitbucket_read_issue" => {
            let (workspace, repo) = workspace_repo(args)?;
            let id = need_id(args)?;
            Ok(format!(
                "{base}/repositories/{workspace}/{repo}/issues/{id}"
            ))
        }
        "bitbucket_list_pull_requests" => {
            let (workspace, repo) = workspace_repo(args)?;
            Ok(format!(
                "{base}/repositories/{workspace}/{repo}/pullrequests?state=OPEN&pagelen={PAGE_LEN}"
            ))
        }
        "bitbucket_read_pull_request" => {
            let (workspace, repo) = workspace_repo(args)?;
            let id = need_id(args)?;
            Ok(format!(
                "{base}/repositories/{workspace}/{repo}/pullrequests/{id}"
            ))
        }
        "bitbucket_list_pipelines" => {
            let (workspace, repo) = workspace_repo(args)?;
            Ok(format!(
                "{base}/repositories/{workspace}/{repo}/pipelines?pagelen={PAGE_LEN}"
            ))
        }
        _ => Err(ReadToolOutcome::error(format!(
            "Unknown Bitbucket tool: {name}."
        ))),
    }
}

/// Read a required string argument, or name what is missing.
fn need_str(args: &Value, key: &str) -> Result<String, ReadToolOutcome> {
    match args.get(key).and_then(Value::as_str) {
        Some(text) if !text.trim().is_empty() => Ok(text.trim().to_string()),
        _ => Err(ReadToolOutcome::error(format!(
            "Missing argument: {key} is needed for this Bitbucket call."
        ))),
    }
}

/// Read the required `id` argument.
fn need_id(args: &Value) -> Result<u64, ReadToolOutcome> {
    match args.get("id").and_then(Value::as_u64) {
        Some(id) => Ok(id),
        None => Err(ReadToolOutcome::error(
            "Missing argument: id is needed for this Bitbucket call.".to_string(),
        )),
    }
}

/// The message inside a Bitbucket error reply, when the reply
/// is the error envelope `{error: {message: "..."}}`.
fn api_error_message(value: &Value) -> Option<String> {
    value
        .get("error")
        .and_then(|error| error.get("message"))
        .and_then(Value::as_str)
        .map(str::to_string)
}

/// Turn an error envelope into plain words. Two cases get
/// their own sentence because the error is a setting on the
/// repository, not a failure: a repo with its issue tracker
/// off, and a repo with pipelines off. The reply is never
/// faked into an empty list.
fn api_error_outcome(name: &str, message: &str) -> ReadToolOutcome {
    match name {
        "bitbucket_list_issues" | "bitbucket_read_issue" => ReadToolOutcome::error(
            "This repository has no issue tracker turned on in Bitbucket, so there are no issues to read. Turn the tracker on in the repository settings if it should have one."
                .to_string(),
        ),
        "bitbucket_list_pipelines" => ReadToolOutcome::error(
            "Pipelines are not turned on for this repository in Bitbucket, so there are no pipeline runs to list. Turn pipelines on in the repository settings if it should have them."
                .to_string(),
        ),
        _ => ReadToolOutcome::error(format!("Bitbucket could not do that: {message}")),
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

/// The display name of the user object at `key`, or an empty
/// string. Bitbucket names people with `display_name`.
fn display_name_of(value: &Value, key: &str) -> String {
    value
        .get(key)
        .and_then(|user| user.get("display_name"))
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string()
}

/// The `values` array out of the list envelope.
fn values(value: &Value) -> Option<&Vec<Value>> {
    value.get("values").and_then(Value::as_array)
}

/// Format a parsed reply for the tool that asked for it.
fn format_reply(name: &str, value: &Value) -> ReadToolOutcome {
    match name {
        "bitbucket_list_repos" => list_repos(value),
        "bitbucket_list_files" => list_files(value),
        "bitbucket_list_issues" => list_issues(value),
        "bitbucket_read_issue" => read_issue(value),
        "bitbucket_list_pull_requests" => list_pull_requests(value),
        "bitbucket_read_pull_request" => read_pull_request(value),
        "bitbucket_list_pipelines" => list_pipelines(value),
        _ => ReadToolOutcome::error(format!("Unknown Bitbucket tool: {name}.")),
    }
}

fn list_repos(value: &Value) -> ReadToolOutcome {
    let Some(items) = values(value) else {
        return not_a_list();
    };
    if items.is_empty() {
        return ReadToolOutcome::ok("No repositories were returned.".to_string());
    }
    let mut lines = vec![format!("Repositories ({}):", items.len())];
    for item in items {
        let mut line = format!("- {}", text(item, "full_name"));
        let name = text(item, "name");
        if !name.is_empty() && text(item, "full_name") != name {
            line.push_str(&format!(" ({name})"));
        }
        lines.push(line);
    }
    ReadToolOutcome::ok(lines.join("\n"))
}

fn list_files(value: &Value) -> ReadToolOutcome {
    let Some(items) = values(value) else {
        return not_a_list();
    };
    if items.is_empty() {
        return ReadToolOutcome::ok("This folder is empty.".to_string());
    }
    let mut lines = vec![format!("Files ({}):", items.len())];
    for item in items {
        let path = text(item, "path");
        let kind = text(item, "type");
        let size = item.get("size").and_then(Value::as_u64);
        let line = match (kind.as_str(), size) {
            ("commit_directory", _) => format!("- {path} (folder)"),
            ("blob", Some(size)) => format!("- {path} (file, {size} bytes)"),
            ("blob", None) => format!("- {path} (file)"),
            _ => format!("- {path} ({kind})"),
        };
        lines.push(line);
    }
    ReadToolOutcome::ok(lines.join("\n"))
}

/// The read file outcome: the body already is the file text.
fn read_file(body: &str) -> ReadToolOutcome {
    if body.trim().is_empty() {
        return ReadToolOutcome::ok("The file is empty.".to_string());
    }
    ReadToolOutcome::ok(truncate(body, FILE_TEXT_LIMIT_CHARS, "the file"))
}

fn list_issues(value: &Value) -> ReadToolOutcome {
    let Some(items) = values(value) else {
        return not_a_list();
    };
    if items.is_empty() {
        return ReadToolOutcome::ok("No issues were returned.".to_string());
    }
    let mut lines = vec![format!("Issues ({}):", items.len())];
    for item in items {
        lines.push(id_line(item));
    }
    ReadToolOutcome::ok(lines.join("\n"))
}

fn list_pull_requests(value: &Value) -> ReadToolOutcome {
    let Some(items) = values(value) else {
        return not_a_list();
    };
    if items.is_empty() {
        return ReadToolOutcome::ok("No open pull requests were returned.".to_string());
    }
    let mut lines = vec![format!("Open pull requests ({}):", items.len())];
    for item in items {
        lines.push(id_line(item));
    }
    ReadToolOutcome::ok(lines.join("\n"))
}

/// One "#id title (state, by display name)" line.
fn id_line(item: &Value) -> String {
    let id = item.get("id").and_then(Value::as_u64).unwrap_or(0);
    let by = display_name_of(item, "author");
    let by = if by.is_empty() {
        display_name_of(item, "reporter")
    } else {
        by
    };
    if by.is_empty() {
        format!("#{} {} ({})", id, text(item, "title"), text(item, "state"))
    } else {
        format!(
            "#{} {} ({}, by {})",
            id,
            text(item, "title"),
            text(item, "state"),
            by
        )
    }
}

fn read_issue(value: &Value) -> ReadToolOutcome {
    let id = value.get("id").and_then(Value::as_u64).unwrap_or(0);
    let mut lines = vec![format!(
        "Issue #{id}: {} ({})",
        text(value, "title"),
        text(value, "state")
    )];
    let reporter = display_name_of(value, "reporter");
    if !reporter.is_empty() {
        lines.push(format!("Reported by {reporter}"));
    }
    let body = value
        .get("content")
        .and_then(|content| content.get("raw"))
        .and_then(Value::as_str)
        .unwrap_or("");
    if !body.is_empty() {
        lines.push(truncate(body, BODY_TEXT_LIMIT_CHARS, "the text"));
    }
    ReadToolOutcome::ok(lines.join("\n"))
}

fn read_pull_request(value: &Value) -> ReadToolOutcome {
    let id = value.get("id").and_then(Value::as_u64).unwrap_or(0);
    let mut lines = vec![format!(
        "Pull request #{id}: {} ({})",
        text(value, "title"),
        text(value, "state")
    )];
    let author = display_name_of(value, "author");
    if !author.is_empty() {
        lines.push(format!("Opened by {author}"));
    }
    let body = text(value, "description");
    if !body.is_empty() {
        lines.push(truncate(&body, BODY_TEXT_LIMIT_CHARS, "the text"));
    }
    ReadToolOutcome::ok(lines.join("\n"))
}

fn list_pipelines(value: &Value) -> ReadToolOutcome {
    let Some(items) = values(value) else {
        return not_a_list();
    };
    if items.is_empty() {
        return ReadToolOutcome::ok("No pipeline runs were returned.".to_string());
    }
    let mut lines = vec![format!("Pipeline runs ({}):", items.len())];
    for item in items {
        let state = item.get("state").cloned().unwrap_or(Value::Null);
        let state_name = text(&state, "name");
        let result = state
            .get("result")
            .and_then(|result| result.get("name"))
            .and_then(Value::as_str)
            .unwrap_or("");
        let state_text = if result.is_empty() {
            state_name
        } else {
            format!("{state_name}, {result}")
        };
        let target = item.get("target").cloned().unwrap_or(Value::Null);
        let branch = text(&target, "ref_name");
        let uuid = text(item, "uuid");
        if branch.is_empty() {
            lines.push(format!("- {uuid} ({state_text})"));
        } else {
            lines.push(format!("- {uuid} on {branch} ({state_text})"));
        }
    }
    ReadToolOutcome::ok(lines.join("\n"))
}

fn not_a_list() -> ReadToolOutcome {
    ReadToolOutcome::error("Bitbucket sent a reply in a shape that was not expected.".to_string())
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
