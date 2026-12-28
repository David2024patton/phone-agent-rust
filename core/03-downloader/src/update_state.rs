//! The update download state machine: the one place that
//! decides which shape an update surface may render.
//!
//! This module exists because of a state honesty defect
//! (0.36.111, David's phone, 2026-12-27): the shell used to
//! guess "paused" from a negative, a downloading record with
//! nothing running at that instant, so a fresh download's
//! first frame rendered the paused body and a Resume button
//! before flipping to downloading once the worker claimed
//! the slot. Paused is a state here, not a guess: it is
//! entered only through [`UpdateStateMachine::pause`], which
//! refuses every source phase except
//! [`UpdatePhase::Downloading`], and the Resume label and
//! action are visible only in [`UpdatePhase::Paused`]
//! ([`UpdateStateMachine::resume_visible`]).
//!
//! A fresh start ([`UpdateStateMachine::start_fresh`])
//! enters [`UpdatePhase::Downloading`] directly and can
//! never pass through Paused. A downloading record whose
//! process died is not a pause either: it stays Downloading
//! with nothing running, and the shell renders that as
//! stopped, with a Continue action, never Resume.
//!
//! Diagnostics: every transition reports one line through
//! the caller's log callback naming the event only
//! (`update_state_fresh_start`, `update_state_pause`,
//! `update_state_resume`, and the terminal events), the
//! event-name-and-count shape the Beacon collector carries.
//! No version names, URLs, or byte counts ride these lines.

/// One phase of an update download, mirroring the persisted
/// record phases the Java shell keeps in UpdateState.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UpdatePhase {
    /// Nothing offered, nothing in flight.
    Idle,
    /// The feed offers a newer version; the user has not
    /// started the download.
    Offering,
    /// Bytes are moving, or a fresh start has claimed the
    /// download and its first frame is rendering.
    Downloading,
    /// The user paused this download. The only phase where
    /// a Resume label or action may appear.
    Paused,
    /// The finished file is being checked.
    Verifying,
    /// Downloaded and verified, ready to install.
    Ready,
    /// The verified file is being handed to the installer.
    Installing,
    /// The update was refused before or after download.
    Refused,
    /// The download or its check failed.
    Failed,
}

impl UpdatePhase {
    /// True while a live update surface that is already
    /// polling must schedule its next poll after rendering
    /// this phase. Downloading and Verifying are in flight.
    /// Paused is the load-bearing case (the 0.36.111 proof
    /// findings): a poll started by a Resume tap can land
    /// while the record still says Paused, because the
    /// resume worker has not claimed the download and
    /// rewritten the record yet. If that poll were the
    /// last one, the open card would freeze in the paused
    /// shape for the whole resumed download, and a poll
    /// that lands in the same claim window on a fresh
    /// start would freeze the downloading shape's progress
    /// text at its first frame. A surface that opens in
    /// the paused shape does not start a poll (Paused is a
    /// standing state); only a poll already running, started
    /// by a user action or an in-flight phase, continues
    /// through it. Terminal and standing phases (Idle,
    /// Offering, Ready, Installing, Refused, Failed) end
    /// the poll: their shapes are static, or another
    /// surface owns them. The Java shell mirrors this rule
    /// in UpdatePrompt.pollContinues, with the same words.
    pub fn surface_poll_continues(self) -> bool {
        matches!(
            self,
            UpdatePhase::Downloading | UpdatePhase::Verifying | UpdatePhase::Paused
        )
    }

    /// The persisted record string for this phase, the same
    /// words UpdateState writes on the Java side.
    pub fn as_record(self) -> &'static str {
        match self {
            UpdatePhase::Idle => "idle",
            UpdatePhase::Offering => "offering",
            UpdatePhase::Downloading => "downloading",
            UpdatePhase::Paused => "paused",
            UpdatePhase::Verifying => "verifying",
            UpdatePhase::Ready => "ready",
            UpdatePhase::Installing => "installing",
            UpdatePhase::Refused => "refused",
            UpdatePhase::Failed => "failed",
        }
    }
}

/// The state machine one update download runs through. The
/// machine owns no I/O: callers persist the phase it reports
/// and render from it.
#[derive(Debug, Clone)]
pub struct UpdateStateMachine {
    phase: UpdatePhase,
    /// How many times a real user pause has been entered in
    /// this machine's life. A fresh start leaves this at
    /// zero, which is how a surface (and a test) can tell a
    /// pause happened from a state that merely looks still.
    pause_count: u32,
}

impl Default for UpdateStateMachine {
    fn default() -> Self {
        Self::new()
    }
}

impl UpdateStateMachine {
    /// A machine at rest, in [`UpdatePhase::Idle`].
    pub fn new() -> Self {
        UpdateStateMachine {
            phase: UpdatePhase::Idle,
            pause_count: 0,
        }
    }

    /// A machine restored from a persisted phase, for a
    /// surface reattaching after a recreation. Restoring
    /// never invents a pause: the restored phase is taken
    /// as recorded, and the pause count starts at zero
    /// unless the phase itself is Paused.
    pub fn restored(phase: UpdatePhase) -> Self {
        UpdateStateMachine {
            phase,
            pause_count: u32::from(phase == UpdatePhase::Paused),
        }
    }

    /// The current phase.
    pub fn phase(&self) -> UpdatePhase {
        self.phase
    }

    /// How many real user pauses this machine has entered.
    pub fn pause_count(&self) -> u32 {
        self.pause_count
    }

    /// True only while paused by the user. This is the one
    /// gate for the Resume label and the Resume action: a
    /// surface that asks here can never show Resume for a
    /// fresh start, a still-starting download, or a record
    /// left behind by a dead process.
    pub fn resume_visible(&self) -> bool {
        self.phase == UpdatePhase::Paused
    }

    /// Record an offer. An active download, pause, verify,
    /// ready, refused, or failed record is never overwritten
    /// by an offer, matching UpdateState.writeOffering.
    pub fn offer(&mut self, log: &dyn Fn(&str)) {
        match self.phase {
            UpdatePhase::Idle | UpdatePhase::Offering => {
                self.phase = UpdatePhase::Offering;
                log("update_state_offer count=1");
            }
            _ => log("update_state_offer_ignored count=1"),
        }
    }

    /// Start a download fresh (or reattach to one already
    /// claimed). The first phase entered is Downloading,
    /// directly: no intermediate state exists in this
    /// transition, so the first rendered frame of a fresh
    /// download is the downloading shape. A start also
    /// clears any earlier pause bookkeeping for the new
    /// download only when it comes from Paused through
    /// [`Self::resume`]; a start from any other phase is a
    /// fresh download and resets the pause count.
    pub fn start_fresh(&mut self, log: &dyn Fn(&str)) {
        self.phase = UpdatePhase::Downloading;
        self.pause_count = 0;
        log("update_state_fresh_start count=1");
    }

    /// The user pauses this download. Only a downloading
    /// download can be paused; from any other phase this
    /// refuses and changes nothing, so no code path that is
    /// not a real user pause of a live download can put the
    /// machine into Paused. Returns true when the pause
    /// landed.
    pub fn pause(&mut self, log: &dyn Fn(&str)) -> bool {
        if self.phase != UpdatePhase::Downloading {
            log("update_state_pause_refused count=1");
            return false;
        }
        self.phase = UpdatePhase::Paused;
        self.pause_count += 1;
        log("update_state_pause count=1");
        true
    }

    /// Resume a paused download. Only Paused can resume;
    /// from any other phase this refuses and changes
    /// nothing. A landed resume returns to Downloading.
    pub fn resume(&mut self, log: &dyn Fn(&str)) -> bool {
        if self.phase != UpdatePhase::Paused {
            log("update_state_resume_refused count=1");
            return false;
        }
        self.phase = UpdatePhase::Downloading;
        log("update_state_resume count=1");
        true
    }

    /// The download finished and its file is being checked.
    /// Only Downloading reaches Verifying.
    pub fn begin_verify(&mut self, log: &dyn Fn(&str)) -> bool {
        if self.phase != UpdatePhase::Downloading {
            log("update_state_verify_refused count=1");
            return false;
        }
        self.phase = UpdatePhase::Verifying;
        log("update_state_verify count=1");
        true
    }

    /// The file checked out: ready to install.
    pub fn mark_ready(&mut self, log: &dyn Fn(&str)) {
        self.phase = UpdatePhase::Ready;
        log("update_state_ready count=1");
    }

    /// The update was refused, with the reason held by the
    /// caller, never by this machine.
    pub fn mark_refused(&mut self, log: &dyn Fn(&str)) {
        self.phase = UpdatePhase::Refused;
        log("update_state_refused count=1");
    }

    /// The download or its check failed.
    pub fn mark_failed(&mut self, log: &dyn Fn(&str)) {
        self.phase = UpdatePhase::Failed;
        log("update_state_failed count=1");
    }

    /// Back to rest (up to date, installed, or cleared).
    pub fn clear(&mut self, log: &dyn Fn(&str)) {
        self.phase = UpdatePhase::Idle;
        self.pause_count = 0;
        log("update_state_clear count=1");
    }
}
