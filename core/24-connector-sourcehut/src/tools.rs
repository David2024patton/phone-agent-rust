//! The read-only SourceHut tool definitions.
//!
//! This family is deliberately small: two read tools, not
//! eight. SourceHut is the smallest forge this app connects
//! to, and these two tools cover what this connector claims:
//! who the token belongs to, and which git repositories that
//! account can see. There is no write tool here, and there
//! are no issue or merge request tools: SourceHut's todo and
//! lists live behind different APIs this connector does not
//! claim.

use serde_json::{json, Value};

/// Said when a SourceHut tool runs before SourceHut is
/// connected.
pub const NOT_CONNECTED_TEXT: &str = "SourceHut is not connected yet, so this call could not run. Add a SourceHut personal access token from the SourceHut screen in Settings, then ask again.";

/// The names of every tool this connector offers.
pub const TOOL_NAMES: [&str; 2] = ["sourcehut_profile", "sourcehut_list_repos"];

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
pub fn is_sourcehut_tool(name: &str) -> bool {
    TOOL_NAMES.contains(&name)
}

/// The OpenAI-style tools array for the SourceHut read tools.
pub fn tool_definitions() -> Value {
    let tool = |name: &str, description: &str| {
        json!({
            "type": "function",
            "function": {
                "name": name,
                "description": description,
                "parameters": {
                    "type": "object",
                    "properties": {},
                    "required": []
                }
            }
        })
    };
    json!([
        tool(
            "sourcehut_profile",
            "Show the SourceHut account the saved token belongs to: its canonical name and account id."
        ),
        tool(
            "sourcehut_list_repos",
            "List the git repositories the signed-in SourceHut account can see, with visibility and description."
        ),
    ])
}
