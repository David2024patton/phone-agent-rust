//! The transport seam between this crate and the app shell.
//!
//! The shell owns the real HTTP stack and the token storage.
//! This crate only describes the calls it needs, so the logic
//! here can be tested with a fake and the shell can swap
//! transports without touching the connector.
//!
//! Azure DevOps personal access tokens travel as HTTP Basic:
//! the user name is empty and the password is the token. The
//! seam takes `user` and `pass` separately so the shell builds
//! the Basic header (see `auth::basic_authorization_header`)
//! and this crate never formats the token into a string.

/// Minimal HTTP surface the Azure DevOps connector needs.
///
/// `Err` is a plain-words message that already says what went
/// wrong, including the HTTP status code when there is one, so
/// callers can map it to a sentence for the user. Error text
/// must never carry the credentials.
pub trait Http {
    /// GET `url`, authenticating with HTTP Basic using `user`
    /// and `pass`. Returns the reply body.
    fn get_basic(&self, url: &str, user: &str, pass: &str) -> Result<String, String>;

    /// POST `url` with a JSON `body`, authenticating with HTTP
    /// Basic using `user` and `pass`. Returns the reply body.
    /// The work item query (WIQL) is the one POST this crate
    /// makes, and it only reads.
    fn post_json(&self, url: &str, user: &str, pass: &str, body: &str) -> Result<String, String>;
}
