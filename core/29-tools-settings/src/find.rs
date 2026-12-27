//! app_settings_find: search the catalog by plain words.
//!
//! Scoring follows the original's search shape: a word
//! that hits the key scores most, a keyword hit next, an
//! about hit least, and a word equal to the whole key
//! outranks everything. An empty query lists every row,
//! like the original. Rows come back best first, then by
//! key, capped by the named find cap setting.

use crate::catalog::{Catalog, CatalogEntry};

/// One matched row with its score.
#[derive(Debug, Clone, PartialEq)]
pub struct FindHit<'a> {
    /// The matched row.
    pub entry: &'a CatalogEntry,
    /// The match score; higher is a better match.
    pub score: u32,
}

fn words(text: &str) -> Vec<String> {
    text.to_ascii_lowercase()
        .split(|ch: char| !ch.is_alphanumeric() && ch != '_')
        .filter(|word| !word.is_empty())
        .map(|word| word.to_string())
        .collect()
}

fn score(entry: &CatalogEntry, query_words: &[String], whole: &str) -> u32 {
    let mut total = 0;
    if !whole.is_empty() && entry.key == whole {
        total += 100;
    }
    let key_words = words(&entry.key);
    let keyword_words = words(&entry.keywords);
    let about_words = words(&entry.about);
    for word in query_words {
        if key_words.iter().any(|candidate| candidate == word) {
            total += 10;
        } else if entry.key.contains(word.as_str()) {
            total += 6;
        }
        if keyword_words.iter().any(|candidate| candidate == word) {
            total += 5;
        }
        if about_words.iter().any(|candidate| candidate == word) {
            total += 2;
        }
    }
    total
}

/// Search the catalog for `query`, best matches first,
/// capped at `max_results` rows. An empty query returns
/// the whole catalog in key order, capped the same way.
pub fn find_settings<'a>(catalog: &'a Catalog, query: &str, max_results: u32) -> Vec<FindHit<'a>> {
    let query_words = words(query);
    let whole = query.trim().to_ascii_lowercase();
    let mut hits: Vec<FindHit> = if query_words.is_empty() {
        catalog
            .entries
            .iter()
            .map(|entry| FindHit { entry, score: 1 })
            .collect()
    } else {
        catalog
            .entries
            .iter()
            .map(|entry| FindHit {
                entry,
                score: score(entry, &query_words, &whole),
            })
            .filter(|hit| hit.score > 0)
            .collect()
    };
    hits.sort_by(|a, b| {
        b.score
            .cmp(&a.score)
            .then_with(|| a.entry.key.cmp(&b.entry.key))
    });
    hits.truncate(max_results.max(1) as usize);
    hits
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::build_catalog;
    use pa_config::Settings;

    fn catalog() -> Catalog {
        build_catalog(&Settings::default(), 2000, "SETTINGS")
    }

    #[test]
    fn empty_query_lists_the_catalog() {
        let catalog = catalog();
        let hits = find_settings(&catalog, "", 25);
        assert_eq!(hits.len(), 25);
        let all = find_settings(&catalog, "  ", 10_000);
        assert_eq!(all.len(), catalog.entries.len());
    }

    #[test]
    fn words_find_rows_by_key_keyword_and_about() {
        let catalog = catalog();
        let hits = find_settings(&catalog, "temperature", 25);
        assert_eq!(hits[0].entry.key, "sampler_temp");
        let hits = find_settings(&catalog, "context window", 25);
        assert!(hits.iter().any(|hit| hit.entry.key == "n_ctx"));
        let hits = find_settings(&catalog, "agent settings access", 25);
        assert_eq!(hits[0].entry.key, "agent_settings_access");
    }

    #[test]
    fn an_exact_key_outranks_partial_hits() {
        let catalog = catalog();
        let hits = find_settings(&catalog, "max_tokens", 25);
        assert_eq!(hits[0].entry.key, "max_tokens");
    }

    #[test]
    fn nonsense_matches_nothing() {
        let catalog = catalog();
        assert!(find_settings(&catalog, "zzqqxxyy", 25).is_empty());
    }
}
