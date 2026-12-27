//! The transport seam between this crate and the app shell.
//!
//! The shell owns the real HTTP stack and the token storage.
//! This crate only describes the two calls it needs, so the
//! logic here can be tested with a fake and the shell can swap
//! transports without touching the connector.

/// Said by the default write verbs below: the transport
/// handed to the connector cannot send write calls, so
/// nothing was sent. A transport that supports the write
/// tools overrides all three write verbs.
pub const WRITE_NOT_SUPPORTED_TEXT: &str =
    "This connection cannot send GitHub write calls yet, so nothing was sent.";

/// Minimal HTTP surface the GitHub connector needs.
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

    /// POST `url` with a JSON body. When `bearer` is set,
    /// send it as the authorization bearer token. Returns
    /// the reply body.
    ///
    /// The default says the transport cannot write, in
    /// plain words, so an existing read-only transport
    /// keeps working unchanged and a write attempted
    /// through it fails honestly instead of silently.
    fn post_json(
        &self,
        _url: &str,
        _bearer: Option<&str>,
        _body: &serde_json::Value,
    ) -> Result<String, String> {
        Err(WRITE_NOT_SUPPORTED_TEXT.to_string())
    }

    /// PUT `url` with a JSON body. Same contract as
    /// `post_json`.
    fn put_json(
        &self,
        _url: &str,
        _bearer: Option<&str>,
        _body: &serde_json::Value,
    ) -> Result<String, String> {
        Err(WRITE_NOT_SUPPORTED_TEXT.to_string())
    }

    /// DELETE `url` with a JSON body. Same contract as
    /// `post_json`.
    fn delete_json(
        &self,
        _url: &str,
        _bearer: Option<&str>,
        _body: &serde_json::Value,
    ) -> Result<String, String> {
        Err(WRITE_NOT_SUPPORTED_TEXT.to_string())
    }

    /// Send one request with an explicit method, for the
    /// generic API door (0.36.95, KG38). `body` is the
    /// JSON body for a write method, or None for a read.
    ///
    /// The default dispatches over the verbs above, so an
    /// existing transport keeps working: GET reads, POST
    /// and PUT send JSON, DELETE sends its JSON verb (the
    /// door itself refuses DELETE before ever calling
    /// this), and any other method (PATCH is the one the
    /// door allows that has no verb here) answers with
    /// the not-supported text. A transport that can send
    /// PATCH overrides this.
    fn request_json(
        &self,
        method: &str,
        url: &str,
        bearer: Option<&str>,
        body: Option<&serde_json::Value>,
    ) -> Result<String, String> {
        let empty = serde_json::Value::Object(serde_json::Map::new());
        match method {
            "GET" => self.get(url, bearer),
            "POST" => self.post_json(url, bearer, body.unwrap_or(&empty)),
            "PUT" => self.put_json(url, bearer, body.unwrap_or(&empty)),
            "DELETE" => self.delete_json(url, bearer, body.unwrap_or(&empty)),
            _ => Err(WRITE_NOT_SUPPORTED_TEXT.to_string()),
        }
    }
}
