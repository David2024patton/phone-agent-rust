//! The brief's input facts and its assembled shape.
//!
//! Every fact here is a plain snapshot the shell read out
//! of a store that already exists: run facts from the run
//! records (the shell's RunStore document), waiting asks
//! from the records parked in the waiting state by the
//! approvals ladder (core/12-approvals), and the active
//! Pro's name and starters from core/15-pals. This crate
//! defines the shapes; it reads no store itself except
//! its own (see `store`).

use serde::{Deserialize, Serialize};

/// One run, as the brief needs it, read from one run
/// record. The state word is the record's own word:
/// "done", "failed", "stopped", and "interrupted" are
/// the outcomes the brief names; a record still in a live
/// state is not a brief fact and the assembly skips it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RunFact {
    /// The run id, named in the brief line so the run can
    /// be found again from its record.
    pub run_id: String,
    /// The record's state word.
    pub state: String,
    /// When the run ended, milliseconds since the epoch,
    /// or 0 when the record carries no end time. The
    /// since the last brief filter reads this.
    pub ended_ms: i64,
    /// The last step the run reached, for interrupted
    /// runs: the brief names an interrupted run with its
    /// last step, per the Phase 21 spec. 0 when unknown.
    pub last_step: i64,
    /// The run's own interrupted note, when the record
    /// carries one. Informational only; the line builder
    /// names the step, not this text.
    pub interrupted_note: String,
}

/// One approval ask still waiting, as the brief needs
/// it. The persisted surface for an open ask today is a
/// run record parked in the waiting state; when the ask
/// was parked, the shell stamped the record with the
/// ask's kind (the action class word from
/// core/12-approvals) and the tool that was asked about.
/// Records parked before that stamp existed carry an
/// empty kind and read as a plain approval ask.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WaitingAsk {
    /// The action class word from core/12-approvals
    /// (for example "world_acting"), or "plan" for a plan
    /// approval ask, or empty when the record predates
    /// the stamp.
    pub kind: String,
    /// The tool that was asked about, or empty for a plan
    /// ask or an unstamped record.
    pub tool: String,
}

/// Everything one assembly reads, gathered by the shell.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BriefInputs {
    /// The active Pro's name. The brief speaks in this
    /// name, because the Pro is the Assistant's face.
    /// Empty when no Pro is active; the assembly falls
    /// back to "Alpha83" and says so in its notes.
    pub pal_name: String,
    /// The active Pro's conversation starters, offered
    /// under the brief as they are offered today.
    pub starters: Vec<String>,
    /// Every run fact the shell read from the run
    /// records, newest first as the records are stored.
    pub runs: Vec<RunFact>,
    /// Every approval ask currently waiting.
    pub waiting: Vec<WaitingAsk>,
    /// Playbook names from the playbook list, the pre
    /// Step 3 standing jobs source (see `schedule`).
    pub playbooks: Vec<String>,
}

/// One assembled brief, ready for the shell to render
/// and to speak. The lines are the card; the speech text
/// is the same content as one spoken paragraph set, fed
/// to core/06-voice-out by the shell's "Read it to me"
/// action.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Brief {
    /// The local date this brief belongs to, as
    /// "YYYY-MM-DD" in the shell's local time.
    pub date: String,
    /// The name the brief speaks in: the active Pro's
    /// name, or the fallback when none is active.
    pub pal_name: String,
    /// The card's lines, in order.
    pub lines: Vec<String>,
    /// The brief as speech: the same lines joined for
    /// the speech engine.
    pub speech_text: String,
    /// The active Pro's starters, carried through so the
    /// card offers them under the brief.
    pub starters: Vec<String>,
    /// True when nothing changed since the last brief
    /// and nothing waits: the honest empty brief. The
    /// card still shows, with its one plain line.
    pub empty: bool,
    /// When this brief was assembled, milliseconds since
    /// the epoch, as passed in by the shell. Becomes the
    /// store watermark when the brief is saved.
    pub assembled_ms: i64,
}
