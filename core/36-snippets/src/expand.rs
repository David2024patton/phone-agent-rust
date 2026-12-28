//! Slash invocation: expanding a snippet into the
//! message text, ported from the snippet branch of
//! the original's SlashCommands.resolve.
//!
//! The rule: when the composer text opens with a
//! slash word that names a snippet (matched case
//! insensitively, the original lowercases the typed
//! word before lookup), the whole message becomes
//! the snippet's body. When words follow the slash
//! name and are non-blank, every literal `$ARG` in
//! the body is replaced by those words; with no
//! argument the body goes as is.
//!
//! Precedence is the caller's to settle, as it is in
//! the original: built-in commands and skills resolve
//! ahead of snippets, so the shell checks those names
//! first and calls here only for a word they do not
//! own. What comes back is plain message text: the
//! expansion is the user's own words riding the same
//! send path as typed text, and it changes nothing
//! about approvals.

use crate::model::Snippet;

/// The argument marker inside a snippet body, the
/// original's literal.
pub const ARG_MARKER: &str = "$ARG";

/// The outcome of one expansion attempt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Expansion {
    /// The text named no snippet; it goes as typed.
    NotASnippet,
    /// The text named this snippet; the message is
    /// the expanded body.
    Expanded {
        /// The snippet's stored name, as saved.
        name: String,
        /// The expanded message text.
        text: String,
    },
}

/// Expand `input` against the store's snippets, the
/// original's snippet branch. The input is expected
/// trimmed, as the composer trims before sending;
/// this function trims again so a direct caller gets
/// the same answer.
pub fn expand(input: &str, snippets: &[Snippet]) -> Expansion {
    let trimmed = input.trim();
    if !trimmed.starts_with('/') {
        return Expansion::NotASnippet;
    }
    let mut parts = trimmed.splitn(2, char::is_whitespace);
    let word = parts.next().unwrap_or_default();
    let argument = parts.next().unwrap_or_default().trim();
    let wanted = word[1..].to_lowercase();
    if wanted.is_empty() {
        return Expansion::NotASnippet;
    }
    let Some(snippet) = snippets
        .iter()
        .find(|snippet| snippet.name.to_lowercase() == wanted)
    else {
        return Expansion::NotASnippet;
    };
    let text = if argument.is_empty() {
        snippet.body.clone()
    } else {
        snippet.body.replace(ARG_MARKER, argument)
    };
    Expansion::Expanded {
        name: snippet.name.clone(),
        text,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn store() -> Vec<Snippet> {
        vec![
            Snippet {
                id: "1".to_owned(),
                name: "standup".to_owned(),
                body: "Write my standup notes.".to_owned(),
            },
            Snippet {
                id: "2".to_owned(),
                name: "sum".to_owned(),
                body: "Summarize $ARG and $ARG again.".to_owned(),
            },
        ]
    }

    #[test]
    fn plain_text_is_untouched() {
        assert_eq!(expand("hello there", &store()), Expansion::NotASnippet);
        assert_eq!(expand("/unknown do it", &store()), Expansion::NotASnippet);
        assert_eq!(expand("/", &store()), Expansion::NotASnippet);
    }

    #[test]
    fn bare_name_expands_to_the_body() {
        match expand("/standup", &store()) {
            Expansion::Expanded { name, text } => {
                assert_eq!(name, "standup");
                assert_eq!(text, "Write my standup notes.");
            }
            other => panic!("expected expansion, got {other:?}"),
        }
    }

    #[test]
    fn match_is_case_insensitive() {
        assert!(matches!(
            expand("/STANDUP", &store()),
            Expansion::Expanded { .. }
        ));
    }

    #[test]
    fn argument_replaces_every_marker() {
        match expand("/sum the report", &store()) {
            Expansion::Expanded { text, .. } => {
                assert_eq!(text, "Summarize the report and the report again.");
            }
            other => panic!("expected expansion, got {other:?}"),
        }
    }

    #[test]
    fn argument_without_a_marker_is_dropped_like_the_original() {
        // The original replaces markers only; words
        // after a markerless snippet's name do not ride
        // along. Recorded as the ported shape.
        match expand("/standup extra words", &store()) {
            Expansion::Expanded { text, .. } => {
                assert_eq!(text, "Write my standup notes.");
            }
            other => panic!("expected expansion, got {other:?}"),
        }
    }
}
