//! Module 29-crews: Crews, named groups of two or more
//! Pros who hold a conversation together (Phase 22).
//!
//! A crew is just a bunch of Pros together in a group.
//! Each Pro speaks from its own brain, system prompt,
//! knowledge, tool set, and memory; the crew never
//! blends its Pros into one voice. Crew isolation is
//! absolute (a Pro talks only inside its own crew; a
//! Pro in two crews carries nothing across; David
//! himself is unbound).
//!
//! Who speaks is settled by @mentions alone (the
//! mention rules, 0.36.138): a Pro speaks when a
//! message @names it, Pro replies hand the turn on the
//! same way, an @named outsider routes through the
//! pull-in road, and the Orchestrator is the one
//! exemption. Before 0.36.138 the table went round in
//! listed order and any bare name counted as an
//! address; David replaced those rules with the
//! mention gate.
//!
//! File map, one job per file:
//!
//! - `crew` holds the Crew record, its JSON wire shape,
//!   and validation. The record carries join records so
//!   pull-ins seat members without rework, and the
//!   creation skill never writes through here.
//! - `store` holds the crew store file (crew records
//!   only), beside the Pal store, in the same format
//!   discipline.
//! - `mentions` holds the pure mention policy: the
//!   @mention parse, the who-speaks plan for one
//!   message, and the crew table rules prompt block.
//! - `exchange` holds the shared seat shape and the
//!   crew memory visibility rule.
//!
//! The feature sits behind the `crews_enabled` switch
//! in pa-config (named opt-out, default on); the shell
//! wiring (app-core `crews_jni`) checks the loaded
//! setting and answers an empty state when the switch
//! is off. Diagnostics: every rejection and store
//! problem is a plain words note returned with the
//! result, and the JNI wire logs each note through the
//! app diag channel. Telemetry: the JNI wire pulses the
//! crew event names (event names only, never chat
//! content) to the Beacon collector.

mod crew;
mod exchange;
mod mentions;
mod store;

pub use crew::{keep_valid, Crew, Join, Limits, JOIN_SOURCES, MAX_ID_CHARS};
pub use exchange::{memory_visible_to, Seat};
pub use mentions::{mention_plan, parse_mentions, rules_block, Addressed, Author, MentionPlan};
pub use store::{load, save, state_json, Loaded};
