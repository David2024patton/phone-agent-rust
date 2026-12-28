//! Persistence for David's tier overrides: one JSON file
//! the caller roots under the app files dir.
//!
//! ```json
//! {"overrides": {"com.example.app": "known"}}
//! ```
//!
//! Only David's overrides are persisted. The floor and the
//! category table always come from crate data, so an update
//! to them rides the next app build. A stored override that
//! names a floor package is dropped with a note: the floor
//! is not David's to move.

use std::path::Path;

use serde_json::{json, Map, Value};

use crate::floor::{is_floor, FLOOR_PACKAGES};
use crate::store_io::{parse_object, read_text, write_atomic};
use crate::tierbook::TierBook;
use crate::tiers::Tier;

const TAG: &str = "tier overrides";

/// A loaded tier book plus the plain words reasons collected
/// while loading. The caller logs every reason through the
/// diag channel.
pub struct LoadedBook {
    /// The tier book, floor and tables plus kept overrides.
    pub book: TierBook,
    /// Plain words reasons to log; empty on a clean load.
    pub notes: Vec<String>,
}

/// Load the tier overrides at `path`. Never panics; every
/// failure reads as no overrides plus a note saying why.
pub fn load(path: &Path) -> LoadedBook {
    let mut notes = Vec::new();
    let Some(text) = read_text(path, TAG, &mut notes) else {
        return LoadedBook {
            book: TierBook::new(),
            notes,
        };
    };
    let Some(parsed) = parse_object(&text, TAG, &mut notes) else {
        return LoadedBook {
            book: TierBook::new(),
            notes,
        };
    };
    let mut raw: std::collections::BTreeMap<String, Tier> = Default::default();
    if let Some(object) = parsed.get("overrides").and_then(Value::as_object) {
        for (package, word) in object {
            let Some(word) = word.as_str() else {
                notes.push(format!(
                    "approvals: the tier override for {package:?} was not a tier word, so it was dropped"
                ));
                continue;
            };
            let Some(tier) = Tier::from_word(word) else {
                notes.push(format!(
                    "approvals: the tier override for {package:?} named an unknown tier {word:?}, so it was dropped"
                ));
                continue;
            };
            if is_floor(package) {
                notes.push(format!(
                    "approvals: the tier override for {package:?} named a blocked floor app, so it was dropped; the floor cannot be softened"
                ));
                continue;
            }
            raw.insert(package.clone(), tier);
        }
    }
    LoadedBook {
        book: TierBook::from_overrides(raw),
        notes,
    }
}

/// The full tier state JSON the settings sheet renders:
/// David's overrides and the bundled floor list.
pub fn state_json(path: &Path) -> (String, Vec<String>) {
    let loaded = load(path);
    let overrides: Map<String, Value> = loaded
        .book
        .overrides()
        .iter()
        .map(|(package, tier)| (package.clone(), json!(tier.as_str())))
        .collect();
    let state = json!({
        "overrides": overrides,
        "floor": FLOOR_PACKAGES,
    });
    (state.to_string(), loaded.notes)
}

/// Persist David's overrides from a tier book. Returns
/// whether the file landed, plus the reasons to log.
pub fn save(path: &Path, book: &TierBook) -> (bool, Vec<String>) {
    let mut notes = Vec::new();
    let overrides: Map<String, Value> = book
        .overrides()
        .iter()
        .map(|(package, tier)| (package.clone(), json!(tier.as_str())))
        .collect();
    let body = json!({ "overrides": overrides }).to_string();
    let ok = write_atomic(path, &body, TAG, &mut notes);
    (ok, notes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store_io::temp_store;
    use crate::tiers::AppRef;

    #[test]
    fn missing_store_reads_as_no_overrides_with_a_note() {
        let path = temp_store("tier-missing", "tiers.json");
        let loaded = load(&path);
        assert!(loaded.book.overrides().is_empty());
        assert_eq!(loaded.notes.len(), 1);
    }

    #[test]
    fn overrides_round_trip_through_save_and_load() {
        let path = temp_store("tier-roundtrip", "tiers.json");
        let mut book = TierBook::new();
        book.set_override("com.example.bankapp", Tier::Known)
            .expect("override");
        book.set_override("com.example.mystery", Tier::BlockedCategory)
            .expect("override");
        let (ok, notes) = save(&path, &book);
        assert!(ok, "save notes: {notes:?}");
        let loaded = load(&path);
        assert_eq!(
            loaded.book.tier_of(&AppRef::new("com.example.bankapp")),
            Tier::Known
        );
        assert_eq!(
            loaded.book.tier_of(&AppRef::new("com.example.mystery")),
            Tier::BlockedCategory
        );
        let (text, _) = state_json(&path);
        let v: Value = serde_json::from_str(&text).expect("state parses");
        assert_eq!(v["overrides"]["com.example.bankapp"], json!("known"));
        assert!(v["floor"]
            .as_array()
            .expect("floor list")
            .iter()
            .any(|p| p == "com.venmo"));
    }

    #[test]
    fn stored_floor_override_is_dropped_with_a_note() {
        let path = temp_store("tier-floor", "tiers.json");
        std::fs::write(
            &path,
            json!({"overrides": {"com.venmo": "known", "com.example.x": "bogus"}}).to_string(),
        )
        .expect("write");
        let loaded = load(&path);
        assert!(loaded.book.overrides().is_empty());
        assert_eq!(loaded.notes.len(), 2, "notes: {:?}", loaded.notes);
        assert_eq!(
            loaded.book.tier_of(&AppRef::new("com.venmo")),
            Tier::BlockedFloor
        );
    }
}
