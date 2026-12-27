//! One proxy setting, in the original's shape.
//!
//! A port of `ProviderProxy` from the original's
//! `llm/ProviderControls.kt`: a mode, a type, a host, a
//! port, and optional credentials. The validation wording
//! and bounds match the original's `error()` rule, with the
//! numeric bounds read from `pa-config` settings instead of
//! literals. Credentials live only in this struct in memory;
//! the shell keeps the password in its encrypted vault and
//! diagnostics never see any field but mode and type.

use pa_config::Settings;
use serde::{Deserialize, Serialize};

/// How a proxy setting takes effect.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ProxyMode {
    /// Take the wider scope's setting: for a per-provider
    /// proxy that is the global proxy; for the global proxy
    /// itself it is the system default route.
    Inherit,
    /// Connect with no proxy at all, ignoring any wider
    /// scope and the system default.
    Direct,
    /// Connect through the host and port named here.
    Custom,
}

/// The wire protocol the proxy speaks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ProxyType {
    /// An HTTP proxy; the only type that may carry
    /// credentials, as in the original.
    Http,
    /// A SOCKS5 proxy, without authentication.
    Socks5,
}

/// One proxy setting, for either scope.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ProviderProxy {
    pub mode: ProxyMode,
    pub proxy_type: ProxyType,
    pub host: String,
    pub port: u32,
    pub username: String,
    pub password: String,
}

impl Default for ProviderProxy {
    fn default() -> Self {
        ProviderProxy {
            mode: ProxyMode::Inherit,
            proxy_type: ProxyType::Http,
            host: String::new(),
            port: Settings::default().global_proxy_default_port,
            username: String::new(),
            password: String::new(),
        }
    }
}

impl ProviderProxy {
    /// A setting that forces a direct connection.
    pub fn direct() -> Self {
        ProviderProxy {
            mode: ProxyMode::Direct,
            ..ProviderProxy::default()
        }
    }

    /// The first validation problem with this setting, in
    /// the original's wording, or None when the setting is
    /// usable. Only a CUSTOM setting can be invalid; the
    /// other modes carry no route to check.
    pub fn error(&self, settings: &Settings) -> Option<String> {
        if self.mode != ProxyMode::Custom {
            return None;
        }
        let host_bad = self.host.is_empty()
            || self.host.chars().count() as u32 > settings.global_proxy_host_max_chars
            || self.host.chars().any(|c| {
                c.is_whitespace() || matches!(c, '/' | '\\' | '@' | '?' | '#') || c.is_control()
            })
            || self.host.contains("://");
        if host_bad {
            return Some("Enter a proxy host without a URL, path or credentials.".to_owned());
        }
        if !(1..=65535).contains(&self.port) {
            return Some("Enter a port from 1 to 65535.".to_owned());
        }
        let creds_bad = self.username.chars().count() as u32
            > settings.global_proxy_username_max_chars
            || self.password.chars().count() as u32 > settings.global_proxy_password_max_chars
            || self
                .username
                .chars()
                .chain(self.password.chars())
                .any(|c| c.is_control())
            || self.username.contains(':');
        if creds_bad {
            return Some("Enter valid proxy credentials.".to_owned());
        }
        if self.proxy_type == ProxyType::Socks5
            && (!self.username.is_empty() || !self.password.is_empty())
        {
            return Some("Proxy authentication is available for HTTP proxies.".to_owned());
        }
        None
    }

    /// This setting with its credentials removed, the form
    /// that may be shown or logged.
    pub fn without_credentials(&self) -> Self {
        let mut out = self.clone();
        out.username = String::new();
        out.password = String::new();
        out
    }
}
