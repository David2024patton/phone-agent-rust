//! The slash list's shape, ported from the original's
//! SlashMenu and SlashCommands.
//!
//! The list docks over the composer while a slash word
//! is being typed. `menu_query` finds that word in the
//! composer text, `ranked_slash` orders the attachable
//! skills against what was typed, and `pick_skill` is
//! the tap decision: the skill attaches, and the words
//! typed before or after the slash word stay in the
//! composer. `compose_send` is what the composer
//! actually sends once the owner taps send, the text
//! the existing slash loader already understands.
//!
//! Deliberate difference from the original's menu: the
//! original mixes built-in commands and snippets into
//! the same list. Ours has no snippet store yet (KG33)
//! and its built-in slash words already resolve inside
//! the existing send path, so this list carries the
//! skill section only, with the same ranking. The
//! Arguments state still reports the typed command so
//! the surface can show its hint row (a skill takes a
//! note) or the unknown note.

use serde::Serialize;

use crate::config::AttachConfig;
use crate::model::AttachEntry;

/// Where the slash menu stands in the composer text,
/// the original's MenuQuery.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum MenuQuery {
    /// A "/word" being typed at `start` until `end`
    /// (character offsets), anywhere in the text;
    /// `query` is the word so far, without the slash,
    /// lowercased.
    Typing {
        start: usize,
        end: usize,
        query: String,
    },
    /// The text opens with a whole command and goes on
    /// with its argument.
    Arguments {
        /// The whole first word, lowercased, slash
        /// included.
        command: String,
    },
}

/// The slash token pattern, the original's TOKEN:
/// a slash followed by name characters only. A path
/// such as /sdcard/x fails it at the second slash, so
/// a path is never a command.
fn is_token(text: &str) -> bool {
    let Some(rest) = text.strip_prefix('/') else {
        return false;
    };
    rest.chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | ':' | '.' | '-'))
}

/// What the menu should show for `text` with the
/// cursor at character offset `cursor`, or none for
/// no menu. A port of the original's menuQuery, over
/// character offsets instead of byte offsets so the
/// shell's Java side (UTF-16 offsets) and this side
/// agree on plain text; the shell converts.
pub fn menu_query(text: &str, cursor: usize, config: &AttachConfig) -> Option<MenuQuery> {
    let chars: Vec<char> = text.chars().collect();
    let at = cursor.min(chars.len());
    let mut start = at;
    while start > 0 && !chars[start - 1].is_whitespace() {
        start -= 1;
    }
    let mut end = at;
    while end < chars.len() && !chars[end].is_whitespace() {
        end += 1;
    }
    let token: String = chars[start..end].iter().collect();
    if is_token(&token) && token.chars().count() <= config.token_max_chars {
        return Some(MenuQuery::Typing {
            start,
            end,
            query: token[1..].to_lowercase(),
        });
    }
    let trimmed: String = chars.iter().collect::<String>().trim_start().to_owned();
    let mut parts = trimmed.splitn(2, |c: char| c.is_whitespace());
    let first = parts.next().unwrap_or("");
    if parts.next().is_some() && is_token(first) && first.chars().count() > 1 {
        return Some(MenuQuery::Arguments {
            command: first.to_lowercase(),
        });
    }
    None
}

/// How well an entry matches what was typed after the
/// slash, the original's slashRank: 0 is the exact
/// name, then names that start with it, names that
/// contain it, and last titles or descriptions. None
/// leaves the entry out. An empty query ranks 4, so
/// every entry stands and the caller keeps the
/// catalog order.
fn slash_rank(entry: &AttachEntry, query: &str) -> Option<u8> {
    if query.is_empty() {
        return Some(4);
    }
    let name = entry.name.to_lowercase();
    if name == query {
        Some(0)
    } else if name.starts_with(query) {
        Some(1)
    } else if name.contains(query) {
        Some(2)
    } else if entry.description.to_lowercase().starts_with(query) {
        Some(3)
    } else if entry.description.to_lowercase().contains(query)
        || entry.category.to_lowercase().contains(query)
    {
        Some(4)
    } else {
        None
    }
}

/// The ranked, capped slash list for one typing query:
/// best matches first, catalog order inside one rank,
/// cut at the named slash cap.
pub fn ranked_slash(
    entries: &[AttachEntry],
    query: &str,
    config: &AttachConfig,
) -> Vec<AttachEntry> {
    let mut ranked: Vec<(u8, usize, &AttachEntry)> = entries
        .iter()
        .enumerate()
        .filter_map(|(i, e)| slash_rank(e, query).map(|r| (r, i, e)))
        .collect();
    ranked.sort_by_key(|(r, i, _)| (*r, *i));
    ranked
        .into_iter()
        .take(config.slash_cap)
        .map(|(_, _, e)| e.clone())
        .collect()
}

/// The no-match note the list shows, the original's
/// slash_no_match shape naming the typed word.
pub fn slash_no_match_text(query: &str) -> String {
    format!("Nothing matches \"/{query}\"")
}

/// The composer text without the slash word between
/// `start` and `end` (character offsets), joined with
/// one space: the words typed around a picked command
/// go with it. A port of the original's textAround.
pub fn text_around(text: &str, start: usize, end: usize) -> String {
    let chars: Vec<char> = text.chars().collect();
    let start = start.min(chars.len());
    let end = end.min(chars.len()).max(start);
    let before: String = chars[..start].iter().collect();
    let after: String = chars[end..].iter().collect();
    format!("{} {}", before.trim_end(), after.trim_start())
        .trim()
        .to_owned()
}

/// What a slash list tap does, the original's
/// Pick.AttachSkill: the skill attaches and never
/// sends; `leftover` is what stays in the composer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SlashPick {
    /// The picked skill's name, slash removed.
    pub name: String,
    /// The composer text that stays after the pick:
    /// everything typed around the slash word.
    pub leftover: String,
}

/// The pick decision for one tapped slash entry.
pub fn pick_skill(entry: &AttachEntry, text: &str, typing: &MenuQuery) -> SlashPick {
    let leftover = match typing {
        MenuQuery::Typing { start, end, .. } => text_around(text, *start, *end),
        _ => text.trim().to_owned(),
    };
    SlashPick {
        name: entry.name.clone(),
        leftover,
    }
}

/// What the composer actually sends once the owner
/// taps send, a port of the original's composeSend:
/// "/name" alone when the note is empty, "/name note"
/// otherwise, the plain note when nothing is attached.
/// This text is the one load path: the existing
/// prepare seam loads the named skill from it.
pub fn compose_send(attached: Option<&str>, typed: &str) -> String {
    let note = typed.trim();
    let skill = attached.map(str::trim).unwrap_or("");
    if skill.is_empty() {
        return note.to_owned();
    }
    if note.is_empty() {
        format!("/{skill}")
    } else {
        format!("/{skill} {note}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::tests::demo_entry;

    fn cfg() -> AttachConfig {
        AttachConfig::default()
    }

    fn entries() -> Vec<AttachEntry> {
        vec![
            demo_entry("plan", "writing"),
            demo_entry("planet", "general"),
            demo_entry("alpha", "general"),
        ]
    }

    #[test]
    fn menu_query_finds_the_token_at_the_cursor() {
        // At the start.
        let q = menu_query("/pla", 4, &cfg());
        assert_eq!(
            q,
            Some(MenuQuery::Typing {
                start: 0,
                end: 4,
                query: "pla".to_owned()
            })
        );
        // Anywhere in the message.
        let q = menu_query("fix the /alp build", 12, &cfg());
        assert_eq!(
            q,
            Some(MenuQuery::Typing {
                start: 8,
                end: 12,
                query: "alp".to_owned()
            })
        );
        // A bare slash is an empty query: the whole
        // list stands.
        let q = menu_query("/", 1, &cfg());
        assert_eq!(
            q,
            Some(MenuQuery::Typing {
                start: 0,
                end: 1,
                query: String::new()
            })
        );
        // No slash word, no menu.
        assert_eq!(menu_query("plain text", 5, &cfg()), None);
        // A path is not a command.
        assert_eq!(menu_query("/sdcard/x", 9, &cfg()), None);
    }

    #[test]
    fn menu_query_arguments_state_and_token_cap() {
        let q = menu_query("/plan write the spec", 21, &cfg());
        assert_eq!(
            q,
            Some(MenuQuery::Arguments {
                command: "/plan".to_owned()
            })
        );
        // Past the token cap the word is no longer a
        // name being typed.
        let long = format!("/{}", "a".repeat(49));
        assert_eq!(menu_query(&long, 50, &cfg()), None);
    }

    #[test]
    fn ranking_puts_exact_then_prefix_then_contains() {
        let rows = ranked_slash(&entries(), "plan", &cfg());
        let names: Vec<&str> = rows.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(names, vec!["plan", "planet"]);
        let rows = ranked_slash(&entries(), "alp", &cfg());
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].name, "alpha");
        // A description word still finds its skill.
        let rows = ranked_slash(&entries(), "the alpha", &cfg());
        assert_eq!(rows[0].name, "alpha");
        // Nothing matches: the list is empty and the
        // surface shows the note.
        assert!(ranked_slash(&entries(), "zzz", &cfg()).is_empty());
        assert_eq!(slash_no_match_text("zzz"), "Nothing matches \"/zzz\"");
    }

    #[test]
    fn empty_query_keeps_catalog_order_and_the_cap_applies() {
        let rows = ranked_slash(&entries(), "", &cfg());
        let names: Vec<&str> = rows.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(names, vec!["plan", "planet", "alpha"]);
        let small = AttachConfig::from_settings(100, 2, 48, 120);
        assert_eq!(ranked_slash(&entries(), "", &small).len(), 2);
    }

    #[test]
    fn pick_attaches_and_keeps_the_words_around() {
        let typing = menu_query("fix /alp now", 8, &cfg()).unwrap();
        let pick = pick_skill(&entries()[2], "fix /alp now", &typing);
        assert_eq!(pick.name, "alpha");
        assert_eq!(pick.leftover, "fix now");
        assert_eq!(text_around("/plan", 0, 5), "");
    }

    #[test]
    fn compose_send_is_the_originals_shape() {
        assert_eq!(compose_send(Some("plan"), ""), "/plan");
        assert_eq!(compose_send(Some("plan"), "  write it "), "/plan write it");
        assert_eq!(compose_send(None, "hello"), "hello");
        assert_eq!(compose_send(Some("  "), "hello"), "hello");
        assert_eq!(compose_send(None, ""), "");
    }
}
