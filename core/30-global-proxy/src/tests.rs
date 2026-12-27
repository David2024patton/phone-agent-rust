//! Tests for the proxy shape, validation, and resolution.
//! The validation cases mirror the original's
//! ProviderControlsDeviceTest expectations where they
//! overlap: host without URL furniture, port range, and
//! the SOCKS5 credential refusal.

use super::*;
use pa_config::Settings;

fn custom(host: &str, port: u32) -> ProviderProxy {
    ProviderProxy {
        mode: ProxyMode::Custom,
        host: host.to_owned(),
        port,
        ..ProviderProxy::default()
    }
}

#[test]
fn defaults_match_the_original() {
    let p = ProviderProxy::default();
    assert_eq!(p.mode, ProxyMode::Inherit);
    assert_eq!(p.proxy_type, ProxyType::Http);
    assert_eq!(p.port, 8080);
    assert!(p.error(&Settings::default()).is_none());
}

#[test]
fn validation_rejects_url_shaped_hosts() {
    let s = Settings::default();
    for host in [
        "http://proxy.local",
        "proxy.local/path",
        "user@proxy.local",
        "",
    ] {
        assert!(custom(host, 8080).error(&s).is_some(), "host {host}");
    }
    assert!(custom("proxy.local", 8080).error(&s).is_none());
    assert!(custom("proxy.local", 0).error(&s).is_some());
    assert!(custom("proxy.local", 65536).error(&s).is_some());
}

#[test]
fn socks5_with_credentials_is_refused() {
    let s = Settings::default();
    let mut p = custom("proxy.local", 1080);
    p.proxy_type = ProxyType::Socks5;
    p.username = "u".to_owned();
    assert_eq!(
        p.error(&s).as_deref(),
        Some("Proxy authentication is available for HTTP proxies.")
    );
    p.username = String::new();
    assert!(p.error(&s).is_none());
}

#[test]
fn global_custom_applies_when_no_per_provider() {
    let s = Settings::default();
    let g = custom("proxy.local", 3128);
    match resolve(None, &g, &s).unwrap() {
        EffectiveProxy::Custom { host, port, .. } => {
            assert_eq!(host, "proxy.local");
            assert_eq!(port, 3128);
        }
        other => panic!("expected custom, got {other:?}"),
    }
}

#[test]
fn per_provider_wins_over_global() {
    let s = Settings::default();
    let g = custom("global.local", 3128);
    let per = ProviderProxy::direct();
    assert_eq!(resolve(Some(&per), &g, &s).unwrap(), EffectiveProxy::Direct);
    let per_custom = custom("per.local", 9999);
    match resolve(Some(&per_custom), &g, &s).unwrap() {
        EffectiveProxy::Custom { host, .. } => assert_eq!(host, "per.local"),
        other => panic!("expected per-provider custom, got {other:?}"),
    }
}

#[test]
fn per_provider_inherit_falls_through_to_global() {
    let s = Settings::default();
    let g = custom("global.local", 3128);
    let per = ProviderProxy::default();
    match resolve(Some(&per), &g, &s).unwrap() {
        EffectiveProxy::Custom { host, .. } => assert_eq!(host, "global.local"),
        other => panic!("expected global custom, got {other:?}"),
    }
}

#[test]
fn global_inherit_is_system_and_direct_is_direct() {
    let s = Settings::default();
    assert_eq!(
        resolve(None, &ProviderProxy::default(), &s).unwrap(),
        EffectiveProxy::System
    );
    assert_eq!(
        resolve(None, &ProviderProxy::direct(), &s).unwrap(),
        EffectiveProxy::Direct
    );
}

#[test]
fn switch_off_skips_global_but_not_per_provider() {
    let mut s = Settings::default();
    s.global_proxy_enabled = false;
    let g = custom("global.local", 3128);
    assert_eq!(resolve(None, &g, &s).unwrap(), EffectiveProxy::System);
    let per = custom("per.local", 9999);
    match resolve(Some(&per), &g, &s).unwrap() {
        EffectiveProxy::Custom { host, .. } => assert_eq!(host, "per.local"),
        other => panic!("expected per-provider custom, got {other:?}"),
    }
}

#[test]
fn invalid_custom_refuses_instead_of_falling_back() {
    let s = Settings::default();
    let g = custom("bad host", 3128);
    assert!(resolve(None, &g, &s).is_err());
}

#[test]
fn diag_line_carries_no_route_or_secret() {
    let mut p = custom("secret-host.local", 3128);
    p.username = "someone".to_owned();
    p.password = "hunter2".to_owned();
    let line = diag_line(EVENT_PROXY_APPLIED, &p);
    assert!(line.contains("mode=custom"));
    assert!(!line.contains("secret-host"));
    assert!(!line.contains("3128"));
    assert!(!line.contains("hunter2"));
    let bare = p.without_credentials();
    assert!(bare.username.is_empty() && bare.password.is_empty());
}
