//! The bundled data tables for app tiers: the BLOCKED floor,
//! the category keyword segments, and the known list.
//!
//! The floor is a data file in the crate on purpose: it
//! rides app updates, so a newly found banking, authenticator,
//! or crypto package ships with the next build. Nothing here
//! can be softened by a setting. A package lands on the floor
//! only when its name is certain; the category table in
//! `crate::tierbook` is the catch-net for the rest.

/// Banking, authenticator, and crypto packages that are
/// always blocked, at every rung, with no override. Extend
/// only with package names that are certainly real.
pub const FLOOR_PACKAGES: &[&str] = &[
    // Banking and money.
    "com.chase.sig.android",
    "com.bankofamerica.digitalwallet",
    "com.wf.wellsfargomobile",
    "com.citi.citimobile",
    "com.usaa.mobile.android.usaa",
    "com.konylabs.capitalone",
    "com.fidelity.android",
    "com.vanguard",
    "com.schwab.mobile",
    "com.robinhood.android",
    "com.squareup.cash",
    "com.venmo",
    "com.paypal.android.p2pmobile",
    // Authenticators.
    "com.google.android.apps.authenticator2",
    "com.azure.authenticator",
    "com.authy.authy",
    "com.duosecurity.duomobile",
    // Crypto.
    "com.coinbase.android",
    "com.coinbase.wallet",
    "io.metamask",
    "com.wallet.crypto.trustapp",
    "com.exodus",
    "com.ledger.live",
];

/// Package name segments that mark an app as looking like
/// finance, authentication, or crypto by category. A match
/// is a guess (tier BlockedCategory), never the floor.
pub const CATEGORY_KEYWORDS: &[&str] = &["bank", "authenticator", "crypto", "wallet", "securid"];

/// The category words a host may report for an app that map
/// to the same category guess.
pub const CATEGORY_WORDS: &[&str] = &["finance", "authenticator", "crypto"];

/// Apps the crate knows by name and treats as known when no
/// floor entry, override, or category guess claims them
/// first. Ordinary apps with package names that are certain.
pub const KNOWN_PACKAGES: &[&str] = &[
    "com.google.android.gm",
    "com.google.android.apps.maps",
    "com.google.android.youtube",
    "com.google.android.apps.photos",
    "com.google.android.calendar",
    "com.google.android.apps.messaging",
    "com.spotify.music",
    "com.android.chrome",
    "org.mozilla.firefox",
    "com.whatsapp",
    "com.microsoft.office.outlook",
    "com.netflix.mediaclient",
];

/// True when the package sits on the bundled floor.
pub fn is_floor(package: &str) -> bool {
    FLOOR_PACKAGES.contains(&package)
}

/// True when the package is on the bundled known list.
pub fn is_known(package: &str) -> bool {
    KNOWN_PACKAGES.contains(&package)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn floor_and_known_lists_do_not_overlap() {
        for package in KNOWN_PACKAGES {
            assert!(!is_floor(package), "{package} is in both lists");
        }
    }

    #[test]
    fn starter_floor_entries_are_present() {
        for package in [
            "com.chase.sig.android",
            "com.google.android.apps.authenticator2",
            "io.metamask",
            "com.venmo",
        ] {
            assert!(is_floor(package), "{package} missing from the floor");
        }
    }
}
