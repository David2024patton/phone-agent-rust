//! Speech text preparation: the one path reply text takes
//! before it can be spoken.
//!
//! The raw reply runs through the inference crate's
//! [`ThinkFilter`] first (fed whole, then flushed), so
//! think content can never be spoken even when the source
//! text was never filtered upstream. Whitespace is then
//! normalized (runs of whitespace and newlines collapse to
//! single spaces, ends trimmed), and the clean text is
//! chunked by `chunk` under the caller's caps.

use pa_inference::ThinkFilter;

use crate::chunk::chunk_for_speech;

/// A reply prepared for speech.
#[derive(Debug, Clone, PartialEq)]
pub struct SpeechText {
    /// The normalized visible text: think content removed,
    /// whitespace collapsed. This is the whole reply, not
    /// one chunk.
    pub text: String,
    /// True when the filter saw a think block in the raw
    /// text and stripped it.
    pub stripped_think: bool,
    /// The text cut into speech chunks by
    /// [`chunk_for_speech`], in speaking order. Empty when
    /// there is nothing to say.
    pub chunks: Vec<String>,
}

/// Prepare `raw` for speech under the chunk caps
/// (`first_chunk_chars` for the first chunk,
/// `max_chunk_chars` for the rest; both are the named
/// settings `voice_speech_first_chunk_chars` and
/// `voice_speech_max_chunk_chars` at the call site).
pub fn prepare_speech(raw: &str, first_chunk_chars: usize, max_chunk_chars: usize) -> SpeechText {
    let mut filter = ThinkFilter::new();
    let mut visible = filter.feed(raw.as_bytes());
    visible.extend_from_slice(&filter.flush());
    let stripped_think = filter.ever_thought();
    let decoded = String::from_utf8_lossy(&visible);
    let text = decoded.split_whitespace().collect::<Vec<_>>().join(" ");
    let chunks = chunk_for_speech(&text, first_chunk_chars, max_chunk_chars);
    SpeechText {
        text,
        stripped_think,
        chunks,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn thinking_reply_speaks_only_the_answer() {
        let out = prepare_speech(
            "<think>secret reasoning</think>The answer is forty two.",
            60,
            240,
        );
        assert!(out.stripped_think);
        assert_eq!(out.text, "The answer is forty two.");
        assert_eq!(out.chunks, vec!["The answer is forty two.".to_owned()]);
        for chunk in &out.chunks {
            assert!(!chunk.contains("secret"));
            assert!(!chunk.contains("reasoning"));
        }
    }

    #[test]
    fn unclosed_think_yields_no_spoken_text() {
        let out = prepare_speech("<think>secret reasoning that never ends", 60, 240);
        assert!(out.stripped_think);
        assert_eq!(out.text, "");
        assert!(out.chunks.is_empty());
    }

    #[test]
    fn think_only_reply_speaks_nothing() {
        let out = prepare_speech("<think>all of it hidden</think>", 60, 240);
        assert!(out.stripped_think);
        assert!(out.chunks.is_empty());
    }

    #[test]
    fn plain_reply_is_not_flagged_as_stripped() {
        let out = prepare_speech("A plain answer.", 60, 240);
        assert!(!out.stripped_think);
        assert_eq!(out.text, "A plain answer.");
        assert_eq!(out.chunks, vec!["A plain answer.".to_owned()]);
    }

    #[test]
    fn answer_around_a_think_block_is_kept_whole() {
        let out = prepare_speech(
            "Start here. <think>ponder quietly</think> And finish here.",
            60,
            240,
        );
        assert!(out.stripped_think);
        assert_eq!(out.text, "Start here. And finish here.");
        assert!(!out.text.contains("ponder"));
    }

    #[test]
    fn whitespace_and_newlines_collapse() {
        let out = prepare_speech("Hello\n\n   there,\t world.  ", 60, 240);
        assert_eq!(out.text, "Hello there, world.");
    }

    #[test]
    fn chunk_caps_come_from_the_caller() {
        let raw = "One sentence here. Another sentence follows it. And a third one ends it.";
        let out = prepare_speech(raw, 20, 40);
        assert!(out.chunks.len() > 1);
        assert!(out.chunks[0].chars().count() <= 20);
        for chunk in &out.chunks[1..] {
            assert!(chunk.chars().count() <= 40);
        }
    }
}
