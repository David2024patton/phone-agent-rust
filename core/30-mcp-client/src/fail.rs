//! The one failure shape every transport and connection
//! error takes. The message is always plain words safe to
//! show the user and safe to hand the model: it never
//! carries a header value, an env value, or a server
//! argument body.

/// A transport or protocol failure.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fail {
    /// Plain-words message.
    pub message: String,
    /// True when the server answered 401 with an OAuth
    /// challenge: the server is there, it wants
    /// authorization, and it claims no tools.
    pub needs_auth: bool,
    /// The `resource_metadata` URL from the challenge,
    /// when the server sent one. Recorded for the day the
    /// OAuth flow is built; never followed by this build.
    pub resource_metadata: Option<String>,
}

impl Fail {
    /// A plain failure with a message.
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            needs_auth: false,
            resource_metadata: None,
        }
    }

    /// A 401 challenge failure.
    pub fn auth(resource_metadata: Option<String>, message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            needs_auth: true,
            resource_metadata,
        }
    }
}

impl std::fmt::Display for Fail {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.message)
    }
}

impl std::error::Error for Fail {}
