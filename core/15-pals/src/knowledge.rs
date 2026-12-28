//! Knowledge files and skill snapshots a Pal carries, plus
//! the bounded local passage search over them.
//!
//! This mirrors the original `AgentKnowledgeSearch` and
//! `MemoryMatch` behavior: passage windows of 1,400 chars
//! stepping 1,200 chars, and a token overlap relevance score
//! with a substring bonus. No embedding provider, network, or
//! filesystem access is involved.
//!
//! One deliberate delta from the original: the original folds
//! text with Unicode compatibility normalization (NFKC)
//! before matching. This port lowercases and collapses
//! whitespace only, so compatibility folding is the one place
//! where matching can differ from the original.

use std::collections::HashSet;

/// Max knowledge files one Pal carries.
pub const MAX_KNOWLEDGE_FILES: usize = 8;
/// Max chars in one knowledge file text.
pub const MAX_KNOWLEDGE_FILE_CHARS: usize = 32_000;
/// Max chars across all knowledge file texts on one Pal.
pub const MAX_KNOWLEDGE_TOTAL_CHARS: usize = 96_000;
/// Max skill snapshots one Pal carries.
pub const MAX_SKILLS: usize = 6;
/// Max chars in one skill snapshot content.
pub const MAX_SKILL_CONTENT_CHARS: usize = 8_000;
/// Max chars across all skill snapshot contents on one Pal.
pub const MAX_SKILLS_TOTAL_CHARS: usize = 24_000;
/// Passage window size in chars.
pub const PASSAGE_WINDOW_CHARS: usize = 1_400;
/// Passage window step in chars.
pub const PASSAGE_STEP_CHARS: usize = 1_200;
/// Max hits one knowledge search returns.
pub const MAX_SEARCH_HITS: usize = 6;
/// Max passages one direct knowledge read returns.
pub const MAX_READ_PASSAGES: usize = 4;

/// One knowledge file saved on a Pal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KnowledgeFile {
    /// Stable id the model cites as the source id.
    pub id: String,
    /// Display name the model cites.
    pub name: String,
    /// The full file text. Never placed in the prompt block;
    /// the model reaches it only through the knowledge tool.
    pub text: String,
}

/// One instruction only skill snapshot saved on a Pal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkillSnapshot {
    /// Exact skill name the model passes to the skill tool.
    pub name: String,
    /// The skill instructions text.
    pub content: String,
}

/// One passage hit from a knowledge search or read.
#[derive(Debug, Clone, PartialEq)]
pub struct KnowledgeHit {
    /// Id of the file the passage came from.
    pub file_id: String,
    /// Name of the file the passage came from.
    pub file_name: String,
    /// 1-based passage number inside its file.
    pub passage: usize,
    /// Total passages in that file.
    pub total_passages: usize,
    /// The passage text.
    pub text: String,
    /// Relevance score for a search hit; 0 for a direct read.
    pub score: f64,
}

/// Split `text` into passage windows of 1,400 chars with a
/// step of 1,200 chars, so neighbours overlap by 200 chars.
/// A partial final window is included. Windows are built on
/// chars, so sizes are exact char counts, never byte counts.
pub fn passages(text: &str) -> Vec<String> {
    let chars: Vec<char> = text.chars().collect();
    let mut out = Vec::new();
    let mut start = 0usize;
    while start < chars.len() {
        let end = (start + PASSAGE_WINDOW_CHARS).min(chars.len());
        out.push(chars[start..end].iter().collect());
        if end == chars.len() {
            break;
        }
        start += PASSAGE_STEP_CHARS;
    }
    out
}

const FILLER: &[&str] = &[
    "a", "an", "the", "i", "my", "me", "user", "users", "is", "are", "am", "to", "of", "and",
    "for", "in", "on", "it", "this", "that", "please", "remember",
];

/// The match key for a text: lowercased, whitespace runs
/// collapsed to one space, trimmed, with trailing sentence
/// punctuation characters stripped.
pub fn match_key(text: &str) -> String {
    let lowered = text.to_lowercase();
    let mut collapsed = String::with_capacity(lowered.len());
    let mut last_was_space = false;
    for ch in lowered.chars() {
        if ch.is_whitespace() {
            if !last_was_space {
                collapsed.push(' ');
            }
            last_was_space = true;
        } else {
            collapsed.push(ch);
            last_was_space = false;
        }
    }
    let trimmed = collapsed.trim();
    trimmed
        .trim_end_matches(|c| c == '.' || c == '!' || c == '?')
        .to_owned()
}

/// The distinct content tokens of a text: maximal runs of
/// Unicode alphanumeric chars over its match key, minus the
/// filler word set.
pub fn match_tokens(text: &str) -> HashSet<String> {
    let key = match_key(text);
    let mut tokens = HashSet::new();
    let mut current = String::new();
    for ch in key.chars() {
        if ch.is_alphanumeric() {
            current.push(ch);
        } else if !current.is_empty() {
            if !FILLER.contains(&current.as_str()) {
                tokens.insert(current.clone());
            }
            current.clear();
        }
    }
    if !current.is_empty() && !FILLER.contains(&current.as_str()) {
        tokens.insert(current);
    }
    tokens
}

/// Relevance of `text` to `query`: the share of distinct
/// query terms present in the content tokens, plus 1.0 when
/// the query is non-blank and the content key contains the
/// whole query key. A query with no terms scores 0.
pub fn relevance(text: &str, query: &str) -> f64 {
    let terms = match_tokens(query);
    if terms.is_empty() {
        return 0.0;
    }
    let content = match_tokens(text);
    let matches = terms.intersection(&content).count();
    let mut score = matches as f64 / terms.len() as f64;
    let query_key = match_key(query);
    if !query_key.is_empty() && match_key(text).contains(&query_key) {
        score += 1.0;
    }
    score
}

/// Search the knowledge files for passages matching `query`.
/// When `file_id` is given, only that file is searched. Each
/// passage is scored on its text plus the file name. Hits at
/// or below 0 are dropped unless the query is blank. Order is
/// score descending, then file name ascending, then passage
/// number ascending, and at most 6 hits come back.
pub fn search_knowledge(
    files: &[KnowledgeFile],
    query: &str,
    file_id: Option<&str>,
) -> Vec<KnowledgeHit> {
    let mut hits: Vec<KnowledgeHit> = Vec::new();
    for file in files {
        if let Some(wanted) = file_id {
            if file.id != wanted {
                continue;
            }
        }
        let windows = passages(&file.text);
        let total = windows.len();
        for (index, window) in windows.into_iter().enumerate() {
            let score = relevance(&format!("{} {}", window, file.name), query);
            if !query.trim().is_empty() && score <= 0.0 {
                continue;
            }
            hits.push(KnowledgeHit {
                file_id: file.id.clone(),
                file_name: file.name.clone(),
                passage: index + 1,
                total_passages: total,
                text: window,
                score,
            });
        }
    }
    hits.sort_by(|a, b| {
        b.score
            .partial_cmp(&a.score)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| a.file_name.cmp(&b.file_name))
            .then_with(|| a.passage.cmp(&b.passage))
    });
    hits.truncate(MAX_SEARCH_HITS);
    hits
}

/// Read up to 4 passages from one file, starting at the
/// 1-based `passage`. Empty when the file is unknown or the
/// passage is out of range.
pub fn read_knowledge(files: &[KnowledgeFile], file_id: &str, passage: usize) -> Vec<KnowledgeHit> {
    let Some(file) = files.iter().find(|f| f.id == file_id) else {
        return Vec::new();
    };
    let windows = passages(&file.text);
    if passage == 0 || passage > windows.len() {
        return Vec::new();
    }
    let total = windows.len();
    windows
        .into_iter()
        .enumerate()
        .skip(passage - 1)
        .take(MAX_READ_PASSAGES)
        .map(|(index, text)| KnowledgeHit {
            file_id: file.id.clone(),
            file_name: file.name.clone(),
            passage: index + 1,
            total_passages: total,
            text,
            score: 0.0,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn patterned(chars: usize) -> String {
        (0..chars)
            .map(|i| char::from(b'a' + (i % 26) as u8))
            .collect()
    }

    fn file(id: &str, name: &str, text: &str) -> KnowledgeFile {
        KnowledgeFile {
            id: id.to_owned(),
            name: name.to_owned(),
            text: text.to_owned(),
        }
    }

    #[test]
    fn passage_windows_have_the_right_sizes_and_overlaps() {
        let text = patterned(3_000);
        let windows = passages(&text);
        let sizes: Vec<usize> = windows.iter().map(|w| w.chars().count()).collect();
        assert_eq!(sizes, vec![1400, 1400, 600]);
        let chars: Vec<char> = text.chars().collect();
        let second_start: String = chars[1200..1400].iter().collect();
        assert!(windows[1].starts_with(&second_start));
        let first_tail: String = chars[1200..1400].iter().collect();
        assert!(windows[0].ends_with(&first_tail));
        let third: String = chars[2400..3000].iter().collect();
        assert_eq!(windows[2], third);
    }

    #[test]
    fn empty_text_has_no_passages() {
        assert!(passages("").is_empty());
    }

    #[test]
    fn relevance_full_term_match_scores_one_without_bonus() {
        assert_eq!(relevance("alpha beta", "beta alpha"), 1.0);
    }

    #[test]
    fn relevance_no_match_scores_zero() {
        assert_eq!(relevance("alpha beta", "zebra"), 0.0);
        assert_eq!(relevance("alpha beta", "the a an"), 0.0);
        assert_eq!(relevance("alpha beta", ""), 0.0);
    }

    #[test]
    fn relevance_substring_adds_the_bonus() {
        assert_eq!(relevance("alpha beta gamma", "alpha beta"), 2.0);
        assert_eq!(relevance("alpha beta gamma", "beta"), 2.0);
    }

    #[test]
    fn search_orders_by_score_then_name_then_passage() {
        let files = vec![
            file("b", "Beta notes", "zebra"),
            file("a", "Alpha notes", "zebra"),
        ];
        let hits = search_knowledge(&files, "zebra", None);
        assert_eq!(hits.len(), 2);
        assert_eq!(hits[0].file_name, "Alpha notes");
        assert_eq!(hits[1].file_name, "Beta notes");
        let filtered = search_knowledge(&files, "zebra", Some("b"));
        assert_eq!(filtered.len(), 1);
        assert_eq!(filtered[0].file_id, "b");
    }

    #[test]
    fn search_takes_at_most_six_hits() {
        let big = "zebra ".repeat(2_000);
        let files = vec![file("big", "Big", &big)];
        let hits = search_knowledge(&files, "zebra", None);
        assert_eq!(hits.len(), 6);
    }

    #[test]
    fn read_knowledge_pages_four_at_a_time() {
        let files = vec![file("big", "Big", &patterned(7_000))];
        let hits = read_knowledge(&files, "big", 2);
        let numbers: Vec<usize> = hits.iter().map(|h| h.passage).collect();
        assert_eq!(numbers, vec![2, 3, 4, 5]);
        assert!(hits.iter().all(|h| h.total_passages == 6));
        assert!(read_knowledge(&files, "big", 99).is_empty());
        assert!(read_knowledge(&files, "big", 0).is_empty());
        assert!(read_knowledge(&files, "ghost", 1).is_empty());
    }
}
