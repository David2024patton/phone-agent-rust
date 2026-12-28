//! One creation proposal: a finished draft Pal record, the
//! research basis under it, who proposed it, and the crew
//! that wanted it (recorded only; creation seats nobody).

use serde_json::{json, Value};

use pa_pals::Pal;

use crate::basis::ResearchBasis;

/// A Pro creation proposal, from either door in addendum
/// two: David's own word, or a Pro proposing a specialist.
#[derive(Debug, Clone)]
pub struct Proposal {
    /// The draft Pro. A new record with a fresh id; creation
    /// never edits or overwrites an existing Pro.
    pub pal: Pal,
    /// The research basis, shown in the proposal (ask mode)
    /// or in the creation note (auto mode and David's door).
    pub basis: ResearchBasis,
    /// The proposing Pro's id, or empty when David proposed
    /// it by his own word.
    pub creator_id: String,
    /// True when David said to make this Pro. His word is
    /// approval enough in either pro_creation_mode.
    pub david_word: bool,
    /// The crew that wanted the new Pro, named on the
    /// proposal only. Seating follows the crew rules and
    /// never happens here.
    pub wanted_crew: String,
}

impl Proposal {
    /// The JSON the shell renders: the draft Pal (the
    /// prefilled editor draft in ask mode), the basis note
    /// and its researched marking, the creator, the wanted
    /// crew, and the strictness the new Pro starts at.
    pub fn to_json(&self) -> Value {
        json!({
            "pal": self.pal.to_json(None),
            "basis": self.basis.note,
            "researched": self.basis.researched,
            "creatorId": self.creator_id,
            "davidWord": self.david_word,
            "wantedCrew": self.wanted_crew,
            "strictness": self.pal.strictness,
        })
    }

    /// Read one proposal back from the JSON shape above.
    /// `None` only when the Pal half cannot be read at all;
    /// the gates in `create` are what refuse a bad draft.
    pub fn from_json(value: &Value) -> Option<Proposal> {
        let pal = Pal::from_json(value.get("pal")?)?;
        let basis_note = value
            .get("basis")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_owned();
        let researched = value
            .get("researched")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        Some(Proposal {
            pal,
            basis: ResearchBasis {
                researched,
                note: basis_note,
            },
            creator_id: value
                .get("creatorId")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_owned(),
            david_word: value
                .get("davidWord")
                .and_then(Value::as_bool)
                .unwrap_or(false),
            wanted_crew: value
                .get("wantedCrew")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_owned(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::basis::ResearchBasis;

    #[test]
    fn proposal_json_round_trips() {
        let mut pal = Pal::default();
        pal.id = "u-test".to_owned();
        pal.name = "Rust Reviewer".to_owned();
        pal.examples = "Example: a review that catches a borrow error.".to_owned();
        pal.strictness = 2;
        let proposal = Proposal {
            pal,
            basis: ResearchBasis {
                researched: true,
                note: "Researched: ownership first.".to_owned(),
            },
            creator_id: "coder".to_owned(),
            david_word: false,
            wanted_crew: "Backend crew".to_owned(),
        };
        let back = Proposal::from_json(&proposal.to_json()).expect("round trip");
        assert_eq!(back.pal.name, "Rust Reviewer");
        assert_eq!(back.pal.strictness, 2);
        assert!(back.basis.researched);
        assert_eq!(back.wanted_crew, "Backend crew");
    }
}
