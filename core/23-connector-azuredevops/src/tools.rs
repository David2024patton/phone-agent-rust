//! The read-only Azure DevOps tool definitions.
//!
//! Every tool here only reads. There is no write tool in this
//! connector, by design: this stage is sign-in and reading,
//! and writes stay out until a later approved stage.
//!
//! Azure DevOps calls issues work items. The two issue tool
//! names keep the word "issues" so the model can find them;
//! their descriptions and output say "work items" the way
//! Azure DevOps does.

use serde_json::{json, Value};

/// Said when an Azure DevOps tool runs before Azure DevOps
/// is connected.
pub const NOT_CONNECTED_TEXT: &str = "Azure DevOps is not connected yet, so this call could not run. Add your Azure DevOps personal access token on the Azure DevOps screen in Settings, then ask again.";

/// The names of every tool this connector offers.
pub const TOOL_NAMES: [&str; 8] = [
    "azure_list_repos",
    "azure_list_files",
    "azure_read_file",
    "azure_list_issues",
    "azure_read_issue",
    "azure_list_pull_requests",
    "azure_read_pull_request",
    "azure_list_pipelines",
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
pub fn is_azure_tool(name: &str) -> bool {
    TOOL_NAMES.contains(&name)
}

/// The OpenAI-style tools array for the Azure DevOps read tools.
pub fn tool_definitions() -> Value {
    let project = json!({
        "type": "string",
        "description": "The Azure DevOps project name."
    });
    let repo = json!({
        "type": "string",
        "description": "The repository name or id."
    });
    let path = json!({
        "type": "string",
        "description": "The path inside the repository, for example /src/main.rs."
    });
    let id = json!({
        "type": "integer",
        "description": "The work item or pull request id."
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
            "azure_list_repos",
            "List the repositories in the Azure DevOps organization, with their project and default branch.",
            json!({}),
            &[]
        ),
        tool(
            "azure_list_files",
            "List the files and folders at a path in an Azure DevOps repository. Leave path out for the repository root.",
            json!({ "project": project.clone(), "repo": repo.clone(), "path": path.clone() }),
            &["project", "repo"]
        ),
        tool(
            "azure_read_file",
            "Read one file from an Azure DevOps repository and return its text.",
            json!({ "project": project.clone(), "repo": repo.clone(), "path": path.clone() }),
            &["project", "repo", "path"]
        ),
        tool(
            "azure_list_issues",
            "List the most recently changed work items in a project. Azure DevOps calls issues work items.",
            json!({ "project": project.clone() }),
            &["project"]
        ),
        tool(
            "azure_read_issue",
            "Read one work item (issue) from Azure DevOps by its id, with its description as plain text.",
            json!({ "id": id.clone() }),
            &["id"]
        ),
        tool(
            "azure_list_pull_requests",
            "List the pull requests across the Azure DevOps organization, with their status and repository.",
            json!({}),
            &[]
        ),
        tool(
            "azure_read_pull_request",
            "Read one pull request from Azure DevOps by its id.",
            json!({ "id": id }),
            &["id"]
        ),
        tool(
            "azure_list_pipelines",
            "List the pipelines in an Azure DevOps project.",
            json!({ "project": project }),
            &["project"]
        ),
    ])
}
