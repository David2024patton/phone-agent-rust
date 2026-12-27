//! Pure decision logic for back and forward, ported from
//! the original's HistoryStep.kt, including redirect
//! bounces and overshoot correction. The shell host feeds
//! it positions read from the WebView's own back/forward
//! list and acts on the outcome; the logic itself is
//! tested here without a WebView.

/// Where the WebView is in its own back/forward list.
///
/// Index and url come straight from the WebView's
/// copyBackForwardList, which is why they can be trusted
/// where reading location.href could not: the page's own
/// URL only changes when a document commits, so a read
/// taken while a navigation was still in flight returned
/// the document being left behind, and the history step
/// looked like it had failed to move.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HistoryPosition {
    /// The current entry's index in the list.
    pub index: i64,
    /// How many entries the list holds.
    pub size: i64,
    /// The current entry's URL, when the list reports one.
    pub url: Option<String>,
}

/// What to do after one step through WebView history.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HistoryStepOutcome {
    /// Landed on the entry the step aimed for.
    Landed {
        /// The entry landed on.
        index: i64,
        /// That entry's URL.
        url: Option<String>,
    },
    /// The list moved somewhere else entirely: step back
    /// to this index and use it.
    Correct {
        /// The entry to walk back to.
        index: i64,
    },
    /// A completed step returned to the entry it started
    /// from: a redirect bounced us forward, so the entry
    /// behind that one is the real destination.
    Bounce,
    /// Nothing provable happened; report the current
    /// state without stepping again.
    Stalled {
        /// Why, in plain words for the model.
        reason: String,
    },
}

/// Decides the next move after a history step.
///
/// `reached_target` means the back/forward list was
/// OBSERVED at the target entry, even if it has since
/// moved off it. That distinction is what makes a
/// redirect bounce safe to retry: the entry really was
/// visited and the browser came back on its own, so
/// stepping again cannot skip anything. Without the
/// observation a retry would be a guess, and the
/// original's on-device QA (2026-09-17, four trials)
/// showed what a guessed retry costs: back() after a
/// click-driven navigation landed three entries behind
/// every time, because each step's landing could not be
/// read and every step was retried.
#[allow(clippy::too_many_arguments)]
pub fn decide_history_step(
    start_url: &str,
    target_index: i64,
    position: &HistoryPosition,
    reached_target: bool,
    back: bool,
    attempts: u32,
    max_attempts: u32,
    can_step_further: bool,
) -> HistoryStepOutcome {
    if !reached_target {
        // Past the entry it was aiming for: a WebView that
        // skipped entries gets walked back to the intended
        // one rather than silently returning a page the
        // caller never asked to land on.
        let overshot = if back {
            position.index < target_index
        } else {
            position.index > target_index
        };
        return if position.index == target_index {
            HistoryStepOutcome::Landed {
                index: position.index,
                url: position.url.clone(),
            }
        } else if overshot {
            HistoryStepOutcome::Correct {
                index: target_index,
            }
        } else {
            HistoryStepOutcome::Stalled {
                reason: format!(
                    "the history step did not complete in time (still at entry {} of {})",
                    position.index, position.size
                ),
            }
        };
    }

    let landed = position.url.as_deref().unwrap_or("");
    if landed.is_empty() {
        return HistoryStepOutcome::Stalled {
            reason: format!(
                "the browser did not report a URL for history entry {}",
                position.index
            ),
        };
    }
    // Standing on the entry the step started from, having
    // been observed at the target in between: the browser
    // bounced back on its own, so stepping again targets
    // the entry behind this one without skipping anything.
    if !same_document(landed, start_url) {
        return HistoryStepOutcome::Landed {
            index: position.index,
            url: position.url.clone(),
        };
    }
    if attempts >= max_attempts {
        return HistoryStepOutcome::Stalled {
            reason: format!("the page kept returning to '{start_url}' after {attempts} attempts"),
        };
    }
    if !can_step_further {
        return HistoryStepOutcome::Stalled {
            reason: format!("there is no further entry to step to before '{start_url}'"),
        };
    }
    HistoryStepOutcome::Bounce
}

/// True when two URLs address the same document. The
/// query string and fragment are part of a document's
/// identity: /Apage.html?p=T1 and /Apage.html?p=CTL are
/// different history entries, and treating them as one
/// made every step look like it had failed to move. Only
/// a trailing slash and an empty query are ignored.
pub fn same_document(url_a: &str, url_b: &str) -> bool {
    fn normalize(url: &str) -> String {
        let trimmed = url.trim().strip_suffix('/').unwrap_or(url.trim());
        let trimmed = trimmed.strip_suffix('?').unwrap_or(trimmed);
        trimmed.to_owned()
    }
    normalize(url_a).eq_ignore_ascii_case(&normalize(url_b))
}

/// The entry a step from `start_index` aims for: one back
/// for "back", one forward for "forward".
pub fn target_history_index(start_index: i64, back: bool) -> i64 {
    if back {
        start_index - 1
    } else {
        start_index + 1
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn position(index: i64, url: &str) -> HistoryPosition {
        HistoryPosition {
            index,
            size: 5,
            url: Some(url.to_owned()),
        }
    }

    #[test]
    fn a_step_observed_at_its_target_and_staying_there_landed() {
        let outcome = decide_history_step(
            "https://x/b",
            0,
            &position(0, "https://x/a"),
            true,
            true,
            1,
            5,
            true,
        );
        assert_eq!(
            outcome,
            HistoryStepOutcome::Landed {
                index: 0,
                url: Some("https://x/a".to_owned())
            }
        );
    }

    #[test]
    fn a_bounce_back_to_the_start_steps_again() {
        let outcome = decide_history_step(
            "https://x/b",
            0,
            &position(1, "https://x/b"),
            true,
            true,
            1,
            5,
            true,
        );
        assert_eq!(outcome, HistoryStepOutcome::Bounce);
    }

    #[test]
    fn a_bounce_with_no_further_entry_stalls() {
        let outcome = decide_history_step(
            "https://x/b",
            0,
            &position(1, "https://x/b"),
            true,
            true,
            1,
            5,
            false,
        );
        assert!(matches!(outcome, HistoryStepOutcome::Stalled { .. }));
    }

    #[test]
    fn an_overshoot_is_corrected_to_the_target() {
        let outcome = decide_history_step(
            "https://x/c",
            1,
            &position(0, "https://x/a"),
            false,
            true,
            1,
            5,
            true,
        );
        assert_eq!(outcome, HistoryStepOutcome::Correct { index: 1 });
    }

    #[test]
    fn a_step_that_never_moved_stalls_with_its_position() {
        let outcome = decide_history_step(
            "https://x/c",
            1,
            &position(2, "https://x/c"),
            false,
            true,
            1,
            5,
            true,
        );
        match outcome {
            HistoryStepOutcome::Stalled { reason } => {
                assert!(reason.contains("entry 2 of 5"), "{reason}");
            }
            other => panic!("expected a stall, got {other:?}"),
        }
    }

    #[test]
    fn same_document_keeps_query_and_fragment_identity() {
        assert!(same_document(
            "https://x/a.html?p=T1",
            "https://x/a.html?p=T1"
        ));
        assert!(!same_document(
            "https://x/a.html?p=T1",
            "https://x/a.html?p=CTL"
        ));
        assert!(same_document("https://x/a/", "https://x/a"));
        assert!(same_document("https://x/a?", "https://x/a"));
    }
}
