//! The connector contract, copied from the GitHub connector.
//!
//! Every connector presents the same shape to the rest of the
//! app: an identity, a tool family, an auth state, and a
//! health check that reports in plain words. Connectors
//! differ in their tools and their sign-in flow; the contract
//! does not.
//!
//! One difference from GitHub is forced by this family:
//! Forgejo, Gitea, and Codeberg have no OAuth scopes. There
//! is nothing to ask for and nothing to grant in pieces, so a
//! signed-in `AuthState` here always carries an empty scopes
//! list. The field stays in the shape so the app can handle
//! every connector the same way.

use crate::health;
use crate::http::Http;
use crate::tools::NOT_CONNECTED_TEXT;

/// Connector id for the Forgejo family.
pub const CONNECTOR_ID: &str = "forgejo";
/// Display name shown in the app.
pub const CONNECTOR_DISPLAY_NAME: &str = "Forgejo / Gitea / Codeberg";
/// Tool family name the Forgejo read tools belong to.
pub const TOOL_FAMILY: &str = "forgejo_read";

/// The honesty line the shell prints on the connect screen.
///
/// Forgejo, Gitea, and Codeberg tokens are not scoped, so the
/// user is told plainly what a token can do and what this app
/// does about it: it builds no writing tools at all.
pub const HONESTY_LINE: &str = "Forgejo, Gitea, and Codeberg have no OAuth scopes. A token from them carries everything the account can do. This app builds no writing tools, and writing stays locked until the approvals stage.";

/// The API root for an instance address: the instance address
/// with `/api/v1` on the end, trailing slashes removed.
pub fn api_base(instance_url: &str) -> String {
    format!("{}/api/v1", instance_url.trim_end_matches('/'))
}

/// Whether a connector is signed in, and if so, as whom.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum AuthState {
    /// No sign-in is stored.
    #[default]
    SignedOut,
    /// Signed in as `login`. `scopes` is always empty for
    /// this family: Forgejo, Gitea, and Codeberg have no
    /// OAuth scopes to grant.
    SignedIn {
        /// The account login name.
        login: String,
        /// Always empty for this family; see the file docs.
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
    /// Stable short id, for example "forgejo".
    fn id(&self) -> &str;
    /// Name shown to the user.
    fn display_name(&self) -> &str;
    /// The family its tools belong to.
    fn tool_family(&self) -> &str;
    /// The current sign-in state.
    fn auth_state(&self) -> &AuthState;
    /// Check that the stored sign-in still works against the
    /// instance at `instance_url`.
    fn check_health(&self, http: &dyn Http, instance_url: &str) -> HealthReport;
}

/// The Forgejo family connector.
///
/// Holds only the sign-in state and the token the caller
/// handed in. The token itself stays owned by the caller's
/// storage (the shell's KeyVault); this struct borrows the
/// value for the life of the connector work and never writes
/// it anywhere.
#[derive(Debug, Clone, Default)]
pub struct ForgejoConnector {
    auth_state: AuthState,
    token: Option<String>,
}

impl ForgejoConnector {
    /// A connector with no sign-in stored.
    pub fn new() -> Self {
        ForgejoConnector {
            auth_state: AuthState::SignedOut,
            token: None,
        }
    }

    /// A connector signed in as `login`, holding `token` for
    /// its calls. The scopes list is set empty on purpose:
    /// this family has no OAuth scopes.
    pub fn signed_in(login: String, token: String) -> Self {
        ForgejoConnector {
            auth_state: AuthState::SignedIn {
                login,
                scopes: Vec::new(),
            },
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

impl Connector for ForgejoConnector {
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

    fn check_health(&self, http: &dyn Http, instance_url: &str) -> HealthReport {
        match self.token.as_deref() {
            Some(token) => health::check_health(http, instance_url, token),
            None => HealthReport {
                ok: false,
                detail: NOT_CONNECTED_TEXT.to_string(),
            },
        }
    }
}
