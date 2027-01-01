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
    /// The `Content-Range` header of a 206 response, parsed
    /// as `(start, end, total)`: the first and last byte
    /// positions this response carries (both inclusive) and
    /// the full size of the file. `None` when the server
    /// sent no usable header. The parallel download checks
    /// the start against the range it asked for, so a server
    /// answering 206 for the wrong slice cannot silently
    /// land its bytes in the wrong place.
    pub content_range: Option<(u64, u64, u64)>,
    /// The response body as a byte stream.
    pub body: Box<dyn Read>,
}

/// Parse a `Content-Range` header value (`bytes
/// 100-199/1234`) into `(start, end, total)`. A `*` total
/// or any malformed shape reads as `None`: the caller then
/// trusts the 206 status alone, as the single-stream road
/// always has.
fn parse_content_range(value: &str) -> Option<(u64, u64, u64)> {
    let rest = value.trim().strip_prefix("bytes ")?.trim();
    let (span, total) = rest.split_once('/')?;
    let (start, end) = span.split_once('-')?;
    Some((
        start.trim().parse().ok()?,
        end.trim().parse().ok()?,
        total.trim().parse().ok()?,
    ))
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

    /// Issue one GET for the bounded byte range `start..=end`
    /// (both inclusive), sending `Range: bytes=<start>-<end>`.
    /// The parallel download drives one of these per part.
    /// The response is raw, exactly like [`Transport::get`]:
    /// a server that honors ranges answers 206 with a
    /// `Content-Range` header, and a server that ignores the
    /// header answers 200 with the whole body; the caller
    /// judges which one it got.
    ///
    /// # Errors
    ///
    /// As [`Transport::get`].
    fn get_range(&self, url: &str, start: u64, end: u64) -> Result<Response, DlError>;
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
        let range_header = range_from.filter(|n| *n > 0).map(|n| format!("bytes={n}-"));
        self.request(url, range_header.as_deref())
    }

    fn get_range(&self, url: &str, start: u64, end: u64) -> Result<Response, DlError> {
        self.request(url, Some(&format!("bytes={start}-{end}")))
    }
}

impl UreqTransport {
    /// One GET with an optional pre-built `Range` header
    /// value, shared by the open-ended and bounded roads.
    fn request(&self, url: &str, range_header: Option<&str>) -> Result<Response, DlError> {
        let mut request = self.agent.get(url);
        if let Some(value) = range_header {
            request = request.set("Range", value);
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
        let content_range = resp.header("Content-Range").and_then(parse_content_range);
        Ok(Response {
            status,
            location,
            content_length,
            content_range,
            body: Box::new(resp.into_reader()),
        })
    }
}
