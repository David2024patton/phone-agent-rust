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
//! - `tools`: the read-only tool definitions and their names.
//! - `read_tools`: running one read tool and formatting the
//!   reply as compact plain text.
//! - `health`: the signed-in check against `GET /user`.
//!
//! Account values (client id, scopes, API base, token) arrive
//! as parameters from the caller, who reads them from pa-config.
//! Nothing about a specific account is wired into this code.

mod base64;
mod contract;
mod device_flow;
mod errors;
mod health;
mod http;
mod read_tools;
mod tools;

pub use contract::{AuthState, Connector, GithubConnector, HealthReport, TOOL_FAMILY};
pub use device_flow::{
    build_device_code_request, build_poll_request, parse_device_code_response, parse_poll_response,
    DeviceCodeGrant, PollClock, PollOutcome,
};
pub use health::check_health;
pub use http::Http;
pub use read_tools::run_read_tool;
pub use tools::{is_github_tool, tool_definitions, ReadToolOutcome, NOT_CONNECTED_TEXT};
