//! The snippets slash list: the rows the composer
//! offers while a slash word is being typed, ported
//! from the SNIPPETS group of the original's
//! SlashMenu and the menuQuery half of its
//! SlashCommands.
//!
//! This is the snippets section of the composer's
//! slash menu. The skills section is KG32's surface
//! (release 0.36.90, its own branch); the two lists
//! meet at landing, per the join note in
//! DRIFT-0.36.91. Until then this list carries
//! snippets only, ranked and capped the same way the
//! original ranks its menu rows.

use crate::config::SnippetConfig;
use crate::model::Snippet;

/// Where the slash word stands in the composer text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MenuQuery {
    /// No slash word is being typed; no list.
    None,
    /// A slash word is being typed between `start`
    /// and `end` (byte offsets); `query` is the word
    /// so far, without the slash, lowercased.
    Typing {
        /// Byte offset where the slash word starts.
        start: usize,
        /// Byte offset where the slash word ends.
        end: usize,
        /// The word so far, lowercased.
        query: String,
    },
}

/// One row of the slash list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SlashRow {
    /// The snippet's stored name, without the slash.
    pub name: String,
    /// The body's first line, the row's hint.
    pub hint: String,
    /// Whether the body takes a `$ARG` argument, the
    /// original's usage pill condition.
    pub takes_argument: bool,
}

/// The slash token shape, the original's: a slash
/// then letters, digits, underscore, colon, dot, or
/// hyphen, and nothing else (a path with a second
/// slash is not a command).
fn is_slash_token(token: &str) -> bool {
    token.len() > 1
        && token.starts_with('/')
        && token[1..]
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | ':' | '.' | '-'))
}

/// What the menu should show for `text` with the
/// cursor at byte offset `cursor`, the original's
/// menuQuery narrowed to the typing case this list
/// serves.
pub fn menu_query(text: &str, cursor: usize) -> MenuQuery {
    let at = cursor.min(text.len());
    let at = (0..=at)
        .rev()
        .find(|i| text.is_char_boundary(*i))
        .unwrap_or(0);
    let bytes = text.as_bytes();
    let mut start = at;
    while start > 0 && !bytes[start - 1].is_ascii_whitespace() {
        start -= 1;
    }
    let mut end = at;
    while end < text.len() && !bytes[end].is_ascii_whitespace() {
        end += 1;
    }
    let token = &text[start..end];
    if is_slash_token(token) && token.chars().count() <= 48 {
        return MenuQuery::Typing {
            start,
            end,
            query: token[1..].to_lowercase(),
        };
    }
    MenuQuery::None
}

/// The match rank of one snippet name against the
/// query, the original's slashRank narrowed to names:
/// exact 0, name prefix 1, name contains 2, else no
/// match. An empty query matches everything at the
/// keep-order rank.
fn rank(name: &str, query: &str) -> Option<u8> {
    if query.is_empty() {
        return Some(4);
    }
    let name = name.to_lowercase();
    if name == query {
        Some(0)
    } else if name.starts_with(query) {
        Some(1)
    } else if name.contains(query) {
        Some(2)
    } else {
        None
    }
}

/// The ranked, capped rows for a query, best matches
/// first; rows at the same rank keep the store's
/// name order. An empty query keeps the store order,
/// as the original's menu does.
pub fn slash_rows(snippets: &[Snippet], query: &str, config: &SnippetConfig) -> Vec<SlashRow> {
    let mut scored: Vec<(u8, usize, SlashRow)> = snippets
        .iter()
        .enumerate()
        .filter_map(|(index, snippet)| {
            rank(&snippet.name, query).map(|rank| {
                (
                    rank,
                    index,
                    SlashRow {
                        name: snippet.name.clone(),
                        hint: snippet.hint().to_owned(),
                        takes_argument: snippet.takes_argument(),
                    },
                )
            })
        })
        .collect();
    scored.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
    scored
        .into_iter()
        .take(config.slash_cap)
        .map(|(_, _, row)| row)
        .collect()
}

/// The pick decision for a snippet row, the
/// original's pick for SNIPPET with nothing else
/// typed: the slash word goes into the composer as
/// "/name " and the user finishes and sends by hand,
/// so the pick itself never sends anything.
pub fn pick_insert(name: &str) -> String {
    format!("/{name} ")
}

/// The composer text with the slash word between
/// `start` and `end` replaced by `replacement`, the
/// rest of the typed words kept.
pub fn replace_token(text: &str, start: usize, end: usize, replacement: &str) -> String {
    let mut out = String::with_capacity(text.len() + replacement.len());
    out.push_str(&text[..start]);
    out.push_str(replacement);
    out.push_str(&text[end..]);
    out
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
                body: "Summarize $ARG.".to_owned(),
            },
            Snippet {
                id: "3".to_owned(),
                name: "summary".to_owned(),
                body: "Long form.".to_owned(),
            },
        ]
    }

    #[test]
    fn menu_query_finds_the_token_at_the_cursor() {
        match menu_query("hey /sta", 8) {
            MenuQuery::Typing { start, end, query } => {
                assert_eq!((start, end), (4, 8));
                assert_eq!(query, "sta");
            }
            other => panic!("expected typing, got {other:?}"),
        }
        assert_eq!(menu_query("plain text", 5), MenuQuery::None);
        assert_eq!(menu_query("/sdcard/x", 9), MenuQuery::None);
    }

    #[test]
    fn rows_rank_exact_then_prefix_then_contains() {
        let rows = slash_rows(&store(), "sum", &SnippetConfig::default());
        let names: Vec<&str> = rows.iter().map(|row| row.name.as_str()).collect();
        assert_eq!(names, vec!["sum", "summary"]);
        let rows = slash_rows(&store(), "a", &SnippetConfig::default());
        let names: Vec<&str> = rows.iter().map(|row| row.name.as_str()).collect();
        assert_eq!(names, vec!["standup", "summary"]);
    }

    #[test]
    fn empty_query_keeps_store_order_and_the_cap_applies() {
        let config = SnippetConfig::from_settings(200, 100_000, 2);
        let rows = slash_rows(&store(), "", &config);
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].name, "standup");
    }

    #[test]
    fn rows_carry_the_hint_and_argument_flag() {
        let rows = slash_rows(&store(), "sum", &SnippetConfig::default());
        assert_eq!(rows[0].hint, "Summarize $ARG.");
        assert!(rows[0].takes_argument);
        assert!(!rows[1].takes_argument);
    }

    #[test]
    fn pick_inserts_the_slash_word_and_keeps_other_words() {
        assert_eq!(pick_insert("sum"), "/sum ");
        assert_eq!(
            replace_token("hey /su later", 4, 7, "/sum "),
            "hey /sum  later"
        );
    }
}
