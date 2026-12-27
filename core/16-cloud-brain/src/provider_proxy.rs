//! Per-provider proxy (KG9), ported one for one from the
//! original's `ProviderProxy` in `ProviderControls.kt` and
//! the selection rule in `ProviderNetwork.kt`.
//!
//! A proxy record can carry credentials, so the whole
//! record lives only in the KeyVault: it is never part of
//! the provider record, never printed (the `Debug` impl
//! shows mode and type only, like the original's
//! `toString`), never logged, and never rides a telemetry
//! pulse.
//!
//! Selection: a provider whose mode is INHERIT uses the
//! global proxy; a global proxy whose mode is INHERIT means
//! no proxy at all. A saved proxy that fails validation is
//! a hard failure at request time, never a silent fall back
//! to a direct connection (the original's rule, kept).
//!
//! The caps are named settings in pa-config
//! (`provider_proxy_host_max_chars`,
//! `provider_proxy_default_port`,
//! `provider_proxy_username_max_chars`,
//! `provider_proxy_password_max_chars`); the error strings
//! are the original's, word for word.

use pa_config::Settings;
use serde::{Deserialize, Serialize};

/// How one provider's traffic is routed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ProviderProxyMode {
    /// Use the global proxy (or no proxy, when the global
    /// is also INHERIT).
    #[default]
    Inherit,
    /// Connect directly, ignoring any global proxy.
    Direct,
    /// Use this record's host and port.
    Custom,
}

/// The proxy protocol. SOCKS5 takes no credentials in the
/// original, and the validation below keeps that rule.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ProviderProxyType {
    /// An HTTP proxy; credentials ride as a
    /// Proxy-Authorization header.
    #[serde(rename = "HTTP")]
    #[default]
    Http,
    /// A SOCKS5 proxy; no credential fields.
    #[serde(rename = "SOCKS5")]
    Socks5,
}

/// One provider's proxy record, or the global proxy record
/// (the same shape serves both, as in the original).
/// `password` is secret: see the module comment.
#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ProviderProxy {
    /// Routing mode.
    pub mode: ProviderProxyMode,
    /// Proxy protocol.
    #[serde(rename = "type")]
    pub proxy_type: ProviderProxyType,
    /// Proxy host: a bare host, never a URL.
    pub host: String,
    /// Proxy port, 1..65535 for a custom proxy.
    pub port: u32,
    /// Proxy username (HTTP proxies only). Part of the
    /// credential pair: stored only in the KeyVault.
    pub username: String,
    /// Proxy password. Secret: never printed or logged.
    pub password: String,
}

impl Default for ProviderProxy {
    fn default() -> Self {
        ProviderProxy {
            mode: ProviderProxyMode::Inherit,
            proxy_type: ProviderProxyType::Http,
            host: String::new(),
            port: 8080,
            username: String::new(),
            password: String::new(),
        }
    }
}

impl std::fmt::Debug for ProviderProxy {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // The original's toString shape: mode and type only.
        // Host, username, and password never render.
        write!(
            f,
            "ProviderProxy(mode={:?}, type={:?})",
            self.mode, self.proxy_type
        )
    }
}

impl ProviderProxy {
    /// A fresh proxy record whose default port comes from
    /// the named setting, the way the editor seeds it.
    pub fn seeded(s: &Settings) -> ProviderProxy {
        ProviderProxy {
            port: s.provider_proxy_default_port,
            ..ProviderProxy::default()
        }
    }

    /// The DIRECT record: connect with no proxy.
    pub fn direct() -> ProviderProxy {
        ProviderProxy {
            mode: ProviderProxyMode::Direct,
            ..ProviderProxy::default()
        }
    }

    /// The first problem with this record, in the
    /// original's words, or `None` when it is clean. Only a
    /// CUSTOM record is checked; INHERIT and DIRECT carry
    /// no fields that can be wrong.
    pub fn error(&self, s: &Settings) -> Option<String> {
        if self.mode != ProviderProxyMode::Custom {
            return None;
        }
        if self.host.is_empty()
            || self.host.chars().count() as u64 > s.provider_proxy_host_max_chars
            || self
                .host
                .chars()
                .any(|c| c.is_whitespace() || "/\\@?#".contains(c) || c.is_control())
            || self.host.contains("://")
        {
            return Some("Enter a proxy host without a URL, path or credentials.".to_string());
        }
        if !(1..=65535).contains(&self.port) {
            return Some("Enter a port from 1 to 65535.".to_string());
        }
        if self.username.chars().count() as u64 > s.provider_proxy_username_max_chars
            || self.password.chars().count() as u64 > s.provider_proxy_password_max_chars
            || self
                .username
                .chars()
                .chain(self.password.chars())
                .any(|c| c.is_control())
            || self.username.contains(':')
        {
            return Some("Enter valid proxy credentials.".to_string());
        }
        if self.proxy_type == ProviderProxyType::Socks5
            && (!self.username.is_empty() || !self.password.is_empty())
        {
            return Some("Proxy authentication is available for HTTP proxies.".to_string());
        }
        None
    }

    /// This record with the credential pair removed, for
    /// any surface that shows a proxy without its secrets.
    pub fn without_credentials(&self) -> ProviderProxy {
        let mut out = self.clone();
        out.username = String::new();
        out.password = String::new();
        out
    }
}

/// The proxy in force for one provider: the provider's own
/// record, unless its mode is INHERIT, in which case the
/// global record stands in. The original's
/// `ProviderNetwork.selected`, word for word in shape. A
/// result whose mode is still INHERIT means no proxy.
pub fn selected(per_provider: &ProviderProxy, global: &ProviderProxy) -> ProviderProxy {
    if per_provider.mode == ProviderProxyMode::Inherit {
        global.clone()
    } else {
        per_provider.clone()
    }
}

/// The selection, checked: a saved proxy that fails
/// validation is an error, never a silent direct
/// connection. The error is the original's request-time
/// line.
pub fn selected_checked(
    per_provider: &ProviderProxy,
    global: &ProviderProxy,
    s: &Settings,
) -> Result<ProviderProxy, String> {
    let picked = selected(per_provider, global);
    if picked.error(s).is_some() {
        return Err("Saved provider proxy is invalid. Review provider controls.".to_string());
    }
    Ok(picked)
}

/// Parse a stored proxy record from its KeyVault JSON. A
/// body that does not parse yields `None`, so the caller
/// can tell "nothing stored" (a plain INHERIT record) from
/// a stored value; a stored value that parses but is
/// invalid is the caller's hard failure, per
/// [`selected_checked`].
pub fn proxy_from_json(text: &str) -> Option<ProviderProxy> {
    serde_json::from_str(text).ok()
}

/// Serialize a proxy record for the KeyVault. The output
/// is secret-bearing (it can hold the password) and must
/// only ever go to the vault, never to a log or a pulse.
pub fn proxy_to_json(proxy: &ProviderProxy) -> String {
    serde_json::to_string(proxy).unwrap_or_else(|_| "{}".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s() -> Settings {
        Settings::default()
    }

    fn custom(host: &str, port: u32) -> ProviderProxy {
        ProviderProxy {
            mode: ProviderProxyMode::Custom,
            host: host.to_string(),
            port,
            ..ProviderProxy::default()
        }
    }

    #[test]
    fn defaults_are_inherit_http_8080() {
        let p = ProviderProxy::seeded(&s());
        assert_eq!(p.mode, ProviderProxyMode::Inherit);
        assert_eq!(p.proxy_type, ProviderProxyType::Http);
        assert_eq!(p.port, 8080);
        assert_eq!(p.error(&s()), None);
    }

    #[test]
    fn non_custom_modes_are_never_invalid() {
        let mut p = ProviderProxy::direct();
        p.host = "not a host ://".to_string();
        p.port = 0;
        assert_eq!(p.error(&s()), None);
    }

    #[test]
    fn bad_hosts_refused() {
        for host in [
            "",
            "http://proxy.example",
            "proxy example",
            "proxy/path",
            "user@proxy.example",
            "proxy?x",
        ] {
            assert_eq!(
                custom(host, 8080).error(&s()).as_deref(),
                Some("Enter a proxy host without a URL, path or credentials."),
                "host {host:?}"
            );
        }
        assert_eq!(custom("proxy.example", 8080).error(&s()), None);
        assert_eq!(custom("192.168.1.10", 3128).error(&s()), None);
    }

    #[test]
    fn bad_ports_refused() {
        for port in [0, 65536] {
            assert_eq!(
                custom("proxy.example", port).error(&s()).as_deref(),
                Some("Enter a port from 1 to 65535.")
            );
        }
        assert_eq!(custom("proxy.example", 65535).error(&s()), None);
    }

    #[test]
    fn bad_credentials_refused() {
        let mut p = custom("proxy.example", 8080);
        p.username = "a:b".to_string();
        assert_eq!(
            p.error(&s()).as_deref(),
            Some("Enter valid proxy credentials.")
        );
        let mut p = custom("proxy.example", 8080);
        p.password = "x".repeat(4097);
        assert_eq!(
            p.error(&s()).as_deref(),
            Some("Enter valid proxy credentials.")
        );
    }

    #[test]
    fn socks5_takes_no_credentials() {
        let mut p = custom("proxy.example", 1080);
        p.proxy_type = ProviderProxyType::Socks5;
        p.username = "u".to_string();
        assert_eq!(
            p.error(&s()).as_deref(),
            Some("Proxy authentication is available for HTTP proxies.")
        );
        p.username = String::new();
        assert_eq!(p.error(&s()), None);
    }

    #[test]
    fn selection_falls_back_to_global_only_on_inherit() {
        let global = custom("global.example", 3128);
        let inherit = ProviderProxy::default();
        assert_eq!(selected(&inherit, &global), global);
        let own = custom("own.example", 8080);
        assert_eq!(selected(&own, &global), own);
        assert_eq!(
            selected(&ProviderProxy::direct(), &global).mode,
            ProviderProxyMode::Direct
        );
        // Global INHERIT under a provider INHERIT stays
        // INHERIT: no proxy.
        assert_eq!(
            selected(&inherit, &ProviderProxy::default()).mode,
            ProviderProxyMode::Inherit
        );
    }

    #[test]
    fn invalid_saved_proxy_is_a_hard_failure() {
        let bad = custom("bad host", 8080);
        let err = selected_checked(&bad, &ProviderProxy::default(), &s()).unwrap_err();
        assert_eq!(
            err,
            "Saved provider proxy is invalid. Review provider controls."
        );
    }

    #[test]
    fn debug_and_stripped_copy_hide_secrets() {
        let mut p = custom("proxy.example", 8080);
        p.username = "alice".to_string();
        p.password = "hunter2-password".to_string();
        let rendered = format!("{p:?}");
        assert!(!rendered.contains("hunter2-password"));
        assert!(!rendered.contains("alice"));
        assert!(!rendered.contains("proxy.example"));
        let stripped = p.without_credentials();
        assert!(stripped.username.is_empty() && stripped.password.is_empty());
        assert_eq!(stripped.host, "proxy.example");
    }

    #[test]
    fn json_round_trip_and_bad_json_is_none() {
        let p = custom("proxy.example", 3128);
        let back = proxy_from_json(&proxy_to_json(&p)).unwrap();
        assert_eq!(back, p);
        assert!(proxy_from_json("not json").is_none());
        // The wire words match the original's enum names.
        let text = proxy_to_json(&p);
        assert!(text.contains("\"CUSTOM\""), "{text}");
        assert!(text.contains("\"HTTP\""), "{text}");
    }
}
