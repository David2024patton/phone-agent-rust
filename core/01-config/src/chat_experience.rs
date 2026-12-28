//! Chat experience words: the search depth and image
//! frequency vocabularies, and the two resolutions every
//! consumer shares.
//!
//! Search depth words: "instant", "deep",
//! "deep_research", "max_research". An unknown word
//! resolves to "instant", the depth with no research
//! requirement, so a bad value can never invent a
//! minimum.
//!
//! Image frequency words: "never", "sometimes",
//! "always", plus the per-chat-only word "default",
//! which means the chat inherits the global setting.
//! An unknown per-chat word resolves like "default";
//! an unknown global word resolves to "sometimes", the
//! global default.

use crate::settings::Settings;

/// The per-chat image frequency word that inherits the
/// global setting.
pub const IMAGE_FREQUENCY_DEFAULT: &str = "default";

/// The image frequency word that asks for a picture
/// with every answer.
pub const IMAGE_FREQUENCY_ALWAYS: &str = "always";

/// Normalize a search depth word: one of the four
/// known words, lowercased, or "instant" for anything
/// else (including empty).
pub fn search_depth_word(word: &str) -> &'static str {
    match word.trim().to_ascii_lowercase().as_str() {
        "deep" => "deep",
        "deep_research" => "deep_research",
        "max_research" => "max_research",
        _ => "instant",
    }
}

/// The depth name as the research nudge speaks it:
/// lowercased, underscores as spaces ("deep_research"
/// reads "deep research").
pub fn search_depth_display(word: &str) -> String {
    search_depth_word(word).replace('_', " ")
}

/// The minimum pages a turn at `depth` must read
/// before answering, from the named per-depth
/// settings. Every depth outside the three research
/// depths asks for 0, meaning no requirement.
pub fn research_min_reads(settings: &Settings, depth: &str) -> u64 {
    match search_depth_word(depth) {
        "deep" => settings.research_min_reads_deep,
        "deep_research" => settings.research_min_reads_deep_research,
        "max_research" => settings.research_min_reads_max_research,
        _ => 0,
    }
}

/// Normalize an image frequency word that may appear
/// as a global value: "never" and "always" pass,
/// anything else is "sometimes", the global default.
fn global_image_frequency_word(word: &str) -> &'static str {
    match word.trim().to_ascii_lowercase().as_str() {
        "never" => "never",
        "always" => "always",
        _ => "sometimes",
    }
}

/// Resolve a chat's effective image frequency: the
/// per-chat pick wins unless it is "default" or
/// unknown, in which case the global setting decides.
/// Mirrors the original's
/// `ChatExperience.effectiveImageFrequency(perChat,
/// global)`.
pub fn effective_image_frequency(per_chat: &str, global: &str) -> &'static str {
    match per_chat.trim().to_ascii_lowercase().as_str() {
        "never" => "never",
        "sometimes" => "sometimes",
        "always" => "always",
        _ => global_image_frequency_word(global),
    }
}

/// True when the effective image frequency asks for a
/// picture with every answer.
pub fn always_images(per_chat: &str, global: &str) -> bool {
    effective_image_frequency(per_chat, global) == IMAGE_FREQUENCY_ALWAYS
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn depth_words_normalize_and_unknown_is_instant() {
        assert_eq!(search_depth_word("deep"), "deep");
        assert_eq!(search_depth_word("DEEP_RESEARCH"), "deep_research");
        assert_eq!(search_depth_word(" max_research "), "max_research");
        assert_eq!(search_depth_word("instant"), "instant");
        assert_eq!(search_depth_word(""), "instant");
        assert_eq!(search_depth_word("turbo"), "instant");
    }

    #[test]
    fn depth_display_replaces_underscores_with_spaces() {
        assert_eq!(search_depth_display("deep_research"), "deep research");
        assert_eq!(search_depth_display("max_research"), "max research");
        assert_eq!(search_depth_display("deep"), "deep");
    }

    #[test]
    fn minimums_come_from_the_named_settings() {
        let s = Settings::default();
        assert_eq!(research_min_reads(&s, "deep"), 2);
        assert_eq!(research_min_reads(&s, "deep_research"), 5);
        assert_eq!(research_min_reads(&s, "max_research"), 8);
        assert_eq!(research_min_reads(&s, "instant"), 0);
        assert_eq!(research_min_reads(&s, "nonsense"), 0);
        let mut custom = Settings::default();
        custom.research_min_reads_deep = 3;
        assert_eq!(research_min_reads(&custom, "deep"), 3);
    }

    #[test]
    fn per_chat_default_inherits_the_global_word() {
        assert_eq!(effective_image_frequency("default", "always"), "always");
        assert_eq!(effective_image_frequency("", "never"), "never");
        assert_eq!(
            effective_image_frequency("default", "sometimes"),
            "sometimes"
        );
    }

    #[test]
    fn per_chat_pick_wins_over_the_global_word() {
        assert_eq!(effective_image_frequency("always", "never"), "always");
        assert_eq!(effective_image_frequency("never", "always"), "never");
        assert_eq!(
            effective_image_frequency("sometimes", "always"),
            "sometimes"
        );
    }

    #[test]
    fn unknown_words_fall_back_safely() {
        // An unknown per-chat word inherits, like "default".
        assert_eq!(effective_image_frequency("loud", "always"), "always");
        // An unknown global word is the global default.
        assert_eq!(effective_image_frequency("default", "loud"), "sometimes");
        assert!(always_images("default", "always"));
        assert!(!always_images("default", "sometimes"));
        assert!(always_images("always", "never"));
    }
}
