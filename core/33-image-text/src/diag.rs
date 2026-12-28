//! Diagnostics and telemetry names for image text,
//! from birth.
//!
//! Every outcome carries plain diag lines for the shell
//! to write to the diag log, and the shell emits the
//! Beacon pulse events named here (our own collector at
//! pulse.itak.live/pulse) when a read runs. Event names
//! and counts only: recognized text, an image's content,
//! and a file path never ride a diag line or a pulse
//! from this module, by design.

/// Pulse event when an image's text is read on device.
pub const EVENT_READ: &str = "image_text.read";
/// Pulse event when a cached text answers instead of a
/// fresh read.
pub const EVENT_CACHE_HIT: &str = "image_text.cache_hit";
/// Pulse event when an image is substituted into a
/// message as text.
pub const EVENT_SUBSTITUTED: &str = "image_text.substituted";
/// Pulse event when a read or a call is refused.
pub const EVENT_REFUSED: &str = "image_text.refused";

/// The diag line for one finished read. Counts only:
/// how many characters came back, never the text.
pub fn read_note(chars: usize, cached: bool) -> String {
    if cached {
        format!("image text: cached text used, {chars} chars")
    } else {
        format!("image text: image read on device, {chars} chars")
    }
}

/// The diag line for a substitution pass over one
/// message. Counts only.
pub fn substituted_note(images: usize, with_text: usize) -> String {
    format!("image text: {images} images substituted, {with_text} with text read")
}

/// The diag line for a refusal, with the plain reason
/// class and no values.
pub fn refused_note(reason: &str) -> String {
    format!("image text: refused, {reason}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notes_carry_counts_and_names_only() {
        assert_eq!(
            read_note(42, false),
            "image text: image read on device, 42 chars"
        );
        assert_eq!(read_note(7, true), "image text: cached text used, 7 chars");
        assert_eq!(
            substituted_note(3, 2),
            "image text: 3 images substituted, 2 with text read"
        );
        assert_eq!(
            refused_note("the switch is off"),
            "image text: refused, the switch is off"
        );
        assert_eq!(EVENT_READ, "image_text.read");
    }
}
