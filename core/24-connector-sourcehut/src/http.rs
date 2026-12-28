//! The transport seam between this crate and the app shell.
//!
//! The shell owns the real HTTP stack and the token storage.
//! This crate only describes the calls it needs, so the logic
//! here can be tested with a fake and the shell can swap
//! transports without touching the connector.
//!
//! SourceHut speaks GraphQL, so the main call is a JSON POST.
//! A plain GET is included for completeness, matching the
//! shape of the GitHub connector's seam.

/// Minimal HTTP surface the SourceHut connector needs.
///
/// `Err` is a plain-words message that already says what went
/// wrong, including the HTTP status code when there is one, so
/// callers can map it to a sentence for the user.
pub trait Http {
    /// GET `url`. When `bearer` is set, send it as the
    /// authorization bearer token. Returns the reply body.
    fn get(&self, url: &str, bearer: Option<&str>) -> Result<String, String>;

    /// POST `url` with `body` as the JSON request body. When
    /// `bearer` is set, send it as the authorization bearer
    /// token. Returns the reply body.
    fn post_json(&self, url: &str, bearer: Option<&str>, body: &str) -> Result<String, String>;
}
