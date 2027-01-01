//! One streaming reply session: SSE parsing plus think
//! filtering, combined.
//!
//! Bytes from the network go in through
//! [`StreamSession::feed`]; visible answer text comes out.
//! Two kinds of thought are kept out of the answer:
//!
//! - Reasoning deltas (the Kilo shape): the SSE parser flags
//!   them and drops their text, and the flag lands in
//!   [`StreamSession::thought`].
//! - Think blocks inside the content itself (`<think>...`
//!   markup some doors inline): pa-inference's `ThinkFilter`
//!   hides them, and its `ever_thought` lands in the same
//!   flag.
//!
//! Either way the caller sees one `thought()` answer: did
//! this reply think before it answered.

use std::collections::BTreeMap;

use pa_inference::ThinkFilter;

use crate::request::{build_body, build_body_with_tools, parse_messages_from_json};
use crate::request_anthropic::build_body_anthropic;
use crate::request_gemini::build_gemini_body;
use crate::request_responses::build_body_responses;
use crate::sse::{ChunkFact, SseParser, Usage};
use crate::sse_anthropic::AnthropicSseParser;
use crate::sse_gemini::GeminiSseParser;
use crate::sse_responses::ResponsesSseParser;
use crate::wire::Wire;

/// The SSE parser for the wire a session speaks. Every
/// variant emits the same [`ChunkFact`]s, so the absorb
/// path below (think filtering, tool call assembly, usage
/// and finish recording) is shared by all four wires.
#[derive(Debug)]
enum Parser {
    Chat(SseParser),
    Anthropic(AnthropicSseParser),
    Responses(ResponsesSseParser),
    Gemini(GeminiSseParser),
}

impl Default for Parser {
    /// The chat wire is the default: it is the shape every
    /// door spoke before the other wires existed.
    fn default() -> Self {
        Parser::Chat(SseParser::new())
    }
}

impl Parser {
    fn feed(&mut self, bytes: &[u8]) -> Vec<ChunkFact> {
        match self {
            Parser::Chat(p) => p.feed(bytes),
            Parser::Anthropic(p) => p.feed(bytes),
            Parser::Responses(p) => p.feed(bytes),
            Parser::Gemini(p) => p.feed(bytes),
        }
    }

    fn finish(&mut self) -> Vec<ChunkFact> {
        match self {
            Parser::Chat(p) => p.finish(),
            Parser::Anthropic(p) => p.finish(),
            Parser::Responses(p) => p.finish(),
            Parser::Gemini(p) => p.finish(),
        }
    }
}

/// One tool call assembled from the fragments a stream
/// carried for a single index.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ToolCall {
    /// The call id. Empty when no fragment carried one.
    pub id: String,
    /// The function name. Empty when no fragment carried
    /// one; what an unnamed call means is the agent loop's
    /// call, never guessed here.
    pub name: String,
    /// The arguments string: every fragment for this index
    /// concatenated in arrival order.
    pub arguments: String,
}

/// A stateful session for one streaming reply.
#[derive(Debug, Default)]
pub struct StreamSession {
    parser: Parser,
    filter: ThinkFilter,
    thought: bool,
    usage: Option<Usage>,
    /// Reasoning bytes counted at the wire parsers (the
    /// reasoning channel's text, counted and dropped). The
    /// in-content think blocks are counted by the think
    /// filter instead; `reasoning_bytes` adds both.
    wire_reasoning_bytes: usize,
    finish_reason: Option<String>,
    done: bool,
    tool_calls: BTreeMap<u64, ToolCall>,
    stall: Option<crate::stall::StallGuard>,
}

impl StreamSession {
    /// A fresh session, nothing fed yet. Speaks the chat
    /// completions wire, the shape every door spoke before
    /// the harness pool learned the other two.
    pub fn new() -> Self {
        Self::default()
    }

    /// A fresh session speaking the given wire: the reply
    /// bytes are parsed by that wire's SSE parser, and
    /// everything else (think filtering, tool call
    /// assembly, usage, finish) behaves exactly as the
    /// chat wire's session does.
    pub fn with_wire(wire: Wire) -> Self {
        let parser = match wire {
            Wire::ChatCompletions => Parser::Chat(SseParser::new()),
            Wire::AnthropicMessages => Parser::Anthropic(AnthropicSseParser::new()),
            Wire::OpenAiResponses => Parser::Responses(ResponsesSseParser::new()),
            Wire::Gemini => Parser::Gemini(GeminiSseParser::new()),
        };
        Self {
            parser,
            ..Self::default()
        }
    }

    /// Feed raw stream bytes; returns the answer text that
    /// became visible during this feed (possibly empty). The
    /// text always decodes cleanly on its own: a character
    /// split across feeds is held until it completes. The
    /// think filter also holds back a short tail (up to one
    /// tag long) that could be the start of a split think
    /// tag, so the last few characters of a reply land at
    /// [`StreamSession::finish`] instead of in a feed.
    pub fn feed(&mut self, bytes: &[u8]) -> String {
        let facts = self.parser.feed(bytes);
        self.absorb(facts)
    }

    /// Arm the stall guard (KG18) on this session, starting
    /// its first window at `now_ms` on the caller's
    /// monotonic clock. From then on [`StreamSession::feed_at`]
    /// reports every read as proof of life, and
    /// [`StreamSession::check_stall`] is the watchdog's
    /// question. A session with no guard behaves exactly as
    /// before.
    pub fn set_stall_guard(&mut self, windows: crate::stall::StallWindows, who: &str, now_ms: u64) {
        self.stall = Some(crate::stall::StallGuard::new(windows, who, now_ms));
    }

    /// Feed raw stream bytes read at `now_ms`: any bytes at
    /// all are proof of life for the stall guard (a
    /// keep-alive line included), and visible text counts
    /// as output, ending the guard's first-output window.
    pub fn feed_at(&mut self, bytes: &[u8], now_ms: u64) -> String {
        if let Some(guard) = &mut self.stall {
            guard.touch(now_ms);
        }
        let visible = self.feed(bytes);
        if !visible.is_empty() {
            if let Some(guard) = &mut self.stall {
                guard.note_output(now_ms);
            }
        }
        visible
    }

    /// The watchdog's question: has this stream been
    /// silent for the whole window in force? Returns the
    /// fired stall once, and None when no guard is armed,
    /// the stream is alive, or the guard already fired.
    pub fn check_stall(&mut self, now_ms: u64) -> Option<crate::stall::Stall> {
        self.stall.as_mut().and_then(|guard| guard.check(now_ms))
    }

    /// End of stream: returns any remaining visible text,
    /// including a trailing chunk that never got its newline
    /// and whatever the think filter was holding back.
    pub fn finish(&mut self) -> String {
        let facts = self.parser.finish();
        let mut text = self.absorb(facts);
        let tail = self.filter.flush();
        // At end of stream the held bytes go out as they are;
        // lossy decoding here can only meet genuinely corrupt
        // data, the honest end of the line.
        text.push_str(&String::from_utf8_lossy(&tail));
        text
    }

    /// True if this reply thought before answering, by
    /// reasoning delta or by an in-content think block.
    pub fn thought(&self) -> bool {
        self.thought || self.filter.ever_thought()
    }

    /// Token counts as (prompt, completion, total), when the
    /// door reported them.
    pub fn usage(&self) -> Option<(u64, u64, u64)> {
        self.usage
            .map(|u| (u.prompt_tokens, u.completion_tokens, u.total_tokens))
    }

    /// The full reported usage, splits included, when the
    /// door reported counts. The splits ride along so a
    /// caller can render what the door actually said (the
    /// cached share of the prompt, the reasoning share of
    /// the completion) instead of only the three totals.
    pub fn usage_full(&self) -> Option<Usage> {
        self.usage
    }

    /// Bytes of reasoning this reply produced, counted at
    /// the wire and in the think filter and never kept as
    /// text: the wire reasoning channel's bytes plus any
    /// in-content think blocks the filter dropped. Zero
    /// when the reply carried no reasoning at all.
    pub fn reasoning_bytes(&self) -> usize {
        self.wire_reasoning_bytes + self.filter.thought_bytes()
    }

    /// The finish reason ("stop", "length", ...), when a
    /// chunk carried one.
    pub fn finish_reason(&self) -> Option<&str> {
        self.finish_reason.as_deref()
    }

    /// True once the `data: [DONE]` marker arrived.
    pub fn done(&self) -> bool {
        self.done
    }

    /// The tool calls assembled so far, ordered by index.
    ///
    /// Readable at any time, but a call is only complete
    /// once the stream has finished, in particular when
    /// [`StreamSession::finish_reason`] is `"tool_calls"`:
    /// until then later fragments can still extend a call's
    /// arguments or supply its id or name.
    pub fn tool_calls(&self) -> Vec<ToolCall> {
        self.tool_calls.values().cloned().collect()
    }

    /// Fold parsed chunk facts into the session: collect the
    /// content, run it through the think filter, and record
    /// the flags. Returns the newly visible text.
    fn absorb(&mut self, facts: Vec<ChunkFact>) -> String {
        let mut content: Vec<u8> = Vec::new();
        for fact in facts {
            if fact.reasoning_present {
                self.thought = true;
            }
            self.wire_reasoning_bytes += fact.reasoning_bytes;
            if fact.usage.is_some() {
                self.usage = fact.usage;
            }
            if fact.finish_reason.is_some() {
                self.finish_reason = fact.finish_reason;
            }
            if fact.done {
                self.done = true;
            }
            for delta in &fact.tool_calls {
                let call = self.tool_calls.entry(delta.index).or_default();
                if let Some(id) = &delta.id {
                    if !id.is_empty() {
                        call.id = id.clone();
                    }
                }
                if let Some(name) = &delta.name {
                    if !name.is_empty() {
                        call.name = name.clone();
                    }
                }
                call.arguments.push_str(&delta.arguments);
            }
            content.extend_from_slice(&fact.content);
        }
        let visible = self.filter.feed(&content);
        String::from_utf8_lossy(&visible).into_owned()
    }
}

/// Build one request body in the shape of the given
/// wire, from the shell's messages JSON and an OpenAI
/// style tools JSON array string (empty when the turn
/// offers no tools).
///
/// The messages are parsed once, then dispatched: the
/// chat wire keeps the existing builder's behavior
/// exactly (`build_body_with_tools` when tools are
/// present, `build_body` when they are not), and the
/// other two wires reshape the same conversation (see
/// `request_anthropic` and `request_responses`). Returns
/// `None` when the messages JSON does not parse, or when
/// a non-empty tools string does not parse, so the
/// caller can refuse in plain words instead of sending a
/// broken request.
///
/// `thinking_patch_json` is the native-fields object of
/// one NG10 thinking resolution (see
/// `reasoning_defaults`), merged into the built body at
/// the top level; an empty string merges nothing, which
/// is every caller that does not resolve thinking.
pub fn build_wire_body_from_json(
    messages_json: &str,
    model: &str,
    max_tokens: u32,
    tools_json: &str,
    wire: Wire,
    thinking_patch_json: &str,
) -> Option<String> {
    let messages = parse_messages_from_json(messages_json)?;
    let tools: Option<serde_json::Value> = if tools_json.trim().is_empty() {
        None
    } else {
        Some(serde_json::from_str(tools_json).ok()?)
    };
    let body = match wire {
        Wire::ChatCompletions => match &tools {
            Some(tools) => build_body_with_tools(&messages, model, max_tokens, Some(tools)),
            None => build_body(&messages, model, max_tokens),
        },
        Wire::AnthropicMessages => {
            build_body_anthropic(&messages, model, max_tokens, tools.as_ref())
        }
        Wire::OpenAiResponses => build_body_responses(&messages, model, max_tokens, tools.as_ref()),
        Wire::Gemini => {
            // The Gemini builder takes the tools in their
            // wire JSON text form, like the chat builder's
            // tools path; the parsed value re-serializes.
            let tools_text = tools.as_ref().map(|t| t.to_string());
            build_gemini_body(&messages, max_tokens as u64, tools_text.as_deref()).to_string()
        }
    };
    Some(crate::request::merge_patch(body, thinking_patch_json))
}

#[cfg(test)]
mod tests {
    use super::*;

    const CHUNK: &[u8] = b"data: {\"choices\":[{\"delta\":{\"content\":\"Hello\"}}]}\n\n";

    #[test]
    fn plain_stream_shows_content() {
        // The think filter holds back a short tail that could
        // be the start of a split tag, so a five-letter answer
        // lands whole at finish; feed and finish together are
        // the full visible text.
        let mut s = StreamSession::new();
        let out = s.feed(CHUNK) + &s.finish();
        assert_eq!(out, "Hello");
        assert!(!s.thought());
        assert_eq!(s.usage(), None);
    }

    #[test]
    fn inline_think_block_is_hidden_and_flagged() {
        let mut s = StreamSession::new();
        let out = s.feed(
            b"data: {\"choices\":[{\"delta\":{\"content\":\"<think>ponder</think>Answer\"}}]}\n\n",
        ) + &s.finish();
        assert_eq!(out, "Answer");
        assert!(s.thought());
    }

    #[test]
    fn reasoning_delta_sets_thought_without_leaking() {
        let mut s = StreamSession::new();
        let out = s.feed(
            b"data: {\"choices\":[{\"delta\":{\"content\":\"\",\"reasoning\":\"secret plan\"}}]}\n\n",
        );
        assert_eq!(out, "");
        assert!(s.thought());
        let out =
            s.feed(b"data: {\"choices\":[{\"delta\":{\"content\":\"done\"}}]}\n\n") + &s.finish();
        assert_eq!(out, "done");
    }

    #[test]
    fn done_usage_and_finish_reason_are_recorded() {
        let mut s = StreamSession::new();
        s.feed(b"data: {\"choices\":[{\"delta\":{\"content\":\"x\"},\"finish_reason\":\"stop\"}],\"usage\":{\"prompt_tokens\":1,\"completion_tokens\":2,\"total_tokens\":3}}\n\n");
        s.feed(b"data: [DONE]\n\n");
        assert!(s.done());
        assert_eq!(s.finish_reason(), Some("stop"));
        assert_eq!(s.usage(), Some((1, 2, 3)));
    }

    #[test]
    fn session_carries_full_usage_and_reasoning_bytes() {
        // Wire reasoning ("secret plan", 11 bytes) plus an
        // in-content think block ("inner", 5 bytes) both
        // count toward the session's reasoning byte total,
        // and the full usage keeps its reported splits.
        let mut s = StreamSession::new();
        s.feed(b"data: {\"choices\":[{\"delta\":{\"content\":\"\",\"reasoning\":\"secret plan\"}}]}\n\n");
        s.feed(b"data: {\"choices\":[{\"delta\":{\"content\":\"<think>inner</think>done\"}}]}\n\n");
        s.feed(b"data: {\"choices\":[],\"usage\":{\"prompt_tokens\":100,\"completion_tokens\":40,\"total_tokens\":140,\"prompt_tokens_details\":{\"cached_tokens\":80},\"completion_tokens_details\":{\"reasoning_tokens\":25}}}\n\n");
        s.finish();
        assert!(s.thought());
        assert_eq!(s.reasoning_bytes(), 16);
        let usage = s.usage_full().expect("usage lands");
        assert_eq!(usage.cached_tokens, Some(80));
        assert_eq!(usage.cache_write_tokens, None);
        assert_eq!(usage.reasoning_tokens, Some(25));
    }

    #[test]
    fn interleaved_tool_calls_assemble_by_index_from_awkward_pieces() {
        // Kilo/OpenAI shape: two calls interleaved by index,
        // arguments arriving in fragments.
        let stream: &[u8] = concat!(
            "data: {\"choices\":[{\"delta\":{\"role\":\"assistant\",\"content\":null,\"tool_calls\":[{\"index\":0,\"id\":\"call_1\",\"type\":\"function\",\"function\":{\"name\":\"lookup_weather\",\"arguments\":\"{\\\"city\\\":\\\"Louis\"}}]},\"finish_reason\":null}]}\n\n",
            "data: {\"choices\":[{\"delta\":{\"tool_calls\":[{\"index\":1,\"id\":\"call_2\",\"type\":\"function\",\"function\":{\"name\":\"lookup_time\",\"arguments\":\"{\\\"zone\\\":\"}}]},\"finish_reason\":null}]}\n\n",
            "data: {\"choices\":[{\"delta\":{\"tool_calls\":[{\"index\":0,\"function\":{\"arguments\":\"ville\\\",\\\"units\\\":\\\"f\\\"}\"}}]},\"finish_reason\":null}]}\n\n",
            "data: {\"choices\":[{\"delta\":{\"tool_calls\":[{\"index\":1,\"function\":{\"arguments\":\"\\\"EST\\\"}\"}}]},\"finish_reason\":null}]}\n\n",
            "data: {\"choices\":[{\"delta\":{},\"finish_reason\":\"tool_calls\"}]}\n\n",
            "data: [DONE]\n\n",
        )
        .as_bytes();
        // Feed in awkward pieces: 7-byte slices split lines
        // and split the arguments strings mid-fragment.
        let mut s = StreamSession::new();
        for piece in stream.chunks(7) {
            s.feed(piece);
        }
        s.finish();
        assert_eq!(s.finish_reason(), Some("tool_calls"));
        assert!(s.done());
        assert_eq!(
            s.tool_calls(),
            vec![
                ToolCall {
                    id: "call_1".to_owned(),
                    name: "lookup_weather".to_owned(),
                    arguments: "{\"city\":\"Louisville\",\"units\":\"f\"}".to_owned(),
                },
                ToolCall {
                    id: "call_2".to_owned(),
                    name: "lookup_time".to_owned(),
                    arguments: "{\"zone\":\"EST\"}".to_owned(),
                },
            ]
        );
    }

    #[test]
    fn stream_without_tool_calls_yields_none_and_keeps_content() {
        let mut s = StreamSession::new();
        let out = s.feed(CHUNK) + &s.finish();
        assert_eq!(out, "Hello");
        assert!(s.tool_calls().is_empty());
    }

    const WIRE_MESSAGES_JSON: &str = concat!(
        "[{\"role\":\"system\",\"content\":\"Be brief.\"},",
        "{\"role\":\"user\",\"content\":\"Weather in Louisville?\"},",
        "{\"role\":\"assistant\",\"content\":\"\",\"tool_calls\":[",
        "{\"id\":\"call_1\",\"type\":\"function\",\"function\":",
        "{\"name\":\"lookup_weather\",\"arguments\":\"{\\\"city\\\":\\\"Louisville\\\"}\"}}]},",
        "{\"role\":\"tool\",\"tool_call_id\":\"call_1\",\"content\":\"sunny\"}]"
    );

    const WIRE_TOOLS_JSON: &str = concat!(
        "[{\"type\":\"function\",\"function\":{\"name\":\"lookup_weather\",",
        "\"description\":\"Look up the weather for a city.\",",
        "\"parameters\":{\"type\":\"object\",",
        "\"properties\":{\"city\":{\"type\":\"string\"}}}}}]"
    );

    #[test]
    fn wire_body_chat_shape_matches_the_existing_builder() {
        let body = build_wire_body_from_json(
            WIRE_MESSAGES_JSON,
            "m",
            256,
            WIRE_TOOLS_JSON,
            Wire::ChatCompletions,
            "",
        )
        .expect("messages parse");
        let v: serde_json::Value = serde_json::from_str(&body).expect("body is JSON");
        assert_eq!(v["stream"], true);
        assert_eq!(v["max_tokens"], 256);
        assert_eq!(v["messages"][0]["role"], "system");
        assert_eq!(
            v["messages"][2]["tool_calls"][0]["function"]["name"],
            "lookup_weather"
        );
        assert_eq!(v["messages"][3]["tool_call_id"], "call_1");
        assert_eq!(v["tools"][0]["function"]["name"], "lookup_weather");

        // No tools string: exactly the plain builder's body.
        let plain =
            build_wire_body_from_json(WIRE_MESSAGES_JSON, "m", 256, "", Wire::ChatCompletions, "")
                .expect("messages parse");
        let messages = parse_messages_from_json(WIRE_MESSAGES_JSON).expect("messages parse");
        assert_eq!(plain, build_body(&messages, "m", 256));
    }

    #[test]
    fn wire_body_emits_the_settings_output_budget_on_every_wire() {
        // 0.36.132: the output budget on every wire is the
        // `max_tokens` setting's value, under each wire's
        // own field name. The shipped default pins at
        // 32768 (raised from 8192 in 0.36.133), and a
        // changed setting value changes what every wire
        // emits.
        let shipped = pa_config::Settings::default().max_tokens;
        assert_eq!(shipped, 32768);
        assert_eq!(shipped, pa_config::DEFAULT_MAX_TOKENS);
        let mut changed = pa_config::Settings::default();
        changed.max_tokens = 4321;
        for budget in [shipped, changed.max_tokens] {
            let chat = build_wire_body_from_json(
                WIRE_MESSAGES_JSON,
                "m",
                budget,
                "",
                Wire::ChatCompletions,
                "",
            )
            .expect("messages parse");
            let v: serde_json::Value = serde_json::from_str(&chat).expect("body is JSON");
            assert_eq!(v["max_tokens"], budget);

            let anthropic = build_wire_body_from_json(
                WIRE_MESSAGES_JSON,
                "m",
                budget,
                "",
                Wire::AnthropicMessages,
                "",
            )
            .expect("messages parse");
            let v: serde_json::Value = serde_json::from_str(&anthropic).expect("body is JSON");
            assert_eq!(v["max_tokens"], budget);

            let responses = build_wire_body_from_json(
                WIRE_MESSAGES_JSON,
                "m",
                budget,
                "",
                Wire::OpenAiResponses,
                "",
            )
            .expect("messages parse");
            let v: serde_json::Value = serde_json::from_str(&responses).expect("body is JSON");
            assert_eq!(v["max_output_tokens"], budget);

            let gemini =
                build_wire_body_from_json(WIRE_MESSAGES_JSON, "m", budget, "", Wire::Gemini, "")
                    .expect("messages parse");
            let v: serde_json::Value = serde_json::from_str(&gemini).expect("body is JSON");
            assert_eq!(v["generationConfig"]["maxOutputTokens"], budget);
        }
    }

    #[test]
    fn wire_body_anthropic_shape() {
        let body = build_wire_body_from_json(
            WIRE_MESSAGES_JSON,
            "m",
            256,
            WIRE_TOOLS_JSON,
            Wire::AnthropicMessages,
            "",
        )
        .expect("messages parse");
        let v: serde_json::Value = serde_json::from_str(&body).expect("body is JSON");
        assert_eq!(v["system"], "Be brief.");
        assert_eq!(v["max_tokens"], 256);
        assert_eq!(v["messages"][1]["content"][0]["type"], "tool_use");
        assert_eq!(
            v["messages"][1]["content"][0]["input"],
            serde_json::json!({"city": "Louisville"})
        );
        assert_eq!(v["messages"][2]["content"][0]["type"], "tool_result");
        assert_eq!(v["tools"][0]["name"], "lookup_weather");
        assert_eq!(
            v["tools"][0]["input_schema"],
            serde_json::json!({
                "type": "object",
                "properties": {"city": {"type": "string"}},
            })
        );
        assert!(v["tools"][0].get("type").is_none());
    }

    #[test]
    fn wire_body_responses_shape() {
        let body = build_wire_body_from_json(
            WIRE_MESSAGES_JSON,
            "m",
            256,
            WIRE_TOOLS_JSON,
            Wire::OpenAiResponses,
            "",
        )
        .expect("messages parse");
        let v: serde_json::Value = serde_json::from_str(&body).expect("body is JSON");
        assert_eq!(v["max_output_tokens"], 256);
        assert_eq!(v["input"][0]["role"], "system");
        assert_eq!(v["input"][2]["type"], "function_call");
        assert_eq!(v["input"][2]["call_id"], "call_1");
        assert_eq!(v["input"][3]["type"], "function_call_output");
        assert_eq!(v["input"][3]["output"], "sunny");
        assert_eq!(v["tools"][0]["type"], "function");
        assert_eq!(v["tools"][0]["name"], "lookup_weather");
        assert_eq!(
            v["tools"][0]["parameters"],
            serde_json::json!({
                "type": "object",
                "properties": {"city": {"type": "string"}},
            })
        );
    }

    #[test]
    fn wire_body_rejects_bad_messages_and_bad_tools() {
        assert!(
            build_wire_body_from_json("not json", "m", 8, "", Wire::ChatCompletions, "").is_none()
        );
        assert!(build_wire_body_from_json(
            WIRE_MESSAGES_JSON,
            "m",
            8,
            "not json",
            Wire::AnthropicMessages,
            ""
        )
        .is_none());
    }

    #[test]
    fn wire_body_merges_the_thinking_patch() {
        let body = build_wire_body_from_json(
            WIRE_MESSAGES_JSON,
            "m",
            256,
            "",
            Wire::ChatCompletions,
            r#"{"reasoning_effort":"medium"}"#,
        )
        .expect("messages parse");
        let v: serde_json::Value = serde_json::from_str(&body).expect("body is JSON");
        assert_eq!(v["reasoning_effort"], "medium");
        assert_eq!(v["max_tokens"], 256);
        // A junk patch merges nothing and loses nothing.
        let body = build_wire_body_from_json(
            WIRE_MESSAGES_JSON,
            "m",
            256,
            "",
            Wire::ChatCompletions,
            "not json",
        )
        .expect("messages parse");
        let v: serde_json::Value = serde_json::from_str(&body).expect("body is JSON");
        assert!(v.get("reasoning_effort").is_none());
    }

    #[test]
    fn anthropic_session_assembles_text_tool_call_and_usage() {
        let mut s = StreamSession::with_wire(Wire::AnthropicMessages);
        let out = s.feed(crate::sse_anthropic::tests::CANNED_STREAM) + &s.finish();
        assert_eq!(out, "Let me check. ");
        assert_eq!(
            s.tool_calls(),
            vec![ToolCall {
                id: "toolu_1".to_owned(),
                name: "lookup_weather".to_owned(),
                arguments: "{\"city\":\"Louisville\"}".to_owned(),
            }]
        );
        assert_eq!(s.finish_reason(), Some("tool_use"));
        assert_eq!(s.usage(), Some((11, 7, 18)));
        assert!(s.done());
        assert!(!s.thought());
    }

    #[test]
    fn responses_session_assembles_text_tool_call_and_usage() {
        let mut s = StreamSession::with_wire(Wire::OpenAiResponses);
        let out = s.feed(crate::sse_responses::tests::CANNED_STREAM) + &s.finish();
        assert_eq!(out, "Let me check. ");
        assert_eq!(
            s.tool_calls(),
            vec![ToolCall {
                id: "call_1".to_owned(),
                name: "lookup_weather".to_owned(),
                arguments: "{\"city\":\"Louisville\"}".to_owned(),
            }]
        );
        assert_eq!(s.finish_reason(), Some("stop"));
        assert_eq!(s.usage(), Some((11, 7, 18)));
        assert!(s.done());
    }

    #[test]
    fn gemini_session_assembles_text_tool_call_and_usage() {
        let mut s = StreamSession::with_wire(Wire::Gemini);
        let out = s.feed(
            b"data: {\"candidates\":[{\"content\":{\"parts\":[{\"text\":\"Let me check. \"},{\"functionCall\":{\"name\":\"lookup_weather\",\"args\":{\"city\":\"Louisville\"}}}]}}]}\n\n\
              data: {\"candidates\":[{\"content\":{\"parts\":[]},\"finishReason\":\"STOP\"}],\"usageMetadata\":{\"promptTokenCount\":11,\"candidatesTokenCount\":4,\"thoughtsTokenCount\":3,\"totalTokenCount\":18}}\n\n",
        ) + &s.finish();
        assert_eq!(out, "Let me check. ");
        assert_eq!(
            s.tool_calls(),
            vec![ToolCall {
                id: "gemini_lookup_weather_0".to_owned(),
                name: "lookup_weather".to_owned(),
                arguments: "{\"city\":\"Louisville\"}".to_owned(),
            }]
        );
        assert_eq!(s.finish_reason(), Some("STOP"));
        // Completion counts candidates plus thoughts.
        assert_eq!(s.usage(), Some((11, 7, 18)));
        assert!(s.done());
        assert!(s.thought());
    }

    #[test]
    fn gemini_wire_body_carries_the_thinking_config_patch() {
        // The R3 drive shapes at the seam the shell calls:
        // the builder opens generationConfig with the cap
        // and the reasoning patch folds thinkingConfig into
        // the same object (the one-level merge).
        let body = build_wire_body_from_json(
            "[{\"role\":\"user\",\"content\":\"Hi\"}]",
            "gemini-2.5-pro",
            36_864,
            "",
            Wire::Gemini,
            "{\"generationConfig\":{\"thinkingConfig\":{\"thinkingBudget\":128,\"includeThoughts\":true}}}",
        )
        .expect("messages parse");
        let v: serde_json::Value = serde_json::from_str(&body).expect("body is JSON");
        assert_eq!(v["generationConfig"]["maxOutputTokens"], 36_864);
        assert_eq!(
            v["generationConfig"]["thinkingConfig"],
            serde_json::json!({"thinkingBudget": 128, "includeThoughts": true})
        );
        assert!(v.get("model").is_none());
    }

    #[test]
    fn session_stall_guard_fires_on_silence_and_not_on_a_slow_stream() {
        let windows =
            crate::stall::StallWindows::resolve(true, 90, 600, 300, 600, 30, 3600, false, false);
        // Silent past the window: fires with the plain cause.
        let mut s = StreamSession::new();
        s.set_stall_guard(windows, "The model", 0);
        s.feed_at(CHUNK, 1_000);
        assert!(s.check_stall(90_999).is_none());
        let stall = s.check_stall(91_000).expect("guard fires");
        assert!(stall.plain.contains("sent nothing for 90s"));

        // A slow stream that keeps arriving never fires,
        // even over many windows of total time.
        let mut s = StreamSession::new();
        s.set_stall_guard(windows, "The model", 0);
        let mut now = 0u64;
        for _ in 0..20 {
            now += 60_000;
            s.feed_at(b": keep-alive\n\n", now);
            assert!(s.check_stall(now).is_none());
        }
    }

    #[test]
    fn byte_at_a_time_feeding_matches_whole_feeding() {
        let stream: &[u8] =
            b"data: {\"choices\":[{\"delta\":{\"content\":\"caf\xc3\xa9\"}}]}\n\ndata: [DONE]\n\n";
        let mut whole = StreamSession::new();
        let whole_out = whole.feed(stream) + &whole.finish();

        let mut drip = StreamSession::new();
        let mut drip_out = String::new();
        for byte in stream {
            drip_out.push_str(&drip.feed(&[*byte]));
        }
        drip_out.push_str(&drip.finish());
        assert_eq!(drip_out, whole_out);
        assert_eq!(drip_out, "caf\u{e9}");
        assert!(drip.done());
    }
}
