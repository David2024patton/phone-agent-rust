//! The download engine: retry loops and the single-connection
//! transfer, ported line for line in behavior from the Java.
//!
//! `download` ports `DownloadService.downloadLoop` and
//! `DownloadService.downloadOnce`. `download_update` and
//! `fetch_text` port `Updater.downloadApk`, `Updater.downloadOnce`,
//! and `Updater.fetchText`.

use std::fs::File;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::Path;
use std::time::Duration;

use pa_config::Settings;

use crate::error::DlError;
use crate::transport::{Response, Transport};

/// How a [`download`] call ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// The `.part` file reached the expected size and was renamed
    /// to the final path.
    Done,
    /// The attempts ran out before the file was complete. The
    /// `.part` file is preserved so a later call can resume it.
    Incomplete,
}

/// The status codes the Java treated as a redirect hop.
fn is_redirect(status: u16) -> bool {
    matches!(status, 301 | 302 | 303 | 307 | 308)
}

/// Length of the `.part` file, or `None` when it does not exist.
/// The Java used `part.exists() ? part.length() : 0`; a metadata
/// failure is treated as absent, the same net effect.
fn part_len(part_path: &Path) -> Option<u64> {
    std::fs::metadata(part_path).ok().map(|m| m.len())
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
fn get_following_redirects(
    transport: &dyn Transport,
    settings: &Settings,
    url: &str,
    range_from: Option<u64>,
) -> Result<Response, DlError> {
    let mut current_url = url.to_string();
    let mut last_redirect_status = 0u16;
    for _ in 0..settings.max_redirects {
        let resp = transport.get(&current_url, range_from)?;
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

/// Download `url` into `final_path`, resuming from `part_path`.
///
/// Ports `DownloadService.downloadLoop`: up to
/// `settings.download_max_attempts` attempts, sleeping
/// `settings.download_retry_sleep_ms` after a dropped connection.
/// When the `.part` file reaches `expected_bytes` it is renamed to
/// `final_path` and the outcome is [`Outcome::Done`]; otherwise
/// the outcome is [`Outcome::Incomplete`] and the `.part` file
/// stays on disk for a later resume.
///
/// `log` receives one diagnostics line per dropped connection, in
/// the Java's wording. `progress` is called as bytes land, with
/// `(done, total)` byte counts.
///
/// # Errors
///
/// Returns [`DlError`] only when the final rename fails, matching
/// the Java, where a rename failure failed the whole loop while a
/// download that merely ran out of attempts reported incomplete.
// The argument list mirrors the Java call shape (target, source,
// and callbacks); grouping it would hide the port's contract.
#[allow(clippy::too_many_arguments)]
pub fn download(
    transport: &dyn Transport,
    settings: &Settings,
    url: &str,
    part_path: &Path,
    final_path: &Path,
    expected_bytes: u64,
    log: &dyn Fn(&str),
    progress: &mut dyn FnMut(u64, u64),
) -> Result<Outcome, DlError> {
    for _ in 0..settings.download_max_attempts {
        let have = part_len(part_path).unwrap_or(0);
        if expected_bytes > 0 && have >= expected_bytes {
            break;
        }
        match download_once(
            transport,
            settings,
            url,
            part_path,
            have,
            expected_bytes,
            progress,
        ) {
            Ok(true) => break,
            Ok(false) => {}
            Err(e) => {
                log(&format!("dropped: {e}, resuming"));
                std::thread::sleep(Duration::from_millis(settings.download_retry_sleep_ms));
            }
        }
    }
    if part_len(part_path) == Some(expected_bytes) {
        std::fs::rename(part_path, final_path).map_err(|_| DlError::RenameFailed)?;
        Ok(Outcome::Done)
    } else {
        Ok(Outcome::Incomplete)
    }
}

/// Download an update APK, porting `Updater.downloadApk`.
///
/// Same resume engine as [`download`], with the differences the
/// Java had: up to `settings.update_max_attempts` attempts,
/// `settings.update_retry_sleep_ms` between them, a failure on the
/// last attempt is returned to the caller instead of swallowed,
/// and when `expected_bytes` is known (greater than 0) a final
/// size mismatch is an error. When `expected_bytes` is 0 the size
/// is unknown and completion is the body stream ending, so a
/// cleanly finished transfer renames and succeeds. An existing
/// file at `final_path` is deleted before the rename, like the
/// Java. Use a transport built with the update timeouts
/// ([`crate::UreqTransport::new_update`]).
///
/// # Errors
///
/// Returns the last attempt's [`DlError`] when every attempt
/// failed, [`DlError::Incomplete`] when a known expected size was
/// not reached, and [`DlError::RenameFailed`] when the final
/// rename fails.
// See `download`: the argument list mirrors the Java call shape.
#[allow(clippy::too_many_arguments)]
pub fn download_update(
    transport: &dyn Transport,
    settings: &Settings,
    url: &str,
    part_path: &Path,
    final_path: &Path,
    expected_bytes: u64,
    log: &dyn Fn(&str),
    progress: &mut dyn FnMut(u64, u64),
) -> Result<Outcome, DlError> {
    let max_attempts = settings.update_max_attempts;
    for attempt in 1..=max_attempts {
        let have = part_len(part_path).unwrap_or(0);
        if expected_bytes > 0 && have >= expected_bytes {
            break;
        }
        match download_once(
            transport,
            settings,
            url,
            part_path,
            have,
            expected_bytes,
            progress,
        ) {
            Ok(true) => break,
            Ok(false) => {}
            Err(e) => {
                if attempt == max_attempts {
                    return Err(e);
                }
                log(&format!("dropped: {e}, resuming"));
                std::thread::sleep(Duration::from_millis(settings.update_retry_sleep_ms));
            }
        }
    }
    if expected_bytes > 0 && part_len(part_path) != Some(expected_bytes) {
        return Err(DlError::Incomplete);
    }
    if final_path.exists() {
        let _ = std::fs::remove_file(final_path);
    }
    std::fs::rename(part_path, final_path).map_err(|_| DlError::RenameFailed)?;
    Ok(Outcome::Done)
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
    let range_from = if have > 0 { Some(have) } else { None };
    let mut resp = get_following_redirects(transport, settings, url, range_from)?;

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

/// Fetch a small text body, porting `Updater.fetchText`.
///
/// Redirects are followed by hand, up to `settings.max_redirects`
/// hops. A non-200 final status is [`DlError::Http`]. The body is
/// read fully and decoded as UTF-8, lossy where the bytes are not
/// valid UTF-8. Use a transport built with the update timeouts
/// ([`crate::UreqTransport::new_update`]), as the Java's fetchText
/// connections carried the update timeouts.
///
/// # Errors
///
/// Returns [`DlError::TooManyRedirects`] when the redirect budget
/// runs out, [`DlError::Http`] for a non-200 status, and
/// [`DlError::Transport`] or [`DlError::Io`] for transfer
/// failures.
pub fn fetch_text(
    transport: &dyn Transport,
    settings: &Settings,
    url: &str,
) -> Result<String, DlError> {
    let mut current_url = url.to_string();
    for _ in 0..settings.max_redirects {
        let mut resp = transport.get(&current_url, None)?;
        if is_redirect(resp.status) {
            if let Some(location) = resp.location.clone() {
                current_url = location;
                continue;
            }
        }
        if resp.status != 200 {
            return Err(DlError::Http(resp.status));
        }
        let mut bytes = Vec::new();
        resp.body.read_to_end(&mut bytes)?;
        return Ok(String::from_utf8_lossy(&bytes).into_owned());
    }
    Err(DlError::TooManyRedirects)
}
