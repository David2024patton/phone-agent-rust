//! Module 24-connector-sourcehut: SourceHut token sign-in
//! and read tools.
//!
//! This crate owns everything about SourceHut that can be
//! decided without a socket:
//!
//! - `contract`: the connector contract copied from the
//!   GitHub connector, plus the SourceHut implementation.
//! - `http`: the transport seam. The app shell owns the real
//!   HTTP stack; this crate only says what it needs from it.
//! - `auth`: the one sign-in door, a personal access token
//!   created in the OAuth settings on meta.sr.ht.
//! - `graphql`: the shared GraphQL call shape, including the
//!   errors array SourceHut returns with HTTP 200.
//! - `tools`: the two read-only tool definitions and their
//!   names. Two is the whole family, on purpose.
//! - `read_tools`: running one read tool and formatting the
//!   reply as compact plain text.
//! - `health`: the signed-in check, the profile query against
//!   the meta service.
//!
//! Account values (service addresses, timeout, token) arrive
//! as parameters from the caller, who reads them from the
//! named settings. Nothing about a specific account is wired
//! into this code, and the token never appears in any output.

mod auth;
mod contract;
mod errors;
mod graphql;
mod health;
mod http;
mod read_tools;
mod tools;

pub use auth::{complete_token_sign_in, normalize_token, TOKEN_CREATION_PLACE};
pub use contract::{AuthState, Connector, HealthReport, SourcehutConnector, TOOL_FAMILY};
pub use graphql::{PROFILE_QUERY, REPOS_QUERY};
pub use health::{check_health, fetch_identity, Identity};
pub use http::Http;
pub use read_tools::{run_read_tool, DESCRIPTION_TEXT_LIMIT_CHARS};
pub use tools::{is_sourcehut_tool, tool_definitions, ReadToolOutcome, NOT_CONNECTED_TEXT};
