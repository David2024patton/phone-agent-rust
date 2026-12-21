//! The read-only GitHub tool definitions.
//!
//! Every tool here only reads. There is no write tool in this
//! connector, by design: the first GitHub stage is sign-in and
//! reading, and writes stay out until a later approved stage.

use serde_json::{json, Value};

/// Said when a GitHub tool runs before GitHub is connected.
pub const NOT_CONNECTED_TEXT: &str = "GitHub is not connected yet, so this call could not run. Connect GitHub from the GitHub screen in Settings (or the GitHub button in the chat header), then ask again.";

/// The names of every tool this connector offers.
pub const TOOL_NAMES: [&str; 8] = [
    "github_list_repos",
    "github_list_files",
    "github_read_file",
    "github_list_issues",
    "github_read_issue",
    "github_list_pull_requests",
    "github_read_pull_request",
    "github_workflow_runs",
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
pub fn is_github_tool(name: &str) -> bool {
    TOOL_NAMES.contains(&name)
}

/// The OpenAI-style tools array for the GitHub read tools.
pub fn tool_definitions() -> Value {
    let owner = json!({
        "type": "string",
        "description": "The GitHub user or organization that owns the repository."
    });
    let repo = json!({
        "type": "string",
        "description": "The repository name."
    });
    let path = json!({
        "type": "string",
        "description": "The path inside the repository, for example src/main.rs."
    });
    let number = json!({
        "type": "integer",
        "description": "The issue or pull request number."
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
            "github_list_repos",
            "List the signed-in user's GitHub repositories, most recently updated first.",
            json!({}),
            &[]
        ),
        tool(
            "github_list_files",
            "List the files and folders at a path in a GitHub repository. Leave path out for the repository root.",
            json!({ "owner": owner.clone(), "repo": repo.clone(), "path": path.clone() }),
            &["owner", "repo"]
        ),
        tool(
            "github_read_file",
            "Read one file from a GitHub repository and return its text.",
            json!({ "owner": owner.clone(), "repo": repo.clone(), "path": path.clone() }),
            &["owner", "repo", "path"]
        ),
        tool(
            "github_list_issues",
            "List the open issues in a GitHub repository. Pull requests are not included.",
            json!({ "owner": owner.clone(), "repo": repo.clone() }),
            &["owner", "repo"]
        ),
        tool(
            "github_read_issue",
            "Read one issue from a GitHub repository by its number.",
            json!({
                "owner": owner.clone(),
                "repo": repo.clone(),
                "number": number.clone()
            }),
            &["owner", "repo", "number"]
        ),
        tool(
            "github_list_pull_requests",
            "List the open pull requests in a GitHub repository.",
            json!({ "owner": owner.clone(), "repo": repo.clone() }),
            &["owner", "repo"]
        ),
        tool(
            "github_read_pull_request",
            "Read one pull request from a GitHub repository by its number.",
            json!({
                "owner": owner.clone(),
                "repo": repo.clone(),
                "number": number.clone()
            }),
            &["owner", "repo", "number"]
        ),
        tool(
            "github_workflow_runs",
            "List the most recent GitHub Actions workflow runs in a repository, with their status and result.",
            json!({ "owner": owner, "repo": repo }),
            &["owner", "repo"]
        ),
    ])
}
