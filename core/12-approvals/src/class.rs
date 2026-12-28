//! The action classes the policy engine sorts tool calls
//! into. These mirror the agent loop's tool classes one for
//! one, with identical wire words, so a verdict and a tool
//! card always name the same class the same way.

use serde::{Deserialize, Serialize};

/// What kind of thing a tool call is, for approval purposes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ActionClass {
    /// Reads inside the chat tools. Changes nothing.
    #[serde(rename = "read_only")]
    ReadOnly,
    /// Reads from the network. Data leaves the device.
    #[serde(rename = "network_read")]
    NetworkRead,
    /// Opens another app with a draft or intent ready.
    /// Nothing is sent by the draft itself.
    #[serde(rename = "draft_intent")]
    DraftIntent,
    /// Reads something stored on the phone.
    #[serde(rename = "phone_read")]
    PhoneRead,
    /// Acts in the world: sends, posts, types into another
    /// app, or changes state outside the chat.
    #[serde(rename = "world_acting")]
    WorldActing,
    /// Touches sensitive information, location included.
    #[serde(rename = "sensitive")]
    Sensitive,
}

impl ActionClass {
    /// The wire word for this class, identical to the agent
    /// loop's tool class words.
    pub fn as_str(self) -> &'static str {
        match self {
            ActionClass::ReadOnly => "read_only",
            ActionClass::NetworkRead => "network_read",
            ActionClass::DraftIntent => "draft_intent",
            ActionClass::PhoneRead => "phone_read",
            ActionClass::WorldActing => "world_acting",
            ActionClass::Sensitive => "sensitive",
        }
    }

    /// What this class does, in plain words, for the prompt.
    pub fn plain_words(self) -> &'static str {
        match self {
            ActionClass::ReadOnly => "This only reads. It does not change anything.",
            ActionClass::NetworkRead => {
                "This reads from the network, so a request leaves the phone."
            }
            ActionClass::DraftIntent => {
                "This opens another app with a draft ready. Nothing is sent by the draft itself."
            }
            ActionClass::PhoneRead => "This reads something stored on the phone.",
            ActionClass::WorldActing => {
                "This acts in the world: it can send, post, type into another app, or change things outside this chat."
            }
            ActionClass::Sensitive => "This touches sensitive information.",
        }
    }

    /// What allowing this class sets in motion, in plain
    /// words, for the prompt's changes line.
    pub fn changes_words(self) -> &'static str {
        match self {
            ActionClass::ReadOnly | ActionClass::PhoneRead => {
                "Allowing it changes nothing on the phone or in the world."
            }
            ActionClass::NetworkRead => {
                "Allowing it sends the request out from the phone, and the reply comes back into the chat."
            }
            ActionClass::DraftIntent => {
                "Allowing it opens the other app with the draft in place. Sending stays your step."
            }
            ActionClass::WorldActing => {
                "Allowing it carries the action out. Treat it as done once it runs."
            }
            ActionClass::Sensitive => {
                "Allowing it lets the agent use the sensitive information for this one action."
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wire_words_match_the_agent_loop() {
        let cases = [
            (ActionClass::ReadOnly, "read_only"),
            (ActionClass::NetworkRead, "network_read"),
            (ActionClass::DraftIntent, "draft_intent"),
            (ActionClass::PhoneRead, "phone_read"),
            (ActionClass::WorldActing, "world_acting"),
            (ActionClass::Sensitive, "sensitive"),
        ];
        for (class, word) in cases {
            assert_eq!(class.as_str(), word);
            let json = serde_json::to_string(&class).expect("ser");
            assert_eq!(json, format!("\"{word}\""));
            let back: ActionClass = serde_json::from_str(&json).expect("de");
            assert_eq!(back, class);
        }
    }
}
