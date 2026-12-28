//! Masking: deciding whether an app's screen may be
//! read at all.
//!
//! The verdict comes from the approvals tier book
//! (core/12-approvals). An app on the BLOCKED floor, or
//! one that only looks like banking, authentication, or
//! crypto by category, is masked: its screen is never
//! summarized and never captured. The words used for a
//! masked app name only the kind of app, never the
//! package, so nothing about the app leaks into a
//! summary or a refusal.

use pa_approvals::{AppRef, Tier, TierBook};

/// Whether one app's screen may be read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mask {
    /// The screen may be read.
    Visible,
    /// The screen is never read. The tier says which
    /// blocked kind claimed it.
    Masked(Tier),
}

/// The mask verdict for one package.
pub fn verdict(book: &TierBook, package: &str) -> Mask {
    match book.tier_of(&AppRef::new(package)) {
        tier @ (Tier::BlockedFloor | Tier::BlockedCategory) => Mask::Masked(tier),
        _ => Mask::Visible,
    }
}

/// True when one package's screen is never read. This
/// is the plain yes or no the shell's JNI export asks
/// for.
pub fn is_masked(book: &TierBook, package: &str) -> bool {
    matches!(verdict(book, package), Mask::Masked(_))
}

/// The plain words for a masked tier: a noun phrase
/// naming only the kind of app, never the package.
/// Only the two blocked tiers have words; any other
/// tier gets the generic phrase and should never be
/// asked for in practice.
pub fn masked_words(tier: Tier) -> &'static str {
    match tier {
        Tier::BlockedFloor => "a banking, authenticator, or crypto app",
        Tier::BlockedCategory => "an app that looks like banking, authentication, or crypto",
        Tier::Known | Tier::Unknown => "a blocked app",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn floor_and_category_packages_are_masked() {
        let book = TierBook::new();
        assert_eq!(
            verdict(&book, "com.venmo"),
            Mask::Masked(Tier::BlockedFloor)
        );
        assert_eq!(
            verdict(&book, "com.example.bankapp"),
            Mask::Masked(Tier::BlockedCategory)
        );
        assert!(is_masked(&book, "com.venmo"));
        assert!(is_masked(&book, "com.example.bankapp"));
    }

    #[test]
    fn known_and_unknown_packages_are_visible() {
        let book = TierBook::new();
        assert_eq!(verdict(&book, "com.spotify.music"), Mask::Visible);
        assert_eq!(verdict(&book, "com.example.mystery"), Mask::Visible);
        assert!(!is_masked(&book, "com.spotify.music"));
        assert!(!is_masked(&book, "com.example.mystery"));
    }

    #[test]
    fn masked_words_name_the_kind_never_the_package() {
        let floor = masked_words(Tier::BlockedFloor);
        assert_eq!(floor, "a banking, authenticator, or crypto app");
        let category = masked_words(Tier::BlockedCategory);
        assert_eq!(
            category,
            "an app that looks like banking, authentication, or crypto"
        );
        for words in [floor, category] {
            assert!(!words.contains("com."), "{words}");
            assert!(!words.contains("venmo"), "{words}");
        }
    }
}
