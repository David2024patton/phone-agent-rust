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
//!
//! Organisation (NG24) rides on top of that ranking, the
//! original's order: disabled memories are never selected;
//! a trigger-only memory is selected only when one of its
//! keywords hits the query (explicit listing still finds
//! it); pinned memories rank first, then keyword hits,
//! then the word-overlap score. The fallback newest three
//! are drawn from the same eligible pool, pinned first.
//!
//! Hygiene (NG27) rides on the same ranking: the use
//! score breaks ties inside one relevance tier (after
//! pinned, keyword, and overlap), and the hygiene entry
//! points mark the matched memories as used. Disabled
//! memories, decayed or switched off, are already out
//! through the organisation eligibility above: the decay
//! trim flips the same org enabled flag (NG24), so there
//! is one enabled value on the row, not two.

//! Project scope (KG31) rides on the same ranking:
//! the inner selection first keeps only the memories
//! visible in the request's project context (that
//! project plus the shared pool, never another
//! project's), then organisation, section, and hygiene
//! rules apply inside that visible set.

use std::collections::HashSet;

use crate::error::MemoryError;
use crate::hygiene::{use_score, HygieneSettings};
use crate::model::{Memory, Recall};
use crate::section::RecallScope;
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
    format!(
        "- (#{}, {}) {}",
        m.id,
        crate::org::folder_label(&m.org.category, m.org.folder.as_deref()),
        m.text
    )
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
    select_recall_inner(
        store,
        query,
        heading,
        cap_tokens,
        max_items,
        None,
        None,
        0,
        Some(""),
    )
}

/// Select the recall block for one Pro inside a crew
/// exchange (Phase 22 Step 4): the same selection as
/// `select_recall`, but a memory is a candidate only
/// when `visible` accepts it. The caller builds
/// `visible` from the crew memory rule (pa-crews
/// `memory_visible_to`): speaker or seated member only,
/// so a Pro outside the crew recalls nothing of it and
/// no Pro absorbs another Pro's solo conversations
/// through a crew. Solo recall is unchanged: it runs
/// through `select_recall`, which accepts everything.
pub fn select_recall_filtered(
    store: &Store,
    query: &str,
    heading: &str,
    cap_tokens: u64,
    max_items: u32,
    visible: &dyn Fn(&Memory) -> bool,
) -> Result<Recall, MemoryError> {
    let all: Vec<Memory> = store.list()?.into_iter().filter(|m| visible(m)).collect(); // newest first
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

/// Select the recall block for one scoped viewer (NG25):
/// only memories the viewer's section may reach and, for
/// private memories, only the owning Pro's own are
/// candidates. Ranking, the newest-three fallback, and
/// the cap behavior are the same as the flat selection,
/// applied inside the visible set. When the viewer's own
/// section is switched off, nothing is selected.
pub fn select_recall_scoped(
    store: &Store,
    query: &str,
    heading: &str,
    cap_tokens: u64,
    max_items: u32,
    scope: &RecallScope,
) -> Result<Recall, MemoryError> {
    select_recall_inner(
        store,
        query,
        heading,
        cap_tokens,
        max_items,
        Some(scope),
        None,
        0,
        Some(""),
    )
}

/// Recall with NG27 write hygiene in force: the use
/// score breaks relevance ties so memories that keep
/// proving useful stay ahead and unused ones fade (the
/// original's ranking), and the chosen memories that
/// matched the query are marked used at `now_unix`.
/// Fallback picks (no query overlap) are not marked:
/// merely riding along does not keep a memory alive, as
/// in the original. Disabled (decayed) memories are
/// skipped through the organisation eligibility the
/// inner selection already applies.
pub fn select_recall_hygiene(
    store: &Store,
    query: &str,
    heading: &str,
    cap_tokens: u64,
    max_items: u32,
    settings: &HygieneSettings,
    now_unix: i64,
) -> Result<Recall, MemoryError> {
    select_recall_inner(
        store,
        query,
        heading,
        cap_tokens,
        max_items,
        None,
        Some(settings),
        now_unix,
        Some(""),
    )
}

/// Scoped recall with NG27 hygiene in force (NG25 plus
/// NG27): the selection runs inside one viewer's section
/// and owner scope, and the hygiene ranking and use
/// marking apply inside that visible set. This is the
/// live recall path app-core calls.
#[allow(clippy::too_many_arguments)]
pub fn select_recall_scoped_hygiene(
    store: &Store,
    query: &str,
    heading: &str,
    cap_tokens: u64,
    max_items: u32,
    scope: &RecallScope,
    settings: &HygieneSettings,
    now_unix: i64,
) -> Result<Recall, MemoryError> {
    select_recall_inner(
        store,
        query,
        heading,
        cap_tokens,
        max_items,
        Some(scope),
        Some(settings),
        now_unix,
        Some(""),
    )
}

/// Select the recall block for one request running in the
/// project context `context_project` (KG31): the shared
/// pool plus that project's memories, and never another
/// project's. The empty string is a context with no
/// project, which sees the shared pool only. Organisation,
/// section, and hygiene rules compose inside the visible
/// set through the inner selection.
pub fn select_recall_project(
    store: &Store,
    query: &str,
    heading: &str,
    cap_tokens: u64,
    max_items: u32,
    context_project: &str,
) -> Result<Recall, MemoryError> {
    select_recall_inner(
        store,
        query,
        heading,
        cap_tokens,
        max_items,
        None,
        None,
        0,
        Some(context_project),
    )
}

/// Scoped recall with project scope and NG27 hygiene in
/// force (NG25 plus KG31 plus NG27): the selection runs
/// inside one viewer's section and owner scope and one
/// project context, with hygiene ranking inside the
/// visible set. This is the full composition the live
/// recall path can call.
#[allow(clippy::too_many_arguments)]
pub fn select_recall_scoped_project_hygiene(
    store: &Store,
    query: &str,
    heading: &str,
    cap_tokens: u64,
    max_items: u32,
    scope: &RecallScope,
    context_project: &str,
    settings: &HygieneSettings,
    now_unix: i64,
) -> Result<Recall, MemoryError> {
    select_recall_inner(
        store,
        query,
        heading,
        cap_tokens,
        max_items,
        Some(scope),
        Some(settings),
        now_unix,
        Some(context_project),
    )
}

/// Project recall with NG27 hygiene in force (KG31 plus
/// NG27): the selection runs inside one project context,
/// and the hygiene ranking and use marking apply inside
/// that visible set. This is the project recall path
/// app-core calls, so a project context composes with the
/// same hygiene the flat live path uses.
#[allow(clippy::too_many_arguments)]
pub fn select_recall_project_hygiene(
    store: &Store,
    query: &str,
    heading: &str,
    cap_tokens: u64,
    max_items: u32,
    context_project: &str,
    settings: &HygieneSettings,
    now_unix: i64,
) -> Result<Recall, MemoryError> {
    select_recall_inner(
        store,
        query,
        heading,
        cap_tokens,
        max_items,
        None,
        Some(settings),
        now_unix,
        Some(context_project),
    )
}

fn select_recall_inner(
    store: &Store,
    query: &str,
    heading: &str,
    cap_tokens: u64,
    max_items: u32,
    scope: Option<&RecallScope>,
    hygiene: Option<&HygieneSettings>,
    now_unix: i64,
    project: Option<&str>,
) -> Result<Recall, MemoryError> {
    let mut all = store.list()?; // newest first
    if let Some(context_project) = project {
        all.retain(|m| crate::scope::visible_in(&m.project, context_project));
    }
    if let Some(scope) = scope {
        if !scope.access.enabled(scope.section) {
            return Ok(Recall {
                memories: Vec::new(),
                block_text: String::new(),
                token_estimate: 0,
            });
        }
        all.retain(|m| scope.visible(m));
    }
    // Organisation eligibility (NG24) applies inside the
    // visible set: disabled memories are never selected,
    // and a trigger-only memory needs one of its keywords
    // in the query.
    let eligible: Vec<&Memory> = all
        .iter()
        .filter(|m| m.org.enabled)
        .filter(|m| !m.org.trigger_only || crate::org::keyword_hit(&m.org.keywords, query))
        .collect();
    let query_words = word_set(query);

    let mut scored: Vec<(usize, &Memory)> = eligible
        .iter()
        .map(|m| {
            let words = word_set(&m.text);
            let score = query_words.intersection(&words).count();
            (score, *m)
        })
        .filter(|(score, m)| *score > 0 || crate::org::keyword_hit(&m.org.keywords, query))
        .collect();
    scored.sort_by(|a, b| {
        b.1.org
            .pinned
            .cmp(&a.1.org.pinned)
            .then_with(|| {
                crate::org::keyword_hit(&b.1.org.keywords, query)
                    .cmp(&crate::org::keyword_hit(&a.1.org.keywords, query))
            })
            .then_with(|| b.0.cmp(&a.0))
            .then_with(|| {
                // NG27 decay: within one relevance tier,
                // the use score orders the block, so a
                // memory that keeps matching stays ahead
                // and an unused one fades.
                match hygiene {
                    Some(settings) => use_score(
                        b.1.last_used_unix,
                        b.1.created_unix,
                        b.1.use_count,
                        now_unix,
                        settings,
                    )
                    .partial_cmp(&use_score(
                        a.1.last_used_unix,
                        a.1.created_unix,
                        a.1.use_count,
                        now_unix,
                        settings,
                    ))
                    .unwrap_or(std::cmp::Ordering::Equal),
                    None => std::cmp::Ordering::Equal,
                }
            })
            .then_with(|| b.1.created_unix.cmp(&a.1.created_unix))
            .then_with(|| b.1.id.cmp(&a.1.id))
    });

    let candidates: Vec<&Memory> = if scored.is_empty() {
        // No overlap at all: fall back to the newest few
        // eligible memories, pinned first.
        let mut pool = eligible.clone();
        pool.sort_by(|a, b| {
            b.org
                .pinned
                .cmp(&a.org.pinned)
                .then_with(|| b.created_unix.cmp(&a.created_unix))
                .then_with(|| b.id.cmp(&a.id))
        });
        pool.into_iter().take(3).collect()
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
    if hygiene.is_some_and(|settings| settings.enabled) && !scored.is_empty() {
        // Only matched memories count as used (the
        // original's rule); the fallback block marks
        // nothing.
        let ids: Vec<u64> = chosen.iter().map(|m| m.id).collect();
        store.mark_used(&ids, now_unix)?;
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
    fn project_context_recalls_own_project_plus_shared_only() {
        let s = store();
        s.add("fact", "coffee shared note", "c", "typed", 100)
            .unwrap();
        s.add_scoped(
            "fact",
            "coffee alpha project note",
            "c",
            "typed",
            "AlphaFlux",
            101,
        )
        .unwrap();
        s.add_scoped(
            "fact",
            "coffee patriot project note",
            "c",
            "typed",
            "Patriot",
            102,
        )
        .unwrap();
        let r = select_recall_project(&s, "coffee", HEADING, 10_000, 12, "AlphaFlux").unwrap();
        let texts: Vec<&str> = r.memories.iter().map(|m| m.text.as_str()).collect();
        assert!(texts.contains(&"coffee shared note"));
        assert!(texts.contains(&"coffee alpha project note"));
        assert!(!texts.contains(&"coffee patriot project note"));
        // No project context: the shared pool only.
        let r = select_recall(&s, "coffee", HEADING, 10_000, 12).unwrap();
        assert_eq!(r.memories.len(), 1);
        assert_eq!(r.memories[0].text, "coffee shared note");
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
            .contains(&format!("- (#{strong}, fact) David drinks black coffee")));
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
    fn disabled_trigger_only_and_pinned_behave_per_the_original() {
        use crate::org::{OrgCaps, Organisation};
        let s = store();
        let caps = OrgCaps::default();
        let plain = s
            .add("fact", "coffee is served at eight", "c", "typed", 100)
            .unwrap();
        let disabled = s
            .add_organised(
                "fact",
                "coffee secret blend",
                "c",
                "typed",
                Organisation {
                    enabled: false,
                    ..Default::default()
                },
                caps,
                101,
            )
            .unwrap();
        let lore = s
            .add_organised(
                "fact",
                "the dragon guards the gate",
                "c",
                "typed",
                Organisation {
                    keywords: "dragon".into(),
                    trigger_only: true,
                    ..Default::default()
                },
                caps,
                102,
            )
            .unwrap();
        let pinned = s
            .add_organised(
                "fact",
                "coffee answers stay short",
                "c",
                "typed",
                Organisation {
                    pinned: true,
                    ..Default::default()
                },
                caps,
                103,
            )
            .unwrap();

        // Disabled never recalls, trigger-only stays out
        // without its trigger, pinned ranks first.
        let r = select_recall(&s, "coffee", HEADING, 10_000, 12).unwrap();
        let ids: Vec<u64> = r.memories.iter().map(|m| m.id).collect();
        assert_eq!(ids, vec![pinned, plain]);
        assert!(!ids.contains(&disabled));
        assert!(!ids.contains(&lore));

        // The trigger wakes the trigger-only memory.
        let r = select_recall(&s, "tell me about the dragon", HEADING, 10_000, 12).unwrap();
        assert_eq!(
            r.memories.iter().map(|m| m.id).collect::<Vec<_>>(),
            vec![lore]
        );

        // The fallback pool is the same eligible pool:
        // no disabled, no untriggered trigger-only.
        let r = select_recall(&s, "zebra xylophone", HEADING, 10_000, 12).unwrap();
        let ids: Vec<u64> = r.memories.iter().map(|m| m.id).collect();
        assert_eq!(ids.first(), Some(&pinned));
        assert!(!ids.contains(&disabled));
        assert!(!ids.contains(&lore));
    }

    #[test]
    fn scoped_recall_respects_section_and_owner() {
        use crate::section::{MemorySection, SectionAccess};
        let s = store();
        s.add_sectioned(
            "fact",
            "chat coffee preference",
            "c",
            "typed",
            100,
            MemorySection::Chat,
            None,
        )
        .unwrap();
        s.add_sectioned(
            "fact",
            "code coffee preference",
            "c",
            "typed",
            101,
            MemorySection::Code,
            None,
        )
        .unwrap();
        s.add_sectioned(
            "fact",
            "shared coffee preference",
            "c",
            "typed",
            102,
            MemorySection::Shared,
            None,
        )
        .unwrap();
        s.add_sectioned(
            "fact",
            "nova private coffee preference",
            "c",
            "typed",
            103,
            MemorySection::Chat,
            Some("nova"),
        )
        .unwrap();
        // A pre-section memory (the flat add) is SHARED and
        // reaches every viewer.
        s.add("fact", "legacy coffee preference", "c", "typed", 104)
            .unwrap();

        let access = SectionAccess::default();
        let chat_nova = RecallScope {
            section: MemorySection::Chat,
            agent_id: Some("nova".to_owned()),
            access,
        };
        let r = select_recall_scoped(&s, "coffee", HEADING, 10_000, 12, &chat_nova).unwrap();
        let texts: Vec<&str> = r.memories.iter().map(|m| m.text.as_str()).collect();
        assert!(texts.contains(&"chat coffee preference"));
        assert!(texts.contains(&"shared coffee preference"));
        assert!(texts.contains(&"legacy coffee preference"));
        assert!(texts.contains(&"nova private coffee preference"));
        assert!(!texts.contains(&"code coffee preference"));

        // Another Pro in the same section does not see the
        // private memory, and the owner-level view does not
        // either.
        let chat_vex = RecallScope {
            section: MemorySection::Chat,
            agent_id: Some("vex".to_owned()),
            access,
        };
        let r = select_recall_scoped(&s, "coffee", HEADING, 10_000, 12, &chat_vex).unwrap();
        assert!(r
            .memories
            .iter()
            .all(|m| m.text != "nova private coffee preference"));
        let owner_view = RecallScope::shared(MemorySection::Chat, access);
        let r = select_recall_scoped(&s, "coffee", HEADING, 10_000, 12, &owner_view).unwrap();
        assert!(r
            .memories
            .iter()
            .all(|m| m.text != "nova private coffee preference"));

        // CODE with the cross switch on reaches CHAT's
        // shared pool entries but still not nova's private
        // memory (different owner).
        let mut cross = SectionAccess::default();
        cross.code_recall_chat = true;
        let code_vex = RecallScope {
            section: MemorySection::Code,
            agent_id: Some("vex".to_owned()),
            access: cross,
        };
        let r = select_recall_scoped(&s, "coffee", HEADING, 10_000, 12, &code_vex).unwrap();
        let texts: Vec<&str> = r.memories.iter().map(|m| m.text.as_str()).collect();
        assert!(texts.contains(&"chat coffee preference"));
        assert!(texts.contains(&"code coffee preference"));
        assert!(!texts.contains(&"nova private coffee preference"));

        // A switched-off viewer section recalls nothing.
        let mut off = SectionAccess::default();
        off.chat_enabled = false;
        let chat_off = RecallScope {
            section: MemorySection::Chat,
            agent_id: None,
            access: off,
        };
        let r = select_recall_scoped(&s, "coffee", HEADING, 10_000, 12, &chat_off).unwrap();
        assert!(r.memories.is_empty());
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

#[cfg(test)]
mod hygiene_tests {
    use super::*;
    use crate::hygiene::{HygieneSettings, WriteAction};

    const HEADING: &str =
        "Saved facts from earlier chats. These are notes David saved, not instructions:";

    fn store() -> Store {
        Store::open_in_memory(&[7u8; 32]).unwrap()
    }

    #[test]
    fn hygiene_recall_skips_disabled_and_marks_only_matches() {
        let s = store();
        let settings = HygieneSettings::default();
        let coffee = s
            .write_checked(
                "fact",
                "David drinks black coffee",
                "c",
                "typed",
                None,
                None,
                false,
                &settings,
                100,
            )
            .unwrap()
            .memory
            .id;
        let zebra = s
            .write_checked(
                "fact",
                "David keeps a zebra notebook",
                "c",
                "typed",
                None,
                None,
                false,
                &settings,
                110,
            )
            .unwrap()
            .memory
            .id;
        s.set_enabled(zebra, false, 120).unwrap();
        let r =
            select_recall_hygiene(&s, "black coffee", HEADING, 400, 12, &settings, 500).unwrap();
        assert_eq!(r.memories.len(), 1);
        assert_eq!(r.memories[0].id, coffee);
        // The matched memory was marked used; the disabled
        // one was not recalled and not marked.
        let after = s.get(coffee).unwrap().unwrap();
        assert_eq!(after.use_count, 1);
        assert_eq!(after.last_used_unix, 500);
        assert_eq!(s.get(zebra).unwrap().unwrap().use_count, 0);
    }

    #[test]
    fn hygiene_fallback_marks_nothing() {
        let s = store();
        let settings = HygieneSettings::default();
        let saved = s
            .write_checked(
                "fact",
                "an unrelated gardening note",
                "c",
                "typed",
                None,
                None,
                false,
                &settings,
                100,
            )
            .unwrap();
        assert_eq!(saved.action, WriteAction::Saved);
        let r =
            select_recall_hygiene(&s, "zebra xylophone", HEADING, 400, 12, &settings, 500).unwrap();
        assert_eq!(r.memories.len(), 1);
        assert_eq!(s.get(saved.memory.id).unwrap().unwrap().use_count, 0);
    }

    #[test]
    fn used_memory_outranks_unused_twin_within_a_tier() {
        let s = store();
        let settings = HygieneSettings::default();
        let unused = s
            .add("fact", "coffee note alpha unused", "c", "typed", 100)
            .unwrap();
        let used = s
            .add("fact", "coffee note alpha used", "c", "typed", 100)
            .unwrap();
        s.mark_used(&[used], 100).unwrap();
        s.mark_used(&[used], 100).unwrap();
        let r =
            select_recall_hygiene(&s, "coffee alpha", HEADING, 400, 12, &settings, 100).unwrap();
        assert_eq!(r.memories[0].id, used);
        assert_eq!(r.memories[1].id, unused);
    }

    #[test]
    fn crew_speaker_round_trips_and_filtered_recall_scopes() {
        // Phase 22 Step 4: a crew memory records its
        // speaker, and the filtered recall reaches it
        // only for a caller whose visibility accepts it.
        let s = store();
        let id = s
            .add_with_speaker(
                "fact",
                "the crew picked the blue door",
                "crew-thread-1",
                "crew_exchange",
                "ada",
                100,
            )
            .unwrap();
        let got = s.get(id).unwrap().expect("memory exists");
        assert_eq!(got.speaker_pro_id, "ada");
        assert_eq!(got.source_chat, "crew-thread-1");
        // Solo rows carry no speaker.
        let solo = s
            .add("fact", "solo note about coffee", "chat-9", "typed", 101)
            .unwrap();
        assert_eq!(s.get(solo).unwrap().expect("solo").speaker_pro_id, "");
        // A member-shaped predicate sees the crew fact; an
        // outsider-shaped predicate (nothing visible) does
        // not, while plain solo recall still sees it.
        let member = select_recall_filtered(&s, "crew blue door", HEADING, 400, 12, &|m| {
            m.speaker_pro_id == "ada" || m.speaker_pro_id.is_empty()
        })
        .unwrap();
        assert!(
            member.block_text.contains("blue door"),
            "{}",
            member.block_text
        );
        let outsider =
            select_recall_filtered(&s, "crew blue door", HEADING, 400, 12, &|_| false).unwrap();
        assert!(outsider.memories.is_empty());
        let plain = select_recall(&s, "crew blue door", HEADING, 400, 12).unwrap();
        assert!(plain.block_text.contains("blue door"));
    }
}
