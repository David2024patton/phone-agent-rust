//! The model-facing block: what a model that cannot
//! see images gets in place of one image.
//!
//! The wording is the original's, word for word
//! (data/ImageText.kt `block`): it names the image by
//! its label, says the text was read on the device
//! because the model cannot see images, and says what
//! is NOT included (layout, pictures, colors), so the
//! model never mistakes the text for the whole picture.

/// The block for one image. Blank text (the read ran
/// and found nothing) gets the no-text wording; any
/// other text is carried verbatim under the header.
pub fn block(label: &str, text: &str) -> String {
    if text.trim().is_empty() {
        format!(
            "[No text was found in the image {label}. The model cannot see images, so its picture is not included.]"
        )
    } else {
        format!(
            "[Text read from the image {label} on the device, because this model cannot see images. Layout, pictures and colors are not included.]\n{text}"
        )
    }
}

/// The label an image is named by in its block: its
/// caption when it has one, else its file name, the
/// original's choice (`ref.caption ?: ref.name`).
pub fn label_for<'a>(caption: Option<&'a str>, name: &'a str) -> &'a str {
    match caption {
        Some(caption) if !caption.trim().is_empty() => caption,
        _ => name,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn block_with_text_matches_the_original_wording() {
        assert_eq!(
            block("door.jpg", "The door code is 4815."),
            "[Text read from the image door.jpg on the device, because this model cannot see images. Layout, pictures and colors are not included.]\nThe door code is 4815."
        );
    }

    #[test]
    fn block_without_text_matches_the_original_wording() {
        assert_eq!(
            block("door.jpg", ""),
            "[No text was found in the image door.jpg. The model cannot see images, so its picture is not included.]"
        );
        assert_eq!(
            block("door.jpg", "  \n "),
            "[No text was found in the image door.jpg. The model cannot see images, so its picture is not included.]"
        );
    }

    #[test]
    fn label_prefers_a_caption_and_falls_back_to_the_name() {
        assert_eq!(
            label_for(Some("Screenshot of Notes"), "shot.png"),
            "Screenshot of Notes"
        );
        assert_eq!(label_for(Some("  "), "shot.png"), "shot.png");
        assert_eq!(label_for(None, "shot.png"), "shot.png");
    }
}
