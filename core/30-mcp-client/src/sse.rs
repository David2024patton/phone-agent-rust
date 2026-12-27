//! Server-sent events parsing, shared by the Streamable
//! HTTP transport (whose POST replies may arrive as an
//! SSE stream) and the legacy HTTP+SSE transport (whose
//! whole inbound side is one SSE stream).

/// Parse a complete SSE body into (event, data) pairs,
/// one per blank-line block. Data lines join with
/// newlines; a line's one leading space after `data:` is
/// stripped, per the SSE rules the original follows.
pub fn sse_events(body: &str) -> Vec<(Option<String>, String)> {
    let mut out: Vec<(Option<String>, String)> = Vec::new();
    let mut event: Option<String> = None;
    let mut data = String::new();
    let normalized = body.replace("\r\n", "\n").replace('\r', "\n");
    for line in normalized.split('\n') {
        if line.is_empty() {
            if !data.is_empty() {
                out.push((event.take(), std::mem::take(&mut data)));
            } else {
                event = None;
            }
        } else if let Some(rest) = line.strip_prefix("event:") {
            event = Some(rest.trim().to_string());
        } else if let Some(rest) = line.strip_prefix("data:") {
            if !data.is_empty() {
                data.push('\n');
            }
            data.push_str(rest.strip_prefix(' ').unwrap_or(rest));
        }
    }
    if !data.is_empty() {
        out.push((event.take(), data));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_events_and_multiline_data() {
        let body =
            "event: endpoint\ndata: /messages?session=1\n\ndata: {\"a\":1}\ndata: {\"b\":2}\n\n";
        let events = sse_events(body);
        assert_eq!(events.len(), 2);
        assert_eq!(events[0].0.as_deref(), Some("endpoint"));
        assert_eq!(events[0].1, "/messages?session=1");
        assert_eq!(events[1].0, None);
        assert_eq!(events[1].1, "{\"a\":1}\n{\"b\":2}");
    }

    #[test]
    fn crlf_and_trailing_block_without_blank_line() {
        let events = sse_events("data: one\r\n\r\ndata: two");
        assert_eq!(events.len(), 2);
        assert_eq!(events[1].1, "two");
    }

    #[test]
    fn empty_body_yields_nothing() {
        assert!(sse_events("").is_empty());
        assert!(sse_events("\n\n").is_empty());
    }
}
