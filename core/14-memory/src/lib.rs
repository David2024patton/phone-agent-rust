//! Module 14-memory: the experience store, recall, session
//! checkpoints, and the todo and scratchpad state (rusqlite).
//! NG26 adds reviewed consolidation digests (a plan is
//! built from related memories, the owner reviews and
//! approves the digest text, and only then are the
//! originals folded into it) and the folder-hub memory
//! graph view data over the live memories.
//!
//! Phase 9. The harness remembers what David tells it to
//! remember, recalls it inside the budget, and shows him
//! everything it holds. Every text-bearing field is sealed
//! with AES-256-GCM under a key that lives only in the
//! [`Store`] struct (zeroized on drop); the key itself comes
//! from the shell (Android Keystore) and is never stored
//! beside the database.
//!
//! The wrong-key rule: opening an existing store with the
//! wrong key may succeed, because the schema alone proves
//! nothing. The first call that has to open a sealed field
//! ([`Store::list`] is the proving call) fails with a
//! plain-words error instead of returning garbage.
//!
//! This crate depends on no other pa-* crate. Its settings
//! (switches, caps, wording) live in core/01-config and are
//! passed in as plain values by the caller.

mod checkpoint;
mod crypto;
mod digest;
mod error;
mod export;
mod forget;
mod graph;
mod hygiene;
mod model;
mod org;
mod recall;
pub mod scope;
mod scrub;
mod section;
mod store;
mod tools;

pub use digest::consolidation_due;
pub use error::MemoryError;
pub use graph::build_graph;
pub use hygiene::{HygieneSettings, WriteAction, WriteOutcome};
pub use model::{
    Checkpoint, ConsolidationCaps, ConsolidationPlan, DigestInfo, ExportInfo, ForgetReport,
    GraphHub, GraphLink, GraphNode, ImportReport, LinkWhy, Memory, MemoryGraph, Recall,
    RestoreReport,
};
pub use org::{
    built_in_category, category_from_stored, checked_folder_name, checked_keywords,
    checked_trigger_only, folder_label, folder_target, keyword_hit, normalize_keywords,
    parse_keywords, same_folder, OrgCaps, Organisation, CATEGORIES,
};
pub use recall::{
    select_recall, select_recall_filtered, select_recall_hygiene, select_recall_project,
    select_recall_project_hygiene, select_recall_scoped, select_recall_scoped_hygiene,
    select_recall_scoped_project_hygiene,
};
pub use section::{
    checked_agent_id, MemorySection, RecallScope, SectionAccess, EVENT_PRIVATE_SAVE,
    EVENT_SECTION_RECALL, EVENT_SECTION_SAVE,
};
pub use store::Store;
pub use tools::{is_memory_tool, memory_tool_class, memory_tool_schemas};
