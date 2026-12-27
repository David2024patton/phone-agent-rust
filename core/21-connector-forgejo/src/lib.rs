//! Module 21-connector-forgejo: Forgejo, Gitea, and
//! Codeberg sign-in and read tools.
//!
//! One connector serves the whole family because all three
//! run the same API. Which server it talks to is a setting
//! (the instance address), never a value in this code.
//!
//! This crate owns everything about the family that can be
//! decided without a socket:
//!
//! - `contract`: the connector contract, copied from the
//!   GitHub connector, plus this family's implementation.
//! - `http`: the transport seam. The app shell owns the real
//!   HTTP stack; this crate only says what it needs from it.
//! - `pkce`: the RFC 7636 proof key helpers.
//! - `oauth_setup`: the readiness check for the browser
//!   sign-in (instance supplied by the user, client id
//!   registered on that instance), plus the registration
//!   steps the connect screen shows.
//! - `auth_code`: the OAuth authorization code flow with
//!   PKCE, request building and reply parsing. This family
//!   has no device flow and no OAuth scopes.
//! - `tools`: the read-only tool definitions and their names.
//! - `read_tools`: running one read tool and formatting the
//!   reply as compact plain text.
//! - `health`: the signed-in check against `GET /user`,
//!   which also validates a pasted personal token.
//!
//! Account values (instance address, client id, redirect
//! address, token) arrive as parameters from the caller, who
//! reads them from pa-config. Nothing about a specific
//! account or instance is wired into this code. The token
//! itself is stored by the shell in the KeyVault; this crate
//! never writes it anywhere and never puts it in output.

mod base64;
mod contract;
mod errors;
mod health;
mod http;
mod read_tools;
mod tools;

pub mod auth_code;
pub mod oauth_setup;
pub mod pkce;

pub use auth_code::{
    build_authorize_url, build_refresh_request, build_token_exchange_request, exchange_code,
    parse_token_response, refresh_tokens, token_url, TokenGrant,
};
pub use contract::{
    api_base, AuthState, Connector, ForgejoConnector, HealthReport, CONNECTOR_DISPLAY_NAME,
    CONNECTOR_ID, HONESTY_LINE, TOOL_FAMILY,
};
pub use health::check_health;
pub use http::Http;
pub use read_tools::{run_read_tool, RUNS_NOT_OFFERED_TEXT};
pub use tools::{is_forgejo_tool, tool_definitions, ReadToolOutcome, NOT_CONNECTED_TEXT};
