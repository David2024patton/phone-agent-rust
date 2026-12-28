//! The connector contract, copied in shape from the GitHub
//! connector (Phase 11).
//!
//! Every connector presents the same shape to the rest of the
//! app: an identity, a tool family, an auth state, and a
//! health check that reports in plain words. Connectors differ
//! in their tools and their sign-in flow; the contract does
//! not.

use std::fmt;

use crate::health;
use crate::http::Http;
use crate::tools::NOT_CONNECTED_TEXT;

/// Connector id for Bitbucket.
pub const CONNECTOR_ID: &str = "bitbucket";
/// Display name shown in the app.
pub const CONNECTOR_DISPLAY_NAME: &str = "Bitbucket";
/// Tool family name the Bitbucket read tools belong to.
pub const TOOL_FAMILY: &str = "bitbucket_read";

/// Whether a connector is signed in, and if so, as whom.
///
/// Bitbucket note: unlike GitHub OAuth scopes, which are
/// granted to the app at sign-in, Bitbucket API token scopes
/// live on the token itself, inside the user's Atlassian
/// account, and the API does not report them back. So a signed
/// in Bitbucket state always carries an empty `scopes` vec,
/// and `login` carries the account display name from
/// `GET /user`, which is the name Bitbucket shows for the
/// account.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum AuthState {
    /// No sign-in is stored.
    #[default]
    SignedOut,
    /// Signed in as the account named `login`, with the
    /// granted `scopes` (always empty for Bitbucket; see the
    /// note on this enum).
    SignedIn {
        /// The account display name.
        login: String,
        /// Always empty for Bitbucket: token scopes live on
        /// the token, not on this state.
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
    /// Stable short id, for example "bitbucket".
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

/// The Bitbucket connector.
///
/// Holds only the sign-in state and the credential pair the
/// caller handed in (account email and API token). The token
/// stays owned by the caller's KeyVault storage; this struct
/// borrows the value for the life of the connector work and
/// never writes it anywhere.
#[derive(Clone, Default)]
pub struct BitbucketConnector {
    auth_state: AuthState,
    email: Option<String>,
    token: Option<String>,
}

impl fmt::Debug for BitbucketConnector {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // The email and token are never printed: the email is
        // account data and the token is a secret, so the debug
        // form says only whether a pair is held.
        f.debug_struct("BitbucketConnector")
            .field("auth_state", &self.auth_state)
            .field("has_credentials", &self.token.is_some())
            .finish()
    }
}

impl BitbucketConnector {
    /// A connector with no sign-in stored.
    pub fn new() -> Self {
        BitbucketConnector {
            auth_state: AuthState::SignedOut,
            email: None,
            token: None,
        }
    }

    /// A connector signed in as the account with display name
    /// `login`, holding the account `email` and API `token`
    /// for its calls. `scopes` on the auth state is empty by
    /// design: Bitbucket token scopes live on the token
    /// itself and are not reported by the API.
    pub fn signed_in(login: String, email: String, token: String) -> Self {
        BitbucketConnector {
            auth_state: AuthState::SignedIn {
                login,
                scopes: Vec::new(),
            },
            email: Some(email),
            token: Some(token),
        }
    }

    /// Drop the sign-in and the credential pair.
    pub fn sign_out(&mut self) {
        self.auth_state = AuthState::SignedOut;
        self.email = None;
        self.token = None;
    }

    /// The account email for API calls, when signed in.
    pub fn email(&self) -> Option<&str> {
        self.email.as_deref()
    }

    /// The API token for API calls, when signed in.
    pub fn token(&self) -> Option<&str> {
        self.token.as_deref()
    }
}

impl Connector for BitbucketConnector {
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
        match (self.email.as_deref(), self.token.as_deref()) {
            (Some(email), Some(token)) => health::check_health(http, api_base, email, token),
            _ => HealthReport {
                ok: false,
                detail: NOT_CONNECTED_TEXT.to_string(),
            },
        }
    }
}
