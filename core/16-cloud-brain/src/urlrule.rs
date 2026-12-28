//! The base URL rule for provider doors (HARNESS-PLAN
//! Phase 1, step 3).
//!
//! - `https` is always fine.
//! - `http` is fine only where the traffic cannot leave a
//!   network the user already trusts: this device itself
//!   (localhost, loopback) or a tailnet address (the
//!   100.64.0.0/10 range Tailscale hands out). Those answers
//!   carry a plaintext warning, because the traffic is
//!   still unencrypted on that trusted network.
//! - Any other `http` is refused, in plain words: a key or
//!   a conversation sent there crosses the open internet
//!   where anyone on the path can read it.
//! - Anything that does not parse as an http(s) URL with a
//!   host is refused too.

use std::net::Ipv4Addr;

/// The verdict for one base URL.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UrlCheck {
    /// True when the door may be used at all.
    pub ok: bool,
    /// True when the door is allowed but its traffic is
    /// unencrypted (plain http on a trusted network).
    pub plaintext_warning: bool,
    /// Plain-words reason: why the door is refused, or what
    /// the plaintext warning means. Empty for a clean https
    /// door.
    pub reason: String,
}

fn refused(reason: &str) -> UrlCheck {
    UrlCheck {
        ok: false,
        plaintext_warning: false,
        reason: reason.to_owned(),
    }
}

/// Check one base URL against the rule.
pub fn check(base_url: &str) -> UrlCheck {
    let Some((scheme, rest)) = base_url.split_once("://") else {
        return refused("That address does not look like a web address. It should start with https:// or http://.");
    };
    let scheme = scheme.to_ascii_lowercase();
    if scheme != "http" && scheme != "https" {
        return refused("That address does not look like a web address. It should start with https:// or http://.");
    }
    // The host runs to the first path, port, query, or
    // fragment mark; a userinfo part, if any, ends at '@'.
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    let hostport = authority.rsplit('@').next().unwrap_or("");
    let host = host_of(hostport);
    if host.is_empty() {
        return refused("That address has no host in it. Check the address and try again.");
    }
    if scheme == "https" {
        return UrlCheck {
            ok: true,
            plaintext_warning: false,
            reason: String::new(),
        };
    }
    if is_local_host(host) || is_tailnet_host(host) {
        return UrlCheck {
            ok: true,
            plaintext_warning: true,
            reason: "This door uses plain HTTP, so its traffic is not encrypted. It is allowed because this address stays on this device or your private tailnet."
                .to_owned(),
        };
    }
    refused("Plain HTTP is only allowed for this device or your private tailnet. For any other door, use an https:// address so the key and the conversation stay encrypted.")
}

/// The host part of a `host:port` authority: brackets come
/// off an IPv6 literal, the port comes off anything else.
fn host_of(hostport: &str) -> &str {
    if let Some(rest) = hostport.strip_prefix('[') {
        return rest.split(']').next().unwrap_or("");
    }
    hostport.split(':').next().unwrap_or("")
}

/// True for localhost names and loopback addresses.
fn is_local_host(host: &str) -> bool {
    let lower = host.to_ascii_lowercase();
    if lower == "localhost" || lower.ends_with(".localhost") {
        return true;
    }
    if let Ok(ip) = lower.parse::<Ipv4Addr>() {
        return ip.is_loopback();
    }
    lower == "::1"
}

/// True for tailnet addresses: IPv4 in 100.64.0.0/10, the
/// shared address space Tailscale hands out.
fn is_tailnet_host(host: &str) -> bool {
    match host.parse::<Ipv4Addr>() {
        Ok(ip) => {
            let octets = ip.octets();
            octets[0] == 100 && (64..=127).contains(&octets[1])
        }
        Err(_) => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn https_is_always_ok_without_warning() {
        for url in [
            "https://ai.itak.live/v1",
            "https://api.kilo.ai/api/gateway",
            "https://example.com:8443/v1?x=1",
        ] {
            let c = check(url);
            assert!(c.ok, "{url}");
            assert!(!c.plaintext_warning, "{url}");
            assert_eq!(c.reason, "", "{url}");
        }
    }

    #[test]
    fn http_localhost_and_loopback_ok_with_warning() {
        for url in [
            "http://localhost:11434/v1",
            "http://localhost:1234/v1",
            "http://127.0.0.1:8080/v1",
            "http://[::1]:8080/v1",
        ] {
            let c = check(url);
            assert!(c.ok, "{url}");
            assert!(c.plaintext_warning, "{url}");
        }
    }

    #[test]
    fn http_tailnet_ok_with_warning() {
        // The server door's alternate address.
        let c = check("http://100.69.46.95:18090/v1");
        assert!(c.ok);
        assert!(c.plaintext_warning);
        // The edges of 100.64.0.0/10.
        assert!(check("http://100.64.0.1/v1").ok);
        assert!(check("http://100.127.255.254/v1").ok);
    }

    #[test]
    fn http_anywhere_else_is_refused() {
        for url in [
            "http://example.com/v1",
            "http://192.168.1.10:8080/v1",
            "http://100.128.0.1/v1",
            "http://8.8.8.8/v1",
        ] {
            let c = check(url);
            assert!(!c.ok, "{url}");
            assert!(!c.plaintext_warning, "{url}");
            assert!(c.reason.contains("https://"), "{url}: {}", c.reason);
        }
    }

    #[test]
    fn unparseable_addresses_are_refused() {
        for url in [
            "",
            "ai.itak.live/v1",
            "ftp://example.com",
            "https://",
            "http://:8080/v1",
        ] {
            let c = check(url);
            assert!(!c.ok, "{url:?}");
            assert!(!c.reason.is_empty(), "{url:?}");
        }
    }
}
