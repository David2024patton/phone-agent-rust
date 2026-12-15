//! Module 03-downloader: the resumable download engine.
//!
//! This is the Rust port of the download logic that used to live in
//! Java, in `DownloadService.java` (the model download) and in the
//! download half of `Updater.java` (the self-update APK download and
//! the version feed fetch). Behavior matches the Java:
//!
//! - Downloads land in a `.part` file and resume with an HTTP
//!   `Range: bytes=<have>-` request, so bytes already on disk are
//!   never downloaded twice.
//! - Redirects (301, 302, 303, 307, 308) are followed by hand, up
//!   to `Settings::max_redirects` hops, and the Range header is
//!   re-issued on every hop. The production transport is built with
//!   automatic redirects off, exactly like the Java's
//!   `setInstanceFollowRedirects(false)`.
//! - A 206 answer appends at the resume offset. A 200 answer means
//!   the server ignored the Range header, so the `.part` file is
//!   truncated and the download restarts from zero. Any other
//!   status is an error carrying the code, like the Java's
//!   `HTTP <code>` exception.
//! - The retry loop, the sleeps between attempts, the buffer size,
//!   the timeouts, and the redirect limit all come from
//!   `pa_config::Settings`. Nothing is hard coded here.
//!
//! Two entry points mirror the two Java callers:
//!
//! - [`download`] mirrors `DownloadService.downloadLoop`, using the
//!   `download_*` settings. It reports [`Outcome::Incomplete`]
//!   instead of throwing when the retries run out, and the `.part`
//!   file is left in place so a later run can resume it.
//! - [`download_update`] mirrors `Updater.downloadApk`, using the
//!   `update_*` attempt and retry settings. It throws (returns
//!   `Err`) on the last failed attempt and when the finished size
//!   does not match a known expected size. An expected size of 0
//!   means the size is unknown, and completion is the body stream
//!   ending, like `Updater`'s `optLong("bytes", 0)` default.
//!
//! Timeouts live in the transport, not the engine, matching the
//! Java where each `HttpURLConnection` carried its own timeouts.
//! Build the transport with [`UreqTransport::new`] for the model
//! download timeouts, and with [`UreqTransport::new_update`] for
//! the update paths; [`fetch_text`] and [`download_update`] expect
//! a transport built with the update timeouts, because
//! `Updater.fetchText` and `Updater.downloadApk` used the shorter
//! update connect and read timeouts on their connections.
//!
//! Diagnostics: the engine reports dropped connections and retries
//! through the caller's log callback, one plain line per event, and
//! reports progress as `(done, total)` byte counts through the
//! caller's progress callback as bytes land on disk.

mod engine;
mod error;
mod transport;

pub use engine::{download, download_once, download_update, fetch_text, Outcome};
pub use error::DlError;
pub use transport::{Response, Transport, UreqTransport};
