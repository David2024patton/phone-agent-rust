//! The one persisted Providers list order (U4): a one-for-one
//! port of the original's `ProviderListPreferences`.
//!
//! One order covers every provider the list shows: API
//! connections, connected accounts, the built-in provider, and
//! installed providers. The order is a JSON list of provider
//! ids, persisted by the shell; this module owns the four
//! decisions that can be made without storage:
//!
//! - `decode_order`: read the stored JSON back. Bad input
//!   (missing, malformed, not a list of strings) reads as an
//!   empty order, exactly like the original's runCatching
//!   fallback. Duplicate ids keep their first position.
//! - `encode_order`: write the order as JSON, duplicates
//!   dropped, first position kept.
//! - `apply_order`: the providers, deduplicated by id, stably
//!   sorted by their position in the order; ids the order does
//!   not name keep their incoming order at the end.
//! - `move_order`: one step of a reorder. The complete order
//!   is the stored order plus every available id, distinct.
//!   The visible ids are filtered to the available ones and
//!   sorted by the complete order; the moved id swaps places
//!   with its visible neighbor in the complete order. A bad
//!   direction, an id that is not visible, or a missing
//!   neighbor returns the complete order unchanged.
//!
//! The original also maps each provider's enabled flag from a
//! separate disabled id set inside `apply`. Ours keeps the
//! enabled flag on the provider record itself (and on the
//! provider settings for the built-in card), so `apply_order`
//! here orders ids only; the shell applies its own flags.
//!
//! The two caps from the original's SettingsBackup validation
//! (order length, id length) are named settings in pa-config
//! (`provider_order_max_entries`,
//! `provider_order_max_id_chars`) and are applied at the
//! persistence edges, decode and encode and move's result:
//! the original refuses an over-cap backup outright, ours
//! drops the overflow instead, because the order is a display
//! preference, never data worth refusing over.
//!
//! Diagnostics: decode failure and cap drops are counted in
//! the returned facts' sibling `OrderDiag` line the JNI layer
//! writes to the diag channel; this module itself stays pure
//! and silent, like the original object.

use std::collections::{HashMap, HashSet};

use pa_config::Settings;

/// Why a decode produced the order it did, as counts only.
/// The JNI layer turns this into one diag line; no id text
/// ever rides it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct OrderDiag {
    /// The raw value was present but not a JSON list of
    /// strings, so the order read as empty.
    pub malformed: bool,
    /// Ids dropped for passing the named id length cap.
    pub dropped_overlong: usize,
    /// Entries dropped past the named order length cap.
    pub dropped_over_cap: usize,
}

/// Decode the stored order JSON. `None` and malformed input
/// both read as an empty order.
pub fn decode_order(raw: Option<&str>, settings: &Settings) -> (Vec<String>, OrderDiag) {
    let mut diag = OrderDiag::default();
    let Some(raw) = raw else {
        return (Vec::new(), diag);
    };
    let parsed: Result<Vec<String>, _> = serde_json::from_str(raw);
    let list = match parsed {
        Ok(list) => list,
        Err(_) => {
            diag.malformed = true;
            return (Vec::new(), diag);
        }
    };
    let order = clean(list, settings, &mut diag);
    (order, diag)
}

/// Encode an order for persistence: distinct, caps applied,
/// as a JSON list of strings.
pub fn encode_order(order: &[String], settings: &Settings) -> String {
    let mut diag = OrderDiag::default();
    let cleaned = clean(order.to_vec(), settings, &mut diag);
    serde_json::to_string(&cleaned).unwrap_or_else(|_| "[]".to_owned())
}

/// The ids in display order: deduplicated, stably sorted by
/// position in `order`, unlisted ids last in incoming order.
pub fn apply_order(ids: &[String], order: &[String]) -> Vec<String> {
    let positions: HashMap<&str, usize> = order
        .iter()
        .enumerate()
        .map(|(i, id)| (id.as_str(), i))
        .collect();
    let mut seen: HashSet<&str> = HashSet::new();
    let mut out: Vec<String> = ids
        .iter()
        .filter(|id| seen.insert(id.as_str()))
        .cloned()
        .collect();
    // sort_by_key is stable, so unlisted ids (all MAX) keep
    // their incoming relative order, as the original's
    // sortedBy does.
    out.sort_by_key(|id| positions.get(id.as_str()).copied().unwrap_or(usize::MAX));
    out
}

/// One reorder step, the original's `move` one for one. The
/// result is the new complete order to persist, with the
/// named caps applied at the edge.
pub fn move_order(
    order: &[String],
    available: &[String],
    visible: &[String],
    id: &str,
    direction: i32,
    settings: &Settings,
) -> Vec<String> {
    let mut complete: Vec<String> = Vec::new();
    let mut seen: HashSet<&str> = HashSet::new();
    for candidate in order.iter().chain(available.iter()) {
        if seen.insert(candidate.as_str()) {
            complete.push(candidate.clone());
        }
    }
    if direction != -1 && direction != 1 {
        return finish_move(complete, settings);
    }
    let positions: HashMap<&str, usize> = complete
        .iter()
        .enumerate()
        .map(|(i, v)| (v.as_str(), i))
        .collect();
    let available_set: HashSet<&str> = available.iter().map(String::as_str).collect();
    let mut shown: Vec<String> = Vec::new();
    let mut shown_seen: HashSet<&str> = HashSet::new();
    for candidate in visible {
        if available_set.contains(candidate.as_str()) && shown_seen.insert(candidate.as_str()) {
            shown.push(candidate.clone());
        }
    }
    shown.sort_by_key(|v| positions.get(v.as_str()).copied().unwrap_or(usize::MAX));
    let Some(index) = shown.iter().position(|v| v == id) else {
        return finish_move(complete, settings);
    };
    let neighbor_index = index as i32 + direction;
    if neighbor_index < 0 || neighbor_index as usize >= shown.len() {
        return finish_move(complete, settings);
    }
    let neighbor = shown[neighbor_index as usize].clone();
    let from = complete.iter().position(|v| v == id);
    let to = complete.iter().position(|v| v == &neighbor);
    if let (Some(from), Some(to)) = (from, to) {
        complete.swap(from, to);
    }
    finish_move(complete, settings)
}

/// Apply the named caps to a move result before it is
/// persisted: overlong ids dropped, overflow past the entry
/// cap dropped.
fn finish_move(order: Vec<String>, settings: &Settings) -> Vec<String> {
    let mut diag = OrderDiag::default();
    clean(order, settings, &mut diag)
}

/// Shared cleanup for the persistence edges: distinct with
/// first position kept, overlong ids dropped, entries past
/// the cap dropped, drops counted into `diag`.
fn clean(list: Vec<String>, settings: &Settings, diag: &mut OrderDiag) -> Vec<String> {
    let max_id_chars = settings.provider_order_max_id_chars as usize;
    let max_entries = settings.provider_order_max_entries as usize;
    let mut seen: HashSet<String> = HashSet::new();
    let mut out: Vec<String> = Vec::new();
    for id in list {
        if id.chars().count() > max_id_chars {
            diag.dropped_overlong += 1;
            continue;
        }
        if !seen.insert(id.clone()) {
            continue;
        }
        if out.len() >= max_entries {
            diag.dropped_over_cap += 1;
            continue;
        }
        out.push(id);
    }
    out
}

/// The provider order settings as the JSON the shell reads:
/// `{"maxEntries":..,"maxIdChars":..}`.
pub fn config_json(settings: &Settings) -> String {
    serde_json::json!({
        "maxEntries": settings.provider_order_max_entries,
        "maxIdChars": settings.provider_order_max_id_chars,
    })
    .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settings() -> Settings {
        Settings::default()
    }

    fn ids(words: &[&str]) -> Vec<String> {
        words.iter().map(|w| w.to_string()).collect()
    }

    #[test]
    fn decode_reads_a_stored_order() {
        let (order, diag) = decode_order(Some("[\"b\",\"a\",\"c\"]"), &settings());
        assert_eq!(order, ids(&["b", "a", "c"]));
        assert_eq!(diag, OrderDiag::default());
    }

    #[test]
    fn decode_missing_and_malformed_read_empty() {
        let (order, diag) = decode_order(None, &settings());
        assert!(order.is_empty());
        assert!(!diag.malformed);
        for raw in ["not json", "{\"a\":1}", "[1,2]", "\"one\""] {
            let (order, diag) = decode_order(Some(raw), &settings());
            assert!(order.is_empty(), "raw {raw}");
            assert!(diag.malformed, "raw {raw}");
        }
    }

    #[test]
    fn decode_dedups_keeping_first_position() {
        let (order, _) = decode_order(Some("[\"a\",\"b\",\"a\",\"c\",\"b\"]"), &settings());
        assert_eq!(order, ids(&["a", "b", "c"]));
    }

    #[test]
    fn decode_applies_the_named_caps() {
        let mut s = settings();
        s.provider_order_max_entries = 2;
        s.provider_order_max_id_chars = 3;
        let (order, diag) = decode_order(Some("[\"abcd\",\"a\",\"b\",\"c\"]"), &s);
        assert_eq!(order, ids(&["a", "b"]));
        assert_eq!(diag.dropped_overlong, 1);
        assert_eq!(diag.dropped_over_cap, 1);
    }

    #[test]
    fn encode_dedups_and_round_trips() {
        let encoded = encode_order(&ids(&["x", "y", "x"]), &settings());
        assert_eq!(encoded, "[\"x\",\"y\"]");
        let (decoded, _) = decode_order(Some(&encoded), &settings());
        assert_eq!(decoded, ids(&["x", "y"]));
    }

    #[test]
    fn apply_sorts_by_order_with_unlisted_last_in_incoming_order() {
        let out = apply_order(&ids(&["a", "b", "c", "d"]), &ids(&["c", "a"]));
        assert_eq!(out, ids(&["c", "a", "b", "d"]));
    }

    #[test]
    fn apply_dedups_providers_by_id() {
        let out = apply_order(&ids(&["a", "b", "a"]), &ids(&["b", "a"]));
        assert_eq!(out, ids(&["b", "a"]));
    }

    #[test]
    fn apply_with_empty_order_keeps_incoming_order() {
        let out = apply_order(&ids(&["z", "y", "x"]), &[]);
        assert_eq!(out, ids(&["z", "y", "x"]));
    }

    #[test]
    fn move_swaps_with_the_visible_neighbor() {
        let out = move_order(
            &ids(&["a", "b", "c"]),
            &ids(&["a", "b", "c"]),
            &ids(&["a", "b", "c"]),
            "b",
            1,
            &settings(),
        );
        assert_eq!(out, ids(&["a", "c", "b"]));
        let out = move_order(
            &ids(&["a", "b", "c"]),
            &ids(&["a", "b", "c"]),
            &ids(&["a", "b", "c"]),
            "b",
            -1,
            &settings(),
        );
        assert_eq!(out, ids(&["b", "a", "c"]));
    }

    #[test]
    fn move_completes_the_order_from_available() {
        // Nothing stored yet: the first move persists the
        // whole available list in its new order.
        let out = move_order(
            &[],
            &ids(&["a", "b", "c"]),
            &ids(&["a", "b", "c"]),
            "a",
            1,
            &settings(),
        );
        assert_eq!(out, ids(&["b", "a", "c"]));
    }

    #[test]
    fn move_skips_hidden_neighbors() {
        // b is not visible (filtered out): a moving down swaps
        // with c, its next visible neighbor, in the complete
        // order.
        let out = move_order(
            &ids(&["a", "b", "c"]),
            &ids(&["a", "b", "c"]),
            &ids(&["a", "c"]),
            "a",
            1,
            &settings(),
        );
        assert_eq!(out, ids(&["c", "b", "a"]));
    }

    #[test]
    fn move_at_the_edges_and_bad_input_changes_nothing() {
        let all = ids(&["a", "b", "c"]);
        for (id, direction) in [("a", -1), ("c", 1), ("a", 0), ("a", 2), ("gone", 1)] {
            let out = move_order(&all, &all, &all, id, direction, &settings());
            assert_eq!(out, all, "id {id} direction {direction}");
        }
    }

    #[test]
    fn config_json_carries_the_named_settings() {
        let json = config_json(&settings());
        let value: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(value["maxEntries"], 100);
        assert_eq!(value["maxIdChars"], 500);
        let mut s = settings();
        s.provider_order_max_entries = 7;
        let value: serde_json::Value = serde_json::from_str(&config_json(&s)).unwrap();
        assert_eq!(value["maxEntries"], 7);
    }
}
