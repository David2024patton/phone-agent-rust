//! Module 19-connector-github: GitHub sign-in and read tools.
//!
//! This crate owns everything about GitHub that can be decided
//! without a socket:
//!
//! - `contract`: the connector contract every later connector
//!   copies, plus the GitHub implementation of it.
//! - `http`: the transport seam. The app shell owns the real
//!   HTTP stack; this crate only says what it needs from it.
//! - `device_flow`: the OAuth device flow, request building,
//!   reply parsing, and the poll clock state machine.
//! - `reply`: reading an OAuth reply body in either shape
//!   it can arrive in (JSON or form-encoded), and the
//!   failure kinds a reply or a poll can end with.
//! - `tools`: the read-only tool definitions and their names.
//! - `read_tools`: running one read tool and formatting the
//!   reply as compact plain text.
//! - `prepared`: the prepared change store the write tools
//!   keep their approved change sets in.
//! - `api_door`: the generic GitHub API door and GitHub
//!   search (0.36.95, KG38): `github_api` with its fence
//!   rules (reads ride the stored credential, writes ride
//!   the write tools' grant rule, DELETE refused outright)
//!   and `github_search` with the original's five kinds.
//! - `write_tools`: the write tools (prepare a pull request,
//!   push it, open it, comment on an issue), each fenced by
//!   an approval record from pa-approvals, and only offered
//!   when the caller says writes are enabled.
//! - `health`: the signed-in check against `GET /user`.
//! - `pat`: the personal access token fallback road
//!   (0.36.46, NG30): paste shape check and validation
//!   of a pasted token against `GET /user`.
//! - `refresh`: refresh token redemption with rotation
//!   (0.36.46, NG30): the refresh request builder, the
//!   reply reader, the due check, and the failure
//!   throttle, following the Forgejo crate's pattern.
//!
//! Account values (client id, scopes, API base, token) arrive
//! as parameters from the caller, who reads them from pa-config.
//! Nothing about a specific account is wired into this code.

mod api_door;
mod base64;
mod contract;
mod device_flow;
mod errors;
mod health;
mod http;
mod pat;
mod prepared;
mod read_tools;
mod refresh;
mod reply;
mod tools;
mod write_tools;

pub use api_door::{
    api_tool_definitions, is_github_api_tool, normalize_api_path, ApiDoorConfig, ApiToolOutcome,
    GithubApiDoor, API_TOOL_FAMILY, API_TOOL_NAMES, API_WRITE_STAGE, DELETE_REFUSED_TEXT,
    DOOR_OFF_TEXT,
};
pub use contract::{AuthState, Connector, GithubConnector, HealthReport, TOOL_FAMILY};
pub use device_flow::{
    build_device_code_request, build_poll_request, device_code_from, parse_device_code_response,
    parse_poll_response, poll_outcome_from, DeviceCodeGrant, PollClock, PollOutcome, ReplyError,
};
pub use health::check_health;
pub use http::{Http, WRITE_NOT_SUPPORTED_TEXT};
pub use pat::{clean_pat, validate_pat, PatIdentity, PAT_FORMAT_REFUSAL};
pub use prepared::{FileChange, PreparedChange, PreparedState, PreparedStore};
pub use read_tools::run_read_tool;
pub use refresh::{
    build_refresh_request, expiry_at_ms, parse_refresh_response, redeem_refresh, refresh_due,
    refresh_outcome_from, RefreshGrant, RefreshOutcome, RefreshThrottle, REFRESH_TOKEN_GRANT_TYPE,
};
pub use reply::{parse_reply_fields, FailureKind, ReplyFields};
pub use tools::{is_github_tool, tool_definitions, ReadToolOutcome, NOT_CONNECTED_TEXT};
pub use write_tools::{
    is_github_write_tool, tool_definitions_with_writes, write_tool_definitions, write_tool_info,
    GithubWriteTools, WriteToolClass, WriteToolInfo, WriteToolOutcome, COMMENT_STAGE,
    NOT_ENABLED_TEXT, NO_APPROVAL_TEXT, OPEN_STAGE, PUSH_STAGE, WRITE_TOOL_FAMILY,
    WRITE_TOOL_NAMES,
};
