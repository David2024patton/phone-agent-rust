//! The connector contract, copied from the GitHub connector.
//!
//! Every connector presents the same shape to the rest of the
//! app: an identity, a tool family, an auth state, and a
//! health check that reports in plain words. Connectors differ
//! in their tools and their sign-in flow; the contract does
//! not.

use crate::auth;
use crate::health;
use crate::http::Http;
use crate::tools::NOT_CONNECTED_TEXT;

/// Connector id for Azure DevOps.
pub const CONNECTOR_ID: &str = "azuredevops";
/// Display name shown in the app.
pub const CONNECTOR_DISPLAY_NAME: &str = "Azure DevOps";
/// Tool family name the Azure DevOps read tools belong to.
pub const TOOL_FAMILY: &str = "azuredevops_read";

/// Whether a connector is signed in, and if so, as whom.
///
/// For Azure DevOps, `login` carries the display name Azure
/// reports for the token (`providerDisplayName` from the
/// connection data call). `scopes` is always an empty vec
/// here: a personal access token's scopes are chosen on the
/// Azure DevOps page when the token is created, and the API
/// does not report them back, so this crate does not guess
/// them.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum AuthState {
    /// No sign-in is stored.
    #[default]
    SignedOut,
    /// Signed in as `login` (the token owner's display name),
    /// with `scopes` always empty for the reason above.
    SignedIn {
        /// The token owner's display name.
        login: String,
        /// Always empty: PAT scopes are set at token creation
        /// and are not reported by the API.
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

/// Build the effective API base from the base URL setting and
/// the organization setting: `{base}/{org}`. When the
/// organization is empty, the result is the bare base, and
/// calls against it will fail until the user types their
/// organization name in Settings.
pub fn effective_base(base_url: &str, org: &str) -> String {
    let base = base_url.trim().trim_end_matches('/');
    let org = org.trim().trim_matches('/');
    if org.is_empty() {
        base.to_string()
    } else {
        format!("{base}/{org}")
    }
}

/// The contract every connector presents to the rest of the app.
pub trait Connector {
    /// Stable short id, for example "azuredevops".
    fn id(&self) -> &str;
    /// Name shown to the user.
    fn display_name(&self) -> &str;
    /// The family its tools belong to.
    fn tool_family(&self) -> &str;
    /// The current sign-in state.
    fn auth_state(&self) -> &AuthState;
    /// Check that the stored sign-in still works. `api_base`
    /// is the effective base (base URL plus organization) and
    /// `api_version` is the Azure DevOps API version setting.
    fn check_health(&self, http: &dyn Http, api_base: &str, api_version: &str) -> HealthReport;
}

/// The Azure DevOps connector.
///
/// Holds only the sign-in state and the token the caller
/// handed in. The token itself stays owned by the caller's
/// storage (the KeyVault); this struct borrows the value for
/// the life of the connector work and never writes it
/// anywhere.
#[derive(Debug, Clone, Default)]
pub struct AzureDevOpsConnector {
    auth_state: AuthState,
    pat: Option<String>,
}

impl AzureDevOpsConnector {
    /// A connector with no sign-in stored.
    pub fn new() -> Self {
        AzureDevOpsConnector {
            auth_state: AuthState::SignedOut,
            pat: None,
        }
    }

    /// A connector signed in with `pat`, owned by the person
    /// Azure DevOps calls `display_name`. The scopes vec is
    /// empty on purpose: PAT scopes are chosen when the token
    /// is created and the API does not report them.
    pub fn signed_in(display_name: String, pat: String) -> Self {
        AzureDevOpsConnector {
            auth_state: AuthState::SignedIn {
                login: display_name,
                scopes: Vec::new(),
            },
            pat: Some(pat),
        }
    }

    /// Drop the sign-in and the token.
    pub fn sign_out(&mut self) {
        self.auth_state = AuthState::SignedOut;
        self.pat = None;
    }

    /// The token for API calls, when signed in.
    pub fn token(&self) -> Option<&str> {
        self.pat.as_deref()
    }
}

impl Connector for AzureDevOpsConnector {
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

    fn check_health(&self, http: &dyn Http, api_base: &str, api_version: &str) -> HealthReport {
        match self.pat.as_deref() {
            Some(pat) if auth::pat_present(pat) => {
                health::check_health(http, api_base, pat, api_version)
            }
            _ => HealthReport {
                ok: false,
                detail: NOT_CONNECTED_TEXT.to_string(),
            },
        }
    }
}
