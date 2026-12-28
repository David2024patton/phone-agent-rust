//! The window a run budgets against, lowered when the
//! server rejects a request as too long: the original's
//! ContextBudget (ContextOverflow.kt:106-119), copied
//! one for one. The session owns one per run; its limit
//! starts at the run's starting window (which already
//! folds in any previously learned window, applied by
//! the session at begin) and only ever moves down.

use pa_config::Settings;

use super::recovery::Recovery;

/// The run's mutable context budget: the current limit
/// plus the recovery state.
#[derive(Debug, Clone, PartialEq)]
pub struct ContextBudget {
    /// The window, in tokens, the run currently budgets
    /// against.
    pub limit: u64,
    /// The recovery state for this run.
    pub recovery: Recovery,
}

impl ContextBudget {
    /// A budget starting at the run's starting limit,
    /// with a fresh recovery state.
    pub fn new(limit: u64) -> ContextBudget {
        ContextBudget {
            limit,
            recovery: Recovery::default(),
        }
    }

    /// True when `failure` was a "too long" rejection
    /// this run can still retry after compacting: the
    /// recovery state advances, the limit lowers to the
    /// learned window when one was named, and the caller
    /// owes a compaction (recovery.force_compaction) and
    /// the notice. False leaves both untouched.
    pub fn recover(
        &mut self,
        failure: Option<&str>,
        estimated: u64,
        key: &str,
        settings: &Settings,
    ) -> bool {
        let Some(next) = self
            .recovery
            .after(failure, self.limit, estimated, key, settings)
        else {
            return false;
        };
        self.limit = next.limit_for(self.limit);
        self.recovery = next;
        true
    }

    /// Clear the force-compaction flag after the
    /// compaction the recovery forced has run.
    pub fn settle(&mut self) {
        self.recovery = self.recovery.settled();
    }
}
