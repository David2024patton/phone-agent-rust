//! The address guard for network reads.
//!
//! A host name is never trusted on its own: the caller resolves
//! it first and every resolved address must be a public address
//! before any fetch runs, so DNS cannot walk a fetch onto a
//! private range, the tailnet, or the phone itself.

use std::net::IpAddr;

/// True when `ip` is a public address a fetch may go to.
///
/// Refused: loopback, private ranges, link local, carrier NAT
/// and tailnet space (100.64.0.0/10), unspecified, multicast,
/// broadcast, 192.0.0.0/24, 198.18.0.0/15, IPv6 unique local
/// (fc00::/7), and IPv4 mapped or compatible IPv6 forms of any
/// refused IPv4 range.
pub fn is_public_ip(ip: &IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => is_public_v4(&v4.octets()),
        IpAddr::V6(v6) => {
            let seg = v6.segments();
            if seg[0] == 0 && seg[1] == 0 && seg[2] == 0 && seg[3] == 0 && seg[4] == 0 {
                if seg[5] == 0xffff {
                    // IPv4 mapped: judge the embedded IPv4.
                    let octets = [
                        (seg[6] >> 8) as u8,
                        seg[6] as u8,
                        (seg[7] >> 8) as u8,
                        seg[7] as u8,
                    ];
                    return is_public_v4(&octets);
                }
                if seg[5] == 0 && !(seg[6] == 0 && (seg[7] == 0 || seg[7] == 1)) {
                    // IPv4 compatible (::a.b.c.d): judge the IPv4.
                    let octets = [
                        (seg[6] >> 8) as u8,
                        seg[6] as u8,
                        (seg[7] >> 8) as u8,
                        seg[7] as u8,
                    ];
                    return is_public_v4(&octets);
                }
            }
            if v6.is_loopback() || v6.is_unspecified() || v6.is_multicast() {
                return false;
            }
            // Link local fe80::/10.
            if (seg[0] & 0xffc0) == 0xfe80 {
                return false;
            }
            // Unique local fc00::/7.
            if (seg[0] & 0xfe00) == 0xfc00 {
                return false;
            }
            true
        }
    }
}

fn is_public_v4(octets: &[u8; 4]) -> bool {
    let v4 = std::net::Ipv4Addr::from(*octets);
    if v4.is_loopback()
        || v4.is_private()
        || v4.is_link_local()
        || v4.is_unspecified()
        || v4.is_multicast()
        || v4.is_broadcast()
    {
        return false;
    }
    // Carrier NAT and tailnet space 100.64.0.0/10.
    if octets[0] == 100 && (octets[1] & 0xc0) == 0x40 {
        return false;
    }
    // 192.0.0.0/24 protocol assignments.
    if octets[0] == 192 && octets[1] == 0 && octets[2] == 0 {
        return false;
    }
    // Benchmarking range 198.18.0.0/15.
    if octets[0] == 198 && (octets[1] & 0xfe) == 18 {
        return false;
    }
    true
}

/// Split a URL into its scheme and host, in plain words on
/// failure. The host is lowercased, without port or brackets.
pub fn parse_url(url: &str) -> Result<(String, String), String> {
    let (scheme, rest) = url
        .split_once("://")
        .ok_or_else(|| "That address does not look like a web address.".to_string())?;
    let scheme = scheme.to_ascii_lowercase();
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    if authority.contains('@') {
        return Err("Addresses with a user name in them are not fetched.".to_string());
    }
    let host = if let Some(inner) = authority.strip_prefix('[') {
        // IPv6 literal: host runs to the closing bracket.
        match inner.split(']').next() {
            Some(h) if !h.is_empty() => h.to_string(),
            _ => return Err("That address has no host.".to_string()),
        }
    } else {
        authority
            .split(':')
            .next()
            .unwrap_or("")
            .trim_end_matches('.')
            .to_ascii_lowercase()
    };
    if host.is_empty() {
        return Err("That address has no host.".to_string());
    }
    Ok((scheme, host))
}

/// Check one URL and the addresses its host resolved to.
///
/// The scheme must be http or https. When `allowed_hosts` is
/// non-empty the host must equal an entry or be a subdomain of
/// one. Every resolved address must be public: one bad address
/// refuses the whole fetch.
pub fn check_url(url: &str, resolved: &[IpAddr], allowed_hosts: &[String]) -> Result<(), String> {
    // The scheme is judged before the host, so a file: or
    // intent: address gets the scheme refusal even when it
    // carries no host at all.
    if let Some((scheme, _)) = url.split_once("://") {
        let scheme = scheme.to_ascii_lowercase();
        if scheme != "http" && scheme != "https" {
            return Err(format!(
                "Only http and https addresses can be fetched, not {scheme}."
            ));
        }
    }
    let (_scheme, host) = parse_url(url)?;
    if !allowed_hosts.is_empty() {
        let allowed = allowed_hosts.iter().any(|entry| {
            let entry = entry.trim().trim_end_matches('.').to_ascii_lowercase();
            host == entry || host.ends_with(&format!(".{entry}"))
        });
        if !allowed {
            return Err(format!(
                "The host {host} is not on the allowed hosts list, so the fetch was refused."
            ));
        }
    }
    if resolved.is_empty() {
        return Err(format!("The host {host} could not be resolved."));
    }
    for ip in resolved {
        if !is_public_ip(ip) {
            return Err(format!(
                "The host {host} resolves to {ip}, which is not a public address, so the fetch was refused."
            ));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::{Ipv4Addr, Ipv6Addr};

    fn v4(a: u8, b: u8, c: u8, d: u8) -> IpAddr {
        IpAddr::V4(Ipv4Addr::new(a, b, c, d))
    }

    #[test]
    fn public_addresses_pass() {
        assert!(is_public_ip(&v4(8, 8, 8, 8)));
        assert!(is_public_ip(&v4(93, 184, 216, 34)));
        assert!(is_public_ip(&v4(172, 32, 0, 1)));
        assert!(is_public_ip(&v4(100, 128, 0, 1)));
        assert!(is_public_ip(
            &"2606:4700:4700::1111".parse::<IpAddr>().unwrap()
        ));
    }

    #[test]
    fn refused_ipv4_ranges_fail() {
        for ip in [
            v4(127, 0, 0, 1),
            v4(10, 1, 2, 3),
            v4(192, 168, 1, 5),
            v4(172, 16, 0, 9),
            v4(172, 31, 255, 255),
            v4(169, 254, 1, 1),
            v4(100, 64, 0, 1),
            v4(100, 69, 46, 95),
            v4(100, 127, 255, 255),
            v4(0, 0, 0, 0),
            v4(224, 0, 0, 1),
            v4(255, 255, 255, 255),
            v4(192, 0, 0, 8),
            v4(198, 18, 0, 1),
            v4(198, 19, 255, 1),
        ] {
            assert!(!is_public_ip(&ip), "{ip} should be refused");
        }
    }

    #[test]
    fn refused_ipv6_ranges_fail() {
        for text in [
            "::1",
            "::",
            "fe80::1",
            "febf::1",
            "fc00::1",
            "fd12:3456::1",
            "ff02::1",
            "::ffff:127.0.0.1",
            "::ffff:100.64.0.1",
            "::ffff:192.168.0.1",
            "::10.0.0.1",
            "::100.64.0.1",
        ] {
            let ip: IpAddr = text.parse().unwrap();
            assert!(!is_public_ip(&ip), "{text} should be refused");
        }
        let mapped_public: IpAddr = "::ffff:8.8.8.8".parse().unwrap();
        assert!(is_public_ip(&mapped_public));
        let _ = Ipv6Addr::LOCALHOST;
    }

    #[test]
    fn check_url_accepts_public_https() {
        assert!(check_url("https://example.com/page", &[v4(93, 184, 216, 34)], &[]).is_ok());
    }

    #[test]
    fn check_url_refuses_file_scheme() {
        let err = check_url("file:///etc/passwd", &[v4(8, 8, 8, 8)], &[]).unwrap_err();
        assert!(err.contains("not file"), "{err}");
    }

    #[test]
    fn check_url_refuses_one_bad_address_among_good() {
        let err = check_url(
            "https://example.com/",
            &[v4(8, 8, 8, 8), v4(127, 0, 0, 1)],
            &[],
        )
        .unwrap_err();
        assert!(err.contains("not a public address"), "{err}");
    }

    #[test]
    fn allowed_hosts_suffix_match_and_mismatch() {
        let allowed = vec!["example.com".to_string()];
        assert!(check_url("https://example.com/", &[v4(8, 8, 8, 8)], &allowed).is_ok());
        assert!(check_url("https://docs.example.com/", &[v4(8, 8, 8, 8)], &allowed).is_ok());
        let err = check_url("https://notexample.com/", &[v4(8, 8, 8, 8)], &allowed).unwrap_err();
        assert!(err.contains("not on the allowed hosts list"), "{err}");
        let err = check_url("https://other.org/", &[v4(8, 8, 8, 8)], &allowed).unwrap_err();
        assert!(err.contains("not on the allowed hosts list"), "{err}");
    }
}
