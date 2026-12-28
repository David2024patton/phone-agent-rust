//! The HTTP seam for sending pulses: the `Poster` trait.

/// The HTTP seam. A production implementation POSTs `body` to
/// `url` as `application/json` with the header
/// `X-Pulse-Key: <key>` and returns true only when the collector
/// answers HTTP 200, exactly like the Java's `post`. Any failure
/// (unreachable, timeout, non-200) returns false so the payload
/// stays queued.
pub trait Poster {
    fn post(&self, url: &str, key: &str, body: &str) -> bool;
}
