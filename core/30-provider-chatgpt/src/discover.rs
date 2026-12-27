//! The newer-model check candidates, word for word the
//! original's list: three documented models the
//! catalog can omit, each verified by a tiny inference
//! request before it is remembered. The verification
//! itself runs at the app-core seam (it needs the
//! provider); this module owns the candidate list and
//! the result wording.

use crate::models::ModelEntry;
use crate::protocol::Config;

/// The documented candidates absent from a catalog,
/// in the original's order.
pub fn candidates(catalog: &[ModelEntry]) -> Vec<ModelEntry> {
    [
        ModelEntry::candidate("gpt-6.1-sol", "GPT-6.1 Sol"),
        ModelEntry::candidate("gpt-6-sol", "GPT-6 Sol"),
        ModelEntry::candidate("gpt-6-luna", "GPT-6 Luna"),
    ]
    .into_iter()
    .filter(|candidate| catalog.iter().all(|m| m.id != candidate.id))
    .collect()
}

/// The prompt the verification request sends, the
/// original's exact words.
pub const CHECK_PROMPT: &str = "Reply exactly OK.";

/// A verified candidate stamped with the plan note,
/// ready to store in verified_models.
pub fn verified(config: &Config, candidate: &ModelEntry) -> ModelEntry {
    let mut entry = candidate.clone();
    entry.note = Some(config.verified_model_note.clone());
    entry
}

/// The result line for a finished check.
pub fn result_text(added: usize, candidate_count: usize) -> String {
    if added > 0 {
        format!(
            "Added {added} newer {}.",
            if added == 1 { "model" } else { "models" }
        )
    } else if candidate_count == 0 {
        "Your checked models are up to date.".to_owned()
    } else {
        "No newer models could be confirmed. Check your connection or try again later.".to_owned()
    }
}
