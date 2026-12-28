//! Module 20-connector-gitlab: GitLab sign-in and read tools.
//!
//! This crate owns everything about GitLab that can be decided
//! without a socket:
//!
//! - `contract`: the connector contract, copied in shape from
//!   the GitHub connector, plus the GitLab implementation.
//! - `http`: the transport seam. The app shell owns the real
//!   HTTP stack; this crate only says what it needs from it.
//! - `device_flow`: the OAuth device authorization grant
//!   (GitLab 17.1 and later), request building, reply parsing,
//!   the endpoint builders, and the poll clock state machine.
//! - `reply`: reading an OAuth reply body in either shape
//!   it can arrive in (JSON or form-encoded), and the
//!   failure kinds a reply or a poll can end with.
//! - `tools`: the read-only tool definitions and their names.
//! - `read_tools`: running one read tool and formatting the
//!   reply as compact plain text.
//! - `health`: the signed-in check against `GET /user`.
//!
//! Account values (client id, scopes, instance base URL,
//! token) arrive as parameters from the caller, who reads them
//! from pa-config. Nothing about a specific account or a
//! specific GitLab instance is wired into this code. Callers
//! hand in the instance base URL (for example
//! "https://gitlab.com"); this crate builds the API base
//! (`{base}/api/v4`) and the OAuth endpoints (`{base}/oauth/...`)
//! from it, so a self-hosted GitLab works the same way.

mod contract;
mod device_flow;
mod errors;
mod health;
mod http;
mod read_tools;
mod refresh;
mod reply;
mod tools;

pub use contract::{AuthState, Connector, GitlabConnector, HealthReport, TOOL_FAMILY};
pub use device_flow::{
    api_base, build_device_code_request, build_poll_request, device_code_from, device_code_url,
    parse_device_code_response, parse_poll_response, poll_outcome_from, token_url, DeviceCodeGrant,
    PollClock, PollOutcome, ReplyError,
};
pub use health::check_health;
pub use http::Http;
pub use read_tools::run_read_tool;
pub use refresh::{
    build_refresh_request, expiry_at_ms, parse_refresh_response, redeem_refresh, refresh_due,
    refresh_outcome_from, RefreshGrant, RefreshOutcome, RefreshThrottle, REFRESH_TOKEN_GRANT_TYPE,
};
pub use reply::{parse_reply_fields, FailureKind, ReplyFields};
pub use tools::{is_gitlab_tool, tool_definitions, ReadToolOutcome, NOT_CONNECTED_TEXT};
