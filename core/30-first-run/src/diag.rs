//! Plain words diagnostic notes for the first-run
//! module. Every problem this crate meets is a note in
//! this shape, returned with the result so the caller
//! can land it on the app diagnostic channel; nothing
//! here panics and nothing is swallowed silently.

/// Note prefix for this module on the diag channel.
pub const DIAG_PREFIX: &str = "first-run";

/// Build one diag note line for a checklist problem.
pub fn note(what: &str) -> String {
    format!("{DIAG_PREFIX}: {what}")
}
