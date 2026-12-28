//! Reply formatting: chunking and HTML rendering, ported
//! from the original's TelegramFormatting.

/// Split `text` into chunks of at most `limit` characters
/// on line boundaries where one is near, never breaking a
/// surrogate pair. A blank text earns one plain chunk.
/// The original's telegramChunks, ported (char based here,
/// which also keeps every multi byte character whole).
pub fn chunks(text: &str, limit: usize) -> Vec<String> {
    assert!((100..=3_500).contains(&limit));
    if text.trim().is_empty() {
        return vec!["No text response.".to_string()];
    }
    let chars: Vec<char> = text.chars().collect();
    let mut out: Vec<String> = Vec::new();
    let mut start = 0usize;
    while chars.len() - start > limit {
        let window_end = start + limit;
        let mut cut = window_end;
        let mut probe = window_end;
        while probe > start + limit / 2 {
            if chars[probe - 1] == '\n' {
                cut = probe;
                break;
            }
            probe -= 1;
        }
        out.push(chars[start..cut].iter().collect::<String>());
        start = cut;
        while start < chars.len() && chars[start] == '\n' {
            start += 1;
        }
    }
    if start < chars.len() {
        out.push(chars[start..].iter().collect());
    }
    out
}

fn escape(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// Render plain text as Telegram HTML: escape everything,
/// turn fenced blocks into pre, and **bold** into b. The
/// original's telegramHtml, ported.
pub fn html(text: &str) -> String {
    fn paragraph(value: &str) -> String {
        let escaped = escape(value);
        let mut out = String::new();
        let mut rest = escaped.as_str();
        while let Some(open) = rest.find("**") {
            out.push_str(&rest[..open]);
            let after = &rest[open + 2..];
            match after.find("**") {
                Some(close) => {
                    out.push_str("<b>");
                    out.push_str(&after[..close]);
                    out.push_str("</b>");
                    rest = &after[close + 2..];
                }
                None => {
                    out.push_str("**");
                    rest = after;
                }
            }
        }
        out.push_str(rest);
        out
    }
    let mut out = String::new();
    let mut rest = text;
    while let Some(fence) = rest.find("```") {
        out.push_str(&paragraph(&rest[..fence]));
        let after_open = &rest[fence + 3..];
        let body_start = after_open.find('\n').map(|i| i + 1).unwrap_or(0);
        let body = &after_open[body_start..];
        match body.find("```") {
            Some(close) => {
                out.push_str("<pre>");
                out.push_str(&escape(&body[..close]));
                out.push_str("</pre>");
                rest = &body[close + 3..];
            }
            None => {
                out.push_str(&paragraph(&rest[fence..]));
                return out;
            }
        }
    }
    out.push_str(&paragraph(rest));
    out
}

/// Map a provider error line to the original's plain
/// Telegram wording by HTTP status, when it carries one.
pub fn agent_error(text: &str) -> String {
    let trimmed = text.trim();
    let status: Option<u32> = trimmed
        .strip_prefix("HTTP")
        .and_then(|rest| rest.split_whitespace().next())
        .and_then(|word| word.parse().ok());
    match status {
        Some(429) => "The model provider is rate limited. Wait, or choose another model, then retry or resume this saved task.".to_string(),
        Some(401) | Some(403) => "The model provider rejected access. Check its connection in the app, then retry or resume this saved task.".to_string(),
        Some(404) => "The selected model is unavailable. Choose another model and retry or resume this saved task.".to_string(),
        Some(code) if (500..=599).contains(&code) => "The model provider is temporarily unavailable. Retry or resume this saved task when it returns.".to_string(),
        _ => text.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chunks_split_on_lines_and_keep_the_cap() {
        let text = (0..40)
            .map(|i| format!("line {i}"))
            .collect::<Vec<_>>()
            .join("\n");
        let parts = chunks(&text, 100);
        assert!(parts.len() > 1);
        for part in &parts {
            assert!(part.chars().count() <= 100);
        }
        assert_eq!(chunks("  ", 100), vec!["No text response.".to_string()]);
    }

    #[test]
    fn html_escapes_and_formats() {
        assert_eq!(html("a < b & **bold**"), "a &lt; b &amp; <b>bold</b>");
        assert_eq!(html("```rust\nx < y\n```"), "<pre>x &lt; y\n</pre>");
    }

    #[test]
    fn agent_error_maps_statuses() {
        assert!(agent_error("HTTP 429 slow down").contains("rate limited"));
        assert!(agent_error("HTTP 503 down").contains("temporarily unavailable"));
        assert_eq!(agent_error("plain failure"), "plain failure");
    }
}
