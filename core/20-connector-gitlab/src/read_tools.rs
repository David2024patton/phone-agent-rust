//! Running the read-only GitLab tools.
//!
//! Each run builds one `{base}/api/v4` URL, makes one GET
//! through the `Http` seam, and formats the reply as compact
//! plain text the model can use. Raw JSON is never passed
//! through.
//!
//! Two shape differences from the GitHub connector, both
//! forced by the GitLab API:
//!
//! - A project is named by its path with namespace (for
//!   example "group/project") or its numeric id, and that
//!   value goes in the URL percent-encoded, so "group/project"
//!   becomes "group%2Fproject".
//! - `gitlab_read_file` uses GitLab's raw file endpoint, which
//!   returns the file text itself, not a JSON record with
//!   base64 content. So that one tool skips JSON parsing and
//!   this crate needs no base64 decoder.

use serde_json::Value;

use crate::device_flow::api_base;
use crate::errors::plain_http_error;
use crate::http::Http;
use crate::tools::{is_gitlab_tool, ReadToolOutcome, NOT_CONNECTED_TEXT};

/// Projects asked for in one list call.
pub const PROJECTS_PER_PAGE: u32 = 30;
/// Characters of a file kept before the truncation note.
pub const FILE_TEXT_LIMIT_CHARS: usize = 8000;
/// Characters of an issue or merge request body kept.
pub const BODY_TEXT_LIMIT_CHARS: usize = 2000;

/// Run one read tool by name.
///
/// `base_url` is the GitLab instance base, for example
/// "https://gitlab.com"; the API base is built from it.
/// `token` is the signed-in token.
pub fn run_read_tool(
    http: &dyn Http,
    base_url: &str,
    token: &str,
    name: &str,
    args: &Value,
) -> ReadToolOutcome {
    if !is_gitlab_tool(name) {
        return ReadToolOutcome::error(format!(
            "Unknown GitLab tool: {name}. This connector only runs the read-only GitLab tools."
        ));
    }
    if token.trim().is_empty() {
        return ReadToolOutcome::error(NOT_CONNECTED_TEXT.to_string());
    }
    let base = api_base(base_url);
    let url = match build_url(&base, name, args) {
        Ok(url) => url,
        Err(outcome) => return outcome,
    };
    let body = match http.get(&url, Some(token)) {
        Ok(body) => body,
        Err(err) => return ReadToolOutcome::error(plain_http_error(&err)),
    };
    if name == "gitlab_read_file" {
        return read_file(&body);
    }
    let value: Value = match serde_json::from_str(&body) {
        Ok(value) => value,
        Err(_) => {
            return ReadToolOutcome::error(
                "GitLab sent a reply that could not be read.".to_string(),
            );
        }
    };
    format_reply(name, &value)
}

/// Build the URL for a tool, or say which argument is missing.
fn build_url(base: &str, name: &str, args: &Value) -> Result<String, ReadToolOutcome> {
    let project = |args: &Value| -> Result<String, ReadToolOutcome> {
        Ok(url_encode(&need_str(args, "project")?))
    };
    match name {
        "gitlab_list_repos" => Ok(format!(
            "{base}/projects?membership=true&per_page={PROJECTS_PER_PAGE}"
        )),
        "gitlab_list_files" => {
            let id = project(args)?;
            let mut url = format!("{base}/projects/{id}/repository/tree");
            let mut query: Vec<String> = Vec::new();
            if let Some(path) = args.get("path").and_then(Value::as_str) {
                let path = path.trim_matches('/');
                if !path.is_empty() {
                    query.push(format!("path={}", url_encode(path)));
                }
            }
            if let Some(ref_name) = optional_str(args, "ref") {
                query.push(format!("ref={}", url_encode(&ref_name)));
            }
            if !query.is_empty() {
                url.push('?');
                url.push_str(&query.join("&"));
            }
            Ok(url)
        }
        "gitlab_read_file" => {
            let id = project(args)?;
            let path = url_encode(need_str(args, "path")?.trim_matches('/'));
            let ref_name =
                match optional_str(args, "ref").or_else(|| optional_str(args, "default_branch")) {
                    Some(ref_name) => ref_name,
                    None => {
                        return Err(ReadToolOutcome::error(
                        "Missing argument: ref is needed for this GitLab call. Give the branch \
                         to read from, or give default_branch."
                            .to_string(),
                    ));
                    }
                };
            Ok(format!(
                "{base}/projects/{id}/repository/files/{path}/raw?ref={}",
                url_encode(&ref_name)
            ))
        }
        "gitlab_list_issues" => {
            let id = project(args)?;
            Ok(format!("{base}/projects/{id}/issues?state=opened"))
        }
        "gitlab_read_issue" => {
            let id = project(args)?;
            let iid = need_iid(args)?;
            Ok(format!("{base}/projects/{id}/issues/{iid}"))
        }
        "gitlab_list_merge_requests" => {
            let id = project(args)?;
            Ok(format!("{base}/projects/{id}/merge_requests?state=opened"))
        }
        "gitlab_read_merge_request" => {
            let id = project(args)?;
            let iid = need_iid(args)?;
            Ok(format!("{base}/projects/{id}/merge_requests/{iid}"))
        }
        "gitlab_list_pipelines" => {
            let id = project(args)?;
            Ok(format!("{base}/projects/{id}/pipelines"))
        }
        _ => Err(ReadToolOutcome::error(format!(
            "Unknown GitLab tool: {name}."
        ))),
    }
}

/// Read a required string argument, or name what is missing.
fn need_str(args: &Value, key: &str) -> Result<String, ReadToolOutcome> {
    match args.get(key).and_then(Value::as_str) {
        Some(text) if !text.trim().is_empty() => Ok(text.trim().to_string()),
        _ => Err(ReadToolOutcome::error(format!(
            "Missing argument: {key} is needed for this GitLab call."
        ))),
    }
}

/// Read an optional string argument; blank counts as absent.
fn optional_str(args: &Value, key: &str) -> Option<String> {
    args.get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .map(str::to_string)
}

/// Read the required `iid` argument.
fn need_iid(args: &Value) -> Result<u64, ReadToolOutcome> {
    match args.get("iid").and_then(Value::as_u64) {
        Some(iid) => Ok(iid),
        None => Err(ReadToolOutcome::error(
            "Missing argument: iid is needed for this GitLab call.".to_string(),
        )),
    }
}

/// Percent-encode one URL path segment or query value.
///
/// Everything outside the unreserved set becomes a percent
/// escape, so a slash inside a project path or a file path
/// becomes %2F, which is the encoding the GitLab API expects
/// for those values.
fn url_encode(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for byte in value.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                out.push(byte as char);
            }
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

/// A short field reader: the string at `key`, or a fallback.
fn text(value: &Value, key: &str) -> String {
    value
        .get(key)
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string()
}

/// The username of the user object at `key`, or an empty string.
///
/// GitLab calls the account name field `username`, where
/// GitHub calls it `login`.
fn username_of(value: &Value, key: &str) -> String {
    value
        .get(key)
        .and_then(|user| user.get("username"))
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string()
}

/// Format a parsed reply for the tool that asked for it.
fn format_reply(name: &str, value: &Value) -> ReadToolOutcome {
    match name {
        "gitlab_list_repos" => list_repos(value),
        "gitlab_list_files" => list_files(value),
        "gitlab_list_issues" => list_issues(value),
        "gitlab_read_issue" => read_issue(value, "Issue"),
        "gitlab_list_merge_requests" => list_merge_requests(value),
        "gitlab_read_merge_request" => read_merge_request(value),
        "gitlab_list_pipelines" => list_pipelines(value),
        _ => ReadToolOutcome::error(format!("Unknown GitLab tool: {name}.")),
    }
}

fn list_repos(value: &Value) -> ReadToolOutcome {
    let Some(items) = value.as_array() else {
        return not_a_list();
    };
    if items.is_empty() {
        return ReadToolOutcome::ok("No projects were returned.".to_string());
    }
    let mut lines = vec![format!("Projects ({}):", items.len())];
    for item in items {
        let mut line = format!("- {}", text(item, "path_with_namespace"));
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
    let Some(items) = value.as_array() else {
        return not_a_list();
    };
    if items.is_empty() {
        return ReadToolOutcome::ok("This folder is empty.".to_string());
    }
    let mut lines = vec![format!("Files ({}):", items.len())];
    for item in items {
        // GitLab tree entries name their kind "tree" or "blob";
        // say folder or file, in the GitHub connector's words.
        let raw_kind = text(item, "type");
        let kind = match raw_kind.as_str() {
            "tree" => "dir",
            "blob" => "file",
            other => other,
        };
        lines.push(format!("- {} ({kind})", text(item, "path")));
    }
    ReadToolOutcome::ok(lines.join("\n"))
}

/// Format a raw file body. The raw endpoint sends the file
/// text itself, so there is nothing to parse.
fn read_file(body: &str) -> ReadToolOutcome {
    let kept = truncate(body, FILE_TEXT_LIMIT_CHARS, "the file");
    ReadToolOutcome::ok(format!("File contents:\n{kept}"))
}

fn list_issues(value: &Value) -> ReadToolOutcome {
    let Some(items) = value.as_array() else {
        return not_a_list();
    };
    if items.is_empty() {
        return ReadToolOutcome::ok("No open issues were returned.".to_string());
    }
    let mut lines = vec![format!("Open issues ({}):", items.len())];
    for item in items {
        lines.push(numbered_line(item));
    }
    ReadToolOutcome::ok(lines.join("\n"))
}

fn list_merge_requests(value: &Value) -> ReadToolOutcome {
    let Some(items) = value.as_array() else {
        return not_a_list();
    };
    if items.is_empty() {
        return ReadToolOutcome::ok("No open merge requests were returned.".to_string());
    }
    let mut lines = vec![format!("Open merge requests ({}):", items.len())];
    for item in items {
        lines.push(numbered_line(item));
    }
    ReadToolOutcome::ok(lines.join("\n"))
}

/// One "#iid title (state, by username)" line. GitLab numbers
/// issues and merge requests by `iid`, the number inside the
/// project, not by the global `id`.
fn numbered_line(item: &Value) -> String {
    let iid = item.get("iid").and_then(Value::as_u64).unwrap_or(0);
    let username = username_of(item, "author");
    if username.is_empty() {
        format!("#{} {} ({})", iid, text(item, "title"), text(item, "state"))
    } else {
        format!(
            "#{} {} ({}, by {})",
            iid,
            text(item, "title"),
            text(item, "state"),
            username
        )
    }
}

fn read_issue(value: &Value, kind: &str) -> ReadToolOutcome {
    let iid = value.get("iid").and_then(Value::as_u64).unwrap_or(0);
    let mut lines = vec![format!(
        "{kind} #{iid}: {} ({})",
        text(value, "title"),
        text(value, "state")
    )];
    let username = username_of(value, "author");
    if !username.is_empty() {
        lines.push(format!("Opened by {username}"));
    }
    let body = text(value, "description");
    if !body.is_empty() {
        lines.push(truncate(&body, BODY_TEXT_LIMIT_CHARS, "the text"));
    }
    ReadToolOutcome::ok(lines.join("\n"))
}

fn read_merge_request(value: &Value) -> ReadToolOutcome {
    let mut outcome = read_issue(value, "Merge request");
    if outcome.is_error {
        return outcome;
    }
    let source = text(value, "source_branch");
    let target = text(value, "target_branch");
    if !source.is_empty() && !target.is_empty() {
        outcome
            .text
            .push_str(&format!("\nBranch: {source} into {target}"));
    }
    outcome
}

fn list_pipelines(value: &Value) -> ReadToolOutcome {
    let Some(items) = value.as_array() else {
        return not_a_list();
    };
    if items.is_empty() {
        return ReadToolOutcome::ok("No pipelines were returned.".to_string());
    }
    let mut lines = vec![format!("Pipelines ({}):", items.len())];
    for item in items {
        let id = item.get("id").and_then(Value::as_u64).unwrap_or(0);
        lines.push(format!(
            "- #{} on {} ({})",
            id,
            text(item, "ref"),
            text(item, "status")
        ));
    }
    ReadToolOutcome::ok(lines.join("\n"))
}

fn not_a_list() -> ReadToolOutcome {
    ReadToolOutcome::error("GitLab sent a reply in a shape that was not expected.".to_string())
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
