//! The read_url tool, and the checked fetch flow every
//! network tool shares.
//!
//! Flow: parse the URL, resolve the host, run the address
//! guard, fetch once. A redirect answer starts the whole flow
//! over with the new URL, fresh resolve and fresh guard, at
//! most config.max_redirects hops. The transport never follows
//! redirects itself.

use std::net::IpAddr;

use serde_json::Value;

use crate::config::ToolsConfig;
use crate::net::{FetchReply, Net};
use crate::tools::ChatToolOutcome;
use crate::url_guard::{check_url, parse_url};

/// Character cap on text handed to the model from one page.
pub const RESULT_TEXT_CAP: usize = 8000;

/// Fetch a URL with the guard checked at every hop.
///
/// Guard failures come back as refused outcomes, transport
/// failures as error outcomes.
pub fn fetch_checked(
    start_url: &str,
    config: &ToolsConfig,
    net: &dyn Net,
) -> Result<FetchReply, ChatToolOutcome> {
    let mut url = start_url.to_string();
    let mut hops: u32 = 0;
    loop {
        let (_scheme, host) = match parse_url(&url) {
            Ok(parts) => parts,
            Err(reason) => return Err(ChatToolOutcome::refused(reason)),
        };
        let resolved: Vec<IpAddr> = if let Ok(ip) = host.parse::<IpAddr>() {
            vec![ip]
        } else {
            match net.resolve(&host) {
                Ok(addresses) => addresses,
                Err(reason) => {
                    return Err(ChatToolOutcome::error(format!(
                        "The page could not be fetched: {reason}"
                    )))
                }
            }
        };
        if let Err(reason) = check_url(&url, &resolved, &config.allowed_hosts) {
            return Err(ChatToolOutcome::refused(reason));
        }
        let reply = match net.fetch(&url, config.timeout_ms) {
            Ok(reply) => reply,
            Err(reason) => {
                return Err(ChatToolOutcome::error(format!(
                    "The page could not be fetched: {reason}"
                )))
            }
        };
        if matches!(reply.status, 301 | 302 | 303 | 307 | 308) {
            let Some(location) = reply.location.clone() else {
                return Err(ChatToolOutcome::error(
                    "The page answered with a redirect but no destination.",
                ));
            };
            if hops >= config.max_redirects {
                return Err(ChatToolOutcome::refused(format!(
                    "The page kept redirecting past the limit of {} hops, so the fetch stopped.",
                    config.max_redirects
                )));
            }
            hops += 1;
            url = resolve_redirect(&url, &location);
            continue;
        }
        return Ok(reply);
    }
}

/// Resolve a redirect Location against the URL that sent it.
pub fn resolve_redirect(current: &str, location: &str) -> String {
    let location = location.trim();
    if location.contains("://") {
        return location.to_string();
    }
    let (scheme, rest) = current.split_once("://").unwrap_or(("https", current));
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    if let Some(stripped) = location.strip_prefix("//") {
        return format!("{scheme}://{stripped}");
    }
    if location.starts_with('/') {
        return format!("{scheme}://{authority}{location}");
    }
    // Relative to the directory of the current path.
    let path = rest[authority.len()..]
        .split(['?', '#'])
        .next()
        .unwrap_or("/");
    let dir = path.rfind('/').map(|i| &path[..=i]).unwrap_or("/");
    format!("{scheme}://{authority}{dir}{location}")
}

/// Turn a fetched reply into the text the model reads.
pub fn reply_text(reply: &FetchReply, config: &ToolsConfig) -> (String, bool) {
    let truncated = reply.body.len() > config.max_bytes as usize;
    let body = if truncated {
        &reply.body[..config.max_bytes as usize]
    } else {
        &reply.body[..]
    };
    let raw = String::from_utf8_lossy(body);
    let looks_html = reply.content_type.to_ascii_lowercase().contains("html")
        || raw.trim_start().starts_with('<');
    let mut text = if looks_html {
        crate::text_extract::extract_text(&raw)
    } else {
        raw.trim().to_string()
    };
    let mut capped = false;
    if text.chars().count() > RESULT_TEXT_CAP {
        text = text.chars().take(RESULT_TEXT_CAP).collect();
        capped = true;
    }
    (text, truncated || capped)
}

/// Run the read_url tool.
pub fn run(arguments: &Value, config: &ToolsConfig, net: &dyn Net) -> ChatToolOutcome {
    run_with_budget(arguments, config, net, None)
}

/// Run the read_url tool (ours' web_fetch
/// equivalent), claiming the page on the turn's
/// source budget when one is shared in and the fetch
/// actually returned content.
pub fn run_with_budget(
    arguments: &Value,
    config: &ToolsConfig,
    net: &dyn Net,
    budget: Option<&crate::search_budget::SharedSearchBudget>,
) -> ChatToolOutcome {
    let Some(url) = arguments.get("url").and_then(Value::as_str) else {
        return ChatToolOutcome::error("The read_url tool needs a url to fetch.");
    };
    if let Err(outcome) = check_source(arguments) {
        return outcome;
    }
    match fetch_checked(url, config, net) {
        Ok(reply) => {
            if reply.status >= 400 {
                return ChatToolOutcome::error(format!(
                    "The page answered with status {}, so there was nothing to read.",
                    reply.status
                ));
            }
            let (text, was_cut) = reply_text(&reply, config);
            if text.is_empty() {
                return ChatToolOutcome::ok("The page came back with no readable text.");
            }
            if let Some(budget) = budget {
                if let Ok(mut budget) = budget.lock() {
                    budget.claim_read(url);
                }
            }
            if was_cut {
                ChatToolOutcome::ok(format!(
                    "{text}\n[The page was longer than the limit, so the rest was cut.]"
                ))
            } else {
                ChatToolOutcome::ok(text)
            }
        }
        Err(outcome) => outcome,
    }
}

/// The required provenance argument: every network read names
/// where its target came from. The session asks the user first
/// when the source is context; this crate only checks the
/// argument is present and one of the two words.
pub fn check_source(arguments: &Value) -> Result<(), ChatToolOutcome> {
    match arguments.get("source").and_then(Value::as_str) {
        Some("user_words") | Some("context") => Ok(()),
        _ => Err(ChatToolOutcome::error(
            "This call needs a source argument: user_words or context.",
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::net::FetchReply;
    use crate::test_support::FakeNet;
    use std::net::Ipv4Addr;

    fn public() -> Vec<IpAddr> {
        vec![IpAddr::V4(Ipv4Addr::new(93, 184, 216, 34))]
    }

    fn html_reply(body: &str) -> FetchReply {
        FetchReply {
            status: 200,
            location: None,
            content_type: "text/html".to_string(),
            body: body.as_bytes().to_vec(),
        }
    }

    fn redirect(location: &str) -> FetchReply {
        FetchReply {
            status: 302,
            location: Some(location.to_string()),
            content_type: String::new(),
            body: Vec::new(),
        }
    }

    #[test]
    fn reads_a_public_page_as_text() {
        let mut net = FakeNet::new();
        net.resolve_map.insert("example.com".to_string(), public());
        net.fetch_map.insert(
            "https://example.com/".to_string(),
            html_reply("<p>Hello <b>page</b></p><script>bad()</script>"),
        );
        let out = run(
            &serde_json::json!({"url": "https://example.com/", "source": "user_words"}),
            &ToolsConfig::default(),
            &net,
        );
        assert_eq!(out.text, "Hello page");
        assert_eq!(out.proof, "executed");
    }

    #[test]
    fn literal_private_ip_url_is_refused() {
        let net = FakeNet::new();
        let out = run(
            &serde_json::json!({"url": "http://192.168.1.5/admin", "source": "user_words"}),
            &ToolsConfig::default(),
            &net,
        );
        assert_eq!(out.proof, "refused");
        assert!(out.text.contains("not a public address"), "{}", out.text);
        assert!(net.fetched_urls.borrow().is_empty());
    }

    #[test]
    fn hostname_resolving_private_is_refused() {
        for ip in [
            "127.0.0.1",
            "10.0.0.4",
            "172.16.5.5",
            "100.64.1.1",
            "::1",
            "fe80::1",
            "fd00::1",
        ] {
            let mut net = FakeNet::new();
            net.resolve_map.insert(
                "sneaky.example".to_string(),
                vec![ip.parse::<IpAddr>().unwrap()],
            );
            let out = run(
                &serde_json::json!({"url": "https://sneaky.example/", "source": "context"}),
                &ToolsConfig::default(),
                &net,
            );
            assert_eq!(out.proof, "refused", "{ip}: {}", out.text);
            assert!(net.fetched_urls.borrow().is_empty(), "{ip} was fetched");
        }
    }

    #[test]
    fn one_good_one_bad_address_refuses() {
        let mut net = FakeNet::new();
        net.resolve_map.insert(
            "mixed.example".to_string(),
            vec!["8.8.8.8".parse().unwrap(), "192.168.0.1".parse().unwrap()],
        );
        let out = run(
            &serde_json::json!({"url": "https://mixed.example/", "source": "user_words"}),
            &ToolsConfig::default(),
            &net,
        );
        assert_eq!(out.proof, "refused");
    }

    #[test]
    fn redirect_to_private_is_refused_at_hop_two() {
        let mut net = FakeNet::new();
        net.resolve_map.insert("good.example".to_string(), public());
        net.resolve_map.insert(
            "internal.example".to_string(),
            vec!["10.1.1.1".parse().unwrap()],
        );
        net.fetch_map.insert(
            "https://good.example/".to_string(),
            redirect("https://internal.example/secret"),
        );
        let out = run(
            &serde_json::json!({"url": "https://good.example/", "source": "user_words"}),
            &ToolsConfig::default(),
            &net,
        );
        assert_eq!(out.proof, "refused");
        assert!(out.text.contains("not a public address"), "{}", out.text);
        // Only the first hop was ever fetched.
        assert_eq!(net.fetched_urls.borrow().len(), 1);
    }

    #[test]
    fn redirect_loop_stops_at_the_cap() {
        let config = ToolsConfig {
            max_redirects: 3,
            ..ToolsConfig::default()
        };
        let mut net = FakeNet::new();
        net.resolve_map.insert("loop.example".to_string(), public());
        net.fetch_map.insert(
            "https://loop.example/".to_string(),
            redirect("https://loop.example/"),
        );
        let out = run(
            &serde_json::json!({"url": "https://loop.example/", "source": "user_words"}),
            &config,
            &net,
        );
        assert_eq!(out.proof, "refused");
        assert!(
            out.text.contains("redirecting past the limit"),
            "{}",
            out.text
        );
        // First fetch plus one per allowed hop.
        assert_eq!(net.fetched_urls.borrow().len(), 4);
    }

    #[test]
    fn relative_redirect_is_followed_and_rechecked() {
        let mut net = FakeNet::new();
        net.resolve_map.insert("example.com".to_string(), public());
        net.fetch_map.insert(
            "https://example.com/old/page".to_string(),
            redirect("/new/page"),
        );
        net.fetch_map.insert(
            "https://example.com/new/page".to_string(),
            html_reply("<p>landed</p>"),
        );
        let out = run(
            &serde_json::json!({"url": "https://example.com/old/page", "source": "user_words"}),
            &ToolsConfig::default(),
            &net,
        );
        assert_eq!(out.text, "landed");
    }

    #[test]
    fn body_is_capped_with_a_note() {
        let config = ToolsConfig {
            max_bytes: 10,
            ..ToolsConfig::default()
        };
        let mut net = FakeNet::new();
        net.resolve_map.insert("example.com".to_string(), public());
        net.fetch_map.insert(
            "https://example.com/".to_string(),
            FetchReply {
                status: 200,
                location: None,
                content_type: "text/plain".to_string(),
                body: b"0123456789ABCDEF".to_vec(),
            },
        );
        let out = run(
            &serde_json::json!({"url": "https://example.com/", "source": "user_words"}),
            &config,
            &net,
        );
        assert!(out.text.starts_with("0123456789"), "{}", out.text);
        assert!(out.text.contains("cut"), "{}", out.text);
    }

    #[test]
    fn missing_source_is_an_error() {
        let net = FakeNet::new();
        let out = run(
            &serde_json::json!({"url": "https://example.com/"}),
            &ToolsConfig::default(),
            &net,
        );
        assert!(out.is_error);
        assert!(out.text.contains("source"), "{}", out.text);
    }
}
