//! The read-only Bitbucket tool definitions.
//!
//! Every tool here only reads. There is no write tool in this
//! connector, by design: the first Bitbucket stage is sign-in
//! and reading, and writes stay out until a later approved
//! stage.

use serde_json::{json, Value};

/// Said when a Bitbucket tool runs before Bitbucket is
/// connected.
pub const NOT_CONNECTED_TEXT: &str = "Bitbucket is not connected yet, so this call could not run. Connect Bitbucket from the Bitbucket screen in Settings by pasting your Atlassian API token with your account email, then ask again.";

/// The names of every tool this connector offers.
pub const TOOL_NAMES: [&str; 8] = [
    "bitbucket_list_repos",
    "bitbucket_list_files",
    "bitbucket_read_file",
    "bitbucket_list_issues",
    "bitbucket_read_issue",
    "bitbucket_list_pull_requests",
    "bitbucket_read_pull_request",
    "bitbucket_list_pipelines",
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
pub fn is_bitbucket_tool(name: &str) -> bool {
    TOOL_NAMES.contains(&name)
}

/// The OpenAI-style tools array for the Bitbucket read tools.
pub fn tool_definitions() -> Value {
    let workspace = json!({
        "type": "string",
        "description": "The Bitbucket workspace that owns the repository."
    });
    let repo = json!({
        "type": "string",
        "description": "The repository slug inside the workspace."
    });
    let path = json!({
        "type": "string",
        "description": "The path inside the repository, for example src/main.rs."
    });
    let revision = json!({
        "type": "string",
        "description": "The branch, tag, or commit to read at. Defaults to main."
    });
    let id = json!({
        "type": "integer",
        "description": "The issue or pull request id inside the repository."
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
            "bitbucket_list_repos",
            "List the Bitbucket repositories the signed-in account is a member of.",
            json!({}),
            &[]
        ),
        tool(
            "bitbucket_list_files",
            "List the files and folders at a path in a Bitbucket repository. Leave path out for the repository root, and revision out to read the main branch.",
            json!({
                "workspace": workspace.clone(),
                "repo": repo.clone(),
                "path": path.clone(),
                "revision": revision.clone()
            }),
            &["workspace", "repo"]
        ),
        tool(
            "bitbucket_read_file",
            "Read one file from a Bitbucket repository and return its text. Leave revision out to read the main branch.",
            json!({
                "workspace": workspace.clone(),
                "repo": repo.clone(),
                "path": path.clone(),
                "revision": revision.clone()
            }),
            &["workspace", "repo", "path"]
        ),
        tool(
            "bitbucket_list_issues",
            "List the issues in a Bitbucket repository. A repository with its issue tracker turned off has no issues to list.",
            json!({ "workspace": workspace.clone(), "repo": repo.clone() }),
            &["workspace", "repo"]
        ),
        tool(
            "bitbucket_read_issue",
            "Read one issue from a Bitbucket repository by its id.",
            json!({
                "workspace": workspace.clone(),
                "repo": repo.clone(),
                "id": id.clone()
            }),
            &["workspace", "repo", "id"]
        ),
        tool(
            "bitbucket_list_pull_requests",
            "List the open pull requests in a Bitbucket repository.",
            json!({ "workspace": workspace.clone(), "repo": repo.clone() }),
            &["workspace", "repo"]
        ),
        tool(
            "bitbucket_read_pull_request",
            "Read one pull request from a Bitbucket repository by its id.",
            json!({
                "workspace": workspace.clone(),
                "repo": repo.clone(),
                "id": id
            }),
            &["workspace", "repo", "id"]
        ),
        tool(
            "bitbucket_list_pipelines",
            "List the recent pipeline runs in a Bitbucket repository. A repository with pipelines turned off has no runs to list.",
            json!({ "workspace": workspace, "repo": repo }),
            &["workspace", "repo"]
        ),
    ])
}
