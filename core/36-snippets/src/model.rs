//! One user-saved prompt snippet, the record the
//! store holds. The shape is the original's
//! SnippetEntity: an id, a name, and a body. The name
//! is the slash command the snippet answers to, so it
//! is an identity, not just a label.

use serde::{Deserialize, Serialize};

/// One snippet in the store.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Snippet {
    /// The store id, assigned at creation and stable
    /// across edits.
    pub id: String,
    /// The slash name, without the leading slash. The
    /// store keeps it trimmed, as the original's
    /// repository did on insert.
    pub name: String,
    /// The prompt text the slash invocation expands
    /// into the message. May carry the literal `$ARG`
    /// marker, replaced by the words typed after the
    /// slash name at invocation time.
    pub body: String,
}

impl Snippet {
    /// The body's first line, the hint the slash list
    /// shows beside the name, the original's rule.
    pub fn hint(&self) -> &str {
        self.body.lines().next().unwrap_or_default()
    }

    /// Whether the body takes an argument: the
    /// original shows a usage pill on slash rows whose
    /// body contains the `$ARG` marker.
    pub fn takes_argument(&self) -> bool {
        self.body.contains(crate::expand::ARG_MARKER)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn snippet(body: &str) -> Snippet {
        Snippet {
            id: "1".to_owned(),
            name: "standup".to_owned(),
            body: body.to_owned(),
        }
    }

    #[test]
    fn hint_is_the_first_line() {
        assert_eq!(snippet("First line\nsecond line").hint(), "First line");
        assert_eq!(snippet("").hint(), "");
    }

    #[test]
    fn argument_marker_is_detected() {
        assert!(snippet("Summarize $ARG please").takes_argument());
        assert!(!snippet("Plain body").takes_argument());
    }
}
