//! Telemetry event names for the snippets store and
//! its slash invocation.
//!
//! The shell emits these through the app telemetry
//! channel (the Beacon collector) at the moments the
//! things happen. A pulse carries the event name and,
//! where a count helps, a count only: never a
//! snippet's name or body, never any chat content.
//! A snippet is the user's own words, so its text
//! stays off both the diag and telemetry channels.
//! This crate sends nothing itself.

/// The snippets management surface opened.
pub const EVENT_LIST_OPENED: &str = "snippets_list_opened";
/// A snippet was created in the store.
pub const EVENT_CREATED: &str = "snippets_created";
/// A snippet was edited in the store.
pub const EVENT_EDITED: &str = "snippets_edited";
/// A snippet was deleted from the store.
pub const EVENT_DELETED: &str = "snippets_deleted";
/// A save was refused by validation (name, body, or a
/// duplicate name). The refusal reason stays on the
/// surface, never on the pulse.
pub const EVENT_REFUSED: &str = "snippets_refused";
/// A composer send expanded a snippet into the
/// message through the normal send path.
pub const EVENT_EXPANDED: &str = "snippets_expanded";
/// The snippets slash list appeared over the composer.
pub const EVENT_SLASH_SHOWN: &str = "snippets_slash_shown";
/// A snippet was picked in the slash list and its
/// slash word was placed in the composer.
pub const EVENT_SLASH_PICKED: &str = "snippets_slash_picked";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn event_names_are_stable_and_distinct() {
        let names = [
            EVENT_LIST_OPENED,
            EVENT_CREATED,
            EVENT_EDITED,
            EVENT_DELETED,
            EVENT_REFUSED,
            EVENT_EXPANDED,
            EVENT_SLASH_SHOWN,
            EVENT_SLASH_PICKED,
        ];
        for (i, a) in names.iter().enumerate() {
            assert!(a.starts_with("snippets_"));
            for b in names.iter().skip(i + 1) {
                assert_ne!(a, b);
            }
        }
    }
}
