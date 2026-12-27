//! The access token decision, the original's
//! accessToken rule in pure form: a connected account
//! whose token lives past the refresh skew is used as
//! is; an earliest-refresh gate in the future with a
//! still-valid token also uses it; anything else
//! refreshes. An invalid_grant or invalid_client reply
//! wipes the registration's tokens.

use crate::protocol::Config;
use crate::store::Registration;

/// What the caller should do for an access token.
#[derive(Debug, Clone, PartialEq)]
pub enum AccessDecision {
    /// Use the current token (carried in the
    /// registration; the caller reads it there).
    UseCurrent,
    /// Run the refresh exchange with the refresh token.
    Refresh,
    /// Refuse with this plain-words reason.
    Refuse(String),
}

/// Decide for one registration at one moment.
pub fn access_decision(
    config: &Config,
    account: &Registration,
    force_refresh: bool,
    now_secs: u64,
) -> AccessDecision {
    if !account.connected(config) {
        return AccessDecision::Refuse(
            "Reconnect ChatGPT in Settings > Connected accounts.".to_owned(),
        );
    }
    if !force_refresh && account.expires_at > now_secs + config.refresh_skew_secs {
        return AccessDecision::UseCurrent;
    }
    if account.earliest_refresh_at > now_secs && account.expires_at > now_secs {
        return AccessDecision::UseCurrent;
    }
    if account.refresh_token.is_none() {
        return AccessDecision::Refuse(
            "Reconnect ChatGPT in Settings > Connected accounts.".to_owned(),
        );
    }
    AccessDecision::Refresh
}

/// Whether an OAuth error code is one of the two that
/// wipe the tokens: invalid_grant or invalid_client.
pub fn wipes_tokens(error_code: Option<&str>) -> bool {
    matches!(error_code, Some("invalid_grant") | Some("invalid_client"))
}

/// The user-facing text for an OAuth failure, the
/// original's OAuthException wording.
pub fn oauth_error_text(error_code: Option<&str>, status: u16) -> String {
    if wipes_tokens(error_code) {
        "ChatGPT sign-in expired. Please reconnect your account.".to_owned()
    } else {
        format!("ChatGPT could not finish sign-in (HTTP {status}). Please try again.")
    }
}
