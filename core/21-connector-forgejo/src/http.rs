//! The transport seam between this crate and the app shell.
//!
//! The shell owns the real HTTP stack and the token storage.
//! This crate only describes the two calls it needs, so the
//! logic here can be tested with a fake and the shell can swap
//! transports without touching the connector.

/// Minimal HTTP surface the Forgejo connector needs.
///
/// `Err` is a plain-words message that already says what went
/// wrong, including the HTTP status code when there is one, so
/// callers can map it to a sentence for the user.
pub trait Http {
    /// GET `url`. When `bearer` is set, send it as the
    /// authorization bearer token. Returns the reply body.
    fn get(&self, url: &str, bearer: Option<&str>) -> Result<String, String>;

    /// POST `url` with form fields. Returns the reply body.
    fn post_form(&self, url: &str, fields: &[(String, String)]) -> Result<String, String>;
}
