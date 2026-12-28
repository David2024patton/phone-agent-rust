//! Which proxy a provider connection actually uses.
//!
//! Precedence, stated once and relied on by both the Rust
//! core and the Java shell: a per-provider proxy set to
//! DIRECT or CUSTOM wins over the global proxy. A
//! per-provider proxy set to INHERIT, or no per-provider
//! proxy at all, falls through to the global proxy. The
//! global proxy set to INHERIT means the system default
//! route (whatever the device itself would do). The global
//! proxy set to DIRECT means no proxy, even if the system
//! defines one. When the named feature switch
//! (`global_proxy_enabled`) is off, the global setting is
//! skipped entirely and only a per-provider DIRECT or
//! CUSTOM setting applies.
//!
//! A resolved CUSTOM setting that fails validation is an
//! error, never a silent fall back to direct: that is the
//! original's rule in `ProviderNetwork.selected`.

use crate::spec::{ProviderProxy, ProxyMode, ProxyType};
use pa_config::Settings;

/// The route one connection takes after resolution.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EffectiveProxy {
    /// The system default route: no explicit proxy.
    System,
    /// No proxy at all.
    Direct,
    /// Through this proxy. Credentials ride along for the
    /// transport's proxy authenticator and are never logged.
    Custom {
        proxy_type: ProxyType,
        host: String,
        port: u32,
        username: String,
        password: String,
    },
}

/// Resolve the effective route for one provider.
///
/// `per_provider` is the provider's own proxy setting when
/// one exists (KG9); pass None until that lane lands, which
/// is exactly the INHERIT case. `global` is the saved
/// global proxy.
pub fn resolve(
    per_provider: Option<&ProviderProxy>,
    global: &ProviderProxy,
    settings: &Settings,
) -> Result<EffectiveProxy, String> {
    if let Some(per) = per_provider {
        if per.mode != ProxyMode::Inherit {
            return finish(per, settings);
        }
    }
    if !settings.global_proxy_enabled {
        return Ok(EffectiveProxy::System);
    }
    if global.mode == ProxyMode::Inherit {
        return Ok(EffectiveProxy::System);
    }
    finish(global, settings)
}

fn finish(proxy: &ProviderProxy, settings: &Settings) -> Result<EffectiveProxy, String> {
    if let Some(err) = proxy.error(settings) {
        return Err(err);
    }
    Ok(match proxy.mode {
        ProxyMode::Inherit => EffectiveProxy::System,
        ProxyMode::Direct => EffectiveProxy::Direct,
        ProxyMode::Custom => EffectiveProxy::Custom {
            proxy_type: proxy.proxy_type,
            host: proxy.host.clone(),
            port: proxy.port,
            username: proxy.username.clone(),
            password: proxy.password.clone(),
        },
    })
}
