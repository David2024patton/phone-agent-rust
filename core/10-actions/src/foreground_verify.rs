//! Foreground verification in the action path
//! (0.36.63): after a launch, the real foreground is
//! read back and judged against the target before
//! any success wording is built. This module owns
//! the verdict and its wording; the executors own
//! the acting, and the fallback choice when a
//! launch does not land.
//!
//! Telemetry: callers emit the Beacon event names
//! `launch_app.verify_match` and
//! `launch_app.verify_mismatch` (event names only)
//! through the app-core diag seam.

use pa_approvals::TierBook;
use pa_perception::{mask, Mask};

use crate::host::ActionHost;

/// The verdict of one foreground check.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ForegroundVerdict {
    /// The target package is in front.
    Verified,
    /// A different app is in front; the words name
    /// it (or its masked class) without claiming the
    /// target opened.
    Mismatch { front_words: String },
    /// The foreground could not be read.
    Unavailable { reason: String },
}

/// Read the foreground once and judge it against
/// `package`.
pub fn verify(host: &dyn ActionHost, book: &TierBook, package: &str) -> ForegroundVerdict {
    match host.current_app() {
        Ok(app) if app.package == package => ForegroundVerdict::Verified,
        Ok(app) => {
            let front_words = match mask::verdict(book, &app.package) {
                Mask::Masked(tier) => mask::masked_words(tier).to_string(),
                Mask::Visible => app.package.clone(),
            };
            ForegroundVerdict::Mismatch { front_words }
        }
        Err(reason) => ForegroundVerdict::Unavailable { reason },
    }
}

/// The web fallback URL for a package that did not
/// come to the front, when the fallback switch is
/// on. Maps gets the maps web door; any other
/// package gets the generic web search door.
pub fn fallback_url(
    package: &str,
    fallback_enabled: bool,
    maps_web_url: &str,
    generic_web_search_url: &str,
) -> Option<String> {
    if !fallback_enabled {
        return None;
    }
    if package == "com.google.android.apps.maps" {
        if maps_web_url.is_empty() {
            return None;
        }
        return Some(maps_web_url.to_string());
    }
    if generic_web_search_url.is_empty() {
        return None;
    }
    Some(format!("{generic_web_search_url}{package}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::FakeHost;

    #[test]
    fn verified_only_on_an_exact_foreground_match() {
        let mut host = FakeHost::new("com.example.notes", "Notes");
        host.app_after_launch = Some(pa_perception::HostApp {
            package: "com.example.settings".to_string(),
            label: "Settings".to_string(),
        });
        // Simulate the launch landing, then verify.
        host.launch("com.example.settings", 0).unwrap();
        assert_eq!(
            verify(&host, &TierBook::new(), "com.example.settings"),
            ForegroundVerdict::Verified
        );
        assert_eq!(
            verify(&host, &TierBook::new(), "com.example.other"),
            ForegroundVerdict::Mismatch {
                front_words: "com.example.settings".to_string()
            }
        );
    }

    #[test]
    fn maps_fallback_is_the_maps_web_door() {
        assert_eq!(
            fallback_url(
                "com.google.android.apps.maps",
                true,
                "https://www.google.com/maps",
                "https://duckduckgo.com/?q="
            )
            .as_deref(),
            Some("https://www.google.com/maps")
        );
        assert_eq!(
            fallback_url(
                "com.example.app",
                false,
                "https://www.google.com/maps",
                "https://duckduckgo.com/?q="
            ),
            None
        );
    }
}
