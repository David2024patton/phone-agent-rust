//! Incremental parser for an Anthropic messages SSE
//! stream, the second wire the harness pool speaks.
//!
//! Same contract as the chat parser in `sse`: raw bytes
//! go in through [`AnthropicSseParser::feed`] in whatever
//! chunks the network hands over, and [`ChunkFact`]s come
//! out, so the stream session above this parser never
//! knows which wire it is reading.
//!
//! Anthropic sends pairs of lines: an `event:` line naming
//! what follows, then a `data:` line carrying the JSON
//! (which repeats the name in its own `type` field). The
//! events this parser understands:
//!
//! - `message_start`: carries the prompt token count.
//! - `content_block_start`: a `tool_use` block registers
//!   a tool call at that block index, with its id and name.
//! - `content_block_delta`: `text_delta` is answer text,
//!   `input_json_delta` is a tool call arguments fragment
//!   at the block index, and `thinking_delta` is reasoning
//!   (flagged as present, its text dropped, exactly like
//!   the chat wire's reasoning).
//! - `message_delta`: the stop reason and the completion
//!   token count.
//! - `message_stop`: the stream is done.
//!
//! Unknown events and malformed JSON lines are ignored,
//! never a panic.

use crate::sse::{ChunkFact, ToolCallDelta, Usage};

/// A stateful SSE parser for one Anthropic stream.
#[derive(Debug, Default)]
pub struct AnthropicSseParser {
    /// Bytes not yet terminated by a newline.
    buf: Vec<u8>,
    /// The name on the last `event:` line, used when a
    /// data payload does not repeat it.
    pending_event: String,
    /// Raw input tokens from `message_start`, held so the
    /// `message_delta` usage fact can carry the full
    /// count, not just the completion half. Raw means this
    /// wire's own count, which excludes the cache reads
    /// and writes; `folded_prompt` adds those back for the
    /// counts the session reports.
    prompt_tokens: u64,
    /// The cache split from the stream's usage objects,
    /// held with the prompt count for the same reason:
    /// cache reads and cache writes from `message_start`
    /// (or a later usage object that repeats them). This
    /// wire counts its input tokens EXCLUDING the cache
    /// reads and writes, so the prompt total the session
    /// reports folds all three together, the convention
    /// the NG15 pricing reads (cached inside the prompt).
    cached_tokens: Option<u64>,
    /// Cache-write tokens, held like the reads.
    cache_write_tokens: Option<u64>,
}

impl AnthropicSseParser {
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
            if let Some(fact) = self.parse_line(&line) {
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
        self.parse_line(&line).into_iter().collect()
    }

    /// Record the cache split a usage object carries:
    /// `cache_read_input_tokens` and
    /// `cache_creation_input_tokens`, each only when the
    /// object names it, so an object that reports neither
    /// leaves the held split untouched.
    fn absorb_cache_split(&mut self, usage: Option<&serde_json::Value>) {
        let Some(usage) = usage else { return };
        if let Some(read) = usage
            .get("cache_read_input_tokens")
            .and_then(|n| n.as_u64())
        {
            self.cached_tokens = Some(read);
        }
        if let Some(write) = usage
            .get("cache_creation_input_tokens")
            .and_then(|n| n.as_u64())
        {
            self.cache_write_tokens = Some(write);
        }
    }

    /// The prompt total the session reports: this wire's
    /// raw input count plus the cache reads and writes it
    /// excludes, so the cached counts sit inside the
    /// prompt total (the NG15 pricing convention).
    fn folded_prompt(&self) -> u64 {
        self.prompt_tokens
            + self.cached_tokens.unwrap_or(0)
            + self.cache_write_tokens.unwrap_or(0)
    }

    /// Parse one complete line into a fact, or `None` for
    /// lines that carry no chunk: blanks, `event:` lines
    /// (recorded for the data line after them), unknown
    /// events, and lines that do not decode or parse.
    fn parse_line(&mut self, line: &[u8]) -> Option<ChunkFact> {
        let text = std::str::from_utf8(line).ok()?.trim();
        if text.is_empty() {
            self.pending_event.clear();
            return None;
        }
        if let Some(event) = text.strip_prefix("event:") {
            self.pending_event = event.trim().to_owned();
            return None;
        }
        let data = text.strip_prefix("data:")?.trim();
        if data.is_empty() {
            return None;
        }
        let v: serde_json::Value = serde_json::from_str(data).ok()?;
        let kind = v
            .get("type")
            .and_then(|t| t.as_str())
            .unwrap_or(&self.pending_event)
            .to_owned();
        match kind.as_str() {
            "message_start" => {
                let usage = v.pointer("/message/usage");
                let input = usage
                    .and_then(|u| u.get("input_tokens"))
                    .and_then(|n| n.as_u64())
                    .unwrap_or(0);
                self.absorb_cache_split(usage);
                self.prompt_tokens = input;
                let prompt = self.folded_prompt();
                Some(ChunkFact {
                    usage: Some(Usage {
                        prompt_tokens: prompt,
                        completion_tokens: 0,
                        total_tokens: prompt,
                        cached_tokens: self.cached_tokens,
                        cache_write_tokens: self.cache_write_tokens,
                        reasoning_tokens: None,
                    }),
                    ..ChunkFact::default()
                })
            }
            "content_block_start" => {
                let block = v.get("content_block")?;
                if block.get("type").and_then(|t| t.as_str()) != Some("tool_use") {
                    return None;
                }
                Some(ChunkFact {
                    tool_calls: vec![ToolCallDelta {
                        index: v.get("index").and_then(|n| n.as_u64()).unwrap_or(0),
                        id: block.get("id").and_then(|i| i.as_str()).map(str::to_owned),
                        name: block
                            .get("name")
                            .and_then(|n| n.as_str())
                            .map(str::to_owned),
                        arguments: String::new(),
                    }],
                    ..ChunkFact::default()
                })
            }
            "content_block_delta" => {
                let delta = v.get("delta")?;
                let index = v.get("index").and_then(|n| n.as_u64()).unwrap_or(0);
                match delta.get("type").and_then(|t| t.as_str()) {
                    Some("text_delta") => {
                        let text = delta.get("text").and_then(|t| t.as_str())?;
                        let mut fact = ChunkFact::default();
                        fact.content.extend_from_slice(text.as_bytes());
                        Some(fact)
                    }
                    Some("input_json_delta") => Some(ChunkFact {
                        tool_calls: vec![ToolCallDelta {
                            index,
                            id: None,
                            name: None,
                            arguments: delta
                                .get("partial_json")
                                .and_then(|a| a.as_str())
                                .unwrap_or("")
                                .to_owned(),
                        }],
                        ..ChunkFact::default()
                    }),
                    Some("thinking_delta") => Some(ChunkFact {
                        reasoning_present: true,
                        reasoning_bytes: delta
                            .get("thinking")
                            .and_then(|t| t.as_str())
                            .map(|t| t.len())
                            .unwrap_or(0),
                        ..ChunkFact::default()
                    }),
                    _ => None,
                }
            }
            "message_delta" => {
                let mut fact = ChunkFact::default();
                if let Some(reason) = v.pointer("/delta/stop_reason").and_then(|r| r.as_str()) {
                    fact.finish_reason = Some(reason.to_owned());
                }
                if let Some(output) = v.pointer("/usage/output_tokens").and_then(|n| n.as_u64()) {
                    // A message_delta usage object can repeat
                    // the input side (newer shapes carry the
                    // cache split here too); absorb it before
                    // folding the counts together.
                    let usage = v.pointer("/usage");
                    if let Some(input) = usage
                        .and_then(|u| u.get("input_tokens"))
                        .and_then(|n| n.as_u64())
                    {
                        self.prompt_tokens = input;
                    }
                    self.absorb_cache_split(usage);
                    let prompt = self.folded_prompt();
                    fact.usage = Some(Usage {
                        prompt_tokens: prompt,
                        completion_tokens: output,
                        total_tokens: prompt + output,
                        cached_tokens: self.cached_tokens,
                        cache_write_tokens: self.cache_write_tokens,
                        reasoning_tokens: None,
                    });
                }
                Some(fact)
            }
            "message_stop" => Some(ChunkFact {
                done: true,
                ..ChunkFact::default()
            }),
            _ => None,
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    fn feed_all(pieces: &[&[u8]]) -> Vec<ChunkFact> {
        let mut p = AnthropicSseParser::new();
        let mut facts = Vec::new();
        for piece in pieces {
            facts.extend(p.feed(piece));
        }
        facts.extend(p.finish());
        facts
    }

    pub(crate) const CANNED_STREAM: &[u8] = concat!(
        "event: message_start\n",
        "data: {\"type\":\"message_start\",\"message\":{\"usage\":{\"input_tokens\":11,\"output_tokens\":1}}}\n\n",
        "event: content_block_start\n",
        "data: {\"type\":\"content_block_start\",\"index\":0,\"content_block\":{\"type\":\"text\",\"text\":\"\"}}\n\n",
        "event: content_block_delta\n",
        "data: {\"type\":\"content_block_delta\",\"index\":0,\"delta\":{\"type\":\"text_delta\",\"text\":\"Let me check. \"}}\n\n",
        "event: content_block_start\n",
        "data: {\"type\":\"content_block_start\",\"index\":1,\"content_block\":{\"type\":\"tool_use\",\"id\":\"toolu_1\",\"name\":\"lookup_weather\",\"input\":{}}}\n\n",
        "event: content_block_delta\n",
        "data: {\"type\":\"content_block_delta\",\"index\":1,\"delta\":{\"type\":\"input_json_delta\",\"partial_json\":\"{\\\"city\\\":\"}}\n\n",
        "event: content_block_delta\n",
        "data: {\"type\":\"content_block_delta\",\"index\":1,\"delta\":{\"type\":\"input_json_delta\",\"partial_json\":\"\\\"Louisville\\\"}\"}}\n\n",
        "event: message_delta\n",
        "data: {\"type\":\"message_delta\",\"delta\":{\"stop_reason\":\"tool_use\"},\"usage\":{\"output_tokens\":7}}\n\n",
        "event: message_stop\n",
        "data: {\"type\":\"message_stop\"}\n\n",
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
        assert_eq!(calls[0].id.as_deref(), Some("toolu_1"));
        assert_eq!(calls[0].name.as_deref(), Some("lookup_weather"));
        let arguments: String = calls.iter().map(|c| c.arguments.as_str()).collect();
        assert_eq!(arguments, "{\"city\":\"Louisville\"}");
        let finish = facts.iter().find_map(|f| f.finish_reason.clone());
        assert_eq!(finish.as_deref(), Some("tool_use"));
        let usage = facts.iter().filter_map(|f| f.usage).next_back();
        assert_eq!(
            usage,
            Some(Usage {
                prompt_tokens: 11,
                completion_tokens: 7,
                total_tokens: 18,
                ..Usage::default()
            })
        );
        assert!(facts.iter().any(|f| f.done));
    }

    #[test]
    fn thinking_delta_is_flagged_never_carried() {
        let facts = feed_all(&[
            b"event: content_block_delta\ndata: {\"type\":\"content_block_delta\",\"index\":0,\"delta\":{\"type\":\"thinking_delta\",\"thinking\":\"secret plan\"}}\n\n",
        ]);
        assert_eq!(facts.len(), 1);
        assert!(facts[0].reasoning_present);
        assert!(facts[0].content.is_empty());
        // The byte count rides along ("secret plan" is 11
        // bytes); the text itself never does.
        assert_eq!(facts[0].reasoning_bytes, 11);
    }

    #[test]
    fn cache_split_folds_into_the_prompt_total() {
        // This wire's input_tokens excludes cache reads and
        // writes: 100 input + 900 read + 50 written is a
        // 1,050-token prompt with a 900/50 split, and the
        // message_delta completion completes the count.
        let facts = feed_all(&[
            b"event: message_start\ndata: {\"type\":\"message_start\",\"message\":{\"usage\":{\"input_tokens\":100,\"cache_read_input_tokens\":900,\"cache_creation_input_tokens\":50,\"output_tokens\":1}}}\n\n",
            b"event: message_delta\ndata: {\"type\":\"message_delta\",\"delta\":{\"stop_reason\":\"end_turn\"},\"usage\":{\"output_tokens\":42}}\n\n",
        ]);
        let usage = facts
            .iter()
            .filter_map(|f| f.usage)
            .next_back()
            .expect("usage lands");
        assert_eq!(usage.prompt_tokens, 1050);
        assert_eq!(usage.completion_tokens, 42);
        assert_eq!(usage.total_tokens, 1092);
        assert_eq!(usage.cached_tokens, Some(900));
        assert_eq!(usage.cache_write_tokens, Some(50));
        // No cache keys anywhere: the split stays
        // unreported, and the prompt is the raw input.
        let facts = feed_all(&[
            b"event: message_start\ndata: {\"type\":\"message_start\",\"message\":{\"usage\":{\"input_tokens\":11,\"output_tokens\":1}}}\n\n",
            b"event: message_delta\ndata: {\"type\":\"message_delta\",\"delta\":{\"stop_reason\":\"end_turn\"},\"usage\":{\"output_tokens\":7}}\n\n",
        ]);
        let usage = facts
            .iter()
            .filter_map(|f| f.usage)
            .next_back()
            .expect("usage lands");
        assert_eq!(usage.prompt_tokens, 11);
        assert_eq!(usage.cached_tokens, None);
        assert_eq!(usage.cache_write_tokens, None);
    }

    #[test]
    fn unknown_events_and_bad_json_are_ignored() {
        let facts = feed_all(&[
            b"event: ping\ndata: {\"type\":\"ping\"}\n\n",
            b"event: content_block_delta\ndata: not json\n\n",
            b"event: something_new\ndata: {\"type\":\"something_new\",\"x\":1}\n\n",
        ]);
        assert!(facts.is_empty());
    }

    #[test]
    fn line_split_across_feeds_parses_once() {
        let mut p = AnthropicSseParser::new();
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
