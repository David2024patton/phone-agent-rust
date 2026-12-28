//! Module 30-global-proxy: the global proxy rule for
//! provider traffic (KG13).
//!
//! The proxy shape and validation are a port of the
//! original AndroidHarness `ProviderProxy`; the resolution
//! rule in [`resolve`] is the one place that decides which
//! proxy a provider connection uses, with per-provider
//! settings (KG9) winning over the global one. Every bound
//! comes from `pa-config` (`global_proxy_*`); nothing here
//! is hard coded.
//!
//! Diagnostics and telemetry: the event names below are
//! the whole telemetry surface. They carry the resolved
//! mode and type only, never a host, port, or credential,
//! and they ride the same Beacon channel
//! (pulse.itak.live/pulse) as the rest of the app through
//! the shell's diagnostic seam.

pub mod resolve;
pub mod spec;

#[cfg(test)]
mod tests;

pub use resolve::{resolve, EffectiveProxy};
pub use spec::{ProviderProxy, ProxyMode, ProxyType};

/// Telemetry event name: the global proxy setting was
/// saved from its editor. Mode and type only.
pub const EVENT_GLOBAL_PROXY_SAVED: &str = "global_proxy_saved";
/// Telemetry event name: a provider connection resolved
/// through a custom proxy. Mode and type only.
pub const EVENT_PROXY_APPLIED: &str = "global_proxy_applied";
/// Telemetry event name: a saved proxy failed validation
/// and the connection was refused rather than sent direct.
pub const EVENT_PROXY_REFUSED: &str = "global_proxy_refused";
/// Telemetry event name: the editor's test connection
/// answered through the proxy.
pub const EVENT_PROXY_TEST_OK: &str = "global_proxy_test_ok";
/// Telemetry event name: the editor's test connection
/// failed through the proxy.
pub const EVENT_PROXY_TEST_FAILED: &str = "global_proxy_test_failed";

/// One diagnostic line for a resolution, safe to log: the
/// event name plus the mode and type words only.
pub fn diag_line(event: &str, proxy: &ProviderProxy) -> String {
    let mode = match proxy.mode {
        ProxyMode::Inherit => "inherit",
        ProxyMode::Direct => "direct",
        ProxyMode::Custom => "custom",
    };
    let kind = match proxy.proxy_type {
        ProxyType::Http => "http",
        ProxyType::Socks5 => "socks5",
    };
    format!("{event} mode={mode} type={kind}")
}
