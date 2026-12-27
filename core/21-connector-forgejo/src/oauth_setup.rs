//! The OAuth setup check for the Forgejo family: given
//! the instance address and the client id the user has
//! supplied, say plainly whether the browser sign-in can
//! start, and if not, exactly what is missing.
//!
//! Forgejo is self-hosted, so there is no canonical
//! instance and no shipped client id. Each user points
//! the connector at their own instance and registers an
//! OAuth application on that instance. This module owns
//! the readiness rules so the shell, the JNI wires, and
//! the tests all read the same verdict. It makes no
//! network calls and holds no values beyond its inputs.
//!
//! Diagnostics: the caller logs only the state word from
//! `OAuthSetup::state_word`; the instance address and the
//! client id never reach a diagnostic line or a pulse.

/// What the browser sign-in still needs before it can
/// start, or that it is ready.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OAuthSetup {
    /// No instance address has been supplied yet.
    MissingInstance,
    /// The instance address is present but not usable,
    /// with the reason in plain words.
    InvalidInstance(String),
    /// The instance address is usable but no OAuth
    /// application id has been supplied for it.
    MissingClientId,
    /// Instance and client id are both present and the
    /// instance address is usable.
    Ready,
}

impl OAuthSetup {
    /// The short state word the caller may log. It carries
    /// no part of the instance address or the client id.
    pub fn state_word(&self) -> &'static str {
        match self {
            OAuthSetup::MissingInstance => "missing_instance",
            OAuthSetup::InvalidInstance(_) => "invalid_instance",
            OAuthSetup::MissingClientId => "missing_client_id",
            OAuthSetup::Ready => "ready",
        }
    }

    /// Whether the browser sign-in may start.
    pub fn is_ready(&self) -> bool {
        matches!(self, OAuthSetup::Ready)
    }

    /// The plain words the connect screen shows for this
    /// state. The ready sentence names no instance, so it
    /// is safe on any surface.
    pub fn sentence(&self) -> String {
        match self {
            OAuthSetup::MissingInstance => {
                "No instance is set yet. Enter the address of your own Forgejo or Gitea instance first. No instance ships in the app.".to_string()
            }
            OAuthSetup::InvalidInstance(reason) => reason.clone(),
            OAuthSetup::MissingClientId => {
                "No OAuth application ID is set for this instance yet, so the browser sign-in cannot start. Register an OAuth application on your instance and paste its client ID here, or use the token door below.".to_string()
            }
            OAuthSetup::Ready => {
                "The browser sign-in is ready: an instance and an OAuth application ID are both set.".to_string()
            }
        }
    }
}

/// The steps for registering an OAuth application on the
/// user's own instance, in the order the instance's own
/// settings pages present them. `redirect_uri` is the
/// configured redirect address the registration must
/// carry, read from the `forgejo_redirect_uri` setting
/// by the caller.
pub fn registration_steps(redirect_uri: &str) -> Vec<String> {
    vec![
        "Open your instance and sign in.".to_string(),
        "Go to your account settings, then Applications.".to_string(),
        "Create a new OAuth2 application and give it a name.".to_string(),
        format!("Set its redirect address to {redirect_uri}."),
        "Leave the confidential client option off: this app signs in as a public client with PKCE and holds no client secret.".to_string(),
        "Save, then paste the client ID the instance shows into the Client ID field here.".to_string(),
    ]
}

/// Check the instance address alone. `max_chars` is the
/// `forgejo_instance_url_max_chars` setting.
pub fn check_instance(instance_url: &str, max_chars: u64) -> Result<String, String> {
    let trimmed = instance_url.trim().trim_end_matches('/');
    if trimmed.is_empty() {
        return Err(OAuthSetup::MissingInstance.sentence());
    }
    if trimmed.chars().count() as u64 > max_chars {
        return Err(format!(
            "That instance address is too long: the limit is {max_chars} characters. Check the address and try again."
        ));
    }
    if trimmed.chars().any(char::is_whitespace) {
        return Err(
            "That instance address has a space in it. Check the address and try again.".to_string(),
        );
    }
    let Some(rest) = trimmed
        .strip_prefix("https://")
        .or_else(|| trimmed.strip_prefix("http://"))
    else {
        return Err(
            "That instance address does not start with https:// or http://. Check the address and try again."
                .to_string(),
        );
    };
    let host = rest.split('/').next().unwrap_or("");
    if host.is_empty() {
        return Err(
            "That instance address names no server. Check the address and try again.".to_string(),
        );
    }
    Ok(trimmed.to_string())
}

/// Assess the whole setup: instance first, then the
/// client id. `max_chars` is the
/// `forgejo_instance_url_max_chars` setting.
pub fn assess(instance_url: &str, client_id: &str, max_chars: u64) -> OAuthSetup {
    if instance_url.trim().is_empty() {
        return OAuthSetup::MissingInstance;
    }
    if let Err(reason) = check_instance(instance_url, max_chars) {
        return OAuthSetup::InvalidInstance(reason);
    }
    if client_id.trim().is_empty() {
        return OAuthSetup::MissingClientId;
    }
    OAuthSetup::Ready
}
