//! The web_search tool.
//!
//! The query string the model supplied is the only thing sent:
//! the request URL is the configured search endpoint plus the
//! percent encoded query, and nothing else rides along. The
//! endpoint fetch goes through the same resolve and guard flow
//! as any other fetch. Keyed search doors are a later concern:
//! this stage ships the keyless door only, so the config
//! carries no key field at all.
//!
//! Results are parsed from the DuckDuckGo HTML page: result
//! links are anchors with class result__a whose href is a
//! duckduckgo.com/l/?uddg= wrapper around the real target, and
//! snippets sit in elements with class result__snippet.

use serde_json::Value;

use crate::config::ToolsConfig;
use crate::net::Net;
use crate::read_url::{check_source, fetch_checked};
use crate::tools::ChatToolOutcome;

/// One parsed search result.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchResult {
    /// The result title.
    pub title: String,
    /// The real target URL, unwrapped from the redirect door.
    pub url: String,
    /// The snippet text, when the page carried one.
    pub snippet: String,
}

/// Run the web_search tool.
pub fn run(arguments: &Value, config: &ToolsConfig, net: &dyn Net) -> ChatToolOutcome {
    run_with_budget(arguments, config, net, None)
}

/// Run the web_search tool, claiming every returned
/// result URL on the turn's source budget when one is
/// shared in.
pub fn run_with_budget(
    arguments: &Value,
    config: &ToolsConfig,
    net: &dyn Net,
    budget: Option<&crate::search_budget::SharedSearchBudget>,
) -> ChatToolOutcome {
    let Some(query) = arguments.get("query").and_then(Value::as_str) else {
        return ChatToolOutcome::error("The web_search tool needs a query to search for.");
    };
    if query.trim().is_empty() {
        return ChatToolOutcome::error("The web_search tool needs a query to search for.");
    }
    if let Err(outcome) = check_source(arguments) {
        return outcome;
    }
    let request_url = format!("{}?q={}", config.search_endpoint, percent_encode(query));
    match fetch_checked(&request_url, config, net) {
        Ok(reply) => {
            if reply.status >= 400 {
                return ChatToolOutcome::error(format!(
                    "The search page answered with status {}, so the search could not run.",
                    reply.status
                ));
            }
            let html = String::from_utf8_lossy(&reply.body);
            let results = parse_results(&html, config.search_max_results as usize);
            if let Some(budget) = budget {
                if let Ok(mut budget) = budget.lock() {
                    for result in &results {
                        budget.claim_search_result(&result.url);
                    }
                }
            }
            if results.is_empty() {
                return ChatToolOutcome::ok(format!(
                    "No results came back for the search \"{query}\"."
                ));
            }
            let mut text = String::new();
            for (i, result) in results.iter().enumerate() {
                if i > 0 {
                    text.push('\n');
                }
                text.push_str(&format!("{}. {}\n{}", i + 1, result.title, result.url));
                if !result.snippet.is_empty() {
                    text.push_str(&format!("\n{}", result.snippet));
                }
                text.push('\n');
            }
            ChatToolOutcome::ok(text.trim_end().to_string())
        }
        Err(outcome) => outcome,
    }
}

/// Parse search results out of a DuckDuckGo HTML page, capped
/// at `max` results.
pub fn parse_results(html: &str, max: usize) -> Vec<SearchResult> {
    let anchors = elements_with_class(html, "result__a");
    let snippets = elements_with_class(html, "result__snippet");
    let mut results = Vec::new();
    for (i, (href, title_html)) in anchors.into_iter().enumerate() {
        if results.len() >= max {
            break;
        }
        let Some(href) = href else { continue };
        let url = unwrap_target(&href);
        if url.is_empty() {
            continue;
        }
        let snippet = snippets
            .get(i)
            .map(|(_, html)| clean_text(html))
            .unwrap_or_default();
        results.push(SearchResult {
            title: clean_text(&title_html),
            url,
            snippet,
        });
    }
    results
}

/// Find elements whose class attribute contains `class`,
/// returning each element href (when it is an anchor) and its
/// inner HTML, in document order.
fn elements_with_class(html: &str, class: &str) -> Vec<(Option<String>, String)> {
    let mut out = Vec::new();
    let mut rest = html;
    while let Some(lt) = rest.find('<') {
        rest = &rest[lt..];
        let Some(gt) = rest.find('>') else { break };
        let tag_text = &rest[1..gt];
        let after = &rest[gt + 1..];
        let tag_name = tag_text
            .trim_start_matches('/')
            .split(|c: char| c.is_whitespace() || c == '/')
            .next()
            .unwrap_or("")
            .to_ascii_lowercase();
        if tag_name.is_empty() || tag_text.starts_with('/') {
            rest = after;
            continue;
        }
        if !tag_text.contains(class) {
            rest = after;
            continue;
        }
        let href = extract_attr(tag_text, "href");
        let close = format!("</{tag_name}>");
        let lower = after.to_ascii_lowercase();
        match lower.find(&close) {
            Some(end) => {
                out.push((href, after[..end].to_string()));
                rest = &after[end + close.len()..];
            }
            None => {
                out.push((href, String::new()));
                rest = after;
            }
        }
    }
    out
}

fn extract_attr(tag_text: &str, name: &str) -> Option<String> {
    let needle = format!("{name}=");
    let at = tag_text.find(&needle)? + needle.len();
    let rest = &tag_text[at..];
    if let Some(stripped) = rest.strip_prefix('"') {
        stripped.split('"').next().map(|s| s.to_string())
    } else if let Some(stripped) = rest.strip_prefix('\'') {
        stripped.split('\'').next().map(|s| s.to_string())
    } else {
        rest.split(|c: char| c.is_whitespace() || c == '>')
            .next()
            .map(|s| s.to_string())
    }
}

/// Unwrap a DuckDuckGo redirect door href to its real target.
fn unwrap_target(href: &str) -> String {
    let href = if let Some(stripped) = href.strip_prefix("//") {
        format!("https://{stripped}")
    } else {
        href.to_string()
    };
    if let Some(at) = href.find("uddg=") {
        let raw = &href[at + 5..];
        let raw = raw.split('&').next().unwrap_or(raw);
        return percent_decode(raw);
    }
    href
}

fn clean_text(html: &str) -> String {
    crate::text_extract::extract_text(html)
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// Percent encode a query value: unreserved characters pass,
/// everything else becomes %XX of its UTF-8 bytes. A space is
/// %20, never a plus, so the value stays one query parameter.
pub fn percent_encode(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for byte in text.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(byte as char)
            }
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

/// Percent decode a wrapped target URL.
pub fn percent_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out: Vec<u8> = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            let hex = &text[i + 1..i + 3];
            if let Ok(value) = u8::from_str_radix(hex, 16) {
                out.push(value);
                i += 3;
                continue;
            }
        }
        out.push(if bytes[i] == b'+' { b' ' } else { bytes[i] });
        i += 1;
    }
    String::from_utf8_lossy(&out).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::net::FetchReply;
    use crate::test_support::FakeNet;
    use std::net::{IpAddr, Ipv4Addr};

    const FIXTURE: &str = r#"<html><body>
        <div class="result">
          <a class="result__a" href="//duckduckgo.com/l/?uddg=https%3A%2F%2Fexample.com%2Fpage&amp;rut=abc">Example Page</a>
          <a class="result__snippet" href="//duckduckgo.com/l/?uddg=x">The <b>example</b> snippet text.</a>
        </div>
        <div class="result">
          <a class="result__a" href="https://direct.example.org/item">Direct Result</a>
          <div class="result__snippet">Second snippet.</div>
        </div>
        </body></html>"#;

    #[test]
    fn parses_fixture_results_and_unwraps_targets() {
        let results = parse_results(FIXTURE, 5);
        assert_eq!(results.len(), 2);
        assert_eq!(results[0].title, "Example Page");
        assert_eq!(results[0].url, "https://example.com/page");
        assert_eq!(results[0].snippet, "The example snippet text.");
        assert_eq!(results[1].title, "Direct Result");
        assert_eq!(results[1].url, "https://direct.example.org/item");
        assert_eq!(results[1].snippet, "Second snippet.");
    }

    #[test]
    fn cap_limits_results() {
        assert_eq!(parse_results(FIXTURE, 1).len(), 1);
        assert!(parse_results("<html><body>nothing</body></html>", 5).is_empty());
    }

    #[test]
    fn percent_codec_round_trip() {
        assert_eq!(
            percent_encode("pest control & more"),
            "pest%20control%20%26%20more"
        );
        assert_eq!(
            percent_decode("https%3A%2F%2Fexample.com%2Fa%20b"),
            "https://example.com/a b"
        );
    }

    #[test]
    fn search_runs_end_to_end_through_the_guard() {
        let config = ToolsConfig {
            search_endpoint: "https://search.example/html/".to_string(),
            ..ToolsConfig::default()
        };
        let mut net = FakeNet::new();
        net.resolve_map.insert(
            "search.example".to_string(),
            vec![IpAddr::V4(Ipv4Addr::new(8, 8, 8, 8))],
        );
        net.fetch_map.insert(
            "https://search.example/html/?q=alpha%20flux".to_string(),
            FetchReply {
                status: 200,
                location: None,
                content_type: "text/html".to_string(),
                body: FIXTURE.as_bytes().to_vec(),
            },
        );
        let out = run(
            &serde_json::json!({"query": "alpha flux", "source": "user_words"}),
            &config,
            &net,
        );
        assert!(!out.is_error, "{}", out.text);
        assert!(out.text.contains("Example Page"), "{}", out.text);
        assert!(
            out.text.contains("https://example.com/page"),
            "{}",
            out.text
        );
        // The request URL carried only the query.
        assert_eq!(
            net.fetched_urls.borrow().as_slice(),
            ["https://search.example/html/?q=alpha%20flux"]
        );
    }

    #[test]
    fn search_with_no_results_is_a_plain_outcome() {
        let config = ToolsConfig {
            search_endpoint: "https://search.example/html/".to_string(),
            ..ToolsConfig::default()
        };
        let mut net = FakeNet::new();
        net.resolve_map.insert(
            "search.example".to_string(),
            vec![IpAddr::V4(Ipv4Addr::new(8, 8, 8, 8))],
        );
        net.fetch_map.insert(
            "https://search.example/html/?q=zzzz".to_string(),
            FetchReply {
                status: 200,
                location: None,
                content_type: "text/html".to_string(),
                body: b"<html><body>no matches</body></html>".to_vec(),
            },
        );
        let out = run(
            &serde_json::json!({"query": "zzzz", "source": "user_words"}),
            &config,
            &net,
        );
        assert!(!out.is_error);
        assert!(out.text.contains("No results"), "{}", out.text);
    }

    #[test]
    fn search_endpoint_resolving_private_is_refused() {
        let config = ToolsConfig {
            search_endpoint: "https://search.example/html/".to_string(),
            ..ToolsConfig::default()
        };
        let mut net = FakeNet::new();
        net.resolve_map.insert(
            "search.example".to_string(),
            vec![IpAddr::V4(Ipv4Addr::new(127, 0, 0, 1))],
        );
        let out = run(
            &serde_json::json!({"query": "anything", "source": "user_words"}),
            &config,
            &net,
        );
        assert_eq!(out.proof, "refused");
    }
}
