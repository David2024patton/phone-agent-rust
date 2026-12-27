//! The run stop latch for the workspace tools (KG17).
//!
//! A tool step runs on the agent driver thread, inside a
//! native call. The user's stop lands on the UI thread in
//! a different native call, so the two meet only through
//! a shared latch: the shell sets it from the stop path
//! (through the app core's JNI), the agent begin clears
//! it, and the long running tools poll it. Bash is the
//! tool that can run long, so Bash is the consumer: its
//! poll loop checks the latch on every poll and kills
//! the command's process group when it is set, the same
//! shape as the original's command cancellation, which
//! kills the shell and its children together.
//!
//! The latch is process wide and run scoped: at most one
//! agent run drives workspace tools at a time, and the
//! begin of a run always clears it, so a stop pressed
//! against a finished run can never poison the next run.

use std::sync::atomic::{AtomicBool, Ordering};

static RUN_CANCELLED: AtomicBool = AtomicBool::new(false);

/// Ask the running workspace tool step to stop. Called
/// from the shell's stop path; lock free and safe from
/// any thread.
pub fn request_run_cancel() {
    RUN_CANCELLED.store(true, Ordering::SeqCst);
}

/// Clear the latch. Called when an agent run begins and
/// when a tool step has consumed a landed cancel.
pub fn clear_run_cancel() {
    RUN_CANCELLED.store(false, Ordering::SeqCst);
}

/// Whether a stop has been requested for the current run.
pub fn run_cancel_requested() -> bool {
    RUN_CANCELLED.load(Ordering::SeqCst)
}

/// The shared latch itself, for the Bash poll loop: the
/// loop reads the flag directly on every poll instead of
/// going through a function call per wake.
pub fn latch() -> &'static AtomicBool {
    &RUN_CANCELLED
}

#[cfg(test)]
mod tests {
    use super::{clear_run_cancel, request_run_cancel, run_cancel_requested};

    #[test]
    fn latch_sets_and_clears() {
        clear_run_cancel();
        assert!(!run_cancel_requested());
        request_run_cancel();
        assert!(run_cancel_requested());
        clear_run_cancel();
        assert!(!run_cancel_requested());
    }
}
