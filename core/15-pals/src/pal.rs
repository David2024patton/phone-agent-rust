//! One Pal: the record shape, its JSON form, and validation.
//!
//! A Pal is a brain choice (`provider_id` + `model_id`, the same
//! identity the per-chat override uses; both empty means the
//! global default brain), a system prompt, a tool set name, and
//! an approval strictness rung. The JSON field names are the
//! wire contract with the shell: `id`, `name`, `providerId`,
//! `modelId`, `systemPrompt`, `toolSet`, `strictness`.
//!
//! Validation never panics. A bad Pal is rejected with a plain
//! words reason the caller logs through the diag channel: an
//! empty name, a strictness outside 0..3, or a duplicate id.

use std::collections::HashSet;

use serde_json::{json, Value};

use crate::strictness::{effective_strictness, valid_rung};

/// One Pal preset.
#[derive(Debug, Clone, PartialEq)]
pub struct Pal {
    /// Stable id, unique across built-in and user Pals.
    pub id: String,
    /// Display name. Never empty on a valid Pal.
    pub name: String,
    /// Provider half of the brain identity; empty with an empty
    /// `model_id` means the global default brain.
    pub provider_id: String,
    /// Model half of the brain identity.
    pub model_id: String,
    /// The system prompt this Pal runs chats with.
    pub system_prompt: String,
    /// Tool set name. Stored data only until Phase 6; every Pal
    /// carries "none" in this phase.
    pub tool_set: String,
    /// Approval strictness rung on the ladder scale, 0..3.
    pub strictness: i64,
}

impl Pal {
    /// Parse one Pal from its JSON object. Missing string fields
    /// read as empty and a missing strictness as 0; the shape is
    /// lenient here and `validate` is the gate that rejects.
    /// `None` only when the value is not a JSON object at all.
    pub fn from_json(value: &Value) -> Option<Pal> {
        let obj = value.as_object()?;
        let text = |key: &str| {
            obj.get(key)
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_owned()
        };
        Some(Pal {
            id: text("id"),
            name: text("name"),
            provider_id: text("providerId"),
            model_id: text("modelId"),
            system_prompt: text("systemPrompt"),
            tool_set: text("toolSet"),
            strictness: obj.get("strictness").and_then(Value::as_i64).unwrap_or(0),
        })
    }

    /// This Pal as a JSON object in the wire shape. When
    /// `ladder` is given, the object also carries
    /// `effectiveStrictness`, the rung in force for this Pal
    /// under that ladder (see `crate::strictness`).
    pub fn to_json(&self, ladder: Option<i64>) -> Value {
        let mut obj = json!({
            "id": self.id,
            "name": self.name,
            "providerId": self.provider_id,
            "modelId": self.model_id,
            "systemPrompt": self.system_prompt,
            "toolSet": self.tool_set,
            "strictness": self.strictness,
        });
        if let Some(ladder) = ladder {
            obj["effectiveStrictness"] = json!(effective_strictness(ladder, self.strictness));
        }
        obj
    }

    /// The plain words rejection reason for this Pal, or `None`
    /// when it is valid. `seen_ids` holds the ids already taken
    /// (built-ins first, then earlier user Pals); a Pal whose id
    /// is already there is a duplicate and is rejected.
    pub fn validate(&self, seen_ids: &HashSet<String>) -> Option<String> {
        if self.id.is_empty() {
            return Some(format!(
                "pals: a Pal named {:?} has no id, so it was rejected",
                self.name
            ));
        }
        if seen_ids.contains(&self.id) {
            return Some(format!(
                "pals: two Pals share the id {:?}, so the later one was rejected",
                self.id
            ));
        }
        if self.name.trim().is_empty() {
            return Some(format!(
                "pals: the Pal with id {:?} has an empty name, so it was rejected",
                self.id
            ));
        }
        if !valid_rung(self.strictness) {
            return Some(format!(
                "pals: the Pal {:?} has strictness {}, which is not a rung on the ladder (0 to 3), so it was rejected",
                self.name, self.strictness
            ));
        }
        None
    }
}

/// Keep the valid Pals from `values`, in order, and collect one
/// plain words rejection reason per dropped Pal. `seen_ids`
/// starts with the ids already taken and gains each kept Pal's
/// id, so duplicates inside the list are caught too.
pub fn keep_valid(values: &[Value], seen_ids: &mut HashSet<String>) -> (Vec<Pal>, Vec<String>) {
    let mut kept = Vec::new();
    let mut reasons = Vec::new();
    for value in values {
        match Pal::from_json(value) {
            Some(pal) => match pal.validate(seen_ids) {
                Some(reason) => reasons.push(reason),
                None => {
                    seen_ids.insert(pal.id.clone());
                    kept.push(pal);
                }
            },
            None => reasons
                .push("pals: one stored Pal was not a JSON object, so it was rejected".to_owned()),
        }
    }
    (kept, reasons)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pal(id: &str, name: &str, strictness: i64) -> Pal {
        Pal {
            id: id.to_owned(),
            name: name.to_owned(),
            provider_id: String::new(),
            model_id: String::new(),
            system_prompt: String::new(),
            tool_set: "none".to_owned(),
            strictness,
        }
    }

    #[test]
    fn json_round_trip_keeps_every_field() {
        let mut p = pal("mine", "Mine", 2);
        p.provider_id = "local".to_owned();
        p.model_id = "model.gguf".to_owned();
        p.system_prompt = "Be brief.".to_owned();
        let parsed = Pal::from_json(&p.to_json(None)).expect("object parses");
        assert_eq!(parsed, p);
    }

    #[test]
    fn to_json_carries_effective_strictness_when_ladder_given() {
        let p = pal("mine", "Mine", 2);
        let obj = p.to_json(Some(0));
        assert_eq!(obj["effectiveStrictness"], json!(2));
        let bare = p.to_json(None);
        assert!(bare.get("effectiveStrictness").is_none());
    }

    #[test]
    fn empty_name_is_rejected_in_plain_words() {
        let p = pal("mine", "  ", 1);
        let reason = p.validate(&HashSet::new()).expect("empty name must reject");
        assert!(reason.contains("empty name"), "{reason}");
    }

    #[test]
    fn strictness_off_the_ladder_is_rejected() {
        for bad in [-1, 4, 99] {
            let p = pal("mine", "Mine", bad);
            assert!(p.validate(&HashSet::new()).is_some(), "rung {bad}");
        }
        for good in 0..=3 {
            let p = pal("mine", "Mine", good);
            assert!(p.validate(&HashSet::new()).is_none(), "rung {good}");
        }
    }

    #[test]
    fn duplicate_id_is_rejected() {
        let values = vec![
            pal("same", "First", 1).to_json(None),
            pal("same", "Second", 1).to_json(None),
            pal("other", "Other", 1).to_json(None),
        ];
        let (kept, reasons) = keep_valid(&values, &mut HashSet::new());
        assert_eq!(kept.len(), 2);
        assert_eq!(kept[0].name, "First");
        assert_eq!(reasons.len(), 1);
        assert!(reasons[0].contains("share the id"), "{}", reasons[0]);
    }

    #[test]
    fn non_object_entry_is_rejected_not_panicked() {
        let values = vec![json!("junk"), json!(7)];
        let (kept, reasons) = keep_valid(&values, &mut HashSet::new());
        assert!(kept.is_empty());
        assert_eq!(reasons.len(), 2);
    }
}
