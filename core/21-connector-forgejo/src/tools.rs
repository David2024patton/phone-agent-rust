//! The read-only Forgejo family tool definitions.
//!
//! Every tool here only reads. There is no write tool in
//! this connector, by design: this family hands out tokens
//! with no scopes, so the read-only line is held by building
//! no writing tools at all, and writes stay out until the
//! approvals stage.

use serde_json::{json, Value};

/// Said when a Forgejo tool runs before an instance is
/// connected.
pub const NOT_CONNECTED_TEXT: &str = "Forgejo is not connected yet, so this call could not run. Connect a Forgejo, Gitea, or Codeberg instance from the Forgejo screen in Settings, then ask again.";

/// The names of every tool this connector offers.
pub const TOOL_NAMES: [&str; 8] = [
    "forgejo_list_repos",
    "forgejo_list_files",
    "forgejo_read_file",
    "forgejo_list_issues",
    "forgejo_read_issue",
    "forgejo_list_pull_requests",
    "forgejo_read_pull_request",
    "forgejo_list_workflow_runs",
];

/// The outcome of running one read tool.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ReadToolOutcome {
    /// Compact plain text the model can use.
    pub text: String,
    /// True when the call could not run or failed.
    pub is_error: bool,
}

impl ReadToolOutcome {
    pub(crate) fn ok(text: String) -> Self {
        ReadToolOutcome {
            text,
            is_error: false,
        }
    }

    pub(crate) fn error(text: String) -> Self {
        ReadToolOutcome {
            text,
            is_error: true,
        }
    }
}

/// True when `name` is one of this connector's tools.
pub fn is_forgejo_tool(name: &str) -> bool {
    TOOL_NAMES.contains(&name)
}

/// The OpenAI-style tools array for the Forgejo read tools.
pub fn tool_definitions() -> Value {
    let owner = json!({
        "type": "string",
        "description": "The user or organization that owns the repository on the connected instance."
    });
    let repo = json!({
        "type": "string",
        "description": "The repository name."
    });
    let path = json!({
        "type": "string",
        "description": "The path inside the repository, for example src/main.rs."
    });
    let reference = json!({
        "type": "string",
        "description": "The branch, tag, or commit to read from. Leave it out for the repository's default branch."
    });
    let index = json!({
        "type": "integer",
        "description": "The issue or pull request index, the number shown in its address on the instance."
    });
    let tool = |name: &str, description: &str, properties: Value, required: &[&str]| {
        json!({
            "type": "function",
            "function": {
                "name": name,
                "description": description,
                "parameters": {
                    "type": "object",
                    "properties": properties,
                    "required": required
                }
            }
        })
    };
    json!([
        tool(
            "forgejo_list_repos",
            "List the signed-in user's repositories on the connected Forgejo, Gitea, or Codeberg instance.",
            json!({}),
            &[]
        ),
        tool(
            "forgejo_list_files",
            "List the files and folders at a path in a repository. Leave path out for the repository root and ref out for the default branch.",
            json!({
                "owner": owner.clone(),
                "repo": repo.clone(),
                "path": path.clone(),
                "ref": reference.clone()
            }),
            &["owner", "repo"]
        ),
        tool(
            "forgejo_read_file",
            "Read one file from a repository and return its text. Leave ref out for the default branch.",
            json!({
                "owner": owner.clone(),
                "repo": repo.clone(),
                "path": path.clone(),
                "ref": reference.clone()
            }),
            &["owner", "repo", "path"]
        ),
        tool(
            "forgejo_list_issues",
            "List the open issues in a repository. Pull requests are not included.",
            json!({ "owner": owner.clone(), "repo": repo.clone() }),
            &["owner", "repo"]
        ),
        tool(
            "forgejo_read_issue",
            "Read one issue from a repository by its index.",
            json!({
                "owner": owner.clone(),
                "repo": repo.clone(),
                "index": index.clone()
            }),
            &["owner", "repo", "index"]
        ),
        tool(
            "forgejo_list_pull_requests",
            "List the open pull requests in a repository.",
            json!({ "owner": owner.clone(), "repo": repo.clone() }),
            &["owner", "repo"]
        ),
        tool(
            "forgejo_read_pull_request",
            "Read one pull request from a repository by its index.",
            json!({
                "owner": owner.clone(),
                "repo": repo.clone(),
                "index": index
            }),
            &["owner", "repo", "index"]
        ),
        tool(
            "forgejo_list_workflow_runs",
            "List the most recent workflow (Actions) runs in a repository, with their status and result. Some instances do not offer run state.",
            json!({ "owner": owner, "repo": repo }),
            &["owner", "repo"]
        ),
    ])
}
