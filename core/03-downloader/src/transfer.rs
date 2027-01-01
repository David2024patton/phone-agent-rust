//! The single-connection transfer: one attempt at moving bytes
//! from the server into the `.part` file.
//!
//! `download_once` ports the shared shape of
//! `DownloadService.downloadOnce` and `Updater.downloadOnce`. The
//! attempt loops in `crate::engine` call it once per attempt; the
//! redirect following it relies on lives here too, since the
//! transfer is the one that re-issues the Range header on every
//! hop.

use std::fs::File;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::Path;

use pa_config::Settings;

use crate::error::DlError;
use crate::transport::{Response, Transport};

/// The status codes the Java treated as a redirect hop.
pub(crate) fn is_redirect(status: u16) -> bool {
    matches!(status, 301 | 302 | 303 | 307 | 308)
}

/// The range one request asks for: the single-stream road's
/// open-ended resume offset, or one bounded part of the
/// parallel road. Every redirect hop re-issues the same
/// range, whichever shape it takes.
#[derive(Debug, Clone, Copy)]
pub(crate) enum RangeRequest {
    /// `Range: bytes=<n>-`, or no header when `None` (the
    /// transport itself also skips the header for 0).
    OpenEnded(Option<u64>),
    /// `Range: bytes=<start>-<end>`, both inclusive.
    Bounded(u64, u64),
}

impl RangeRequest {
    fn issue(self, transport: &dyn Transport, url: &str) -> Result<Response, DlError> {
        match self {
            RangeRequest::OpenEnded(from) => transport.get(url, from),
            RangeRequest::Bounded(start, end) => transport.get_range(url, start, end),
        }
    }
}

/// Issue GETs until a non-redirect response arrives, following
/// redirects by hand like the Java hop loop.
///
/// Every hop re-issues the same Range offset, as the Java rebuilt
/// the connection with the same `have` on each hop. The request
/// budget is `settings.max_redirects` connections, the Java's hop
/// count. When the budget runs out on a redirect response, that
/// response is returned as-is; the caller then judges its status,
/// which is what the Java did when its hop loop ended on a
/// redirect connection.
pub(crate) fn get_following_redirects(
    transport: &dyn Transport,
    settings: &Settings,
    url: &str,
    range: RangeRequest,
) -> Result<Response, DlError> {
    let mut current_url = url.to_string();
    let mut last_redirect_status = 0u16;
    for _ in 0..settings.max_redirects {
        let resp = range.issue(transport, &current_url)?;
        if is_redirect(resp.status) {
            if let Some(location) = resp.location.clone() {
                last_redirect_status = resp.status;
                current_url = location;
                continue;
            }
        }
        return Ok(resp);
    }
    Err(DlError::Http(last_redirect_status))
}

/// One connection: transfer as much of `url` as the server sends,
/// appending to the `.part` file at `have`.
///
/// Ports the shared shape of `DownloadService.downloadOnce` and
/// `Updater.downloadOnce`:
///
/// - Redirects are followed by hand, up to
///   `settings.max_redirects` hops, re-issuing the Range header on
///   every hop.
/// - Status 206 appends at offset `have`. Status 200 means the
///   server ignored the Range header: the `.part` file is
///   truncated and the transfer restarts from 0. Any other status
///   is [`DlError::Http`].
/// - The body streams into the `.part` file through a buffer of
///   `settings.download_buffer_bytes` bytes. `progress(done,
///   total)` is called as bytes land, where `total` is
///   `expected_bytes` when known, else `have` plus the response
///   content length when the server sent one.
///
/// Returns `true` when the stream ended and the file is complete:
/// `done >= expected_bytes`, or any clean stream end when
/// `expected_bytes` is 0 (unknown size).
///
/// # Errors
///
/// Returns [`DlError::Http`] for an unusable status,
/// [`DlError::Transport`] when a request fails outright, and
/// [`DlError::Io`] for local file or stream failures.
pub fn download_once(
    transport: &dyn Transport,
    settings: &Settings,
    url: &str,
    part_path: &Path,
    have: u64,
    expected: u64,
    progress: &mut dyn FnMut(u64, u64),
) -> Result<bool, DlError> {
    download_once_with_stop(
        transport,
        settings,
        url,
        part_path,
        have,
        expected,
        progress,
        &|| false,
    )
}

/// [`download_once`] with a user pause seam: `stop` is
/// consulted once per buffer of bytes landed, and when it
/// answers true the transfer ends at once with
/// [`DlError::Paused`], leaving the `.part` file holding
/// exactly the bytes written so far. The pause is real: the
/// connection is dropped and no further bytes are read, so
/// a paused download stays at its byte count until a later
/// run resumes it with a Range request.
#[allow(clippy::too_many_arguments)]
pub fn download_once_with_stop(
    transport: &dyn Transport,
    settings: &Settings,
    url: &str,
    part_path: &Path,
    have: u64,
    expected: u64,
    progress: &mut dyn FnMut(u64, u64),
    stop: &dyn Fn() -> bool,
) -> Result<bool, DlError> {
    let range_from = if have > 0 { Some(have) } else { None };
    let mut resp = get_following_redirects(
        transport,
        settings,
        url,
        RangeRequest::OpenEnded(range_from),
    )?;

    let (append, mut done) = match resp.status {
        206 => (have > 0, have),
        200 => (false, 0),
        code => return Err(DlError::Http(code)),
    };
    let total = if expected > 0 {
        expected
    } else {
        resp.content_length.map_or(done, |len| done + len)
    };

    let mut file = File::options()
        .write(true)
        .create(true)
        .truncate(false)
        .open(part_path)?;
    file.seek(SeekFrom::Start(if append { have } else { 0 }))?;
    if !append {
        file.set_len(0)?;
    }

    let mut buffer = vec![0u8; settings.download_buffer_bytes];
    loop {
        if stop() {
            return Err(DlError::Paused);
        }
        let n = resp.body.read(&mut buffer)?;
        if n == 0 {
            break;
        }
        file.write_all(&buffer[..n])?;
        done += n as u64;
        progress(done, total);
    }
    Ok(expected == 0 || done >= expected)
}
