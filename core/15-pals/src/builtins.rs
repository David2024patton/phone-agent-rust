//! The built-in Pals: shipped as data, not code.
//!
//! The list lives in `assets/pals.json` next to this crate and
//! is compiled in with `include_str!`, the same pattern the
//! cloud brain catalog uses for its bundled snapshot. Editing a
//! built-in Pal is editing that data file; no code changes.
//! Built-ins are parsed and validated on every read: a bad entry
//! in the data file is dropped with a plain words reason for the
//! diag channel, never a panic. The built-in data test keeps a
//! bad file from shipping.

use std::collections::HashSet;

use serde_json::Value;

use crate::pal::{keep_valid, Pal};

/// The built-in Pals data, exactly as shipped.
const BUILTINS_JSON: &str = include_str!("../assets/pals.json");

/// The Orchestrator's built-in id. The Orchestrator is
/// the one Pro with a wired-in crew rule (0.36.138): in
/// a crew conversation it may speak without being
/// @mentioned, and it answers or routes when David
/// posts with no @mention. The crew mention policy
/// (pa-crews) takes this id as a parameter; naming it
/// once here keeps the id from being spelled in two
/// crates.
pub const ORCHESTRATOR_ID: &str = "orchestrator";

/// The built-in Pals, validated, plus one plain words reason
/// per dropped entry (empty on a clean data file).
pub fn builtins() -> (Vec<Pal>, Vec<String>) {
    let parsed: Value = match serde_json::from_str(BUILTINS_JSON) {
        Ok(v) => v,
        Err(e) => {
            return (
                Vec::new(),
                vec![format!(
                    "pals: the built-in Pal data did not parse ({e}), so no built-in Pals are offered"
                )],
            );
        }
    };
    let Some(entries) = parsed.as_array() else {
        return (
            Vec::new(),
            vec![
                "pals: the built-in Pal data was not a list, so no built-in Pals are offered"
                    .to_owned(),
            ],
        );
    };
    keep_valid(entries, &mut HashSet::new())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builtin_data_is_clean_and_complete() {
        let (pals, reasons) = builtins();
        assert!(reasons.is_empty(), "built-in rejections: {reasons:?}");
        let ids: Vec<&str> = pals.iter().map(|p| p.id.as_str()).collect();
        assert_eq!(ids, vec!["aide", "coder", "researcher", "orchestrator"]);
    }

    #[test]
    fn builtin_facts_match_the_phase4_spec() {
        let (pals, _) = builtins();
        let by_id = |id: &str| pals.iter().find(|p| p.id == id).expect("built-in exists");
        // All four ship on the global default brain (empty
        // provider and model) with tool set "none".
        for p in &pals {
            assert!(p.provider_id.is_empty(), "{}", p.id);
            assert!(p.model_id.is_empty(), "{}", p.id);
            assert_eq!(p.tool_set, "none", "{}", p.id);
            assert!(!p.system_prompt.is_empty(), "{}", p.id);
        }
        assert_eq!(by_id("aide").name, "Aide");
        assert_eq!(by_id("aide").strictness, 1);
        assert_eq!(by_id("coder").name, "Coder");
        assert_eq!(by_id("coder").strictness, 1);
        assert_eq!(by_id("researcher").name, "Researcher");
        assert_eq!(by_id("researcher").strictness, 0);
        // The Orchestrator (0.36.138): David's crew host.
        // Same built-in shape as Aide and Coder, with a
        // persona and description written for the job.
        let orch = by_id(ORCHESTRATOR_ID);
        assert_eq!(orch.name, "Orchestrator");
        assert_eq!(orch.strictness, 1);
        assert!(!orch.persona.is_empty());
        assert!(!orch.description.is_empty());
    }
}
