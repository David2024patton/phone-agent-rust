//! Pull readable text out of an HTML body: tags, scripts, and
//! styles go away, block elements become line breaks, entities
//! are decoded, and whitespace is collapsed.

/// Extract readable text from HTML.
pub fn extract_text(html: &str) -> String {
    let without_raw = strip_raw_text_elements(html);
    let mut out = String::with_capacity(without_raw.len());
    let mut chars = without_raw.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '<' {
            let mut tag = String::new();
            for t in chars.by_ref() {
                if t == '>' {
                    break;
                }
                tag.push(t);
            }
            let name = tag
                .trim_start_matches('/')
                .split(|c: char| c.is_whitespace() || c == '/')
                .next()
                .unwrap_or("")
                .to_ascii_lowercase();
            if is_block_tag(&name) {
                out.push('\n');
            } else {
                out.push(' ');
            }
        } else {
            out.push(c);
        }
    }
    let decoded = decode_entities(&out);
    collapse_lines(&decoded)
}

/// Remove script and style elements with their contents.
pub fn strip_raw_text_elements(html: &str) -> String {
    let lower = html.to_ascii_lowercase();
    let mut out = String::with_capacity(html.len());
    let mut rest = html;
    let mut rest_lower = lower.as_str();
    loop {
        let script_at = rest_lower.find("<script");
        let style_at = rest_lower.find("<style");
        let (at, tag) = match (script_at, style_at) {
            (Some(a), Some(b)) if a <= b => (a, "script"),
            (Some(a), None) => (a, "script"),
            (_, Some(b)) => (b, "style"),
            (None, None) => break,
        };
        out.push_str(&rest[..at]);
        let close = format!("</{tag}>");
        match rest_lower[at..].find(&close) {
            Some(end) => {
                let skip = at + end + close.len();
                rest = &rest[skip..];
                rest_lower = &rest_lower[skip..];
            }
            None => {
                // An unclosed raw element swallows the rest.
                rest = "";
                break;
            }
        }
    }
    out.push_str(rest);
    out
}

fn is_block_tag(name: &str) -> bool {
    matches!(
        name,
        "p" | "div"
            | "br"
            | "li"
            | "ul"
            | "ol"
            | "tr"
            | "h1"
            | "h2"
            | "h3"
            | "h4"
            | "h5"
            | "h6"
            | "blockquote"
            | "pre"
            | "table"
            | "section"
            | "article"
            | "header"
            | "footer"
    )
}

/// Decode the common HTML entities.
pub fn decode_entities(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        let after = &rest[at..];
        let Some(end) = after.find(';') else {
            out.push_str(after);
            return out;
        };
        let entity = &after[..=end];
        let decoded = match entity {
            "&amp;" => Some("&"),
            "&lt;" => Some("<"),
            "&gt;" => Some(">"),
            "&quot;" => Some("\""),
            "&apos;" => Some("'"),
            "&#39;" => Some("'"),
            "&nbsp;" => Some(" "),
            _ => {
                if let Some(num) = entity
                    .strip_prefix("&#")
                    .and_then(|n| n.strip_suffix(';'))
                    .and_then(|n| n.parse::<u32>().ok())
                    .and_then(char::from_u32)
                {
                    out.push(num);
                    None
                } else {
                    Some(entity)
                }
            }
        };
        if let Some(d) = decoded {
            out.push_str(d);
        }
        rest = &after[end + 1..];
    }
    out.push_str(rest);
    out
}

fn collapse_lines(text: &str) -> String {
    let mut lines = Vec::new();
    for line in text.lines() {
        let collapsed: Vec<&str> = line.split_whitespace().collect();
        if !collapsed.is_empty() {
            lines.push(collapsed.join(" "));
        }
    }
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_tags_scripts_and_styles() {
        let html = "<html><head><style>body { color: red; }</style></head>\
                    <body><p>Hello <b>world</b></p><script>alert(1)</script>\
                    <p>Second&nbsp;line &amp; more</p></body></html>";
        let text = extract_text(html);
        assert_eq!(text, "Hello world\nSecond line & more");
        assert!(!text.contains("alert"));
        assert!(!text.contains("color"));
    }

    #[test]
    fn plain_text_passes_through() {
        assert_eq!(extract_text("just some text"), "just some text");
    }
}
