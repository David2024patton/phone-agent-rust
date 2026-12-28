//! Running the read-only SourceHut tools.
//!
//! Each run makes one GraphQL POST through the `Http` seam
//! and formats the reply as compact plain text the model can
//! use. Raw JSON is never passed through, and the token never
//! appears in the output.

use serde_json::Value;

use crate::graphql::{post_query, REPOS_QUERY};
use crate::health::fetch_identity;
use crate::http::Http;
use crate::tools::{is_sourcehut_tool, ReadToolOutcome, NOT_CONNECTED_TEXT};

/// Characters of one repository description kept before the
/// truncation note.
pub const DESCRIPTION_TEXT_LIMIT_CHARS: usize = 160;

/// Run one read tool by name.
///
/// `meta_url` is the meta service GraphQL address and
/// `git_url` is the git service GraphQL address; the caller
/// reads both from the named settings. `token` is the
/// signed-in token. Neither tool takes arguments.
pub fn run_read_tool(
    http: &dyn Http,
    meta_url: &str,
    git_url: &str,
    token: &str,
    name: &str,
    _args: &Value,
) -> ReadToolOutcome {
    if !is_sourcehut_tool(name) {
        return ReadToolOutcome::error(format!(
            "Unknown SourceHut tool: {name}. This connector only runs the read-only SourceHut tools."
        ));
    }
    if token.trim().is_empty() {
        return ReadToolOutcome::error(NOT_CONNECTED_TEXT.to_string());
    }
    match name {
        "sourcehut_profile" => profile(http, meta_url, token),
        "sourcehut_list_repos" => list_repos(http, git_url, token),
        _ => ReadToolOutcome::error(format!("Unknown SourceHut tool: {name}.")),
    }
}

/// `sourcehut_profile`: the identity query, formatted.
fn profile(http: &dyn Http, meta_url: &str, token: &str) -> ReadToolOutcome {
    match fetch_identity(http, meta_url, token) {
        Ok(identity) => ReadToolOutcome::ok(format!(
            "Canonical name: {}\nAccount id: {}",
            identity.canonical_name, identity.id
        )),
        Err(detail) => ReadToolOutcome::error(detail),
    }
}

/// `sourcehut_list_repos`: the account's git repositories.
fn list_repos(http: &dyn Http, git_url: &str, token: &str) -> ReadToolOutcome {
    let data = match post_query(http, git_url, token, REPOS_QUERY) {
        Ok(data) => data,
        Err(detail) => return ReadToolOutcome::error(detail),
    };
    let results = data
        .get("me")
        .and_then(|me| me.get("repositories"))
        .and_then(|repos| repos.get("results"))
        .and_then(Value::as_array);
    let Some(items) = results else {
        return ReadToolOutcome::error(
            "SourceHut sent a reply in a shape that was not expected.".to_string(),
        );
    };
    if items.is_empty() {
        return ReadToolOutcome::ok(
            "This SourceHut account has no git repositories visible.".to_string(),
        );
    }
    let mut lines = vec![format!("Git repositories ({}):", items.len())];
    for item in items {
        let mut line = format!("- {}", text(item, "name"));
        let visibility = text(item, "visibility");
        if !visibility.is_empty() {
            line.push_str(&format!(" ({visibility})"));
        }
        let description = text(item, "description");
        if !description.is_empty() {
            line.push_str(&format!(
                ": {}",
                truncate(&description, DESCRIPTION_TEXT_LIMIT_CHARS)
            ));
        }
        lines.push(line);
    }
    ReadToolOutcome::ok(lines.join("\n"))
}

/// A short field reader: the string at `key`, or a fallback.
fn text(value: &Value, key: &str) -> String {
    value
        .get(key)
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string()
}

/// Keep the first `limit` characters and add a plain note
/// when anything was cut.
fn truncate(content: &str, limit: usize) -> String {
    if content.chars().count() <= limit {
        return content.to_string();
    }
    let kept: String = content.chars().take(limit).collect();
    format!("{kept}\n[Truncated: the description is longer than this, so only the first part is shown.]")
}
