//! One run's state after "too long" rejections: the
//! original's ContextOverflow.Recovery
//! (ContextOverflow.kt:79-97), copied one for one. The
//! two hard coded caps in the original are named
//! settings here: overflow_max_recoveries and
//! overflow_max_estimate_scale, both read from
//! core/01-config at the moment of the recovery.

use pa_config::Settings;

use super::format::format_token_count;
use super::parse::{is_overflow, reported_limit, reported_tokens};

/// The recovery state: how many recoveries this run has
/// already used, the window the latest rejection named
/// (when it named one smaller than the budget), how far
/// the server's count ran ahead of the estimate, whether
/// a compaction is forced, and the "providerId|model"
/// key the learned window belongs to.
#[derive(Debug, Clone, PartialEq)]
pub struct Recovery {
    /// Recoveries used so far in this run.
    pub attempts: u32,
    /// The window the latest rejection named, when it
    /// named one smaller than the current budget limit.
    pub learned: Option<u64>,
    /// How far the server's count ran ahead of the
    /// estimate; the compaction trigger moves down to
    /// match. Starts at 1.0 and only ever grows.
    pub estimate_scale: f64,
    /// True from a recovery until the compaction it
    /// forced has run (the session settles it then).
    pub force_compaction: bool,
    /// "providerId|model" the learned window belongs to.
    pub key: String,
}

impl Default for Recovery {
    fn default() -> Self {
        Recovery {
            attempts: 0,
            learned: None,
            estimate_scale: 1.0,
            force_compaction: false,
            key: String::new(),
        }
    }
}

impl Recovery {
    /// Turn a failure into the next state, or None when
    /// the failure is missing, is not an overflow, or
    /// the run has already recovered
    /// overflow_max_recoveries times
    /// (ContextOverflow.kt:79-85). `estimated` is the
    /// pre-request context estimate the loop computed
    /// for the rejected request.
    pub fn after(
        &self,
        failure: Option<&str>,
        context_limit: u64,
        estimated: u64,
        key: &str,
        settings: &Settings,
    ) -> Option<Recovery> {
        if failure.is_none()
            || self.attempts >= settings.overflow_max_recoveries
            || !is_overflow(failure)
        {
            return None;
        }
        let counted = reported_tokens(failure);
        let scale = match counted {
            Some(counted) if estimated > 0 && counted > estimated => self
                .estimate_scale
                .max(counted as f64 / estimated as f64)
                .min(settings.overflow_max_estimate_scale),
            _ => self.estimate_scale,
        };
        Some(Recovery {
            attempts: self.attempts + 1,
            learned: reported_limit(failure, settings).filter(|limit| *limit < context_limit),
            estimate_scale: scale,
            force_compaction: true,
            key: key.to_owned(),
        })
    }

    /// The effective limit under this recovery: the
    /// learned window when there is one, never above
    /// the current limit (ContextOverflow.kt:87).
    pub fn limit_for(&self, context_limit: u64) -> u64 {
        match self.learned {
            Some(learned) => learned.min(context_limit),
            None => context_limit,
        }
    }

    /// A compaction threshold divided by the estimate
    /// scale, floored at 1 (ContextOverflow.kt:89).
    pub fn scaled(&self, threshold: u64) -> u64 {
        ((threshold as f64 / self.estimate_scale) as u64).max(1)
    }

    /// The state once the forced compaction has run:
    /// the force flag clears, everything else stays
    /// (ContextOverflow.kt:91).
    pub fn settled(&self) -> Recovery {
        if self.force_compaction {
            Recovery {
                force_compaction: false,
                ..self.clone()
            }
        } else {
            self.clone()
        }
    }

    /// The user-visible notice, verbatim from the
    /// original (ContextOverflow.kt:93-97), with the
    /// learned number rendered by format_token_count.
    pub fn notice(&self) -> String {
        match self.learned {
            Some(learned) => format!(
                "The provider accepts at most {} tokens of context for this model. Compacting earlier messages and sending again.",
                format_token_count(learned)
            ),
            None => "The provider said the conversation is too long for this model. Compacting earlier messages and sending again.".to_owned(),
        }
    }
}
