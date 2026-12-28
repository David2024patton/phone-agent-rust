//! Telemetry and diagnostic names for the bundled
//! skills bundle (KG36, 0.36.94).
//!
//! The shell emits these through the app telemetry
//! channel (the Beacon collector, at
//! https://pulse.itak.live/pulse) at the moments the
//! things happen. A pulse carries the event name and,
//! where a count helps, a count only: never a skill's
//! text, never a skill's name, never any content. This
//! crate sends nothing itself. A bundled skill that
//! fails to parse lands in the catalog refusals with
//! its plain reason on the diagnostic channel, and the
//! shell reports that through EVENT_BUNDLE_REFUSED
//! with the refusal count only.

/// The Playbooks surface opened and showed the catalog.
pub const EVENT_CATALOG_SHOWN: &str = "skills_catalog_shown";
/// The bundled catalog loaded with every bundled skill
/// parsed: the count rides along, names and text never do.
pub const EVENT_BUNDLE_LOADED: &str = "skills_bundle_loaded";
/// One or more bundled skills were refused at load; the
/// count rides along, the reasons stay on the diag
/// channel and in the catalog, never in the pulse.
pub const EVENT_BUNDLE_REFUSED: &str = "skills_bundle_refused";
/// The owner loaded one bundled skill into a run through
/// the normal path (a slash name or the picker).
pub const EVENT_SKILL_LOADED: &str = "skills_skill_loaded";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn event_names_are_stable_and_distinct() {
        let names = [
            EVENT_CATALOG_SHOWN,
            EVENT_BUNDLE_LOADED,
            EVENT_BUNDLE_REFUSED,
            EVENT_SKILL_LOADED,
        ];
        for (i, a) in names.iter().enumerate() {
            assert!(a.starts_with("skills_"));
            for b in names.iter().skip(i + 1) {
                assert_ne!(a, b);
            }
        }
    }
}
