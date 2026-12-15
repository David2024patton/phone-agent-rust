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
