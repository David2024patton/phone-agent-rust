//! The browser host seam: what the shell's bridge
//! implements so this crate can drive a WebView without
//! knowing anything about Android.
//!
//! One method per operation the original's
//! BrowserController exposes to its tools. Every method
//! returns the state read from the page AFTER the action
//! settled (the 0.36.63 honesty law: claims follow a real
//! check, never the intent), and every failure arrives as
//! `Err` carrying plain words: the sentence the model
//! should read. The shell composes those sentences itself
//! (no page came, the element is gone, the wait timed
//! out), and the runners pass them through unchanged.

use crate::config::BrowserConfig;
use crate::state::{BrowserConsoleLog, BrowserEvalOutcome, BrowserScreenshotResult, BrowserState};
use crate::targets::ElementTarget;

/// The browser host the app-core bridge implements over
/// the shell's offscreen WebView.
pub trait BrowserHost {
    /// Navigate to a target the runners already resolved:
    /// an absolute URL, a normalized local URL, or a
    /// workspace file URL on the workspace host. Fails in
    /// plain words when no page came.
    fn navigate(&self, url: &str, config: &BrowserConfig) -> Result<BrowserState, String>;
    /// Click the resolved target element.
    fn click(&self, target: &ElementTarget, config: &BrowserConfig)
        -> Result<BrowserState, String>;
    /// Type text into the resolved target element.
    fn type_text(
        &self,
        target: &ElementTarget,
        text: &str,
        clear_first: bool,
        config: &BrowserConfig,
    ) -> Result<BrowserState, String>;
    /// Scroll the viewport by a signed pixel delta.
    fn scroll(&self, dx: i64, dy: i64, config: &BrowserConfig) -> Result<BrowserState, String>;
    /// Read the current page state without acting.
    fn extract_state(&self, config: &BrowserConfig) -> Result<BrowserState, String>;
    /// Run sandboxed JavaScript in the page and report
    /// its outcome, promises awaited by the host.
    fn eval_user(&self, code: &str, config: &BrowserConfig) -> Result<BrowserEvalOutcome, String>;
    /// Capture the current page as an image saved in the
    /// workspace, and report what was saved.
    fn screenshot(&self, config: &BrowserConfig) -> Result<BrowserScreenshotResult, String>;
    /// Read the console log buffer, with the original's
    /// level and source filters and clear-after-read.
    fn get_logs(
        &self,
        level: Option<&str>,
        source: Option<&str>,
        clear: bool,
        config: &BrowserConfig,
    ) -> Result<Vec<BrowserConsoleLog>, String>;
    /// Block until a condition holds on the page. The
    /// condition word is one of the original's three:
    /// selector, text, url_contains. Fails in plain words
    /// on timeout or an unknown condition.
    fn wait_for(
        &self,
        condition: &str,
        value: &str,
        timeout_ms: u64,
        config: &BrowserConfig,
    ) -> Result<BrowserState, String>;
    /// Step back one history entry, judged by the host's
    /// history rules.
    fn back(&self, config: &BrowserConfig) -> Result<BrowserState, String>;
    /// Step forward one history entry.
    fn forward(&self, config: &BrowserConfig) -> Result<BrowserState, String>;
    /// Reload the current page in place.
    fn refresh(&self, config: &BrowserConfig) -> Result<BrowserState, String>;
    /// The current page URL and title, read from the page.
    fn get_url(&self, config: &BrowserConfig) -> Result<(String, String), String>;
    /// Ask Android to open a URL in the user's default
    /// browser. Ok means the request was dispatched; the
    /// host verifies nothing about the other browser.
    fn open_external(&self, url: &str, config: &BrowserConfig) -> Result<(), String>;
}
