//! Module 29-crews: Crews, named groups of two or more
//! Pros who hold a conversation together (Phase 22).
//!
//! A crew is just a bunch of Pros together in a group.
//! Each Pro speaks from its own brain, system prompt,
//! knowledge, tool set, and memory; the crew never
//! blends its Pros into one voice. Crew talk is full
//! mesh inside the crew (any Pro may address any other)
//! and crew isolation is absolute (a Pro talks only
//! inside its own crew; a Pro in two crews carries
//! nothing across; David himself is unbound).
//!
//! File map, one job per file:
//!
//! - `crew` holds the Crew record, its JSON wire shape,
//!   and validation. The record carries join records so
//!   pull-ins (a later release) seat members without
//!   rework, and the creation skill (a later release)
//!   never writes through here.
//! - `store` holds the crew store file (crew records
//!   only), beside the Pal store, in the same format
//!   discipline.
//! - `exchange` holds the pure exchange rules the shell
//!   driver sequences by: addressing among members
//!   only, listed order for unaddressed turns, the
//!   natural close, the turn cap, and the crew memory
//!   visibility rule.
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
mod store;

pub use crew::{keep_valid, Crew, Join, Limits, JOIN_SOURCES, MAX_ID_CHARS};
pub use exchange::{
    addressed_seat, david_addressed, memory_visible_to, next_speaker, Exchange, Seat,
};
pub use store::{load, save, state_json, Loaded};
