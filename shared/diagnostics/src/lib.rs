//! Shared module diagnostics: per-module debug channel. Every refusal
//! and decision emits its reason here in plain words.
//!
//! This is the Rust port of the Java shell diagnostics in
//! `MainActivity.diag()` plus the step marker file kept current by
//! the native bridge (`jni/bridge.cpp`):
//!
//! - `diag.log` in the app files dir gets one appended line per
//!   event, formatted `HH:mm:ss <msg>`, in local time.
//! - `last-step.txt` in the same dir holds the current step as
//!   plain text, truncated and rewritten on every step change. The
//!   bridge's signal handler writes `CRASH signal <n> during:
//!   <step>` into it when the native side dies, so the next launch
//!   can say where it stopped. Writers only have to keep the file
//!   current; the CRASH wording itself is the writer's choice,
//!   exactly as in the bridge.
//!
//! Every IO error is swallowed, matching the Java, which wrapped
//! all of this in `catch (Exception ignored)`. Diagnostics must
//! never take the app down.
//!
//! Standard library only, no external dependencies.

mod log;
mod text;

pub use log::{DiagLog, DIAG_LOG_FILE, STEP_FILE};
pub use text::{read_text_capped, tail_text, write_step_file};
