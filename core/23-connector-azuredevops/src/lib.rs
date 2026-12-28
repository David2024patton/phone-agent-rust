//! Module 23-connector-azuredevops: Azure DevOps sign-in and
//! read tools.
//!
//! This crate owns everything about Azure DevOps that can be
//! decided without a socket:
//!
//! - `contract`: the connector contract (copied from the
//!   GitHub connector), plus the Azure DevOps implementation
//!   of it and the effective base builder.
//! - `http`: the transport seam. The app shell owns the real
//!   HTTP stack; this crate only says what it needs from it.
//!   Calls authenticate with HTTP Basic, so the seam takes a
//!   user name and a password per call.
//! - `auth`: the personal access token door. PAT calls are
//!   Basic with an empty user name and the token as the
//!   password. There is no device flow module: Microsoft's
//!   device code flow depends on tenant conditional access
//!   policies and is not built.
//! - `tools`: the read-only tool definitions and their names.
//! - `read_tools`: running one read tool and formatting the
//!   reply as compact plain text.
//! - `health`: the signed-in check against
//!   `GET /_apis/connectionData`.
//! - `html`: a tiny tag stripper for work item descriptions.
//!
//! Account values (base URL, organization, API version,
//! token) arrive as parameters from the caller, who reads
//! them from pa-config and the KeyVault. Nothing about a
//! specific account is wired into this code, and the token
//! never appears in any output or error.

mod auth;
mod base64;
mod contract;
mod errors;
mod health;
mod html;
mod http;
mod read_tools;
mod tools;

pub use auth::{basic_authorization_header, pat_authorization_header, BASIC_USER};
pub use contract::{
    effective_base, AuthState, AzureDevOpsConnector, Connector, HealthReport, TOOL_FAMILY,
};
pub use health::check_health;
pub use http::Http;
pub use read_tools::run_read_tool;
pub use tools::{is_azure_tool, tool_definitions, ReadToolOutcome, NOT_CONNECTED_TEXT};
