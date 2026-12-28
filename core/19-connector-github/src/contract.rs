//! The connector contract, Phase 11 step 1.
//!
//! Every later connector copies this shape: an identity, a
//! tool family, an auth state, and a health check that reports
//! in plain words. Connectors differ in their tools and their
//! sign-in flow; the contract they present to the rest of the
//! app does not.

use crate::health;
use crate::http::Http;
use crate::tools::NOT_CONNECTED_TEXT;

/// Connector id for GitHub.
pub const CONNECTOR_ID: &str = "github";
/// Display name shown in the app.
pub const CONNECTOR_DISPLAY_NAME: &str = "GitHub";
/// Tool family name the GitHub read tools belong to.
pub const TOOL_FAMILY: &str = "github_read";

/// Whether a connector is signed in, and if so, as whom.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum AuthState {
    /// No sign-in is stored.
    #[default]
    SignedOut,
    /// Signed in as `login` with the granted `scopes`.
    SignedIn {
        /// The account login name.
        login: String,
        /// The OAuth scopes that were granted.
        scopes: Vec<String>,
    },
}

/// The result of a connector health check, in plain words.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct HealthReport {
    /// True when the connector can make calls right now.
    pub ok: bool,
    /// A plain-words sentence saying what the check found.
    pub detail: String,
}

/// The contract every connector presents to the rest of the app.
pub trait Connector {
    /// Stable short id, for example "github".
    fn id(&self) -> &str;
    /// Name shown to the user.
    fn display_name(&self) -> &str;
    /// The family its tools belong to.
    fn tool_family(&self) -> &str;
    /// The current sign-in state.
    fn auth_state(&self) -> &AuthState;
    /// Check that the stored sign-in still works.
    fn check_health(&self, http: &dyn Http, api_base: &str) -> HealthReport;
}

/// The GitHub connector.
///
/// Holds only the sign-in state and the token the caller handed
/// in. The token itself stays owned by the caller's storage;
/// this struct borrows the value for the life of the connector
/// work and never writes it anywhere.
#[derive(Debug, Clone, Default)]
pub struct GithubConnector {
    auth_state: AuthState,
    token: Option<String>,
}

impl GithubConnector {
    /// A connector with no sign-in stored.
    pub fn new() -> Self {
        GithubConnector {
            auth_state: AuthState::SignedOut,
            token: None,
        }
    }

    /// A connector signed in as `login` with `scopes`, holding
    /// `token` for its calls.
    pub fn signed_in(login: String, scopes: Vec<String>, token: String) -> Self {
        GithubConnector {
            auth_state: AuthState::SignedIn { login, scopes },
            token: Some(token),
        }
    }

    /// Drop the sign-in and the token.
    pub fn sign_out(&mut self) {
        self.auth_state = AuthState::SignedOut;
        self.token = None;
    }

    /// The token for API calls, when signed in.
    pub fn token(&self) -> Option<&str> {
        self.token.as_deref()
    }
}

impl Connector for GithubConnector {
    fn id(&self) -> &str {
        CONNECTOR_ID
    }

    fn display_name(&self) -> &str {
        CONNECTOR_DISPLAY_NAME
    }

    fn tool_family(&self) -> &str {
        TOOL_FAMILY
    }

    fn auth_state(&self) -> &AuthState {
        &self.auth_state
    }

    fn check_health(&self, http: &dyn Http, api_base: &str) -> HealthReport {
        match self.token.as_deref() {
            Some(token) => health::check_health(http, api_base, token),
            None => HealthReport {
                ok: false,
                detail: NOT_CONNECTED_TEXT.to_string(),
            },
        }
    }
}
