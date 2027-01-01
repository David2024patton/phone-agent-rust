//! Incremental parser for server-sent events (SSE) chat
//! streams, the wire format of an OpenAI-style streaming
//! reply.
//!
//! Raw bytes go in through [`SseParser::feed`] in whatever
//! chunks the network hands over; parsed chunk facts come
//! out. Two split hazards are handled here so callers never
//! see them:
//!
//! - A line can split across feeds at any byte. Bytes are
//!   buffered until a newline arrives, so a split line parses
//!   exactly once, whole.
//! - A multi-byte UTF-8 character can split across feeds.
//!   Because parsing waits for whole lines and a line is only
//!   parsed when it decodes as UTF-8, a split character is
//!   held in the buffer, never surfaced as a replacement
//!   character.
//!
//! Reasoning is thought, never answer text: a delta's
//! `reasoning` string (the Kilo shape, where one delta
//! carries both `content` and a separate `reasoning`) is
//! reported only as "reasoning was present". Its text is
//! dropped here, on purpose, so no caller can print it by
//! accident.

/// Token counts reported by the door, when it reports them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Usage {
    /// Tokens in the prompt.
    pub prompt_tokens: u64,
    /// Tokens in the completion.
    pub completion_tokens: u64,
    /// Prompt plus completion, as the door counted it.
    pub total_tokens: u64,
    /// Of the prompt tokens, how many were read from the
    /// prompt cache, when the door reports the split. The
    /// count is part of `prompt_tokens`, never added to it
    /// (the NG15 pricing convention). `None` when the door
    /// reported no cached split at all, which is a different
    /// fact from a reported zero.
    pub cached_tokens: Option<u64>,
    /// Of the prompt tokens, how many were written to the
    /// prompt cache, when the door reports the split. Part
    /// of `prompt_tokens`, like the cached count.
    pub cache_write_tokens: Option<u64>,
    /// Of the completion tokens, how many were reasoning,
    /// when the door reports the split. Part of
    /// `completion_tokens`, never added to it.
    pub reasoning_tokens: Option<u64>,
}

/// One tool call fragment from a single chunk's delta.
///
/// A model builds a tool call across many chunks: the first
/// fragment for an index usually carries the `id` and the
/// function `name`, and the `arguments` string arrives in
/// pieces. This struct is one fragment, exactly as it
/// arrived; assembling fragments by `index` is the stream
/// session's job (see `crate::stream`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ToolCallDelta {
    /// Which tool call this fragment belongs to.
    pub index: u64,
    /// The call id, when this fragment carries one.
    pub id: Option<String>,
    /// The function name, when this fragment carries one.
    pub name: Option<String>,
    /// This chunk's piece of the arguments string. May be
    /// empty; concatenate fragments in arrival order.
    pub arguments: String,
}

/// The facts from one parsed stream chunk.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ChunkFact {
    /// Answer text bytes from this chunk's deltas. May be
    /// empty: many chunks carry reasoning only.
    pub content: Vec<u8>,
    /// Tool call fragments from this chunk's deltas, in the
    /// order they appeared. Empty when the chunk carries no
    /// tool calls.
    pub tool_calls: Vec<ToolCallDelta>,
    /// True when any delta in this chunk carried reasoning
    /// text. The reasoning text itself is never carried here.
    pub reasoning_present: bool,
    /// Bytes of reasoning text this chunk carried, counted
    /// at the parser and then dropped with the text: a
    /// length only, so a caller whose door reports no
    /// reasoning token split can still size an honest
    /// estimate of the thinking. Zero when the chunk
    /// carried no reasoning text (a `reasoning_details`
    /// array with no text counts as present, zero bytes).
    pub reasoning_bytes: usize,
    /// The finish reason ("stop", "length", ...) when a
    /// choice in this chunk finished.
    pub finish_reason: Option<String>,
    /// Token counts, when this chunk carried a usage object.
    pub usage: Option<Usage>,
    /// True when this chunk was the `data: [DONE]` marker.
    pub done: bool,
}

/// A stateful SSE parser for one stream.
#[derive(Debug, Default)]
pub struct SseParser {
    /// Bytes not yet terminated by a newline.
    buf: Vec<u8>,
}

impl SseParser {
    /// A fresh parser with an empty buffer.
    pub fn new() -> Self {
        Self::default()
    }

    /// Feed raw bytes; returns the facts from every line that
    /// completed during this feed, in order.
    pub fn feed(&mut self, bytes: &[u8]) -> Vec<ChunkFact> {
        self.buf.extend_from_slice(bytes);
        let mut facts = Vec::new();
        while let Some(nl) = self.buf.iter().position(|b| *b == b'\n') {
            let line: Vec<u8> = self.buf.drain(..=nl).collect();
            if let Some(fact) = parse_line(&line) {
                facts.push(fact);
            }
        }
        facts
    }

    /// End of stream: parse a trailing line that never got
    /// its newline, if one is buffered.
    pub fn finish(&mut self) -> Vec<ChunkFact> {
        if self.buf.is_empty() {
            return Vec::new();
        }
        let line = std::mem::take(&mut self.buf);
        parse_line(&line).into_iter().collect()
    }
}

/// Parse one complete line into a fact, or `None` for lines
/// that carry no chunk: blanks, comments, `event:` lines, and
/// lines that do not decode or do not parse.
fn parse_line(line: &[u8]) -> Option<ChunkFact> {
    let text = std::str::from_utf8(line).ok()?.trim();
    let data = text.strip_prefix("data:")?.trim();
    if data.is_empty() {
        return None;
    }
    if data == "[DONE]" {
        return Some(ChunkFact {
            done: true,
            ..ChunkFact::default()
        });
    }
    let v: serde_json::Value = serde_json::from_str(data).ok()?;
    let mut fact = ChunkFact::default();
    if let Some(choices) = v.get("choices").and_then(|c| c.as_array()) {
        for choice in choices {
            if let Some(delta) = choice.get("delta") {
                if let Some(content) = delta.get("content").and_then(|c| c.as_str()) {
                    fact.content.extend_from_slice(content.as_bytes());
                }
                fact.reasoning_bytes += delta_reasoning_bytes(delta);
                if delta_has_reasoning(delta) {
                    fact.reasoning_present = true;
                }
                if let Some(calls) = delta.get("tool_calls").and_then(|c| c.as_array()) {
                    for call in calls {
                        fact.tool_calls.push(parse_tool_call_delta(call));
                    }
                }
            }
            if let Some(reason) = choice.get("finish_reason").and_then(|r| r.as_str()) {
                fact.finish_reason = Some(reason.to_owned());
            }
        }
    }
    if let Some(usage) = v.get("usage").filter(|u| u.is_object()) {
        fact.usage = Some(usage_from_chat(usage));
    }
    Some(fact)
}

/// The usage counts from one chat-wire usage object,
/// including the cached and reasoning splits when the
/// object carries them (the `prompt_tokens_details` and
/// `completion_tokens_details` sub-objects). A split the
/// object does not carry stays `None`: not reported is
/// never read as zero.
fn usage_from_chat(usage: &serde_json::Value) -> Usage {
    let detail = |parent: &str, key: &str| -> Option<u64> {
        usage
            .get(parent)
            .and_then(|d| d.get(key))
            .and_then(|n| n.as_u64())
    };
    Usage {
        prompt_tokens: usage
            .get("prompt_tokens")
            .and_then(|n| n.as_u64())
            .unwrap_or(0),
        completion_tokens: usage
            .get("completion_tokens")
            .and_then(|n| n.as_u64())
            .unwrap_or(0),
        total_tokens: usage
            .get("total_tokens")
            .and_then(|n| n.as_u64())
            .unwrap_or(0),
        cached_tokens: detail("prompt_tokens_details", "cached_tokens"),
        cache_write_tokens: detail("prompt_tokens_details", "cache_write_tokens"),
        reasoning_tokens: detail("completion_tokens_details", "reasoning_tokens"),
    }
}

/// Bytes of reasoning text in one delta: the `reasoning`
/// and `reasoning_content` strings, counted and dropped.
/// A `reasoning_details` array carries no plain text here,
/// so it counts zero bytes (its presence is the separate
/// `delta_has_reasoning` fact).
fn delta_reasoning_bytes(delta: &serde_json::Value) -> usize {
    let mut bytes = 0;
    for key in ["reasoning", "reasoning_content"] {
        if let Some(text) = delta.get(key).and_then(|r| r.as_str()) {
            bytes += text.len();
        }
    }
    bytes
}

/// Read one `tool_calls` entry from a delta into a
/// fragment. Missing fields stay absent (`index` defaults
/// to 0, `arguments` to an empty fragment) so a partial
/// entry is carried, never dropped or invented.
fn parse_tool_call_delta(call: &serde_json::Value) -> ToolCallDelta {
    let function = call.get("function");
    ToolCallDelta {
        index: call.get("index").and_then(|n| n.as_u64()).unwrap_or(0),
        id: call.get("id").and_then(|i| i.as_str()).map(str::to_owned),
        name: function
            .and_then(|f| f.get("name"))
            .and_then(|n| n.as_str())
            .map(str::to_owned),
        arguments: function
            .and_then(|f| f.get("arguments"))
            .and_then(|a| a.as_str())
            .unwrap_or("")
            .to_owned(),
    }
}

/// True when a delta carries reasoning text: a non-empty
/// `reasoning` or `reasoning_content` string, or a non-empty
/// `reasoning_details` array. A JSON null is not reasoning.
fn delta_has_reasoning(delta: &serde_json::Value) -> bool {
    for key in ["reasoning", "reasoning_content"] {
        if let Some(text) = delta.get(key).and_then(|r| r.as_str()) {
            if !text.is_empty() {
                return true;
            }
        }
    }
    matches!(
        delta.get("reasoning_details").and_then(|d| d.as_array()),
        Some(details) if !details.is_empty()
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn feed_all(pieces: &[&[u8]]) -> Vec<ChunkFact> {
        let mut p = SseParser::new();
        let mut facts = Vec::new();
        for piece in pieces {
            facts.extend(p.feed(piece));
        }
        facts.extend(p.finish());
        facts
    }

    #[test]
    fn plain_content_chunk() {
        let facts = feed_all(&[
            b"data: {\"choices\":[{\"delta\":{\"content\":\"hi\"},\"finish_reason\":null}]}\n\n",
        ]);
        assert_eq!(facts.len(), 1);
        assert_eq!(facts[0].content, b"hi");
        assert!(!facts[0].reasoning_present);
        assert_eq!(facts[0].finish_reason, None);
        assert!(!facts[0].done);
    }

    #[test]
    fn line_split_across_feeds_parses_once() {
        let line = b"data: {\"choices\":[{\"delta\":{\"content\":\"split\"}}]}\n";
        let mut p = SseParser::new();
        assert!(p.feed(&line[..10]).is_empty());
        assert!(p.feed(&line[10..25]).is_empty());
        let facts = p.feed(&line[25..]);
        assert_eq!(facts.len(), 1);
        assert_eq!(facts[0].content, b"split");
    }

    #[test]
    fn split_multibyte_character_is_held_not_replaced() {
        // The euro sign is 3 bytes (e2 82 ac) inside the JSON
        // string. Feed the stream one byte at a time: the
        // content must come out whole, with no replacement
        // character anywhere.
        let line = "data: {\"choices\":[{\"delta\":{\"content\":\"a\u{20ac}b\"}}]}\n".as_bytes();
        let mut p = SseParser::new();
        let mut facts = Vec::new();
        for byte in line {
            facts.extend(p.feed(&[*byte]));
        }
        assert_eq!(facts.len(), 1);
        assert_eq!(facts[0].content, "a\u{20ac}b".as_bytes());
    }

    #[test]
    fn done_marker_and_empty_content() {
        let facts = feed_all(&[
            b"data: {\"choices\":[{\"delta\":{\"content\":\"\"}}]}\n\n",
            b"data: [DONE]\n\n",
        ]);
        assert_eq!(facts.len(), 2);
        assert!(facts[0].content.is_empty());
        assert!(facts[1].done);
    }

    #[test]
    fn kilo_reasoning_is_flagged_never_carried() {
        // The Kilo shape: one delta carries empty content and
        // a separate reasoning string.
        let facts = feed_all(&[b"data: {\"choices\":[{\"delta\":{\"content\":\"\",\"reasoning\":\"thinking hard\",\"reasoning_details\":[{\"type\":\"reasoning.text\",\"text\":\"thinking hard\"}]},\"finish_reason\":null}]}\n\n"]);
        assert_eq!(facts.len(), 1);
        assert!(facts[0].reasoning_present);
        assert!(
            facts[0].content.is_empty(),
            "reasoning must not leak into content"
        );
    }

    #[test]
    fn null_reasoning_does_not_count() {
        let facts = feed_all(&[b"data: {\"choices\":[{\"delta\":{\"content\":\"x\",\"reasoning\":null},\"finish_reason\":\"stop\"}]}\n\n"]);
        assert!(!facts[0].reasoning_present);
        assert_eq!(facts[0].finish_reason.as_deref(), Some("stop"));
    }

    #[test]
    fn tool_call_delta_is_parsed_as_a_fragment() {
        let facts = feed_all(&[b"data: {\"choices\":[{\"delta\":{\"content\":null,\"tool_calls\":[{\"index\":1,\"id\":\"call_2\",\"type\":\"function\",\"function\":{\"name\":\"lookup\",\"arguments\":\"{\\\"a\\\":\"}}]},\"finish_reason\":null}]}\n\n"]);
        assert_eq!(facts.len(), 1);
        assert_eq!(
            facts[0].tool_calls,
            vec![ToolCallDelta {
                index: 1,
                id: Some("call_2".to_owned()),
                name: Some("lookup".to_owned()),
                arguments: "{\"a\":".to_owned(),
            }]
        );
        assert!(facts[0].content.is_empty());
    }

    #[test]
    fn chunk_without_tool_calls_has_empty_tool_calls() {
        let facts = feed_all(&[b"data: {\"choices\":[{\"delta\":{\"content\":\"hi\"}}]}\n\n"]);
        assert!(facts[0].tool_calls.is_empty());
    }

    #[test]
    fn usage_is_read_when_present() {
        let facts = feed_all(&[b"data: {\"choices\":[],\"usage\":{\"prompt_tokens\":3,\"completion_tokens\":4,\"total_tokens\":7}}\n\n"]);
        assert_eq!(
            facts[0].usage,
            Some(Usage {
                prompt_tokens: 3,
                completion_tokens: 4,
                total_tokens: 7,
                ..Usage::default()
            })
        );
    }

    #[test]
    fn usage_splits_are_read_when_present_and_absent_otherwise() {
        // The details sub-objects ride the usage object;
        // each split is Some only when its key is there.
        let facts = feed_all(&[b"data: {\"choices\":[],\"usage\":{\"prompt_tokens\":100,\"completion_tokens\":40,\"total_tokens\":140,\"prompt_tokens_details\":{\"cached_tokens\":80,\"cache_write_tokens\":5},\"completion_tokens_details\":{\"reasoning_tokens\":25}}}\n\n"]);
        assert_eq!(
            facts[0].usage,
            Some(Usage {
                prompt_tokens: 100,
                completion_tokens: 40,
                total_tokens: 140,
                cached_tokens: Some(80),
                cache_write_tokens: Some(5),
                reasoning_tokens: Some(25),
            })
        );
        // No details objects: the splits stay unreported,
        // never read as zero.
        let facts = feed_all(&[b"data: {\"choices\":[],\"usage\":{\"prompt_tokens\":3,\"completion_tokens\":4,\"total_tokens\":7}}\n\n"]);
        let usage = facts[0].usage.expect("usage read");
        assert_eq!(usage.cached_tokens, None);
        assert_eq!(usage.cache_write_tokens, None);
        assert_eq!(usage.reasoning_tokens, None);
    }

    #[test]
    fn reasoning_bytes_are_counted_and_the_text_dropped() {
        let facts = feed_all(&[
            b"data: {\"choices\":[{\"delta\":{\"reasoning\":\"four five\"}}]}\n\n",
            b"data: {\"choices\":[{\"delta\":{\"reasoning_content\":\"six\"}}]}\n\n",
        ]);
        assert!(facts[0].reasoning_present);
        assert_eq!(facts[0].reasoning_bytes, 9);
        assert_eq!(facts[1].reasoning_bytes, 3);
        assert!(facts.iter().all(|f| f.content.is_empty()));
    }

    #[test]
    fn noise_lines_are_ignored() {
        let facts = feed_all(&[b": a comment\nevent: message\ndata: not json\n\n"]);
        assert!(facts.is_empty());
    }

    #[test]
    fn trailing_line_without_newline_parses_at_finish() {
        let mut p = SseParser::new();
        assert!(p
            .feed(b"data: {\"choices\":[{\"delta\":{\"content\":\"tail\"}}]}")
            .is_empty());
        let facts = p.finish();
        assert_eq!(facts.len(), 1);
        assert_eq!(facts[0].content, b"tail");
    }
}
