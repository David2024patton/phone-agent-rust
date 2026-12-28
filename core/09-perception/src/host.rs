//! The screen host seam: what the shell's bridge
//! implements so this crate can ask about the screen
//! without knowing anything about Android.
//!
//! Every failure arrives as `Err` carrying plain words:
//! the sentence the model should read. The bridge
//! composes those sentences itself (the accessibility
//! service is off, permission was not granted, the
//! window is secure and cannot be seen), and the
//! runners in `crate::tools` pass them through as error
//! outcomes unchanged.

/// Whether the accessibility service is running.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HostStatus {
    /// True when the accessibility service is on.
    pub service_on: bool,
}

/// The app in front, as the host reports it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostApp {
    /// The foreground package name.
    pub package: String,
    /// The app's display label, when the host knows
    /// one. May be empty.
    pub label: String,
}

/// One finished capture, as the host reports it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostCapture {
    /// The path of the saved screenshot file.
    pub file: String,
    /// The image width, in pixels.
    pub width: u32,
    /// The image height, in pixels.
    pub height: u32,
}

/// What a capture takes a picture of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CaptureScope {
    /// This app's own window.
    SelfScreen,
    /// The whole screen, whatever app is in front.
    OtherScreen,
}

impl CaptureScope {
    /// The wire word for this scope, as it appears in
    /// the screen_capture tool's arguments.
    pub fn as_str(self) -> &'static str {
        match self {
            CaptureScope::SelfScreen => "self",
            CaptureScope::OtherScreen => "screen",
        }
    }

    /// The scope for a wire word, or None when the word
    /// names no scope.
    pub fn from_word(word: &str) -> Option<CaptureScope> {
        match word {
            "self" => Some(CaptureScope::SelfScreen),
            "screen" => Some(CaptureScope::OtherScreen),
            _ => None,
        }
    }
}

/// The screen host the app-core bridge implements.
pub trait ScreenHost {
    /// Whether the accessibility service is on.
    fn status(&self) -> Result<HostStatus, String>;
    /// The app in front right now.
    fn current_app(&self) -> Result<HostApp, String>;
    /// The raw snapshot JSON string for the screen
    /// right now. Parse it with `crate::tree`.
    fn snapshot(&self) -> Result<String, String>;
    /// Take a screenshot of the given scope and save
    /// it, returning where it landed.
    fn capture(&self, scope: CaptureScope) -> Result<HostCapture, String>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scope_words_round_trip() {
        for scope in [CaptureScope::SelfScreen, CaptureScope::OtherScreen] {
            assert_eq!(CaptureScope::from_word(scope.as_str()), Some(scope));
        }
        assert_eq!(CaptureScope::SelfScreen.as_str(), "self");
        assert_eq!(CaptureScope::OtherScreen.as_str(), "screen");
        assert_eq!(CaptureScope::from_word("everything"), None);
    }
}
