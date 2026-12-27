//! Plain values the shell passes in for image text.
//!
//! This crate is transport free and config free: it
//! never reads 01-config itself. The shell reads the
//! named settings there (`image_text_enabled`,
//! `image_text_max_edge`, `image_text_cache_dir_name`)
//! and hands this struct in, so the defaults here mirror
//! the 01-config defaults for the same values, which in
//! turn mirror the original's: the switch ships ON
//! (SettingsRepository `readImageText = true`) and the
//! decode edge cap is 2400 (ImageText.MAX_EDGE).

/// The settings the image text paths run under.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct ImageTextConfig {
    /// Master switch: the original's Read text in
    /// images setting. Off means no image is ever read
    /// and no substitution happens.
    pub enabled: bool,
    /// Cap on the long edge of a decoded image, in
    /// pixels. The original downscales on decode so
    /// small print stays readable while the read stays
    /// quick; the shell's decoder honors this value,
    /// this crate carries it so one struct names it.
    pub max_edge: u32,
    /// Name of the folder beside the images that holds
    /// the read-once text cache: one `<name>.txt` per
    /// image, the original's layout.
    pub cache_dir_name: String,
}

impl Default for ImageTextConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            max_edge: 2400,
            cache_dir_name: "text".to_owned(),
        }
    }
}

/// The plain note that replaces an image when no text
/// could be read for it at all (recognition failed or
/// the image is gone). The original's ContextHygiene
/// default note, kept word for word.
pub const OMITTED_NOTE: &str =
    "[Attached image omitted: active model does not support image input]";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_mirror_the_original_and_the_settings() {
        let config = ImageTextConfig::default();
        assert!(config.enabled);
        assert_eq!(config.max_edge, 2400);
        assert_eq!(config.cache_dir_name, "text");
    }
}
