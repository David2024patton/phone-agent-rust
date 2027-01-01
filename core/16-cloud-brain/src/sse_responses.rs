//! Incremental parser for an OpenAI responses SSE
//! stream, the third wire the harness pool speaks.
//!
//! Same contract as the chat parser in `sse`: raw bytes
//! go in through [`ResponsesSseParser::feed`], and
//! [`ChunkFact`]s come out. This wire is data-only (no
//! `event:` lines); every data payload names itself in
//! its `type` field. The events this parser understands:
//!
//! - `response.output_text.delta`: answer text.
//! - `response.output_item.added`: an item of type
//!   `function_call` registers a tool call at its
//!   `output_index`, with its call id and name.
//! - `response.function_call_arguments.delta`: a tool
//!   call arguments fragment at its `output_index`.
//! - `response.reasoning_summary_text.delta`: reasoning
//!   summary text, reported as presence and a byte count
//!   only, never carried as text.
//! - `response.completed`: the final usage counts, a
//!   "stop" finish, and done.
//!
//! Everything else (`response.output_text.done`, item
//! done events, lifecycle noise) and malformed JSON lines
//! are ignored, never a panic.

use crate::sse::{ChunkFact, ToolCallDelta, Usage};

/// A stateful SSE parser for one responses stream.
#[derive(Debug, Default)]
pub struct ResponsesSseParser {
    /// Bytes not yet terminated by a newline.
    buf: Vec<u8>,
}

impl ResponsesSseParser {
    /// A fresh parser with an empty buffer.
    pub fn new() -> Self {
        Self::default()
    }

    /// Feed raw bytes; returns the facts from every line
    /// that completed during this feed, in order.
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

/// Parse one complete line into a fact, or `None` for
/// lines that carry no chunk: blanks, `event:` lines,
/// ignored event types, and lines that do not decode or
/// do not parse.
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
    match v.get("type").and_then(|t| t.as_str()) {
        Some("response.output_text.delta") => {
            let delta = v.get("delta").and_then(|d| d.as_str())?;
            let mut fact = ChunkFact::default();
            fact.content.extend_from_slice(delta.as_bytes());
            Some(fact)
        }
        Some("response.output_item.added") => {
            let item = v.get("item")?;
            if item.get("type").and_then(|t| t.as_str()) != Some("function_call") {
                return None;
            }
            let id = item
                .get("call_id")
                .and_then(|i| i.as_str())
                .or_else(|| item.get("id").and_then(|i| i.as_str()));
            Some(ChunkFact {
                tool_calls: vec![ToolCallDelta {
                    index: v.get("output_index").and_then(|n| n.as_u64()).unwrap_or(0),
                    id: id.map(str::to_owned),
                    name: item.get("name").and_then(|n| n.as_str()).map(str::to_owned),
                    arguments: String::new(),
                }],
                ..ChunkFact::default()
            })
        }
        Some("response.function_call_arguments.delta") => Some(ChunkFact {
            tool_calls: vec![ToolCallDelta {
                index: v.get("output_index").and_then(|n| n.as_u64()).unwrap_or(0),
                id: None,
                name: None,
                arguments: v
                    .get("delta")
                    .and_then(|d| d.as_str())
                    .unwrap_or("")
                    .to_owned(),
            }],
            ..ChunkFact::default()
        }),
        Some("response.reasoning_summary_text.delta") => {
            // Reasoning summary text: presence and byte
            // count only, never carried as text.
            let delta = v.get("delta").and_then(|d| d.as_str()).unwrap_or("");
            Some(ChunkFact {
                reasoning_present: !delta.is_empty(),
                reasoning_bytes: delta.len(),
                ..ChunkFact::default()
            })
        }
        Some("response.completed") => {
            let usage = v.pointer("/response/usage");
            Some(ChunkFact {
                usage: usage.map(|u| Usage {
                    prompt_tokens: u.get("input_tokens").and_then(|n| n.as_u64()).unwrap_or(0),
                    completion_tokens: u.get("output_tokens").and_then(|n| n.as_u64()).unwrap_or(0),
                    total_tokens: u.get("total_tokens").and_then(|n| n.as_u64()).unwrap_or(0),
                    cached_tokens: u
                        .pointer("/input_tokens_details/cached_tokens")
                        .and_then(|n| n.as_u64()),
                    cache_write_tokens: None,
                    reasoning_tokens: u
                        .pointer("/output_tokens_details/reasoning_tokens")
                        .and_then(|n| n.as_u64()),
                }),
                finish_reason: Some("stop".to_owned()),
                done: true,
                ..ChunkFact::default()
            })
        }
        _ => None,
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    fn feed_all(pieces: &[&[u8]]) -> Vec<ChunkFact> {
        let mut p = ResponsesSseParser::new();
        let mut facts = Vec::new();
        for piece in pieces {
            facts.extend(p.feed(piece));
        }
        facts.extend(p.finish());
        facts
    }

    pub(crate) const CANNED_STREAM: &[u8] = concat!(
        "data: {\"type\":\"response.created\",\"response\":{\"id\":\"resp_1\"}}\n\n",
        "data: {\"type\":\"response.output_item.added\",\"output_index\":0,\"item\":{\"type\":\"message\",\"id\":\"msg_1\"}}\n\n",
        "data: {\"type\":\"response.output_text.delta\",\"output_index\":0,\"delta\":\"Let me check. \"}\n\n",
        "data: {\"type\":\"response.output_text.done\",\"output_index\":0,\"text\":\"Let me check. \"}\n\n",
        "data: {\"type\":\"response.output_item.added\",\"output_index\":1,\"item\":{\"type\":\"function_call\",\"call_id\":\"call_1\",\"name\":\"lookup_weather\",\"arguments\":\"\"}}\n\n",
        "data: {\"type\":\"response.function_call_arguments.delta\",\"output_index\":1,\"delta\":\"{\\\"city\\\":\"}\n\n",
        "data: {\"type\":\"response.function_call_arguments.delta\",\"output_index\":1,\"delta\":\"\\\"Louisville\\\"}\"}\n\n",
        "data: {\"type\":\"response.completed\",\"response\":{\"usage\":{\"input_tokens\":11,\"output_tokens\":7,\"total_tokens\":18}}}\n\n",
    )
    .as_bytes();

    #[test]
    fn canned_stream_yields_text_tool_call_and_usage() {
        let facts = feed_all(&[CANNED_STREAM]);
        let content: Vec<u8> = facts.iter().flat_map(|f| f.content.clone()).collect();
        assert_eq!(content, b"Let me check. ");
        let calls: Vec<&ToolCallDelta> = facts.iter().flat_map(|f| &f.tool_calls).collect();
        assert_eq!(calls.len(), 3);
        assert_eq!(calls[0].index, 1);
        assert_eq!(calls[0].id.as_deref(), Some("call_1"));
        assert_eq!(calls[0].name.as_deref(), Some("lookup_weather"));
        let arguments: String = calls.iter().map(|c| c.arguments.as_str()).collect();
        assert_eq!(arguments, "{\"city\":\"Louisville\"}");
        let last = facts.last().expect("completed fact lands");
        assert!(last.done);
        assert_eq!(last.finish_reason.as_deref(), Some("stop"));
        assert_eq!(
            last.usage,
            Some(Usage {
                prompt_tokens: 11,
                completion_tokens: 7,
                total_tokens: 18,
                ..Usage::default()
            })
        );
    }

    #[test]
    fn completed_usage_carries_the_splits_and_summary_deltas_count_bytes() {
        let facts = feed_all(&[
            b"data: {\"type\":\"response.reasoning_summary_text.delta\",\"delta\":\"plan\"}\n\n",
            b"data: {\"type\":\"response.completed\",\"response\":{\"usage\":{\"input_tokens\":100,\"output_tokens\":40,\"total_tokens\":140,\"input_tokens_details\":{\"cached_tokens\":70},\"output_tokens_details\":{\"reasoning_tokens\":22}}}}\n\n",
        ]);
        assert!(facts[0].reasoning_present);
        assert_eq!(facts[0].reasoning_bytes, 4);
        assert!(facts[0].content.is_empty());
        let usage = facts[1].usage.expect("usage lands");
        assert_eq!(usage.cached_tokens, Some(70));
        assert_eq!(usage.cache_write_tokens, None);
        assert_eq!(usage.reasoning_tokens, Some(22));
    }

    #[test]
    fn item_id_is_the_fallback_when_call_id_is_absent() {
        let facts = feed_all(&[
            b"data: {\"type\":\"response.output_item.added\",\"output_index\":2,\"item\":{\"type\":\"function_call\",\"id\":\"fc_9\",\"name\":\"lookup_time\"}}\n\n",
        ]);
        assert_eq!(facts.len(), 1);
        assert_eq!(facts[0].tool_calls[0].index, 2);
        assert_eq!(facts[0].tool_calls[0].id.as_deref(), Some("fc_9"));
    }

    #[test]
    fn noise_and_bad_json_are_ignored() {
        let facts = feed_all(&[
            b"data: not json\n\n",
            b"event: response.created\ndata: {\"type\":\"response.in_progress\"}\n\n",
        ]);
        assert!(facts.is_empty());
    }

    #[test]
    fn line_split_across_feeds_parses_once() {
        let mut p = ResponsesSseParser::new();
        let mut facts = Vec::new();
        for piece in CANNED_STREAM.chunks(5) {
            facts.extend(p.feed(piece));
        }
        facts.extend(p.finish());
        let content: Vec<u8> = facts.iter().flat_map(|f| f.content.clone()).collect();
        assert_eq!(content, b"Let me check. ");
        assert!(facts.iter().any(|f| f.done));
    }
}
