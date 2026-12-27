//! The substitution: a message carrying images, on
//! its way to a model that cannot see images, comes
//! out carrying each image's on-device text instead.
//!
//! The rules are the original's (ContextHygiene
//! `stripImages` plus AgentEngine's call sites):
//!
//! - When the model CAN see images, or the Read text
//!   in images switch is off, the message is left
//!   exactly alone: no read runs, nothing is rewritten.
//! - Otherwise every image is replaced: an image whose
//!   text was read becomes its block; an image with no
//!   read at all (the read failed, or no reader was
//!   available) collapses into the one omitted note
//!   naming every such image.
//! - The replacement rides after the message's own
//!   text, separated by a blank line; a message with no
//!   text of its own becomes the replacement alone.

use crate::block::block;
use crate::config::OMITTED_NOTE;

/// One image riding a message, as the substitution
/// needs it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MessageImage {
    /// The label the block names: caption when there is
    /// one, else the file name (see `crate::block`).
    pub label: String,
    /// The text read from this image on the device, or
    /// None when no read produced text for it (the read
    /// failed or was never run). A Some with blank text
    /// means the read ran and found no text, which is a
    /// different answer from None.
    pub read: Option<String>,
}

/// Whether a message's images should be substituted
/// for the model it is headed to: only when the model
/// cannot see images AND the switch is on.
pub fn should_substitute(model_sees_images: bool, enabled: bool) -> bool {
    !model_sees_images && enabled
}

/// The replacement text for a message's images, or
/// None when the message carries no images at all.
/// Read images become blocks in message order; unread
/// images are named together in the one omitted note,
/// which follows the blocks.
pub fn replacement_for(images: &[MessageImage]) -> Option<String> {
    if images.is_empty() {
        return None;
    }
    let mut parts: Vec<String> = Vec::new();
    let mut unread: Vec<&str> = Vec::new();
    for image in images {
        match &image.read {
            Some(text) => parts.push(block(&image.label, text)),
            None => unread.push(&image.label),
        }
    }
    if !unread.is_empty() {
        parts.push(format!("{OMITTED_NOTE} ({})", unread.join(", ")));
    }
    Some(parts.join("\n\n"))
}

/// Rewrite one message's text with its images
/// substituted. A message with no images, or one the
/// caller should not substitute (see
/// `should_substitute`), comes back unchanged.
pub fn substitute_text(text: &str, images: &[MessageImage]) -> String {
    let Some(replacement) = replacement_for(images) else {
        return text.to_owned();
    };
    if text.trim().is_empty() {
        replacement
    } else {
        format!("{text}\n\n{replacement}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn image(label: &str, read: Option<&str>) -> MessageImage {
        MessageImage {
            label: label.to_owned(),
            read: read.map(|t| t.to_owned()),
        }
    }

    #[test]
    fn substitution_only_for_blind_models_with_the_switch_on() {
        assert!(should_substitute(false, true));
        assert!(!should_substitute(true, true));
        assert!(!should_substitute(false, false));
        assert!(!should_substitute(true, false));
    }

    #[test]
    fn a_read_image_becomes_its_block_after_the_text() {
        let out = substitute_text(
            "What does this say?",
            &[image("door.jpg", Some("The door code is 4815."))],
        );
        assert_eq!(
            out,
            "What does this say?\n\n[Text read from the image door.jpg on the device, because this model cannot see images. Layout, pictures and colors are not included.]\nThe door code is 4815."
        );
    }

    #[test]
    fn an_unread_image_collapses_into_the_omitted_note() {
        let out = substitute_text("", &[image("a.jpg", None), image("b.jpg", None)]);
        assert_eq!(
            out,
            "[Attached image omitted: active model does not support image input] (a.jpg, b.jpg)"
        );
    }

    #[test]
    fn mixed_images_keep_order_and_group_the_unread() {
        let out = substitute_text(
            "Look",
            &[
                image("a.jpg", Some("")),
                image("b.jpg", None),
                image("c.jpg", Some("Sign says stop.")),
            ],
        );
        assert!(out.starts_with("Look\n\n[No text was found in the image a.jpg."));
        assert!(out.contains("[Text read from the image c.jpg"));
        assert!(out.ends_with("(b.jpg)"));
    }

    #[test]
    fn no_images_leaves_the_text_alone() {
        assert_eq!(substitute_text("plain", &[]), "plain");
        assert_eq!(replacement_for(&[]), None);
    }
}
