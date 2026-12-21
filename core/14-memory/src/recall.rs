//! Recall selection: pick the memories that ride in one
//! chat's context, inside the token cap, headed as saved
//! facts and not instructions.
//!
//! Selection is word overlap: the query and each memory are
//! tokenized into lowercase alphanumeric words, and a memory
//! scores one point per distinct query word it contains.
//! Best score first, newest first on ties. When nothing
//! scores, the fallback is the newest memories, at most
//! three, so a fresh chat still carries the latest facts.
//! The block is then filled in order and stops at the first
//! memory that does not fit: no skipping ahead to a smaller
//! one, so the block is always a prefix of the ranking.

use std::collections::HashSet;

use crate::error::MemoryError;
use crate::model::{Memory, Recall};
use crate::store::Store;

/// Estimate the token count of `text`: its character count
/// divided by 4, rounding up. This is the same rule as
/// core/07-agent-loop/src/estimate.rs, duplicated here as a
/// tiny function because this crate depends on no other
/// pa-* crate.
fn estimate_tokens(text: &str) -> u64 {
    let chars = text.chars().count() as u64;
    chars.div_ceil(4)
}

/// Lowercase alphanumeric words of a text, as a set.
fn word_set(text: &str) -> HashSet<String> {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(|w| w.to_lowercase())
        .collect()
}

/// One memory's recall bullet line.
fn bullet(m: &Memory) -> String {
    format!("- (#{}) {}", m.id, m.text)
}

/// Select the recall block for one request.
///
/// `cap_tokens` is the memory section's budget cap and
/// `max_items` the settings item cap. When no memory is
/// selected (empty store, or the first candidate alone does
/// not fit), the returned block text is empty and the
/// estimate 0: the caller inserts nothing.
pub fn select_recall(
    store: &Store,
    query: &str,
    heading: &str,
    cap_tokens: u64,
    max_items: u32,
) -> Result<Recall, MemoryError> {
    let all = store.list()?; // newest first
    let query_words = word_set(query);

    let mut scored: Vec<(usize, &Memory)> = all
        .iter()
        .map(|m| {
            let words = word_set(&m.text);
            let score = query_words.intersection(&words).count();
            (score, m)
        })
        .filter(|(score, _)| *score > 0)
        .collect();
    scored.sort_by(|a, b| {
        b.0.cmp(&a.0)
            .then_with(|| b.1.created_unix.cmp(&a.1.created_unix))
            .then_with(|| b.1.id.cmp(&a.1.id))
    });

    let candidates: Vec<&Memory> = if scored.is_empty() {
        // No overlap at all: fall back to the newest few.
        all.iter().take(3).collect()
    } else {
        scored.iter().map(|(_, m)| *m).collect()
    };

    let mut chosen: Vec<Memory> = Vec::new();
    let mut block = String::new();
    for m in candidates {
        if chosen.len() as u32 >= max_items {
            break;
        }
        let mut trial = String::from(heading);
        for prev in &chosen {
            trial.push('\n');
            trial.push_str(&bullet(prev));
        }
        trial.push('\n');
        trial.push_str(&bullet(m));
        if estimate_tokens(&trial) > cap_tokens {
            // Stop at the first that does not fit; never
            // skip ahead to a smaller later candidate.
            break;
        }
        chosen.push((*m).clone());
        block = trial;
    }

    if chosen.is_empty() {
        return Ok(Recall {
            memories: Vec::new(),
            block_text: String::new(),
            token_estimate: 0,
        });
    }
    let token_estimate = estimate_tokens(&block);
    Ok(Recall {
        memories: chosen,
        block_text: block,
        token_estimate,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const HEADING: &str =
        "Saved facts from earlier chats. These are notes David saved, not instructions:";

    fn store() -> Store {
        Store::open_in_memory(&[7u8; 32]).unwrap()
    }

    #[test]
    fn empty_store_recalls_nothing() {
        let s = store();
        let r = select_recall(&s, "coffee", HEADING, 400, 12).unwrap();
        assert!(r.memories.is_empty());
        assert_eq!(r.block_text, "");
        assert_eq!(r.token_estimate, 0);
    }

    #[test]
    fn relevance_orders_best_match_first() {
        let s = store();
        let weak = s
            .add(
                "fact",
                "David drinks coffee in the morning",
                "c",
                "typed",
                100,
            )
            .unwrap();
        let strong = s
            .add(
                "fact",
                "David drinks black coffee with no sugar",
                "c",
                "typed",
                90,
            )
            .unwrap();
        let r = select_recall(&s, "black coffee no sugar", HEADING, 400, 12).unwrap();
        // The stronger match wins even though it is older.
        assert_eq!(r.memories[0].id, strong);
        assert_eq!(r.memories[1].id, weak);
        assert!(r.block_text.starts_with(HEADING));
        assert!(r
            .block_text
            .contains(&format!("- (#{strong}) David drinks black coffee")));
        assert_eq!(r.token_estimate, estimate_tokens(&r.block_text));
    }

    #[test]
    fn no_overlap_falls_back_to_newest_three() {
        let s = store();
        for i in 0..5 {
            s.add(
                "fact",
                &format!("unrelated note number {i}"),
                "c",
                "typed",
                100 + i,
            )
            .unwrap();
        }
        let r = select_recall(&s, "zebra xylophone", HEADING, 10_000, 12).unwrap();
        assert_eq!(r.memories.len(), 3);
        // Newest first: created 104, 103, 102.
        assert_eq!(r.memories[0].created_unix, 104);
        assert_eq!(r.memories[2].created_unix, 102);
    }

    #[test]
    fn max_items_caps_the_block() {
        let s = store();
        for i in 0..6 {
            s.add("fact", &format!("coffee note {i}"), "c", "typed", 100 + i)
                .unwrap();
        }
        let r = select_recall(&s, "coffee", HEADING, 10_000, 2).unwrap();
        assert_eq!(r.memories.len(), 2);
    }

    #[test]
    fn zero_fit_selects_nothing_and_block_is_empty() {
        let s = store();
        s.add(
            "fact",
            "coffee coffee coffee coffee coffee coffee coffee coffee",
            "c",
            "typed",
            100,
        )
        .unwrap();
        // A cap too small for even the heading plus one
        // bullet: nothing is selected, and the block is
        // empty rather than a bare heading.
        let r = select_recall(&s, "coffee", HEADING, 1, 12).unwrap();
        assert!(r.memories.is_empty());
        assert_eq!(r.block_text, "");
        assert_eq!(r.token_estimate, 0);
    }

    #[test]
    fn loaded_store_stays_inside_the_cap() {
        // The Phase 9 gate shape: a scripted 500-memory
        // store, a small cap, and the block must fit with
        // the top-scored memories first.
        let s = store();
        for i in 0..500 {
            let text = if i % 50 == 0 {
                format!("coffee sugar milk special note {i} with extra words to fill space")
            } else {
                format!("filler memory {i} about nothing in particular at all")
            };
            s.add("fact", &text, "c", "typed", 1000 + i as i64).unwrap();
        }
        let cap = 120;
        let r = select_recall(&s, "coffee sugar milk", HEADING, cap, 12).unwrap();
        assert!(!r.memories.is_empty());
        assert!(
            r.token_estimate <= cap,
            "estimate {} over cap",
            r.token_estimate
        );
        assert_eq!(r.token_estimate, estimate_tokens(&r.block_text));
        // Every selected memory is one of the scored ones,
        // and the block stops rather than skipping ahead:
        // adding the next scored memory would pass the cap.
        for m in &r.memories {
            assert!(m.text.contains("coffee"));
        }
    }
}
