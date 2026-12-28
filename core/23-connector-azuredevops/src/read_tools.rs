//! Running the read-only Azure DevOps tools.
//!
//! Each run builds URLs under the effective base (base URL
//! plus organization), makes calls through the `Http` seam
//! with HTTP Basic (empty user name, the personal access
//! token as the password), and formats the JSON reply as
//! compact plain text the model can use. Raw JSON is never
//! passed through. List replies arrive in Azure's envelope
//! shape, `{count, value}`, and the formatters read `value`.
//!
//! Every call carries `?api-version={version}` (or
//! `&api-version=` when the URL already has a query string).

use serde_json::{json, Value};

use crate::auth::{self, BASIC_USER};
use crate::errors::plain_http_error;
use crate::html::strip_html;
use crate::http::Http;
use crate::tools::{is_azure_tool, ReadToolOutcome, NOT_CONNECTED_TEXT};

/// Most entries shown from any one list call.
pub const MAX_LIST_ITEMS: usize = 30;
/// Most work item ids taken from one WIQL query, and so the
/// most work items one list call shows.
pub const MAX_WORK_ITEMS: usize = 30;
/// Characters of a file kept before the truncation note.
pub const FILE_TEXT_LIMIT_CHARS: usize = 8000;
/// Characters of a work item description or pull request
/// description kept before the truncation note.
pub const BODY_TEXT_LIMIT_CHARS: usize = 2000;

/// The WIQL query behind `azure_list_issues`: the most
/// recently changed work items first. The ids it returns are
/// then read in one batch call.
pub const WIQL_QUERY: &str = "Select [System.Id] From WorkItems Order By [System.ChangedDate] Desc";

/// Run one read tool by name.
///
/// `api_base` is the effective base (base URL plus
/// organization, see `contract::effective_base`). `pat` is the
/// personal access token; it is only handed to the `Http`
/// seam as the Basic password and never appears in the
/// outcome text.
pub fn run_read_tool(
    http: &dyn Http,
    api_base: &str,
    pat: &str,
    api_version: &str,
    name: &str,
    args: &Value,
) -> ReadToolOutcome {
    if !is_azure_tool(name) {
        return ReadToolOutcome::error(format!(
            "Unknown Azure DevOps tool: {name}. This connector only runs the read-only Azure DevOps tools."
        ));
    }
    if !auth::pat_present(pat) {
        return ReadToolOutcome::error(NOT_CONNECTED_TEXT.to_string());
    }
    let base = api_base.trim_end_matches('/');
    match name {
        "azure_list_repos" => list_repos(http, base, pat, api_version),
        "azure_list_files" => list_files(http, base, pat, api_version, args),
        "azure_read_file" => read_file(http, base, pat, api_version, args),
        "azure_list_issues" => list_issues(http, base, pat, api_version, args),
        "azure_read_issue" => read_issue(http, base, pat, api_version, args),
        "azure_list_pull_requests" => list_pull_requests(http, base, pat, api_version),
        "azure_read_pull_request" => read_pull_request(http, base, pat, api_version, args),
        "azure_list_pipelines" => list_pipelines(http, base, pat, api_version, args),
        _ => ReadToolOutcome::error(format!("Unknown Azure DevOps tool: {name}.")),
    }
}

/// One GET through the seam, parsed as JSON.
fn get_json(http: &dyn Http, url: &str, pat: &str) -> Result<Value, ReadToolOutcome> {
    let body = http
        .get_basic(url, BASIC_USER, pat)
        .map_err(|err| ReadToolOutcome::error(plain_http_error(&err)))?;
    parse_body(&body)
}

/// One POST with a JSON body through the seam, parsed as JSON.
fn post_json(http: &dyn Http, url: &str, pat: &str, body: &str) -> Result<Value, ReadToolOutcome> {
    let reply = http
        .post_json(url, BASIC_USER, pat, body)
        .map_err(|err| ReadToolOutcome::error(plain_http_error(&err)))?;
    parse_body(&reply)
}

fn parse_body(body: &str) -> Result<Value, ReadToolOutcome> {
    serde_json::from_str(body).map_err(|_| {
        ReadToolOutcome::error("Azure DevOps sent a reply that could not be read.".to_string())
    })
}

fn list_repos(http: &dyn Http, base: &str, pat: &str, version: &str) -> ReadToolOutcome {
    let url = format!("{base}/_apis/git/repositories?api-version={version}");
    let value = match get_json(http, &url, pat) {
        Ok(value) => value,
        Err(outcome) => return outcome,
    };
    let Some(items) = envelope(&value) else {
        return not_a_list();
    };
    if items.is_empty() {
        return ReadToolOutcome::ok("No repositories were returned.".to_string());
    }
    let shown: Vec<&Value> = items.iter().take(MAX_LIST_ITEMS).collect();
    let mut lines = vec![format!("Repositories ({}):", shown.len())];
    for item in shown {
        let mut line = format!("- {}", text(item, "name"));
        let project = item
            .get("project")
            .map(|p| text(p, "name"))
            .unwrap_or_default();
        if !project.is_empty() {
            line.push_str(&format!(" (project {project})"));
        }
        let branch = text(item, "defaultBranch");
        if !branch.is_empty() {
            line.push_str(&format!(" [{branch}]"));
        }
        lines.push(line);
    }
    ReadToolOutcome::ok(lines.join("\n"))
}

fn list_files(
    http: &dyn Http,
    base: &str,
    pat: &str,
    version: &str,
    args: &Value,
) -> ReadToolOutcome {
    let (project, repo) = match project_repo(args) {
        Ok(pair) => pair,
        Err(outcome) => return outcome,
    };
    let path = args
        .get("path")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|p| !p.is_empty())
        .unwrap_or("/");
    let url = format!(
        "{base}/{project}/_apis/git/repositories/{repo}/items?path={path}&recursionLevel=OneLevel&api-version={version}"
    );
    let value = match get_json(http, &url, pat) {
        Ok(value) => value,
        Err(outcome) => return outcome,
    };
    let Some(items) = envelope(&value) else {
        return not_a_list();
    };
    if items.is_empty() {
        return ReadToolOutcome::ok("This folder is empty.".to_string());
    }
    let shown: Vec<&Value> = items.iter().take(MAX_LIST_ITEMS).collect();
    let mut lines = vec![format!("Files ({}):", shown.len())];
    for item in shown {
        let kind = if item
            .get("isFolder")
            .and_then(Value::as_bool)
            .unwrap_or(false)
        {
            "folder"
        } else {
            "file"
        };
        lines.push(format!("- {} ({kind})", text(item, "path")));
    }
    ReadToolOutcome::ok(lines.join("\n"))
}

fn read_file(
    http: &dyn Http,
    base: &str,
    pat: &str,
    version: &str,
    args: &Value,
) -> ReadToolOutcome {
    let (project, repo) = match project_repo(args) {
        Ok(pair) => pair,
        Err(outcome) => return outcome,
    };
    let path = match need_str(args, "path") {
        Ok(path) => path,
        Err(outcome) => return outcome,
    };
    let url = format!(
        "{base}/{project}/_apis/git/repositories/{repo}/items?path={path}&includeContent=true&api-version={version}"
    );
    let value = match get_json(http, &url, pat) {
        Ok(value) => value,
        Err(outcome) => return outcome,
    };
    let Some(content) = value.get("content").and_then(Value::as_str) else {
        return ReadToolOutcome::error(
            "Azure DevOps did not send the file contents. The path may name a folder, not a file."
                .to_string(),
        );
    };
    let body = truncate(content, FILE_TEXT_LIMIT_CHARS, "the file");
    ReadToolOutcome::ok(format!("File {path}:\n{body}"))
}

fn list_issues(
    http: &dyn Http,
    base: &str,
    pat: &str,
    version: &str,
    args: &Value,
) -> ReadToolOutcome {
    let project = match need_str(args, "project") {
        Ok(project) => project,
        Err(outcome) => return outcome,
    };
    // Step one: the WIQL query returns only ids.
    let url = format!("{base}/{project}/_apis/wit/wiql?api-version={version}");
    let query_body = json!({ "query": WIQL_QUERY }).to_string();
    let reply = match post_json(http, &url, pat, &query_body) {
        Ok(value) => value,
        Err(outcome) => return outcome,
    };
    let ids: Vec<u64> = reply
        .get("workItems")
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(|item| item.get("id").and_then(Value::as_u64))
                .take(MAX_WORK_ITEMS)
                .collect()
        })
        .unwrap_or_default();
    if ids.is_empty() {
        return ReadToolOutcome::ok(format!("The project {project} has no work items."));
    }
    // Step two: one batch call reads the fields for those ids.
    let csv = ids.iter().map(u64::to_string).collect::<Vec<_>>().join(",");
    let url = format!(
        "{base}/_apis/wit/workitems?ids={csv}&fields=System.Title,System.State,System.WorkItemType&api-version={version}"
    );
    let value = match get_json(http, &url, pat) {
        Ok(value) => value,
        Err(outcome) => return outcome,
    };
    let Some(items) = envelope(&value) else {
        return not_a_list();
    };
    if items.is_empty() {
        return ReadToolOutcome::ok(format!("The project {project} has no work items."));
    }
    let mut lines = vec![format!("Work items ({}):", items.len())];
    for item in items {
        let id = item.get("id").and_then(Value::as_u64).unwrap_or(0);
        lines.push(format!(
            "#{id} {} ({}, {})",
            field(item, "System.Title"),
            field(item, "System.State"),
            field(item, "System.WorkItemType")
        ));
    }
    ReadToolOutcome::ok(lines.join("\n"))
}

fn read_issue(
    http: &dyn Http,
    base: &str,
    pat: &str,
    version: &str,
    args: &Value,
) -> ReadToolOutcome {
    let id = match need_id(args) {
        Ok(id) => id,
        Err(outcome) => return outcome,
    };
    let url = format!("{base}/_apis/wit/workitems/{id}?api-version={version}");
    let value = match get_json(http, &url, pat) {
        Ok(value) => value,
        Err(outcome) => return outcome,
    };
    let mut lines = vec![format!(
        "Work item #{id}: {} ({}, {})",
        field(&value, "System.Title"),
        field(&value, "System.State"),
        field(&value, "System.WorkItemType")
    )];
    let description = strip_html(&field(&value, "System.Description"));
    if !description.is_empty() {
        lines.push(truncate(
            &description,
            BODY_TEXT_LIMIT_CHARS,
            "the description",
        ));
    }
    ReadToolOutcome::ok(lines.join("\n"))
}

fn list_pull_requests(http: &dyn Http, base: &str, pat: &str, version: &str) -> ReadToolOutcome {
    let url = format!("{base}/_apis/git/pullrequests?api-version={version}");
    let value = match get_json(http, &url, pat) {
        Ok(value) => value,
        Err(outcome) => return outcome,
    };
    let Some(items) = envelope(&value) else {
        return not_a_list();
    };
    if items.is_empty() {
        return ReadToolOutcome::ok("No pull requests were returned.".to_string());
    }
    let shown: Vec<&Value> = items.iter().take(MAX_LIST_ITEMS).collect();
    let mut lines = vec![format!("Pull requests ({}):", shown.len())];
    for item in shown {
        lines.push(pull_request_line(item));
    }
    ReadToolOutcome::ok(lines.join("\n"))
}

fn read_pull_request(
    http: &dyn Http,
    base: &str,
    pat: &str,
    version: &str,
    args: &Value,
) -> ReadToolOutcome {
    let id = match need_id(args) {
        Ok(id) => id,
        Err(outcome) => return outcome,
    };
    let url = format!("{base}/_apis/git/pullrequests/{id}?api-version={version}");
    let value = match get_json(http, &url, pat) {
        Ok(value) => value,
        Err(outcome) => return outcome,
    };
    let mut lines = vec![pull_request_line(&value)];
    let source = text(&value, "sourceRefName");
    let target = text(&value, "targetRefName");
    if !source.is_empty() && !target.is_empty() {
        lines.push(format!(
            "Merges {} into {}",
            short_ref(&source),
            short_ref(&target)
        ));
    }
    let description = text(&value, "description");
    if !description.is_empty() {
        lines.push(truncate(
            &description,
            BODY_TEXT_LIMIT_CHARS,
            "the description",
        ));
    }
    ReadToolOutcome::ok(lines.join("\n"))
}

/// One "#id title (status, in repo, by name)" line.
fn pull_request_line(item: &Value) -> String {
    let id = item
        .get("pullRequestId")
        .and_then(Value::as_u64)
        .unwrap_or(0);
    let repo = item
        .get("repository")
        .map(|r| text(r, "name"))
        .unwrap_or_default();
    let creator = item
        .get("createdBy")
        .map(|u| text(u, "displayName"))
        .unwrap_or_default();
    let mut line = format!("#{} {} ({})", id, text(item, "title"), text(item, "status"));
    if !repo.is_empty() {
        line.push_str(&format!(", in {repo}"));
    }
    if !creator.is_empty() {
        line.push_str(&format!(", by {creator}"));
    }
    line
}

fn list_pipelines(
    http: &dyn Http,
    base: &str,
    pat: &str,
    version: &str,
    args: &Value,
) -> ReadToolOutcome {
    let project = match need_str(args, "project") {
        Ok(project) => project,
        Err(outcome) => return outcome,
    };
    let url = format!("{base}/{project}/_apis/pipelines?api-version={version}");
    let value = match get_json(http, &url, pat) {
        Ok(value) => value,
        Err(outcome) => return outcome,
    };
    let Some(items) = envelope(&value) else {
        return not_a_list();
    };
    if items.is_empty() {
        return ReadToolOutcome::ok("No pipelines were returned.".to_string());
    }
    let shown: Vec<&Value> = items.iter().take(MAX_LIST_ITEMS).collect();
    let mut lines = vec![format!("Pipelines ({}):", shown.len())];
    for item in shown {
        let folder = text(item, "folder");
        if folder.is_empty() {
            lines.push(format!("- {}", text(item, "name")));
        } else {
            lines.push(format!("- {} ({folder})", text(item, "name")));
        }
    }
    ReadToolOutcome::ok(lines.join("\n"))
}

/// The `value` array of Azure's `{count, value}` list envelope.
fn envelope(value: &Value) -> Option<&Vec<Value>> {
    value.get("value").and_then(Value::as_array)
}

/// The string at `key` inside a work item's `fields` object.
fn field(item: &Value, key: &str) -> String {
    item.get("fields")
        .and_then(|fields| fields.get(key))
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string()
}

/// Drop the `refs/heads/` prefix Azure puts on branch refs.
fn short_ref(name: &str) -> String {
    name.strip_prefix("refs/heads/").unwrap_or(name).to_string()
}

/// Read the required `project` and `repo` arguments.
fn project_repo(args: &Value) -> Result<(String, String), ReadToolOutcome> {
    Ok((need_str(args, "project")?, need_str(args, "repo")?))
}

/// Read a required string argument, or name what is missing.
fn need_str(args: &Value, key: &str) -> Result<String, ReadToolOutcome> {
    match args.get(key).and_then(Value::as_str) {
        Some(text) if !text.trim().is_empty() => Ok(text.trim().to_string()),
        _ => Err(ReadToolOutcome::error(format!(
            "Missing argument: {key} is needed for this Azure DevOps call."
        ))),
    }
}

/// Read the required `id` argument.
fn need_id(args: &Value) -> Result<u64, ReadToolOutcome> {
    match args.get("id").and_then(Value::as_u64) {
        Some(id) => Ok(id),
        None => Err(ReadToolOutcome::error(
            "Missing argument: id is needed for this Azure DevOps call.".to_string(),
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

fn not_a_list() -> ReadToolOutcome {
    ReadToolOutcome::error(
        "Azure DevOps sent a reply in a shape that was not expected.".to_string(),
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
