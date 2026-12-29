//! Built-in seed rule packs. Rules are declarative JSON
//! records (spec section 3.1), parsed into the same Rule
//! type the host sends, so seeds and stored rules evaluate
//! through one path. Pack A (spec 5.1) is the five real
//! missed catches; Pack B (spec 5.2) is the 2026 threat
//! pack, encoded only from facts verified against primary
//! sources (see the pack_b module doc for the manifest).
//! The walk pack (T-I.17) carries the dual-viewport rule.

pub mod pack_a;
pub mod pack_b;
pub mod walk;

use crate::types::Rule;

/// All built-in seed rules, sorted by id (the packs are
/// individually sorted and merged in id order).
pub fn seed_rules() -> Vec<Rule> {
    let mut rules = pack_a::rules();
    rules.extend(pack_b::rules());
    rules.extend(walk::rules());
    rules.sort_by(|a, b| a.id.cmp(&b.id));
    rules
}

/// The seed rules as one JSON array, for the host bridge to
/// hydrate its rule store from a single source of truth.
/// The merge works on the raw pack JSON values, not the
/// parsed Rule structs, so record fields the Rule type
/// does not model (each record's verification block) reach
/// the store unchanged. Key order in the output is the
/// serde_json map order, deterministic across builds.
pub fn seed_rules_json() -> String {
    let mut arr: Vec<serde_json::Value> = Vec::new();
    for raw in [pack_a::RULES_JSON, pack_b::RULES_JSON, walk::RULES_JSON] {
        if let Ok(serde_json::Value::Array(items)) =
            serde_json::from_str::<serde_json::Value>(raw)
        {
            arr.extend(items);
        }
    }
    arr.sort_by(|a, b| a["id"].as_str().cmp(&b["id"].as_str()));
    serde_json::to_string(&serde_json::Value::Array(arr)).unwrap_or_else(|_| "[]".to_string())
}
