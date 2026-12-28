//! The read-only GitLab tool definitions.
//!
//! Every tool here only reads. There is no write tool in this
//! connector, by design: the first GitLab stage is sign-in and
//! reading, and writes stay out until a later approved stage.
//!
//! Names follow the GitHub connector's repo-parallel shape
//! (`gitlab_list_repos`, `gitlab_read_file`, and so on) while
//! the calls underneath use GitLab project semantics: the
//! `project` argument is a project path with namespace, for
//! example "group/project", or a numeric project id, and
//! issues and merge requests are read by their project-local
//! `iid`, not by a global id.

use serde_json::{json, Value};

/// Said when a GitLab tool runs before GitLab is connected.
pub const NOT_CONNECTED_TEXT: &str = "GitLab is not connected yet, so this call could not run. Connect GitLab from the GitLab screen in Settings (or the GitLab button in the chat header), then ask again.";

/// The names of every tool this connector offers.
pub const TOOL_NAMES: [&str; 8] = [
    "gitlab_list_repos",
    "gitlab_list_files",
    "gitlab_read_file",
    "gitlab_list_issues",
    "gitlab_read_issue",
    "gitlab_list_merge_requests",
    "gitlab_read_merge_request",
    "gitlab_list_pipelines",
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
pub fn is_gitlab_tool(name: &str) -> bool {
    TOOL_NAMES.contains(&name)
}

/// The OpenAI-style tools array for the GitLab read tools.
pub fn tool_definitions() -> Value {
    let project = json!({
        "type": "string",
        "description": "The GitLab project: its path with namespace, for example group/project, or its numeric project id as a string."
    });
    let path = json!({
        "type": "string",
        "description": "The path inside the project, for example src/main.rs."
    });
    let ref_name = json!({
        "type": "string",
        "description": "The branch or tag name to read from."
    });
    let iid = json!({
        "type": "integer",
        "description": "The issue or merge request number inside this project (its iid)."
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
            "gitlab_list_repos",
            "List the GitLab projects the signed-in user is a member of, with each project's default branch.",
            json!({}),
            &[]
        ),
        tool(
            "gitlab_list_files",
            "List the files and folders at a path in a GitLab project. Leave path out for the project root. Leave ref out for the default branch.",
            json!({
                "project": project.clone(),
                "path": path.clone(),
                "ref": ref_name.clone()
            }),
            &["project"]
        ),
        tool(
            "gitlab_read_file",
            "Read one file from a GitLab project and return its text. Give ref, or default_branch when you know it, to say which branch to read from.",
            json!({
                "project": project.clone(),
                "path": path.clone(),
                "ref": ref_name.clone(),
                "default_branch": {
                    "type": "string",
                    "description": "The project's default branch name, used when ref is not given."
                }
            }),
            &["project", "path"]
        ),
        tool(
            "gitlab_list_issues",
            "List the open issues in a GitLab project.",
            json!({ "project": project.clone() }),
            &["project"]
        ),
        tool(
            "gitlab_read_issue",
            "Read one issue from a GitLab project by its number inside the project.",
            json!({
                "project": project.clone(),
                "iid": iid.clone()
            }),
            &["project", "iid"]
        ),
        tool(
            "gitlab_list_merge_requests",
            "List the open merge requests in a GitLab project.",
            json!({ "project": project.clone() }),
            &["project"]
        ),
        tool(
            "gitlab_read_merge_request",
            "Read one merge request from a GitLab project by its number inside the project.",
            json!({
                "project": project.clone(),
                "iid": iid
            }),
            &["project", "iid"]
        ),
        tool(
            "gitlab_list_pipelines",
            "List the most recent pipelines in a GitLab project, with their branch and status.",
            json!({ "project": project }),
            &["project"]
        ),
    ])
}
