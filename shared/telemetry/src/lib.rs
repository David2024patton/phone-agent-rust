//! Shared module telemetry: thin automatic debug pulses to our own
//! collector only, behind a config switch with a named opt-out.
//! Vendor telemetry is never involved.
//!
//! This is the Rust port of the Java `Telemetry` class. A pulse is
//! small on purpose: the event name, the app version, the device,
//! the native step marker, and the tail of the on-device diag log.
//! Never chat content, never anything personal. If the collector is
//! unreachable the pulse waits in a capped on-device queue and
//! rides along with the next successful send (store and forward).
//!
//! Differences forced by the port, all deliberate:
//!
//! - The Java persisted the on/off switch and the install id in
//!   SharedPreferences; here they are plain files in the files dir
//!   (`pulse-on.txt`, `install-id.txt`), the same persistence shape
//!   as the queue and the step marker.
//! - The Java ran `send` on a background executor. This crate is
//!   synchronous; threading is the caller's job.
//! - The Java did the HTTP POST itself. Here the caller supplies a
//!   [`Poster`], so this crate carries no HTTP stack and tests can
//!   drive the queue with a fake. The production poster must return
//!   true only on HTTP 200, send the body as JSON, and pass the
//!   pulse key as the `X-Pulse-Key` header, with the connect and
//!   read timeouts from settings (`pulse_connect_timeout_ms`,
//!   `pulse_read_timeout_ms`), matching the Java's `post`.
//! - Named values (URL, key, caps, timeouts) come from
//!   `pa-config` settings, never literals buried here. The one
//!   exception is the step cap below, which the Java hard coded in
//!   its `send` call; it is named here so a dashboard can find it.

mod payload;
mod poster;
mod queue;
mod telemetry;

pub use poster::Poster;
pub use queue::QUEUE_FILE;
pub use telemetry::{Telemetry, INSTALL_ID_FILE, PULSE_ON_FILE, STEP_CAP_CHARS};
