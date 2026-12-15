//! The transport contract: one GET, no redirect following.
//!
//! The engine follows redirects itself, like the Java did with
//! `setInstanceFollowRedirects(false)`, so a transport returns the
//! raw response, whatever its status, and lets the engine decide.
//! Tests drive the engine with a scripted fake transport; the app
//! uses [`UreqTransport`].

use std::io::Read;
use std::time::Duration;

use pa_config::Settings;

use crate::error::DlError;

/// One raw HTTP response, as the engine needs it.
pub struct Response {
    /// The HTTP status code, for example 200, 206, or 302.
    pub status: u16,
    /// The `Location` header, when the response carries one.
    pub location: Option<String>,
    /// The `Content-Length` header, when the server sent one.
    pub content_length: Option<u64>,
    /// The response body as a byte stream.
    pub body: Box<dyn Read>,
}

/// A way to issue one GET request.
///
/// `range_from` mirrors the Java's Range handling: when it is
/// `Some(n)` with `n > 0`, the transport sends the header
/// `Range: bytes=<n>-`. `None` (or `Some(0)`) sends no Range
/// header, matching the Java, which only set the header when it
/// already held bytes.
pub trait Transport {
    /// Issue one GET for `url` and return the raw response.
    ///
    /// # Errors
    ///
    /// Returns [`DlError::Transport`] when the request itself could
    /// not be completed. Any HTTP status, including an error
    /// status, is a successful return; the engine judges statuses.
    fn get(&self, url: &str, range_from: Option<u64>) -> Result<Response, DlError>;
}

/// The production transport, built on ureq 2.
///
/// The agent is built with `redirects(0)`: ureq never follows a
/// redirect on its own, so the engine sees every hop and re-issues
/// the Range header itself, exactly like the Java.
pub struct UreqTransport {
    agent: ureq::Agent,
}

impl UreqTransport {
    /// Build a transport with the model download timeouts from
    /// `settings` (`connect_timeout_ms`, `read_timeout_ms`).
    #[must_use]
    pub fn new(settings: &Settings) -> Self {
        Self::with_timeouts(settings.connect_timeout_ms, settings.read_timeout_ms)
    }

    /// Build a transport with the update timeouts from `settings`
    /// (`update_connect_timeout_ms`, `update_read_timeout_ms`).
    /// This is the transport [`crate::fetch_text`] and
    /// [`crate::download_update`] expect.
    #[must_use]
    pub fn new_update(settings: &Settings) -> Self {
        Self::with_timeouts(
            settings.update_connect_timeout_ms,
            settings.update_read_timeout_ms,
        )
    }

    fn with_timeouts(connect_timeout_ms: u64, read_timeout_ms: u64) -> Self {
        let agent = ureq::AgentBuilder::new()
            .redirects(0)
            .timeout_connect(Duration::from_millis(connect_timeout_ms))
            .timeout_read(Duration::from_millis(read_timeout_ms))
            .build();
        UreqTransport { agent }
    }
}

impl Transport for UreqTransport {
    fn get(&self, url: &str, range_from: Option<u64>) -> Result<Response, DlError> {
        let mut request = self.agent.get(url);
        if let Some(n) = range_from {
            if n > 0 {
                request = request.set("Range", &format!("bytes={n}-"));
            }
        }
        // ureq returns error statuses (4xx and 5xx) as Err. The
        // engine needs the status itself so it can report
        // `HTTP <code>` like the Java, so unwrap that case back
        // into a plain response.
        let resp = match request.call() {
            Ok(resp) => resp,
            Err(ureq::Error::Status(_, resp)) => resp,
            Err(ureq::Error::Transport(e)) => {
                return Err(DlError::Transport(e.to_string()));
            }
        };
        let status = resp.status();
        let location = resp.header("Location").map(str::to_string);
        let content_length = resp
            .header("Content-Length")
            .and_then(|v| v.trim().parse::<u64>().ok());
        Ok(Response {
            status,
            location,
            content_length,
            body: Box::new(resp.into_reader()),
        })
    }
}
