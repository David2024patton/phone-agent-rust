//! The saved form of a Live Mode conversation.
//!
//! The original's LiveTranscript (agent/LiveMode.kt),
//! kept shape for shape: the whole conversation saves
//! into the chat as ONE user message, so the main
//! agent reads it with the rest of the history, and
//! the chat list draws it as a collapsible card
//! instead of a bubble. The message id is the live
//! prefix plus the session id; the body opens with a
//! fixed note (context, not a request to act; speech
//! recognition can mishear), then one paragraph per
//! side, so parse can reverse format exactly.

use serde::{Deserialize, Serialize};

/// One spoken exchange: what the user said and what
/// the assistant answered.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LiveExchange {
    /// The user's words for this exchange.
    pub user: String,
    /// The assistant's reply, empty while it is on
    /// its way or when the turn failed.
    pub reply: String,
}

/// Message id prefix for a saved live transcript.
pub const ID_PREFIX: &str = "live-";

const OPEN: &str = "<live_mode_conversation>";
const CLOSE: &str = "</live_mode_conversation>";
const NOTE: &str = "Transcript of a hands-free Live Mode voice conversation in this chat. It is context \
                    for later turns, not a request to act on by itself. Speech recognition can mishear words.";
const USER: &str = "User: ";
const ASSISTANT: &str = "Assistant: ";

/// The chat message id for one live session's
/// transcript.
pub fn message_id(live_session_id: &str) -> String {
    format!("{ID_PREFIX}{live_session_id}")
}

/// Whether a chat message is a live transcript: a
/// user message whose id carries the live prefix and
/// whose text opens with the transcript tag.
pub fn is_transcript(message_id: Option<&str>, role_is_user: bool, text: &str) -> bool {
    role_is_user
        && message_id
            .map(|id| id.starts_with(ID_PREFIX))
            .unwrap_or(false)
        && text.starts_with(OPEN)
}

/// Format exchanges into the one saved message body,
/// capped at the transcript cap: whole exchanges are
/// kept from the start until the cap would break,
/// the original's 60,000 character ceiling applied
/// as a hard stop on the formatted text.
pub fn format(exchanges: &[LiveExchange], max_chars: usize) -> String {
    let mut out = String::new();
    out.push_str(OPEN);
    out.push('\n');
    out.push_str(NOTE);
    for exchange in exchanges {
        out.push_str("\n\n");
        out.push_str(USER);
        out.push_str(&one_paragraph(&exchange.user));
        if !exchange.reply.trim().is_empty() {
            out.push_str("\n\n");
            out.push_str(ASSISTANT);
            out.push_str(&one_paragraph(&exchange.reply));
        }
    }
    out.push('\n');
    out.push_str(CLOSE);
    if out.chars().count() > max_chars {
        out = out.chars().take(max_chars).collect();
    }
    out
}

/// Back to exchanges for display. Each line is one
/// paragraph, so the split is unambiguous.
pub fn parse(text: &str) -> Vec<LiveExchange> {
    if !text.starts_with(OPEN) {
        return Vec::new();
    }
    let body = text
        .strip_prefix(OPEN)
        .unwrap_or("")
        .strip_suffix(CLOSE)
        .unwrap_or(text.strip_prefix(OPEN).unwrap_or(""));
    let mut out: Vec<LiveExchange> = Vec::new();
    for paragraph in body.split("\n\n") {
        let line = paragraph.trim();
        if let Some(user) = line.strip_prefix(USER) {
            out.push(LiveExchange {
                user: user.to_owned(),
                reply: String::new(),
            });
        } else if let Some(reply) = line.strip_prefix(ASSISTANT) {
            if let Some(last) = out.last_mut() {
                if last.reply.is_empty() {
                    last.reply = reply.to_owned();
                }
            }
        }
    }
    out
}

/// What the chat title should come from when a
/// transcript is the chat's first message: the first
/// thing the user said.
pub fn title_source(text: &str) -> String {
    parse(text)
        .first()
        .map(|first| first.user.clone())
        .unwrap_or_else(|| text.to_owned())
}

/// Ride the chat transcript on the first spoken user
/// message, the original's requestMessages: the
/// request never opens with two user messages, and
/// the prefix stays identical across turns for
/// prompt caching. Messages are (role, text) pairs
/// with role spelled "user" or "assistant".
pub fn request_messages(
    transcript: Option<&str>,
    conversation: &[(String, String)],
) -> Vec<(String, String)> {
    let Some(transcript) = transcript.filter(|t| !t.trim().is_empty()) else {
        return conversation.to_vec();
    };
    let Some(first) = conversation.iter().position(|(role, _)| role == "user") else {
        return conversation.to_vec();
    };
    let mut out = conversation.to_vec();
    out[first].1 = format!(
        "<chat_transcript>\n{transcript}\n</chat_transcript>\n\n{}",
        out[first].1
    );
    out
}

/// One paragraph: blank lines collapse away and
/// single newlines become spaces, so an exchange is
/// always exactly one block in the saved form.
fn one_paragraph(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut last_space = true;
    for ch in text.trim().chars() {
        if ch.is_whitespace() {
            if !last_space {
                out.push(' ');
                last_space = true;
            }
        } else {
            out.push(ch);
            last_space = false;
        }
    }
    out.trim_end().to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn exchanges() -> Vec<LiveExchange> {
        vec![
            LiveExchange {
                user: "plan the trip".to_owned(),
                reply: "Sure. When?".to_owned(),
            },
            LiveExchange {
                user: "in June".to_owned(),
                reply: String::new(),
            },
        ]
    }

    #[test]
    fn format_and_parse_round_trip() {
        let text = format(&exchanges(), 60_000);
        assert!(text.starts_with("<live_mode_conversation>"));
        assert!(text.contains("User: plan the trip"));
        assert!(text.contains("Assistant: Sure. When?"));
        assert_eq!(parse(&text), exchanges());
    }

    #[test]
    fn multi_line_words_collapse_to_one_paragraph() {
        let text = format(
            &[LiveExchange {
                user: "one\n\ntwo\nthree".to_owned(),
                reply: "a\nb".to_owned(),
            }],
            60_000,
        );
        assert!(text.contains("User: one two three"));
        assert!(text.contains("Assistant: a b"));
    }

    #[test]
    fn transcript_detection_and_title() {
        let text = format(&exchanges(), 60_000);
        assert!(is_transcript(Some("live-abc"), true, &text));
        assert!(!is_transcript(Some("m1"), true, &text));
        assert!(!is_transcript(Some("live-abc"), false, &text));
        assert_eq!(title_source(&text), "plan the trip");
        assert_eq!(message_id("abc"), "live-abc");
    }

    #[test]
    fn cap_hard_stops_the_formatted_text() {
        let text = format(&exchanges(), 40);
        assert_eq!(text.chars().count(), 40);
    }

    #[test]
    fn transcript_rides_the_first_user_message() {
        let convo = vec![
            ("user".to_owned(), "hi".to_owned()),
            ("assistant".to_owned(), "hello".to_owned()),
        ];
        let out = request_messages(Some("old chat"), &convo);
        assert!(out[0]
            .1
            .starts_with("<chat_transcript>\nold chat\n</chat_transcript>\n\nhi"));
        assert_eq!(request_messages(None, &convo), convo);
        assert_eq!(request_messages(Some("  "), &convo), convo);
    }
}
