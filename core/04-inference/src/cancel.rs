//! The mid generation cut for local inference (KG17).
//!
//! A stop request for a local step used to land only at
//! the next step boundary: the generate loop ran to its
//! token cap or end of generation, and only then did the
//! run settle stopped. The original cuts a local generate
//! mid stream (LocalNative.cancel on its session handle,
//! driven by coroutine cancellation). This token is the
//! same shape in our stack: one shared flag per loaded
//! session. The generate loops check it once per token
//! and once per prompt decode chunk, so a cancel lands
//! inside the running step, well inside one token of the
//! press. The JNI layer holds a clone of the session's
//! token outside the session lock, so the stop path never
//! waits for the lock the generate itself is holding.
//!
//! The token carries no content and no timing values: it
//! is a plain latch. A generate resets it when it starts,
//! so a cancel pressed against a finished step can never
//! poison the next one.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

/// A shared cancellation latch for one inference session.
/// Clones share the same flag: the session checks its own
/// copy inside the generate loop while the shell sets the
/// flag through another clone from the stop path.
#[derive(Debug, Clone, Default)]
pub struct CancelToken {
    flag: Arc<AtomicBool>,
}

impl CancelToken {
    /// A fresh token, not cancelled.
    pub fn new() -> Self {
        Self::default()
    }

    /// Ask the running generate to stop at its next check.
    /// Idempotent and lock free: safe to call from any
    /// thread, including a UI thread, while a generate is
    /// running on another.
    pub fn cancel(&self) {
        self.flag.store(true, Ordering::SeqCst);
    }

    /// Whether a cancel has been requested since the last
    /// reset.
    pub fn is_cancelled(&self) -> bool {
        self.flag.load(Ordering::SeqCst)
    }

    /// Clear the latch. The generate loop calls this when
    /// a generate starts, never while one is running.
    pub fn reset(&self) {
        self.flag.store(false, Ordering::SeqCst);
    }
}

#[cfg(test)]
mod tests {
    use super::CancelToken;

    #[test]
    fn a_fresh_token_is_not_cancelled() {
        assert!(!CancelToken::new().is_cancelled());
    }

    #[test]
    fn clones_share_the_latch() {
        let token = CancelToken::new();
        let clone = token.clone();
        clone.cancel();
        assert!(token.is_cancelled());
    }

    #[test]
    fn reset_clears_a_landed_cancel() {
        let token = CancelToken::new();
        token.cancel();
        token.reset();
        assert!(!token.is_cancelled());
    }

    #[test]
    fn cancel_is_idempotent() {
        let token = CancelToken::new();
        token.cancel();
        token.cancel();
        assert!(token.is_cancelled());
    }
}
