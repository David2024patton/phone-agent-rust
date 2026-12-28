//! The four request wires a cloud door can speak.
//!
//! The chat completions wire is the original one every door
//! in the preset catalog speaks. The harness pool (NG9)
//! adds two more shapes a free door may answer instead: the
//! Anthropic messages wire and the OpenAI responses wire.
//! Which wire a model answers is learned by probing (see
//! `harness_pool`), and the winning wire is pinned per model
//! under a pin name. The Gemini wire (NG10 R3) is never
//! probed: it is a property of the provider record, chosen
//! by preset or in the provider form, because a Gemini door
//! is a different API root, not a shape a chat door might
//! also answer. This module owns the vocabulary: the pin
//! names the shell stores, and the short tokens the JNI
//! seam passes around.

/// One request wire shape.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wire {
    /// OpenAI-style chat completions: `POST .../chat/completions`.
    ChatCompletions,
    /// Anthropic messages: `POST .../v1/messages`.
    AnthropicMessages,
    /// OpenAI responses: `POST .../responses`.
    OpenAiResponses,
    /// Gemini generate-content: `POST .../models/{model}:streamGenerateContent`.
    Gemini,
}

impl Wire {
    /// The pin name stored with a saved provider or model:
    /// the durable word a later version must keep reading
    /// the same way.
    pub fn pin_name(&self) -> &'static str {
        match self {
            Wire::ChatCompletions => "CHAT_COMPLETIONS",
            Wire::AnthropicMessages => "ANTHROPIC",
            Wire::OpenAiResponses => "OPENAI_RESPONSES",
            Wire::Gemini => "GEMINI",
        }
    }

    /// Read a pin name back. Only the three non-default pin
    /// names are matched exactly; anything else, including
    /// "CHAT_COMPLETIONS" itself, an unknown word, or junk,
    /// falls through to the chat wire, which is the shape
    /// every door spoke before pinning existed.
    pub fn from_pin_name(s: &str) -> Wire {
        match s {
            "ANTHROPIC" => Wire::AnthropicMessages,
            "OPENAI_RESPONSES" => Wire::OpenAiResponses,
            "GEMINI" => Wire::Gemini,
            _ => Wire::ChatCompletions,
        }
    }

    /// The short token the JNI seam passes around.
    pub fn token(&self) -> &'static str {
        match self {
            Wire::ChatCompletions => "chat",
            Wire::AnthropicMessages => "anthropic",
            Wire::OpenAiResponses => "responses",
            Wire::Gemini => "gemini",
        }
    }

    /// Read a token back; an unknown token falls through to
    /// the chat wire, same rule as [`Wire::from_pin_name`].
    pub fn from_token(s: &str) -> Wire {
        match s {
            "anthropic" => Wire::AnthropicMessages,
            "responses" => Wire::OpenAiResponses,
            "gemini" => Wire::Gemini,
            _ => Wire::ChatCompletions,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [Wire; 4] = [
        Wire::ChatCompletions,
        Wire::AnthropicMessages,
        Wire::OpenAiResponses,
        Wire::Gemini,
    ];

    #[test]
    fn pin_names_round_trip() {
        assert_eq!(Wire::ChatCompletions.pin_name(), "CHAT_COMPLETIONS");
        assert_eq!(Wire::AnthropicMessages.pin_name(), "ANTHROPIC");
        assert_eq!(Wire::OpenAiResponses.pin_name(), "OPENAI_RESPONSES");
        assert_eq!(Wire::Gemini.pin_name(), "GEMINI");
        for wire in ALL {
            assert_eq!(Wire::from_pin_name(wire.pin_name()), wire);
        }
    }

    #[test]
    fn tokens_round_trip() {
        assert_eq!(Wire::ChatCompletions.token(), "chat");
        assert_eq!(Wire::AnthropicMessages.token(), "anthropic");
        assert_eq!(Wire::OpenAiResponses.token(), "responses");
        assert_eq!(Wire::Gemini.token(), "gemini");
        for wire in ALL {
            assert_eq!(Wire::from_token(wire.token()), wire);
        }
    }

    #[test]
    fn unknown_words_fall_through_to_chat() {
        for word in ["", "anthropic", "CHAT", "openai_responses", "junk"] {
            assert_eq!(Wire::from_pin_name(word), Wire::ChatCompletions, "{word}");
        }
        for word in ["", "ANTHROPIC", "chat-completions", "junk"] {
            assert_eq!(Wire::from_token(word), Wire::ChatCompletions, "{word}");
        }
    }
}
