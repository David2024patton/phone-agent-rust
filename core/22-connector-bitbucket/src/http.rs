//! The transport seam between this crate and the app shell.
//!
//! The shell owns the real HTTP stack and the token storage.
//! This crate only describes the calls it needs, so the logic
//! here can be tested with a fake and the shell can swap
//! transports without touching the connector.

/// Minimal HTTP surface the Bitbucket connector needs.
///
/// `Err` is a plain-words message that already says what went
/// wrong, including the HTTP status code when there is one, so
/// callers can map it to a sentence for the user. An `Err` must
/// never carry the credential pair or the Basic header value.
pub trait Http {
    /// GET `url`. When `bearer` is set, send it as the
    /// authorization bearer token. Returns the reply body.
    ///
    /// Kept for parity with the shared connector shape. The
    /// Bitbucket read tools and health check do not use it;
    /// they use `get_basic`, because Bitbucket API tokens
    /// authenticate as HTTP Basic, not as a bearer token.
    fn get(&self, url: &str, bearer: Option<&str>) -> Result<String, String>;

    /// GET `url` with HTTP Basic authentication: `user` is the
    /// account email and `pass` is the API token. The
    /// transport builds the `Authorization` header from the
    /// pair (see `auth::basic_authorization`) and must not log
    /// either value or the header. Returns the reply body.
    fn get_basic(&self, url: &str, user: &str, pass: &str) -> Result<String, String>;
}
