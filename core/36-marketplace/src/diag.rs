//! Telemetry event names for the marketplace surfaces.
//!
//! The shell emits these through the app telemetry
//! channel (the Beacon collector) at the moments the
//! things happen. A pulse carries the event name and,
//! where a count helps, a count only: never a listing's
//! text, never the search query, never any content.
//! This crate sends nothing itself. Every failure the
//! flow refuses with also names its cause on the diag
//! channel through the same event, with the plain
//! reason in the surface, never in the pulse.

/// The marketplace surface opened.
pub const EVENT_OPENED: &str = "marketplace_opened";
/// A catalog document loaded and its listings shown.
pub const EVENT_CATALOG_LOADED: &str = "marketplace_catalog_loaded";
/// A listing was installed into the skill store.
pub const EVENT_INSTALLED: &str = "marketplace_installed";
/// An installed listing was removed from the store.
pub const EVENT_REMOVED: &str = "marketplace_removed";
/// A catalog load, fetch, or install was refused; the
/// surface states the reason in plain words.
pub const EVENT_FAILED: &str = "marketplace_failed";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn event_names_are_stable_and_distinct() {
        let names = [
            EVENT_OPENED,
            EVENT_CATALOG_LOADED,
            EVENT_INSTALLED,
            EVENT_REMOVED,
            EVENT_FAILED,
        ];
        for (i, a) in names.iter().enumerate() {
            assert!(a.starts_with("marketplace_"));
            for b in names.iter().skip(i + 1) {
                assert_ne!(a, b);
            }
        }
    }
}
