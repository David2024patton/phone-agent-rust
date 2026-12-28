//! Foreground verification for open and launch style
//! actions (0.36.63, David's phone test item 4).
//!
//! The rule: a success claim follows a check of the
//! real foreground, never the intent to launch. This
//! module owns the target resolution (a plain name
//! like "Maps" to its package), the verdict wording,
//! and the fallback choice. The shell owns the actual
//! polling of the foreground; this module judges the
//! readings it is handed, so every branch is testable
//! without a phone.
//!
//! Telemetry: callers emit the Beacon event names
//! `open_app.verify_match`, `open_app.verify_mismatch`,
//! and `open_app.fallback_taken` (event names only, no
//! target values) through the diag seam in app-core.

/// One foreground reading during verification.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Foreground {
    /// The accessibility eyes are off or no foreground
    /// could be read: verification is unavailable, so
    /// no success may be claimed.
    Unavailable,
    /// A package is in front (may be empty while the
    /// screen is settling).
    Package(String),
}

/// The verdict of a verification.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verdict {
    /// The target package is in front: success may be
    /// claimed, with this exact wording.
    Verified { text: String },
    /// Something else is in front, or nothing could be
    /// read: no success claim, plain failure wording,
    /// and the fallback the agent takes itself, when
    /// one applies.
    NotVerified {
        text: String,
        fallback_url: Option<String>,
    },
}

/// Well known plain names to packages. Only names the
/// shell can actually launch belong here; a name with
/// no entry is not guessed at.
pub fn known_package(target: &str) -> Option<&'static str> {
    match target.trim().to_ascii_lowercase().as_str() {
        "maps" | "google maps" | "google map" => Some("com.google.android.apps.maps"),
        "gmail" | "google mail" => Some("com.google.android.gm"),
        "chrome" | "google chrome" => Some("com.android.chrome"),
        "settings" | "android settings" => Some("com.android.settings"),
        "clock" => Some("com.google.android.deskclock"),
        "calendar" => Some("com.google.android.calendar"),
        "camera" => Some("com.android.camera2"),
        "photos" | "google photos" => Some("com.google.android.apps.photos"),
        "youtube" => Some("com.google.android.youtube"),
        "messages" | "google messages" => Some("com.google.android.apps.messaging"),
        _ => None,
    }
}

/// Resolve a target to the package whose presence in
/// the foreground would verify it. A package shaped
/// target (contains a dot, no spaces) is its own
/// package; a known plain name resolves through the
/// table; anything else cannot be verified and
/// returns None.
pub fn expected_package(target: &str) -> Option<String> {
    let t = target.trim();
    if t.is_empty() || t.starts_with("http://") || t.starts_with("https://") {
        return None;
    }
    if let Some(pkg) = known_package(t) {
        return Some(pkg.to_string());
    }
    if t.contains('.') && !t.contains(char::is_whitespace) {
        return Some(t.to_string());
    }
    None
}

/// True when the target is maps shaped, so the web
/// fallback is the maps web door rather than a search.
pub fn is_maps_target(target: &str, expected: Option<&str>) -> bool {
    if expected == Some("com.google.android.apps.maps") {
        return true;
    }
    let t = target.trim().to_ascii_lowercase();
    t.contains("maps") || t.contains("map.")
}

/// The fallback URL the agent opens itself when a
/// launch does not verify, or None when the fallback
/// switch is off. Maps targets get the maps web door
/// from settings; other targets get the generic web
/// search door with the target as the query.
pub fn fallback_url(
    target: &str,
    expected: Option<&str>,
    fallback_enabled: bool,
    maps_web_url: &str,
    generic_web_search_url: &str,
) -> Option<String> {
    if !fallback_enabled {
        return None;
    }
    if is_maps_target(target, expected) {
        if maps_web_url.is_empty() {
            return None;
        }
        return Some(maps_web_url.to_string());
    }
    if generic_web_search_url.is_empty() {
        return None;
    }
    Some(format!(
        "{generic_web_search_url}{}",
        url_encode(target.trim())
    ))
}

fn url_encode(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char)
            }
            b' ' => out.push('+'),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

/// Judge the final foreground reading after a launch
/// request. `requested_text` is what the shell said
/// when it sent the intent; it is never promoted to
/// a success claim here.
pub fn judge(
    target: &str,
    expected: Option<&str>,
    foreground: &Foreground,
    fallback_enabled: bool,
    maps_web_url: &str,
    generic_web_search_url: &str,
) -> Verdict {
    match (expected, foreground) {
        (Some(pkg), Foreground::Package(front)) if front == pkg => Verdict::Verified {
            text: format!("Opened {target}: verified, {pkg} is in front now."),
        },
        (Some(pkg), Foreground::Package(front)) => {
            let fb = fallback_url(target, expected, fallback_enabled, maps_web_url, generic_web_search_url);
            let front_words = if front.is_empty() {
                "no app could be read in front".to_string()
            } else {
                format!("{front} is in front")
            };
            Verdict::NotVerified {
                text: format!(
                    "The app {target} did not come to the front: {front_words}, not {pkg}. It is not open."
                ),
                fallback_url: fb,
            }
        }
        (Some(pkg), Foreground::Unavailable) => {
            let fb = fallback_url(target, expected, fallback_enabled, maps_web_url, generic_web_search_url);
            Verdict::NotVerified {
                text: format!(
                    "The app {target} could not be verified in front ({pkg} was not read as the foreground app), so it is not claimed as open."
                ),
                fallback_url: fb,
            }
        }
        (None, _) => Verdict::NotVerified {
            text: format!(
                "Opening {target} was requested, but this target cannot be verified in the foreground, so it is not claimed as open."
            ),
            fallback_url: None,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MAPS: &str = "https://www.google.com/maps";
    const SEARCH: &str = "https://duckduckgo.com/?q=";

    #[test]
    fn success_only_after_foreground_match() {
        let v = judge(
            "com.google.android.apps.maps",
            Some("com.google.android.apps.maps"),
            &Foreground::Package("com.google.android.apps.maps".into()),
            true,
            MAPS,
            SEARCH,
        );
        match v {
            Verdict::Verified { text } => {
                assert!(text.contains("verified"), "{text}");
                assert!(text.contains("in front"), "{text}");
            }
            other => panic!("expected verified, got {other:?}"),
        }
    }

    #[test]
    fn mismatch_is_plain_failure_with_maps_fallback() {
        let v = judge(
            "Maps",
            Some("com.google.android.apps.maps"),
            &Foreground::Package("net.itak.phoneagent".into()),
            true,
            MAPS,
            SEARCH,
        );
        match v {
            Verdict::NotVerified { text, fallback_url } => {
                assert!(text.contains("did not come to the front"), "{text}");
                assert!(text.contains("It is not open."), "{text}");
                assert_eq!(fallback_url.as_deref(), Some(MAPS));
            }
            other => panic!("expected not verified, got {other:?}"),
        }
    }

    #[test]
    fn unavailable_foreground_never_claims_success() {
        let v = judge(
            "com.example.app",
            Some("com.example.app"),
            &Foreground::Unavailable,
            true,
            MAPS,
            SEARCH,
        );
        match v {
            Verdict::NotVerified { text, .. } => {
                assert!(text.contains("not claimed as open"), "{text}");
            }
            other => panic!("expected not verified, got {other:?}"),
        }
    }

    #[test]
    fn unverifiable_target_is_requested_not_claimed() {
        let v = judge(
            "some mystery thing",
            None,
            &Foreground::Package("x.y".into()),
            true,
            MAPS,
            SEARCH,
        );
        match v {
            Verdict::NotVerified { text, fallback_url } => {
                assert!(text.contains("was requested"), "{text}");
                assert_eq!(fallback_url, None);
            }
            other => panic!("expected not verified, got {other:?}"),
        }
    }

    #[test]
    fn fallback_switch_off_means_no_fallback() {
        assert_eq!(
            fallback_url(
                "Maps",
                Some("com.google.android.apps.maps"),
                false,
                MAPS,
                SEARCH
            ),
            None
        );
    }

    #[test]
    fn known_names_and_packages_resolve() {
        assert_eq!(
            expected_package("Google Maps").as_deref(),
            Some("com.google.android.apps.maps")
        );
        assert_eq!(
            expected_package("com.example.app").as_deref(),
            Some("com.example.app")
        );
        assert_eq!(expected_package("https://example.com"), None);
        assert_eq!(expected_package("mystery"), None);
    }
}
