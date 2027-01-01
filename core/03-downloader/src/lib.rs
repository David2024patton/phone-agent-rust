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
//!
//! File map, one job per file:
//!
//! - `engine` holds the two attempt-loop entry points, [`download`]
//!   and [`download_update`], plus the `.part` length check they
//!   share.
//! - `transfer` holds [`download_once`], the single-connection
//!   transfer, and the redirect following it relies on.
//! - `fetch` holds [`fetch_text`], the version feed fetch.
//! - `transport` holds the [`Transport`] contract, the [`Response`]
//!   type, and the production [`UreqTransport`].
//! - `error` holds [`DlError`], the one error type.
//! - `update_state` holds the update download state
//!   machine: paused is an explicit phase entered only by a
//!   real user pause, so no surface can render a Resume
//!   action for a download that was never paused.
//! - `parallel` holds the parallel update download
//!   (0.36.146): the update APK fetched as ranged parts
//!   into per-part files beside the `.part` file, joined
//!   into it when every part lands, with the single-stream
//!   engine as the standing fallback whenever the server
//!   does not honor ranges or the file is too small to
//!   split.

mod engine;
mod error;
mod fetch;
mod parallel;
mod transfer;
mod transport;
mod update_state;

pub use engine::{download, download_update, download_update_pausable, Outcome};
pub use error::DlError;
pub use fetch::fetch_text;
pub use parallel::{download_update_parallel, plan_segments, ParallelOutcome, Segment};
pub use transfer::{download_once, download_once_with_stop};
pub use transport::{Response, Transport, UreqTransport};
pub use update_state::{UpdatePhase, UpdateStateMachine};
