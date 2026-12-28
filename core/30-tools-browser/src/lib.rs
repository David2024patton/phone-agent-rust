//! Module 30-tools-browser: the browser tools family
//! (KG20, Phase 6).
//!
//! Fifteen tools drive an in-app WebView the agent
//! controls: navigate, click, type, scroll, get_dom,
//! read, eval, screenshot, get_logs, wait_for, back,
//! forward, refresh, get_url, and open_external. The
//! WebView lives in an offscreen window on a private
//! virtual display owned by the app, so the page renders
//! and reports itself visible while nobody watches it.
//! The crate is transport free: the shell owns the
//! WebView behind the `BrowserHost` seam and passes
//! plain config values in.
//!
//! The rules this module lives by:
//! - Every action is verified against the page state
//!   read after it settles (the 0.36.63 honesty law): a
//!   navigation or action claim follows a real check of
//!   the committed document, never the intent. A target
//!   that produces no page at all fails in plain words
//!   instead of reporting the previous page.
//! - A supplied selector wins over a supplied element
//!   id, and the result says the id was ignored: an id
//!   is only valid for the page state it was indexed
//!   from.
//! - Workspace HTML files are served under the fixed
//!   workspace host origin by request interception, so
//!   relative links, forms, assets, and history behave
//!   like a real site without opening a socket.
//! - Typed text and page content never reach a diag
//!   line or a pulse: notices carry an event name and a
//!   status word only.

pub mod back;
pub mod click;
pub mod config;
pub mod contract;
pub mod eval;
pub mod format;
pub mod forward;
pub mod get_dom;
pub mod get_logs;
pub mod get_url;
pub mod history;
pub mod host;
pub mod load_tracker;
pub mod navigate;
pub mod open_external;
pub mod read;
pub mod refresh;
pub mod screenshot;
pub mod scripts;
pub mod scroll;
pub mod state;
pub mod targets;
pub mod tools;
pub mod type_tool;
pub mod wait_for;

#[cfg(test)]
mod test_support;

pub use config::BrowserConfig;
pub use contract::{is_browser_tool, spec_for, ToolSpec, TOOL_FAMILY, TOOL_SPECS};
pub use format::format_browser_state;
pub use host::BrowserHost;
pub use state::{BrowserConsoleLog, BrowserEvalOutcome, BrowserScreenshotResult, BrowserState};
pub use targets::ElementTarget;
pub use tools::{run_tool, tool_definitions, BrowserToolOutcome};
