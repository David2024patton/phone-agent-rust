//! The connector contract, copied in shape from the GitHub
//! connector (Phase 11 step 1).
//!
//! Every connector presents the same shape to the rest of the
//! app: an identity, a tool family, an auth state, and a health
//! check that reports in plain words. Connectors differ in
//! their tools and their sign-in flow; the contract does not.

use crate::health;
use crate::http::Http;
use crate::tools::NOT_CONNECTED_TEXT;

/// Connector id for GitLab.
pub const CONNECTOR_ID: &str = "gitlab";
/// Display name shown in the app.
pub const CONNECTOR_DISPLAY_NAME: &str = "GitLab";
/// Tool family name the GitLab read tools belong to.
pub const TOOL_FAMILY: &str = "gitlab_read";

/// Whether a connector is signed in, and if so, as whom.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum AuthState {
    /// No sign-in is stored.
    #[default]
    SignedOut,
    /// Signed in as `login` with the granted `scopes`.
    SignedIn {
        /// The account username. GitLab calls this field
        /// `username` on the user record.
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
    /// Stable short id, for example "gitlab".
    fn id(&self) -> &str;
    /// Name shown to the user.
    fn display_name(&self) -> &str;
    /// The family its tools belong to.
    fn tool_family(&self) -> &str;
    /// The current sign-in state.
    fn auth_state(&self) -> &AuthState;
    /// Check that the stored sign-in still works. `base_url`
    /// is the GitLab instance base, for example
    /// "https://gitlab.com".
    fn check_health(&self, http: &dyn Http, base_url: &str) -> HealthReport;
}

/// The GitLab connector.
///
/// Holds only the sign-in state and the token the caller handed
/// in. The token itself stays owned by the caller's storage;
/// this struct borrows the value for the life of the connector
/// work and never writes it anywhere.
#[derive(Debug, Clone, Default)]
pub struct GitlabConnector {
    auth_state: AuthState,
    token: Option<String>,
    refresh_token: Option<String>,
}

impl GitlabConnector {
    /// A connector with no sign-in stored.
    pub fn new() -> Self {
        GitlabConnector {
            auth_state: AuthState::SignedOut,
            token: None,
            refresh_token: None,
        }
    }

    /// A connector signed in as `login` with `scopes`, holding
    /// `token` for its calls.
    pub fn signed_in(login: String, scopes: Vec<String>, token: String) -> Self {
        GitlabConnector {
            auth_state: AuthState::SignedIn { login, scopes },
            token: Some(token),
            refresh_token: None,
        }
    }

    /// A connector signed in as `login` with `scopes`, holding
    /// `token` for its calls and `refresh_token` for renewing
    /// the access token when GitLab sent one at sign-in.
    pub fn signed_in_with_refresh(
        login: String,
        scopes: Vec<String>,
        token: String,
        refresh_token: Option<String>,
    ) -> Self {
        GitlabConnector {
            auth_state: AuthState::SignedIn { login, scopes },
            token: Some(token),
            refresh_token,
        }
    }

    /// Drop the sign-in and both tokens.
    pub fn sign_out(&mut self) {
        self.auth_state = AuthState::SignedOut;
        self.token = None;
        self.refresh_token = None;
    }

    /// The token for API calls, when signed in.
    pub fn token(&self) -> Option<&str> {
        self.token.as_deref()
    }

    /// The refresh token stored at sign-in, when GitLab sent one.
    pub fn refresh_token(&self) -> Option<&str> {
        self.refresh_token.as_deref()
    }
}

impl Connector for GitlabConnector {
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

    fn check_health(&self, http: &dyn Http, base_url: &str) -> HealthReport {
        match self.token.as_deref() {
            Some(token) => health::check_health(http, base_url, token),
            None => HealthReport {
                ok: false,
                detail: NOT_CONNECTED_TEXT.to_string(),
            },
        }
    }
}
