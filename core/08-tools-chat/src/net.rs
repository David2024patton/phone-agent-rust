//! The network seam. The shell owns the real transport; this
//! crate only names what a fetch looks like, so tests can drive
//! every network tool through a fake.

use std::net::IpAddr;

/// One raw fetch reply from the transport.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FetchReply {
    /// HTTP status code.
    pub status: u16,
    /// The Location header on a redirect reply, if any.
    pub location: Option<String>,
    /// The Content-Type header, or an empty string.
    pub content_type: String,
    /// The reply body bytes.
    pub body: Vec<u8>,
}

/// The transport the network tools run over.
///
/// `fetch` never follows redirects itself: redirect handling,
/// with a fresh address check at every hop, lives in this
/// crate where it can be tested.
pub trait Net {
    /// Resolve a host name to its addresses.
    fn resolve(&self, host: &str) -> Result<Vec<IpAddr>, String>;
    /// Fetch one URL once, with no redirect following.
    fn fetch(&self, url: &str, timeout_ms: u64) -> Result<FetchReply, String>;
}
