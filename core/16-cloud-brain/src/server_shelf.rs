//! The server shelf (HARNESS-PLAN Phase 14, step 1): the
//! models a home computer door is known to serve, sized
//! the way the catalog habit sizes every other provider's
//! models.
//!
//! A home door's real listing is its own `/models` answer
//! (parsed by [`crate::models`]); the shelf is what the
//! harness knows before, or instead of, that answer: the
//! bigger models the reference home server (a 24 GB class
//! desktop card, the 7900 XTX shelf in the plan) holds,
//! with their published window sizes. Facts nobody
//! publishes stay unknown (0, `None`), exactly like the
//! models.dev catalog: nothing here invents a number.
//!
//! The shelf feeds the one catalog surface, not a second
//! one: the app core's catalog lookup falls back to
//! [`facts_for`] when the models.dev catalog carries no
//! entry for the server provider's model, and the catalog
//! search appends [`hits`] so the server models list in
//! the picker beside every other provider's models.
//! Prices are the user's own electricity on their own
//! machine: the shelf carries no price, so no estimate is
//! ever quoted for a server model.
//!
//! Debugging from birth: [`facts_for`] and [`hits`] are
//! pure lookups over shipped data, and the app core logs a
//! diag line naming the road (shelf or catalog) whenever a
//! server model lookup lands here, counts only.

use crate::catalog::{CatalogHit, ModelFacts};
use crate::server_provider::SERVER_PRESET_ID;

/// One shelf entry: a model a home door is known to
/// serve, with the facts published for it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ShelfEntry {
    /// The model id the door answers to.
    pub model_id: &'static str,
    /// Display name for the picker.
    pub model_name: &'static str,
    /// Context window, in tokens; 0 = unknown.
    pub window: u64,
    /// Output limit, in tokens; 0 = unknown.
    pub max_output: u64,
    /// The model serves reasoning control.
    pub reasoning: bool,
    /// The model serves tool calls (the agent loop's
    /// requirement on any door it thinks through).
    pub tool_call: bool,
    /// The model takes image input.
    pub vision: bool,
}

/// The shipped shelf, in display order. One entry today:
/// the model the reference home server actually seats.
/// The window is the seat's real served window, recorded
/// in the assembly tests in core/07-agent-loop; the output
/// limit is unpublished and stays 0.
pub const SERVER_SHELF: &[ShelfEntry] = &[ShelfEntry {
    model_id: "AlphaSi",
    model_name: "AlphaSi (home server)",
    window: 131_072,
    max_output: 0,
    reasoning: true,
    tool_call: true,
    vision: false,
}];

/// The whole shelf, in display order.
pub fn shelf() -> &'static [ShelfEntry] {
    SERVER_SHELF
}

/// Facts for one model id on the shelf, exact id first,
/// then the catalog's own suffix habit (the last path
/// segment decides), so a door that reports a prefixed id
/// still sizes. `None` when the shelf does not carry it.
pub fn facts_for(model: &str) -> Option<ModelFacts> {
    let entry = SERVER_SHELF
        .iter()
        .find(|e| e.model_id == model)
        .or_else(|| {
            let suffix = model.rsplit('/').next().unwrap_or(model);
            SERVER_SHELF.iter().find(|e| e.model_id == suffix)
        })?;
    Some(ModelFacts {
        window: entry.window,
        max_output: entry.max_output,
        reasoning: entry.reasoning,
        tool_call: entry.tool_call,
        vision: entry.vision,
        input_price: None,
        output_price: None,
        cache_read_price: None,
        cache_write_price: None,
    })
}

/// The shelf as catalog hits under the server provider,
/// filtered by the same case-insensitive substring rule
/// the catalog search uses, at most `limit` hits. The
/// app core appends these to a catalog search so the
/// server models list through the one picker habit.
pub fn hits(query: &str, limit: usize) -> Vec<CatalogHit> {
    let needle = query.to_lowercase();
    SERVER_SHELF
        .iter()
        .filter(|e| {
            e.model_id.to_lowercase().contains(&needle)
                || e.model_name.to_lowercase().contains(&needle)
        })
        .take(limit)
        .map(|e| CatalogHit {
            provider_id: SERVER_PRESET_ID.to_owned(),
            provider_name: crate::server_provider::DEFAULT_LABEL.to_owned(),
            model_id: e.model_id.to_owned(),
            model_name: e.model_name.to_owned(),
            facts: ModelFacts {
                window: e.window,
                max_output: e.max_output,
                reasoning: e.reasoning,
                tool_call: e.tool_call,
                vision: e.vision,
                input_price: None,
                output_price: None,
                cache_read_price: None,
                cache_write_price: None,
            },
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shelf_carries_the_reference_seat_sized() {
        let facts = facts_for("AlphaSi").expect("the seat is on the shelf");
        assert_eq!(facts.window, 131_072);
        assert_eq!(facts.max_output, 0);
        assert!(facts.tool_call);
        // No price is ever quoted for the user's own machine.
        assert_eq!(facts.input_price, None);
        assert_eq!(facts.output_price, None);
    }

    #[test]
    fn suffix_ids_size_and_unknown_models_do_not() {
        assert!(facts_for("home/AlphaSi").is_some());
        assert!(facts_for("no-such-model").is_none());
        assert!(facts_for("").is_none());
    }

    #[test]
    fn hits_list_the_shelf_under_the_server_provider() {
        let all = hits("", 10);
        assert_eq!(all.len(), 1);
        assert_eq!(all[0].provider_id, "my-server");
        assert_eq!(all[0].model_id, "AlphaSi");
        assert_eq!(all[0].facts.window, 131_072);
        assert_eq!(hits("alphasi", 10).len(), 1);
        assert!(hits("zzz", 10).is_empty());
        assert!(hits("", 0).is_empty());
    }
}
