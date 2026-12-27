//! The service state hand-off: one snapshot, the events
//! that move it, and the restore view a returning card
//! renders. Phase names match the shell's persisted
//! UpdateState record exactly, so the service, the
//! record, and the card all speak the same words.

use serde::{Deserialize, Serialize};

/// One phase of an update download, named exactly as the
/// persisted UpdateState record names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Phase {
    Idle,
    Offering,
    Downloading,
    Verifying,
    Ready,
    Installing,
    Refused,
    Failed,
}

impl Phase {
    /// The persisted record's word for this phase.
    pub fn as_str(&self) -> &'static str {
        match self {
            Phase::Idle => "idle",
            Phase::Offering => "offering",
            Phase::Downloading => "downloading",
            Phase::Verifying => "verifying",
            Phase::Ready => "ready",
            Phase::Installing => "installing",
            Phase::Refused => "refused",
            Phase::Failed => "failed",
        }
    }

    /// Parse a persisted record's phase word. An unknown
    /// word reads as idle, never as an active state.
    pub fn parse(word: &str) -> Phase {
        match word {
            "offering" => Phase::Offering,
            "downloading" => Phase::Downloading,
            "verifying" => Phase::Verifying,
            "ready" => Phase::Ready,
            "installing" => Phase::Installing,
            "refused" => Phase::Refused,
            "failed" => Phase::Failed,
            _ => Phase::Idle,
        }
    }
}

/// One reading of the download the service owns. Done
/// bytes are a publish from the download engine's own
/// progress callback, never a second counting path.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Snapshot {
    pub phase: Phase,
    pub version_name: String,
    pub version_code: i64,
    pub total_bytes: i64,
    pub done_bytes: i64,
    /// The refusal or failure reason, in plain words.
    /// Empty while the download is healthy.
    pub reason: String,
}

impl Snapshot {
    pub fn idle() -> Snapshot {
        Snapshot {
            phase: Phase::Idle,
            version_name: String::new(),
            version_code: 0,
            total_bytes: 0,
            done_bytes: 0,
            reason: String::new(),
        }
    }
}

/// One hand-off event from the service (or the shell on
/// its behalf). Every event the service publishes moves
/// the snapshot through `apply`, so the sequence a card
/// restores from is exactly the sequence the service ran.
#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    /// The service accepted a download and owns it now.
    Start {
        version_name: String,
        version_code: i64,
        total_bytes: i64,
        already_have: i64,
    },
    /// The engine reported progress: bytes on disk so far.
    Progress { done_bytes: i64 },
    /// The download finished; the existing verification
    /// (byte count, SHA-256, signer, package parse) runs.
    VerifyStarted,
    /// Verification passed; the file is ready to install.
    Verified,
    /// Verification refused the file, with its reason.
    Refused { reason: String },
    /// The download or its verify failed, with its reason.
    Failed { reason: String },
}

impl Snapshot {
    /// Apply one hand-off event. Returns the new snapshot,
    /// or a plain-words refusal when the event does not
    /// follow from the current phase: a progress publish
    /// with no download running is a bug, and it is named
    /// instead of silently absorbed.
    pub fn apply(&self, event: &Event) -> Result<Snapshot, String> {
        match event {
            Event::Start {
                version_name,
                version_code,
                total_bytes,
                already_have,
            } => {
                if matches!(
                    self.phase,
                    Phase::Downloading | Phase::Verifying | Phase::Installing
                ) && self.version_code == *version_code
                {
                    return Err(format!(
                        "update {} is already in flight at phase {}",
                        version_name,
                        self.phase.as_str()
                    ));
                }
                if *total_bytes <= 0 {
                    return Err(
                        "the update feed gave no byte count, so the download was not started"
                            .to_string(),
                    );
                }
                Ok(Snapshot {
                    phase: Phase::Downloading,
                    version_name: version_name.clone(),
                    version_code: *version_code,
                    total_bytes: *total_bytes,
                    done_bytes: (*already_have).clamp(0, *total_bytes),
                    reason: String::new(),
                })
            }
            Event::Progress { done_bytes } => {
                if self.phase != Phase::Downloading {
                    return Err(format!(
                        "progress was published while the phase is {}, not downloading",
                        self.phase.as_str()
                    ));
                }
                let mut next = self.clone();
                next.done_bytes = (*done_bytes).clamp(0, next.total_bytes.max(0));
                Ok(next)
            }
            Event::VerifyStarted => {
                if self.phase != Phase::Downloading {
                    return Err(format!(
                        "verification started while the phase is {}, not downloading",
                        self.phase.as_str()
                    ));
                }
                let mut next = self.clone();
                next.phase = Phase::Verifying;
                next.done_bytes = next.total_bytes;
                Ok(next)
            }
            Event::Verified => {
                if self.phase != Phase::Verifying {
                    return Err(format!(
                        "verification passed while the phase is {}, not verifying",
                        self.phase.as_str()
                    ));
                }
                let mut next = self.clone();
                next.phase = Phase::Ready;
                next.done_bytes = next.total_bytes;
                Ok(next)
            }
            Event::Refused { reason } => {
                if !matches!(self.phase, Phase::Downloading | Phase::Verifying) {
                    return Err(format!(
                        "a refusal landed while the phase is {}",
                        self.phase.as_str()
                    ));
                }
                if reason.trim().is_empty() {
                    return Err("a refusal must state its reason".to_string());
                }
                let mut next = self.clone();
                next.phase = Phase::Refused;
                next.reason = reason.clone();
                Ok(next)
            }
            Event::Failed { reason } => {
                if !matches!(self.phase, Phase::Downloading | Phase::Verifying) {
                    return Err(format!(
                        "a failure landed while the phase is {}",
                        self.phase.as_str()
                    ));
                }
                if reason.trim().is_empty() {
                    return Err("a failure must state its reason".to_string());
                }
                let mut next = self.clone();
                next.phase = Phase::Failed;
                next.reason = reason.clone();
                Ok(next)
            }
        }
    }
}

/// What a returning card renders: the snapshot plus the
/// one fact only the live process knows, whether the
/// service is running right now.
#[derive(Debug, Clone, PartialEq)]
pub struct RestoreView {
    pub phase: Phase,
    pub done_bytes: i64,
    pub total_bytes: i64,
    pub percent: i64,
    /// True while the service owns the download. False
    /// with phase downloading is the honest paused shape:
    /// the bytes on disk stand, and Resume is the action.
    pub running: bool,
    pub reason: String,
}

/// Build the restore view from a snapshot and the live
/// running flag. Done bytes never exceed the total, and
/// a ready snapshot always reads complete.
pub fn restore(snapshot: &Snapshot, service_running: bool) -> RestoreView {
    let total = snapshot.total_bytes.max(0);
    let mut done = snapshot.done_bytes.clamp(0, total.max(snapshot.done_bytes));
    if snapshot.phase == Phase::Ready || snapshot.phase == Phase::Verifying {
        done = done.max(0);
    }
    if snapshot.phase == Phase::Ready {
        done = total;
    }
    RestoreView {
        phase: snapshot.phase,
        done_bytes: done,
        total_bytes: total,
        percent: crate::text::percent(done, total),
        running: service_running && matches!(snapshot.phase, Phase::Downloading | Phase::Verifying),
        reason: snapshot.reason.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn started() -> Snapshot {
        Snapshot::idle()
            .apply(&Event::Start {
                version_name: "0.36.112".into(),
                version_code: 155,
                total_bytes: 1_000,
                already_have: 250,
            })
            .unwrap()
    }

    #[test]
    fn start_begins_downloading_at_the_part_files_bytes() {
        let s = started();
        assert_eq!(s.phase, Phase::Downloading);
        assert_eq!(s.done_bytes, 250);
        assert_eq!(s.total_bytes, 1_000);
    }

    #[test]
    fn start_refuses_a_second_download_of_the_same_version() {
        let err = started()
            .apply(&Event::Start {
                version_name: "0.36.112".into(),
                version_code: 155,
                total_bytes: 1_000,
                already_have: 0,
            })
            .unwrap_err();
        assert!(err.contains("already in flight"), "{err}");
    }

    #[test]
    fn start_refuses_without_a_byte_count() {
        let err = Snapshot::idle()
            .apply(&Event::Start {
                version_name: "x".into(),
                version_code: 1,
                total_bytes: 0,
                already_have: 0,
            })
            .unwrap_err();
        assert!(err.contains("no byte count"), "{err}");
    }

    #[test]
    fn progress_publishes_and_clamps_to_the_total() {
        let s = started()
            .apply(&Event::Progress { done_bytes: 5_000 })
            .unwrap();
        assert_eq!(s.done_bytes, 1_000);
        let s = s.apply(&Event::Progress { done_bytes: 400 }).unwrap();
        assert_eq!(s.done_bytes, 400);
    }

    #[test]
    fn progress_with_no_download_running_is_refused() {
        let err = Snapshot::idle()
            .apply(&Event::Progress { done_bytes: 1 })
            .unwrap_err();
        assert!(err.contains("not downloading"), "{err}");
    }

    #[test]
    fn completion_runs_through_verifying_to_ready() {
        let s = started()
            .apply(&Event::VerifyStarted)
            .unwrap()
            .apply(&Event::Verified)
            .unwrap();
        assert_eq!(s.phase, Phase::Ready);
        assert_eq!(s.done_bytes, 1_000);
    }

    #[test]
    fn verified_without_verifying_is_refused() {
        assert!(started().apply(&Event::Verified).is_err());
    }

    #[test]
    fn failure_carries_its_reason() {
        let s = started()
            .apply(&Event::Failed {
                reason: "the connection dropped".into(),
            })
            .unwrap();
        assert_eq!(s.phase, Phase::Failed);
        assert_eq!(s.reason, "the connection dropped");
    }

    #[test]
    fn failure_without_a_reason_is_refused() {
        assert!(started()
            .apply(&Event::Failed { reason: " ".into() })
            .is_err());
    }

    #[test]
    fn refusal_carries_its_reason_from_verifying() {
        let s = started()
            .apply(&Event::VerifyStarted)
            .unwrap()
            .apply(&Event::Refused {
                reason: "fingerprint mismatch".into(),
            })
            .unwrap();
        assert_eq!(s.phase, Phase::Refused);
        assert_eq!(s.reason, "fingerprint mismatch");
    }

    #[test]
    fn restore_of_a_dead_download_reads_paused_at_disk_bytes() {
        let v = restore(&started(), false);
        assert_eq!(v.phase, Phase::Downloading);
        assert!(!v.running);
        assert_eq!(v.done_bytes, 250);
        assert_eq!(v.percent, 25);
    }

    #[test]
    fn restore_of_a_live_download_reads_running() {
        let v = restore(&started(), true);
        assert!(v.running);
    }

    #[test]
    fn restore_of_ready_reads_complete() {
        let s = started()
            .apply(&Event::VerifyStarted)
            .unwrap()
            .apply(&Event::Verified)
            .unwrap();
        let v = restore(&s, false);
        assert_eq!(v.percent, 100);
        assert_eq!(v.done_bytes, v.total_bytes);
    }

    #[test]
    fn phase_words_match_the_persisted_record() {
        for p in [
            Phase::Idle,
            Phase::Downloading,
            Phase::Verifying,
            Phase::Ready,
            Phase::Refused,
            Phase::Failed,
        ] {
            assert_eq!(Phase::parse(p.as_str()), p);
        }
        assert_eq!(Phase::parse("nonsense"), Phase::Idle);
    }
}
