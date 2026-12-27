//! Module 29-pro-creation: the Pro creation skill's write
//! road (Phase 22 addenda two and three).
//!
//! The skill itself is a skill in the library (core/13-skills,
//! playbooks/pro-creation/SKILL.md). This crate is the
//! procedure under it, one level up from skill_manage: where
//! skill_manage writes skills, this module writes Pros, and
//! only through the Pal store in core/15-pals, so a
//! skill-made Pro is the same record an editor-made Pro is.
//!
//! File map, one job per file:
//!
//! - `basis` holds the research basis: whether the creating
//!   Pro could research (the "web" capability on its record),
//!   what the research found, and the honest unresearched
//!   marking when it could not.
//! - `proposal` holds one creation proposal: the draft Pal,
//!   its basis, who proposed it, and the crew it was wanted
//!   for, plus the JSON shape the shell renders.
//! - `create` holds the gates and the settle rule: the
//!   forced Examples check, the settings caps, Pal::validate,
//!   the pro_creation_mode settle (ask holds a prefilled
//!   editor draft, auto creates at once, David's own word
//!   creates in either mode), and the store write.
//! - `skill` holds the creation skill's own SKILL.md text,
//!   compiled in from the library playbook file so the crate
//!   and the library can never drift apart.
//!
//! Guardrails, from the spec, enforced here: creation never
//! edits or overwrites an existing Pro (a proposal whose id
//! is already taken is refused by Pal::validate, and this
//! module writes new records only), creation grants nothing
//! against the BLOCKED floor or the approvals ladder (the
//! new Pro simply carries the strictness its proposal
//! carried, a plain record field), and creation seats
//! nobody in a crew (a wanted crew is recorded on the
//! proposal only).
//!
//! Diagnostics and telemetry: every refusal, hold, and
//! creation returns plain words notes. The JNI wire logs
//! them through the app diag channel, and the diag tail
//! rides the Beacon pulse (pulse.itak.live/pulse) with the
//! event names below. Notes carry event names and Pro
//! names only, never chat content and never the draft's
//! long text sections.

mod basis;
mod create;
mod proposal;
mod skill;

pub use basis::ResearchBasis;
pub use create::{create, settle, Outcome, Settle};
pub use proposal::Proposal;
pub use skill::SKILL_MD;

/// Telemetry event name: a proposal was held as a draft.
pub const EVENT_HELD: &str = "pro_creation.held";
/// Telemetry event name: a Pro was created.
pub const EVENT_CREATED: &str = "pro_creation.created";
/// Telemetry event name: a proposal was refused.
pub const EVENT_REFUSED: &str = "pro_creation.refused";
/// Telemetry event name: a proposal was marked unresearched.
pub const EVENT_UNRESEARCHED: &str = "pro_creation.unresearched";

/// The plain refusal for a proposal with no Examples. The
/// forcing rule binds the skill's road only: editor-made
/// Pros may leave Examples empty.
pub const EMPTY_EXAMPLES_REFUSAL: &str = "Examples are required. A Pro made by the creation skill must show worked examples of good work in its specialty, and this proposal has none. Nothing was written.";
