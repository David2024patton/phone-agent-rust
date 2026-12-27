//! The download engine: the two attempt loops, ported line for
//! line in behavior from the Java.
//!
//! `download` ports `DownloadService.downloadLoop`.
//! `download_update` ports `Updater.downloadApk`. Both drive the
//! single-connection transfer in `crate::transfer` once per
//! attempt and share the `.part` length check below.

use std::path::Path;
use std::time::Duration;

use pa_config::Settings;

use crate::error::DlError;
use crate::transfer::download_once;
use crate::transport::Transport;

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

/// Length of the `.part` file, or `None` when it does not exist.
/// The Java used `part.exists() ? part.length() : 0`; a metadata
/// failure is treated as absent, the same net effect.
fn part_len(part_path: &Path) -> Option<u64> {
    std::fs::metadata(part_path).ok().map(|m| m.len())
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
/// `settings.update_retry_sleep_ms` between them, and a failure
/// on the last attempt is returned to the caller instead of
/// swallowed. Completion is the exact byte count, never the
/// stream ending: the `.part` file is renamed only when its
/// length is exactly `expected_bytes`. When `expected_bytes` is
/// 0 the size is unknown, so the update cannot be checked and
/// the download is refused with [`DlError::Incomplete`]; an
/// update is never declared ready without an exact known size.
/// A `.part` file longer than `expected_bytes` cannot belong to
/// this download, so it is discarded and the download starts
/// over from zero. An existing file at `final_path` is deleted
/// before the rename, like the Java. Use a transport built with
/// the update timeouts ([`crate::UreqTransport::new_update`]).
///
/// # Errors
///
/// Returns the last attempt's [`DlError`] when every attempt
/// failed, [`DlError::Incomplete`] when the expected size is
/// unknown or was not reached exactly, and
/// [`DlError::RenameFailed`] when the final rename fails.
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
    download_update_with_stop(
        transport,
        settings,
        url,
        part_path,
        final_path,
        expected_bytes,
        log,
        progress,
        &|| false,
    )
}

/// [`download_update`] with a user pause seam: `stop` is
/// consulted per buffer of bytes landed (see
/// [`crate::transfer::download_once_with_stop`]), and a true
/// answer ends the download at once with
/// [`DlError::Paused`], the `.part` file preserved at its
/// current byte count and no rename attempted. A pause is
/// never retried inside this call and never reported as a
/// failure: the caller records the paused phase and a later
/// call resumes from the part file.
///
/// # Errors
///
/// As [`download_update`], plus [`DlError::Paused`] when the
/// user paused the download.
// See `download_update`: the argument list mirrors the Java.
#[allow(clippy::too_many_arguments)]
pub fn download_update_pausable(
    transport: &dyn Transport,
    settings: &Settings,
    url: &str,
    part_path: &Path,
    final_path: &Path,
    expected_bytes: u64,
    log: &dyn Fn(&str),
    progress: &mut dyn FnMut(u64, u64),
    stop: &dyn Fn() -> bool,
) -> Result<Outcome, DlError> {
    download_update_with_stop(
        transport,
        settings,
        url,
        part_path,
        final_path,
        expected_bytes,
        log,
        progress,
        stop,
    )
}

#[allow(clippy::too_many_arguments)]
fn download_update_with_stop(
    transport: &dyn Transport,
    settings: &Settings,
    url: &str,
    part_path: &Path,
    final_path: &Path,
    expected_bytes: u64,
    log: &dyn Fn(&str),
    progress: &mut dyn FnMut(u64, u64),
    stop: &dyn Fn() -> bool,
) -> Result<Outcome, DlError> {
    if expected_bytes == 0 {
        log("update download: the expected size is unknown, so the update cannot be checked");
        return Err(DlError::Incomplete);
    }
    let max_attempts = settings.update_max_attempts;
    let initial_have = part_len(part_path).unwrap_or(0);
    log(&format!(
        "update download: expecting {expected_bytes} bytes, {initial_have} already on disk"
    ));
    for attempt in 1..=max_attempts {
        let mut have = part_len(part_path).unwrap_or(0);
        if have > expected_bytes {
            log(&format!(
                "update download: the part on disk is {have} bytes, longer than the expected {expected_bytes}; discarding it and starting over"
            ));
            let _ = std::fs::remove_file(part_path);
            have = 0;
        }
        if have == expected_bytes {
            break;
        }
        if attempt > 1 {
            log(&format!(
                "update download: resuming at {have} of {expected_bytes} bytes (attempt {attempt} of {max_attempts})"
            ));
        }
        match crate::transfer::download_once_with_stop(
            transport,
            settings,
            url,
            part_path,
            have,
            expected_bytes,
            progress,
            stop,
        ) {
            Ok(true) => break,
            Ok(false) => {}
            Err(DlError::Paused) => {
                // A user pause ends the call at once: no
                // retry, no sleep, no rename. The part file
                // stays as the resume point.
                log("update_state_pause count=1");
                return Err(DlError::Paused);
            }
            Err(e) => {
                if attempt == max_attempts {
                    return Err(e);
                }
                log(&format!("dropped: {e}, resuming"));
                std::thread::sleep(Duration::from_millis(settings.update_retry_sleep_ms));
            }
        }
    }
    let actual = part_len(part_path).unwrap_or(0);
    if actual != expected_bytes {
        log(&format!(
            "update download: stopped at {actual} of {expected_bytes} bytes"
        ));
        return Err(DlError::Incomplete);
    }
    log(&format!(
        "update download: complete at {actual} of {expected_bytes} bytes"
    ));
    if final_path.exists() {
        let _ = std::fs::remove_file(final_path);
    }
    std::fs::rename(part_path, final_path).map_err(|_| DlError::RenameFailed)?;
    Ok(Outcome::Done)
}
