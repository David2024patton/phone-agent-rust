//! The render_html tool: sanitize a block of HTML for safe
//! display.
//!
//! An allowlist of formatting tags survives. Script, style,
//! and other active elements are stripped with their contents
//! where they are raw text. Every attribute is stripped except
//! a link href, and an href survives only when it is http or
//! https, gaining rel="noreferrer". No src attribute survives
//! at all, so nothing in the result can load from the network.

use serde_json::Value;

use crate::tools::ChatToolOutcome;

const ALLOWED_TAGS: [&str; 22] = [
    "p",
    "br",
    "b",
    "strong",
    "i",
    "em",
    "ul",
    "ol",
    "li",
    "a",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "blockquote",
    "code",
    "pre",
    "span",
    "div",
    "table",
];

const TABLE_FAMILY: [&str; 5] = ["thead", "tbody", "tfoot", "tr", "td"];

/// Tags dropped with their contents because their content is
/// raw text, not markup.
const RAW_TEXT_TAGS: [&str; 2] = ["script", "style"];

/// Tags dropped whole: the tag and everything inside it.
const DROP_WITH_CONTENTS: [&str; 8] = [
    "iframe", "object", "embed", "form", "button", "textarea", "select", "title",
];

/// Run the render_html tool. The outcome text carries the
/// safe HTML.
pub fn run(arguments: &Value) -> ChatToolOutcome {
    let Some(html) = arguments.get("html").and_then(Value::as_str) else {
        return ChatToolOutcome::error("The render_html tool needs a block of HTML to clean.");
    };
    let (safe, _plain) = sanitize_html(html);
    ChatToolOutcome::ok(safe)
}

/// Sanitize HTML, returning the safe HTML and its plain text.
pub fn sanitize_html(html: &str) -> (String, String) {
    let mut safe = String::with_capacity(html.len());
    let mut plain = String::new();
    let mut rest = html;
    // Stack of dropped elements whose contents are being
    // skipped, by tag name, with nesting depth.
    let mut drop_depth: Vec<(String, usize)> = Vec::new();

    while !rest.is_empty() {
        let Some(lt) = rest.find('<') else {
            if drop_depth.is_empty() {
                push_text(&mut safe, &mut plain, rest);
            }
            break;
        };
        if lt > 0 && drop_depth.is_empty() {
            push_text(&mut safe, &mut plain, &rest[..lt]);
        }
        rest = &rest[lt..];
        let Some(gt) = rest.find('>') else {
            break;
        };
        let tag_text = &rest[1..gt];
        rest = &rest[gt + 1..];
        let tag = parse_tag(tag_text);

        if RAW_TEXT_TAGS.contains(&tag.name.as_str()) {
            if !tag.closing {
                // Skip to the matching close tag.
                let close = format!("</{}>", tag.name);
                let lower = rest.to_ascii_lowercase();
                match lower.find(&close) {
                    Some(at) => {
                        rest = &rest[at + close.len()..];
                    }
                    None => break,
                }
            }
            continue;
        }

        if !drop_depth.is_empty() {
            // Inside a dropped element: track nesting of the
            // same tag, leave on its close.
            let top_name = drop_depth
                .last()
                .map(|(n, _)| n.clone())
                .unwrap_or_default();
            if tag.name == top_name {
                if tag.closing {
                    let depth = &mut drop_depth.last_mut().expect("checked non-empty").1;
                    *depth -= 1;
                    if *depth == 0 {
                        drop_depth.pop();
                    }
                } else if !tag.self_closing {
                    drop_depth.last_mut().expect("checked non-empty").1 += 1;
                }
            }
            continue;
        }

        if DROP_WITH_CONTENTS.contains(&tag.name.as_str()) {
            if !tag.closing && !tag.self_closing {
                drop_depth.push((tag.name.clone(), 1));
            }
            continue;
        }

        if tag.name == "input" || tag.name == "img" {
            if tag.name == "img" && !tag.closing {
                let alt = tag.attr("alt").unwrap_or("");
                if !alt.is_empty() {
                    push_text(&mut safe, &mut plain, alt);
                }
            }
            continue;
        }

        if is_allowed(&tag.name) {
            if tag.closing {
                if tag.name != "br" {
                    safe.push_str(&format!("</{}>", tag.name));
                }
            } else if tag.name == "a" {
                match tag.attr("href") {
                    Some(href) if is_web_href(href) => {
                        safe.push_str(&format!(
                            "<a href=\"{}\" rel=\"noreferrer\">",
                            escape_attr(href)
                        ));
                    }
                    // A bad or missing href drops the tag and
                    // keeps the link text as plain text.
                    _ => {}
                }
            } else if tag.name == "br" {
                safe.push_str("<br>");
                plain.push('\n');
            } else {
                safe.push_str(&format!("<{}>", tag.name));
            }
            continue;
        }
        // Any other tag: drop the tag, keep its text.
    }

    let plain_collapsed = plain
        .lines()
        .map(|line| line.split_whitespace().collect::<Vec<_>>().join(" "))
        .filter(|line| !line.is_empty())
        .collect::<Vec<_>>()
        .join("\n");
    (safe, plain_collapsed)
}

fn is_allowed(name: &str) -> bool {
    ALLOWED_TAGS.contains(&name) || TABLE_FAMILY.contains(&name) || name == "th"
}

fn is_web_href(href: &str) -> bool {
    let lower = href.trim().to_ascii_lowercase();
    lower.starts_with("http://") || lower.starts_with("https://")
}

fn push_text(safe: &mut String, plain: &mut String, text: &str) {
    let decoded = crate::text_extract::decode_entities(text);
    safe.push_str(&escape_text(&decoded));
    plain.push_str(&decoded);
}

fn escape_text(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

fn escape_attr(text: &str) -> String {
    escape_text(text).replace('"', "&quot;")
}

struct Tag {
    name: String,
    closing: bool,
    self_closing: bool,
    attrs: Vec<(String, String)>,
}

impl Tag {
    fn attr(&self, name: &str) -> Option<&str> {
        self.attrs
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, v)| v.as_str())
    }
}

fn parse_tag(text: &str) -> Tag {
    let text = text.trim();
    let (closing, text) = match text.strip_prefix('/') {
        Some(rest) => (true, rest),
        None => (false, text),
    };
    let self_closing = text.ends_with('/');
    let mut parts = text.splitn(2, |c: char| c.is_whitespace() || c == '/');
    let name = parts.next().unwrap_or("").to_ascii_lowercase();
    let attr_text = parts.next().unwrap_or("");
    Tag {
        name,
        closing,
        self_closing,
        attrs: parse_attrs(attr_text),
    }
}

fn parse_attrs(text: &str) -> Vec<(String, String)> {
    let mut attrs = Vec::new();
    let bytes: Vec<char> = text.chars().collect();
    let mut i = 0;
    while i < bytes.len() {
        while i < bytes.len() && (bytes[i].is_whitespace() || bytes[i] == '/') {
            i += 1;
        }
        if i >= bytes.len() {
            break;
        }
        let start = i;
        while i < bytes.len() && bytes[i] != '=' && !bytes[i].is_whitespace() {
            i += 1;
        }
        let name: String = bytes[start..i]
            .iter()
            .collect::<String>()
            .to_ascii_lowercase();
        while i < bytes.len() && bytes[i].is_whitespace() {
            i += 1;
        }
        let mut value = String::new();
        if i < bytes.len() && bytes[i] == '=' {
            i += 1;
            while i < bytes.len() && bytes[i].is_whitespace() {
                i += 1;
            }
            if i < bytes.len() && (bytes[i] == '"' || bytes[i] == '\'') {
                let quote = bytes[i];
                i += 1;
                let vstart = i;
                while i < bytes.len() && bytes[i] != quote {
                    i += 1;
                }
                value = bytes[vstart..i].iter().collect();
                i += 1;
            } else {
                let vstart = i;
                while i < bytes.len() && !bytes[i].is_whitespace() {
                    i += 1;
                }
                value = bytes[vstart..i].iter().collect();
            }
        }
        if !name.is_empty() {
            attrs.push((name, value));
        }
    }
    attrs
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn allowed_formatting_survives() {
        let (safe, plain) = sanitize_html("<p>Hello <b>world</b></p>");
        assert_eq!(safe, "<p>Hello <b>world</b></p>");
        assert_eq!(plain, "Hello world");
    }

    #[test]
    fn script_and_style_are_stripped_with_contents() {
        let (safe, _) =
            sanitize_html("<p>a</p><script>alert(1)</script><style>x{}</style><p>b</p>");
        assert_eq!(safe, "<p>a</p><p>b</p>");
    }

    #[test]
    fn event_handlers_and_src_never_survive() {
        let (safe, _) = sanitize_html("<p onclick=\"evil()\">x</p>");
        assert_eq!(safe, "<p>x</p>");
        let (safe, plain) =
            sanitize_html("<img src=\"https://x.example/a.png\" alt=\"a cat\" onerror=\"evil()\">");
        assert_eq!(safe, "a cat");
        assert_eq!(plain, "a cat");
        assert!(!safe.contains("src"));
    }

    #[test]
    fn good_link_survives_with_noreferrer() {
        let (safe, _) = sanitize_html("<a href=\"https://example.com\" onclick=\"x()\">site</a>");
        assert_eq!(
            safe,
            "<a href=\"https://example.com\" rel=\"noreferrer\">site</a>"
        );
    }

    #[test]
    fn bad_hrefs_drop_to_plain_text() {
        for href in [
            "javascript:alert(1)",
            "data:text/html;base64,AAAA",
            "file:///etc/passwd",
            "intent://scan#Intent",
            "JaVaScRiPt:alert(1)",
        ] {
            let (safe, plain) = sanitize_html(&format!("<a href=\"{href}\">label</a>"));
            assert!(!safe.contains("<a"), "{href} leaked: {safe}");
            assert!(!safe.contains("href"), "{href} leaked: {safe}");
            assert_eq!(plain, "label");
        }
    }

    #[test]
    fn active_elements_are_dropped_with_contents() {
        let (safe, plain) = sanitize_html(
            "<iframe src=\"https://evil.example\">frame text</iframe><form><p>form text</p></form><p>kept</p>",
        );
        assert_eq!(safe, "<p>kept</p>");
        assert_eq!(plain, "kept");
    }

    #[test]
    fn table_family_survives() {
        let (safe, _) = sanitize_html("<table><tr><td colspan=\"2\">cell</td></tr></table>");
        assert_eq!(safe, "<table><tr><td>cell</td></tr></table>");
    }

    #[test]
    fn text_is_escaped() {
        let (safe, _) = sanitize_html("<p>1 &lt; 2 &amp; 3</p>");
        assert_eq!(safe, "<p>1 &lt; 2 &amp; 3</p>");
    }
}
