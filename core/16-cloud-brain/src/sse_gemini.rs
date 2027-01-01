//! Incremental parser for Gemini `streamGenerateContent`
//! server-sent events (NG10 R3).
//!
//! A port of the original's Gemini stream handling
//! (`llm/GeminiProvider.kt`), at the level our hidden
//! reasoning design records: a part marked `thought` is
//! reasoning, reported only as "reasoning was present" and
//! never surfaced as text, exactly like the other parsers.
//! The facts differ from the chat wire in three ways:
//!
//! - Parts, not deltas: a chunk's candidate carries whole
//!   parts. A `functionCall` part is a COMPLETE call (name
//!   plus the arguments as a JSON object), so it becomes
//!   one finished [`ToolCallDelta`] whose arguments string
//!   is the object re-serialized; the session assembler
//!   concatenates it as the whole call, the same landing
//!   the responses parser's completed items get. The call
//!   id is the part's own `id` when the door sends one,
//!   else a synthesized `gemini_{name}_{counter}` id, the
//!   original's synthesis.
//! - Usage is CUMULATIVE: `usageMetadata` repeats on
//!   chunks with running totals, so the parser keeps the
//!   latest and the session emits one usage at stream end
//!   (the parser's `usage` fact rides every chunk that
//!   carries one; the session's keep-the-latest rule does
//!   the rest). Completion counts candidates PLUS
//!   thoughts: the door bills thought tokens as output,
//!   and `thoughtsTokenCount` also sets reasoning-present
//!   on the fact, which is how a thoughts-only chunk (no
//!   parts at all) still records that reasoning happened.
//! - There is no `[DONE]` marker on this wire: the chunk
//!   carrying the candidate's `finishReason` is the last
//!   one, and the parser marks it done.
//!
//! An `error` object inside a chunk is ignored here, as
//! the other parsers ignore in-stream error shapes: on
//! our roads a failed request answers with an HTTP status
//! the shell reads before the stream opens.

use serde_json::Value;

use crate::sse::{ChunkFact, ToolCallDelta, Usage};

/// A stateful parser for one Gemini stream. Bytes go in
/// through [`GeminiSseParser::feed`]; parsed chunk facts
/// come out. Line buffering matches the other parsers: a
/// line split across feeds parses exactly once, whole, and
/// a split multi-byte character is held, never surfaced as
/// a replacement character.
#[derive(Debug, Default)]
pub struct GeminiSseParser {
    /// Bytes not yet terminated by a newline.
    buffer: Vec<u8>,
    /// How many function calls this stream has carried so
    /// far: the next call's assembly index, and the suffix
    /// of its synthesized id when the door sends none (the
    /// original's counter starts at 0).
    calls_seen: u64,
}

impl GeminiSseParser {
    pub fn new() -> Self {
        Self::default()
    }

    /// Feed raw bytes; returns the facts of every chunk
    /// completed by this feed, in arrival order.
    pub fn feed(&mut self, bytes: &[u8]) -> Vec<ChunkFact> {
        self.buffer.extend_from_slice(bytes);
        let mut facts = Vec::new();
        while let Some(pos) = self.buffer.iter().position(|&b| b == b'\n') {
            let line: Vec<u8> = self.buffer.drain(..=pos).collect();
            if let Some(fact) = self.parse_line(&line) {
                facts.push(fact);
            }
        }
        facts
    }

    /// End of stream: parse any trailing line that never
    /// got its newline, the other parsers' finish rule.
    pub fn finish(&mut self) -> Vec<ChunkFact> {
        if self.buffer.is_empty() {
            return Vec::new();
        }
        let rest = std::mem::take(&mut self.buffer);
        match self.parse_line(&rest) {
            Some(fact) => vec![fact],
            None => Vec::new(),
        }
    }

    /// Parse one line. Only `data:` lines carry chunks; a
    /// junk line or an undecodable payload yields no fact.
    fn parse_line(&mut self, line: &[u8]) -> Option<ChunkFact> {
        let text = std::str::from_utf8(line).ok()?.trim();
        let payload = text.strip_prefix("data:")?.trim();
        if payload.is_empty() {
            return None;
        }
        let value: Value = serde_json::from_str(payload).ok()?;
        Some(self.fact_from_chunk(&value))
    }

    /// The chunk fact for one decoded chunk object.
    fn fact_from_chunk(&mut self, value: &Value) -> ChunkFact {
        let mut fact = ChunkFact::default();

        if let Some(usage) = value.get("usageMetadata") {
            let prompt = usage
                .get("promptTokenCount")
                .and_then(|v| v.as_u64())
                .unwrap_or(0);
            let candidates = usage
                .get("candidatesTokenCount")
                .and_then(|v| v.as_u64())
                .unwrap_or(0);
            let thoughts = usage
                .get("thoughtsTokenCount")
                .and_then(|v| v.as_u64())
                .unwrap_or(0);
            let completion = candidates + thoughts;
            fact.usage = Some(Usage {
                prompt_tokens: prompt,
                completion_tokens: completion,
                total_tokens: prompt + completion,
                // This wire reports cache reads only (its
                // implicit caching has no write count), and
                // its thoughts count is the reasoning split
                // of the completion. Each split is Some only
                // when its key rode this chunk.
                cached_tokens: usage
                    .get("cachedContentTokenCount")
                    .and_then(|v| v.as_u64()),
                cache_write_tokens: None,
                reasoning_tokens: usage
                    .get("thoughtsTokenCount")
                    .and_then(|v| v.as_u64()),
            });
            if thoughts > 0 {
                fact.reasoning_present = true;
            }
        }

        let Some(candidate) = value
            .get("candidates")
            .and_then(|c| c.as_array())
            .and_then(|c| c.first())
        else {
            return fact;
        };

        if let Some(reason) = candidate.get("finishReason").and_then(|r| r.as_str()) {
            if !reason.is_empty() {
                fact.finish_reason = Some(reason.to_string());
                fact.done = true;
            }
        }

        if let Some(parts) = candidate
            .get("content")
            .and_then(|c| c.get("parts"))
            .and_then(|p| p.as_array())
        {
            for part in parts {
                if let Some(call) = part.get("functionCall") {
                    let name = call
                        .get("name")
                        .and_then(|n| n.as_str())
                        .unwrap_or("")
                        .to_string();
                    let index = self.calls_seen;
                    self.calls_seen += 1;
                    let id = call
                        .get("id")
                        .and_then(|i| i.as_str())
                        .map(|s| s.to_string())
                        .unwrap_or_else(|| format!("gemini_{name}_{index}"));
                    let arguments = call
                        .get("args")
                        .map(|a| a.to_string())
                        .unwrap_or_else(|| "{}".to_string());
                    fact.tool_calls.push(ToolCallDelta {
                        index,
                        id: Some(id),
                        name: Some(name),
                        arguments,
                    });
                    continue;
                }
                let Some(text) = part.get("text").and_then(|t| t.as_str()) else {
                    continue;
                };
                if part.get("thought").and_then(|t| t.as_bool()) == Some(true) {
                    // Reasoning: presence and byte count only,
                    // never text.
                    fact.reasoning_present = true;
                    fact.reasoning_bytes += text.len();
                } else if !text.is_empty() {
                    fact.content.extend_from_slice(text.as_bytes());
                }
            }
        }
        fact
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn feed_all(parser: &mut GeminiSseParser, text: &str) -> Vec<ChunkFact> {
        parser.feed(text.as_bytes())
    }

    #[test]
    fn text_parts_become_answer_text() {
        let mut parser = GeminiSseParser::new();
        let facts = feed_all(
            &mut parser,
            "data: {\"candidates\":[{\"content\":{\"role\":\"model\",\"parts\":[{\"text\":\"Hello \"}]}}]}\n\n\
             data: {\"candidates\":[{\"content\":{\"role\":\"model\",\"parts\":[{\"text\":\"world\"}]},\"finishReason\":\"STOP\"}],\"usageMetadata\":{\"promptTokenCount\":9,\"candidatesTokenCount\":2,\"totalTokenCount\":11}}\n\n",
        );
        assert_eq!(facts.len(), 2);
        assert_eq!(facts[0].content, b"Hello ");
        assert!(!facts[0].done);
        assert_eq!(facts[1].content, b"world");
        assert_eq!(facts[1].finish_reason.as_deref(), Some("STOP"));
        assert!(facts[1].done);
        let usage = facts[1].usage.expect("usage on the final chunk");
        assert_eq!(usage.prompt_tokens, 9);
        assert_eq!(usage.completion_tokens, 2);
        assert_eq!(usage.total_tokens, 11);
    }

    #[test]
    fn thought_parts_flag_reasoning_and_drop_their_text() {
        let mut parser = GeminiSseParser::new();
        let facts = feed_all(
            &mut parser,
            "data: {\"candidates\":[{\"content\":{\"parts\":[{\"text\":\"secret chain\",\"thought\":true},{\"text\":\"Answer\"}]}}]}\n\n",
        );
        assert_eq!(facts.len(), 1);
        assert!(facts[0].reasoning_present);
        assert_eq!(facts[0].content, b"Answer");
        // "secret chain" is 12 bytes of reasoning, counted
        // and dropped like every other wire.
        assert_eq!(facts[0].reasoning_bytes, 12);
    }

    #[test]
    fn usage_splits_ride_the_metadata() {
        let mut parser = GeminiSseParser::new();
        let facts = feed_all(
            &mut parser,
            "data: {\"usageMetadata\":{\"promptTokenCount\":100,\"candidatesTokenCount\":10,\"thoughtsTokenCount\":30,\"cachedContentTokenCount\":64,\"totalTokenCount\":140}}\n\n",
        );
        let usage = facts[0].usage.expect("usage");
        assert_eq!(usage.prompt_tokens, 100);
        assert_eq!(usage.completion_tokens, 40);
        assert_eq!(usage.cached_tokens, Some(64));
        assert_eq!(usage.cache_write_tokens, None);
        assert_eq!(usage.reasoning_tokens, Some(30));
    }

    #[test]
    fn a_thoughts_only_chunk_records_reasoning_through_usage() {
        // A chunk with no candidate parts at all, only the
        // cumulative usage: thoughtsTokenCount is the one
        // reasoning trace, and completion includes it.
        let mut parser = GeminiSseParser::new();
        let facts = feed_all(
            &mut parser,
            "data: {\"usageMetadata\":{\"promptTokenCount\":12,\"thoughtsTokenCount\":40,\"totalTokenCount\":52}}\n\n",
        );
        assert_eq!(facts.len(), 1);
        assert!(facts[0].content.is_empty());
        assert!(facts[0].reasoning_present);
        let usage = facts[0].usage.expect("usage");
        assert_eq!(usage.prompt_tokens, 12);
        assert_eq!(usage.completion_tokens, 40);
        assert_eq!(usage.total_tokens, 52);
    }

    #[test]
    fn function_call_parts_become_complete_calls() {
        let mut parser = GeminiSseParser::new();
        let facts = feed_all(
            &mut parser,
            "data: {\"candidates\":[{\"content\":{\"parts\":[{\"functionCall\":{\"name\":\"lookup\",\"args\":{\"word\":\"ember\"}}}]}}]}\n\n\
             data: {\"candidates\":[{\"content\":{\"parts\":[{\"functionCall\":{\"id\":\"door-7\",\"name\":\"count\",\"args\":{}}}]},\"finishReason\":\"STOP\"}]}\n\n",
        );
        assert_eq!(facts.len(), 2);
        let first = &facts[0].tool_calls[0];
        assert_eq!(first.name.as_deref(), Some("lookup"));
        assert_eq!(first.id.as_deref(), Some("gemini_lookup_0"));
        assert_eq!(first.index, 0);
        assert_eq!(first.arguments, "{\"word\":\"ember\"}");
        let second = &facts[1].tool_calls[0];
        assert_eq!(second.name.as_deref(), Some("count"));
        assert_eq!(second.id.as_deref(), Some("door-7"));
        assert_eq!(second.index, 1);
        assert!(facts[1].done);
    }

    #[test]
    fn lines_split_across_feeds_parse_once_whole() {
        let mut parser = GeminiSseParser::new();
        let line = "data: {\"candidates\":[{\"content\":{\"parts\":[{\"text\":\"split\"}]}}]}\n";
        let mut facts = Vec::new();
        for byte in line.as_bytes() {
            facts.extend(parser.feed(&[*byte]));
        }
        assert_eq!(facts.len(), 1);
        assert_eq!(facts[0].content, b"split");
    }

    #[test]
    fn junk_and_error_chunks_yield_no_answer_text() {
        let mut parser = GeminiSseParser::new();
        let facts = feed_all(
            &mut parser,
            "event: keepalive\n\ndata: not json\n\ndata: {\"error\":{\"code\":400,\"message\":\"bad\"}}\n\n",
        );
        // The error object parses as a chunk carrying no
        // candidates and no usage: an empty fact, no text.
        assert_eq!(facts.len(), 1);
        assert!(facts[0].content.is_empty());
        assert!(facts[0].usage.is_none());
    }
}
