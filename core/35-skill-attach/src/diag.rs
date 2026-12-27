//! Telemetry event names for the attach surfaces.
//!
//! The shell emits these through the app telemetry
//! channel (the Beacon collector) at the moments the
//! things happen. A pulse carries the event name and,
//! where a count helps, a count only: never a skill's
//! text, never the search query, never any chat
//! content. This crate sends nothing itself.

/// The picker sheet opened from chat.
pub const EVENT_PICKER_OPENED: &str = "skill_attach_picker_opened";
/// A skill was picked in the picker sheet and attached
/// to the conversation.
pub const EVENT_PICKER_PICKED: &str = "skill_attach_picked";
/// The slash list appeared over the composer.
pub const EVENT_SLASH_SHOWN: &str = "skill_attach_slash_shown";
/// A skill was picked in the slash list and attached
/// to the conversation.
pub const EVENT_SLASH_PICKED: &str = "skill_attach_slash_picked";
/// The attached skill was cleared from the composer.
pub const EVENT_CLEARED: &str = "skill_attach_cleared";
/// A send carried an attached skill through the one
/// load path (the composed "/name" text).
pub const EVENT_SENT: &str = "skill_attach_sent";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn event_names_are_stable_and_distinct() {
        let names = [
            EVENT_PICKER_OPENED,
            EVENT_PICKER_PICKED,
            EVENT_SLASH_SHOWN,
            EVENT_SLASH_PICKED,
            EVENT_CLEARED,
            EVENT_SENT,
        ];
        for (i, a) in names.iter().enumerate() {
            assert!(a.starts_with("skill_attach_"));
            for b in names.iter().skip(i + 1) {
                assert_ne!(a, b);
            }
        }
    }
}
