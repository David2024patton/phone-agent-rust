//! Module 22-connector-bitbucket: Bitbucket sign-in and read
//! tools.
//!
//! This crate owns everything about Bitbucket that can be
//! decided without a socket:
//!
//! - `contract`: the connector contract shape copied from the
//!   GitHub connector, plus the Bitbucket implementation of it.
//! - `http`: the transport seam. The app shell owns the real
//!   HTTP stack; this crate only says what it needs from it.
//! - `auth`: the token door. Bitbucket sign-in is an Atlassian
//!   API token plus the account email, sent as HTTP Basic.
//!   There is no OAuth flow here, by design; see `auth`.
//! - `tools`: the read-only tool definitions and their names.
//! - `read_tools`: running one read tool and formatting the
//!   reply as compact plain text.
//! - `health`: the signed-in check against `GET /user`.
//!
//! Account values (email, token, API base) arrive as
//! parameters from the caller, who reads them from settings
//! and the KeyVault. Nothing about a specific account is wired
//! into this code, and the token never appears in any output
//! this crate produces.

mod auth;
mod base64;
mod contract;
mod errors;
mod health;
mod http;
mod read_tools;
mod tools;

pub use auth::basic_authorization;
pub use contract::{AuthState, BitbucketConnector, Connector, HealthReport, TOOL_FAMILY};
pub use health::check_health;
pub use http::Http;
pub use read_tools::run_read_tool;
pub use tools::{is_bitbucket_tool, tool_definitions, ReadToolOutcome, NOT_CONNECTED_TEXT};
