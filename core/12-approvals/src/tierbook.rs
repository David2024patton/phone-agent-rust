//! The tier book: the bundled floor, the category table,
//! and David's own overrides, deciding one app's tier.
//!
//! The order of checks is fixed and matters:
//! 1. The bundled floor wins first. It can never be softened.
//! 2. David's override, recorded by him in Settings.
//! 3. A category guess: a finance, authenticator, or crypto
//!    category word, or a package name carrying a category
//!    keyword segment, reads as BlockedCategory.
//! 4. A known-list entry reads as Known.
//! 5. Anything else is Unknown, and unknown asks.

use std::collections::BTreeMap;

use crate::floor::{is_floor, is_known, CATEGORY_KEYWORDS, CATEGORY_WORDS};
use crate::tiers::{AppRef, Tier};

/// Every app's tier source in one book.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TierBook {
    overrides: BTreeMap<String, Tier>,
}

impl TierBook {
    /// An empty book: floor and category tables only.
    pub fn new() -> TierBook {
        TierBook {
            overrides: BTreeMap::new(),
        }
    }

    /// A book carrying the given overrides. Floor packages
    /// in the input are dropped: the floor is not David's to
    /// move, and a stored entry for one would be a lie.
    pub fn from_overrides(overrides: BTreeMap<String, Tier>) -> TierBook {
        TierBook {
            overrides: overrides
                .into_iter()
                .filter(|(package, _)| !is_floor(package))
                .collect(),
        }
    }

    /// David's overrides, package to tier, in package order.
    pub fn overrides(&self) -> &BTreeMap<String, Tier> {
        &self.overrides
    }

    /// The tier of one app, per the order at the top of this
    /// file.
    pub fn tier_of(&self, app: &AppRef) -> Tier {
        if is_floor(&app.package) {
            return Tier::BlockedFloor;
        }
        if let Some(tier) = self.overrides.get(&app.package) {
            return *tier;
        }
        if category_guess(app) {
            return Tier::BlockedCategory;
        }
        if is_known(&app.package) {
            return Tier::Known;
        }
        Tier::Unknown
    }

    /// Record David's own tier for a package. A package on
    /// the bundled floor refuses, in plain words: the floor
    /// is absolute and no setting can soften it.
    pub fn set_override(&mut self, package: &str, tier: Tier) -> Result<(), String> {
        if is_floor(package) {
            return Err(format!(
                "{package} is on the blocked floor. Banking, authenticator, and crypto apps on the bundled floor are always blocked, and no setting can soften that. The floor changes only when the app itself updates."
            ));
        }
        self.overrides.insert(package.to_owned(), tier);
        Ok(())
    }

    /// Drop David's override for a package, returning whether
    /// one was there.
    pub fn clear_override(&mut self, package: &str) -> bool {
        self.overrides.remove(package).is_some()
    }
}

/// True when the app looks like finance, authentication, or
/// crypto by category: the host's category word names one,
/// or the package name carries a category keyword segment.
fn category_guess(app: &AppRef) -> bool {
    if let Some(category) = &app.category {
        let word = category.trim().to_lowercase();
        if CATEGORY_WORDS.contains(&word.as_str()) {
            return true;
        }
    }
    let package = app.package.to_lowercase();
    CATEGORY_KEYWORDS
        .iter()
        .any(|keyword| package.contains(keyword))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn floor_wins_over_everything() {
        // Even a stored override smuggled into the map at
        // build time is dropped by from_overrides.
        let mut raw = BTreeMap::new();
        raw.insert("com.venmo".to_owned(), Tier::Known);
        let book = TierBook::from_overrides(raw);
        assert_eq!(book.tier_of(&AppRef::new("com.venmo")), Tier::BlockedFloor);
    }

    #[test]
    fn category_guess_by_word_and_by_package_segment() {
        let book = TierBook::new();
        assert_eq!(
            book.tier_of(&AppRef::with_category("com.example.neatapp", "finance")),
            Tier::BlockedCategory
        );
        assert_eq!(
            book.tier_of(&AppRef::new("com.example.bankapp")),
            Tier::BlockedCategory
        );
        assert_eq!(
            book.tier_of(&AppRef::new("com.example.mywallet")),
            Tier::BlockedCategory
        );
        assert_eq!(
            book.tier_of(&AppRef::with_category("com.example.neatapp", "music")),
            Tier::Unknown
        );
    }

    #[test]
    fn known_list_and_unknown() {
        let book = TierBook::new();
        assert_eq!(book.tier_of(&AppRef::new("com.spotify.music")), Tier::Known);
        assert_eq!(
            book.tier_of(&AppRef::new("com.example.mystery")),
            Tier::Unknown
        );
    }

    #[test]
    fn override_beats_category_and_known() {
        let mut book = TierBook::new();
        book.set_override("com.example.bankapp", Tier::Known)
            .expect("category package accepts an override");
        assert_eq!(
            book.tier_of(&AppRef::new("com.example.bankapp")),
            Tier::Known
        );
        book.set_override("com.spotify.music", Tier::Unknown)
            .expect("known package accepts an override");
        assert_eq!(
            book.tier_of(&AppRef::new("com.spotify.music")),
            Tier::Unknown
        );
        assert!(book.clear_override("com.spotify.music"));
        assert_eq!(book.tier_of(&AppRef::new("com.spotify.music")), Tier::Known);
    }

    #[test]
    fn set_override_refuses_a_floor_package_in_plain_words() {
        let mut book = TierBook::new();
        let err = book
            .set_override("com.chase.sig.android", Tier::Known)
            .expect_err("floor package must refuse");
        assert!(err.contains("blocked floor"), "{err}");
        assert!(err.contains("no setting can soften"), "{err}");
        assert_eq!(
            book.tier_of(&AppRef::new("com.chase.sig.android")),
            Tier::BlockedFloor
        );
    }
}
