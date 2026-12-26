//! Memory write hygiene (NG27): the checks the original
//! AndroidHarness runs on every memory write, ported one
//! for one from MemoryRepository.kt, MemoryPolicy.kt
//! (MemoryMatch), and MemoryOrganization.kt (MemoryUse).
//!
//! Three rules, all enforced here so every caller (the
//! agent remember tool, the memory screen, import) gets
//! the same behavior:
//!
//! - Exact duplicates: a write whose normalized key
//!   matches a stored memory changes nothing and reports
//!   the existing memory as unchanged. The tool layer
//!   answers with the original's words: "Already saved;
//!   no duplicate was created."
//! - Near duplicates: a write whose content words overlap
//!   a stored memory past the named thresholds is refused
//!   with the original's wording, unless the caller sets
//!   allow_similar after checking the two are distinct
//!   facts.
//! - Stale updates: an update must carry the exact text
//!   the caller last read for that id (previous_text). A
//!   missing or different previous text is refused with
//!   the original's wording, so a stale caller can never
//!   silently overwrite a newer edit.
//!
//! Decay: every memory carries a use count and a last
//! used time. Recall marks only the memories that matched
//! the query as used. A memory's use score fades with a
//! half life (the original: 30 days), and the score orders
//! recall within a relevance tier. When the enabled count
//! passes the named cap, the lowest scoring memories are
//! disabled, never deleted: the original's trim. A disabled
//! memory stays in the store and in the owner's list, is
//! left out of recall, and an exact re-save of its text is
//! refused with the original's disabled wording until the
//! owner enables it again. The enabled flag is the
//! organisation value on the shared row (NG24): the trim
//! flips `org.enabled` through the store's existing
//! set_enabled, and the memory screen's Enable pill is
//! the owner's undo, so hygiene composes with the landed
//! organisation fields instead of carrying its own.
//!
//! Diagnostics: every refusal and every decay returns
//! counts and ids only through the outcome and error
//! values; memory text never rides a diagnostic. Callers
//! log the `memory_hygiene_*` event names with those ids
//! and counts, and the pulses carry the same fields.

use std::collections::HashSet;

use rusqlite::params;

use crate::error::MemoryError;
use crate::model::Memory;
use crate::store::Store;

/// The insert step of a checked write, supplied by a
/// caller whose save carries more than the plain row:
/// organisation, section, and owner (NG24 and NG25).
/// The hygiene checks run the same either way; only the
/// final insert differs, so a checked save lands on the
/// shared row shape with every landed field intact
/// instead of bypassing them. The arguments are the
/// store, kind, text, source chat, source kind, and the
/// save time.
pub type CheckedSaver<'a> =
    dyn Fn(&Store, &str, &str, &str, &str, i64) -> Result<u64, MemoryError> + 'a;

/// The hygiene thresholds, as plain values. The caller
/// reads them from core/01-config settings and passes
/// them in; this crate depends on no other pa-* crate.
/// The defaults are the original's own numbers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HygieneSettings {
    /// Master switch: false turns every hygiene rule off
    /// and writes behave like the pre-NG27 store.
    pub enabled: bool,
    /// Near duplicate: the share of the smaller text's
    /// content words that must also appear in the other
    /// text, in percent. The original: 80 (0.8).
    pub near_overlap_percent: u32,
    /// Near duplicate: at least this many shared content
    /// words. The original: 3.
    pub near_min_shared_words: u32,
    /// Near duplicate: the smaller text must be at least
    /// this percent of the larger text's word count, so a
    /// short note never swallows a long one. The
    /// original: 65 (0.65).
    pub near_size_ratio_percent: u32,
    /// Decay: the use score half life, in days. The
    /// original: 30.
    pub decay_half_life_days: u32,
    /// Decay: at most this many enabled memories; past
    /// the cap the lowest scoring are disabled. The
    /// original: 400 (MAX_ENABLED).
    pub max_enabled: u32,
}

impl Default for HygieneSettings {
    fn default() -> Self {
        HygieneSettings {
            enabled: true,
            near_overlap_percent: 80,
            near_min_shared_words: 3,
            near_size_ratio_percent: 65,
            decay_half_life_days: 30,
            max_enabled: 400,
        }
    }
}

/// What one checked write did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WriteAction {
    /// A new memory was stored.
    Saved,
    /// An existing memory's text was replaced.
    Updated,
    /// Nothing changed: the write was an exact duplicate,
    /// or an update to the text already stored.
    Unchanged,
}

/// The outcome of one checked write: the memory as it
/// stands after the call, what the call did, and how
/// many memories the decay trim disabled as a result.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WriteOutcome {
    /// The saved, updated, or already existing memory.
    pub memory: Memory,
    /// What the write did.
    pub action: WriteAction,
    /// Memories disabled by the decay trim during this
    /// write (0 unless the enabled cap was passed).
    pub decayed: u32,
}

/// The filler words the original drops before comparing
/// texts (MemoryMatch in MemoryPolicy.kt): small grammar
/// words that carry no fact.
const FILLER: &[&str] = &[
    "a", "an", "the", "i", "my", "me", "user", "users", "is", "are", "am", "to", "of", "and",
    "for", "in", "on", "it", "this", "that", "please", "remember",
];

/// The original's match key (MemoryMatch.key): lowercase,
/// whitespace collapsed to single spaces, trimmed, with
/// trailing sentence punctuation (. ! ?) stripped. Two
/// texts with the same key are the same memory.
pub fn match_key(text: &str) -> String {
    let collapsed = text.split_whitespace().collect::<Vec<_>>().join(" ");
    collapsed
        .to_lowercase()
        .trim_end_matches(['.', '!', '?'])
        .trim()
        .to_owned()
}

/// The content words of a text: alphanumeric words of the
/// match key, minus the filler set.
pub fn content_tokens(text: &str) -> HashSet<String> {
    match_key(text)
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty() && !FILLER.contains(w))
        .map(|w| w.to_owned())
        .collect()
}

/// The original's near duplicate test (MemoryMatch.
/// similar): the shared content words are at least the
/// named share of the smaller text, at least the named
/// count, and the two texts are within the named size
/// ratio of each other. A suggestion in the original,
/// never permission to overwrite; here it is a refusal
/// unless the caller allows similar writes.
pub fn similar(a: &str, b: &str, settings: &HygieneSettings) -> bool {
    let left = content_tokens(a);
    let right = content_tokens(b);
    if left.is_empty() || right.is_empty() {
        return false;
    }
    let shared = left.intersection(&right).count() as u32;
    let smaller = left.len().min(right.len()) as u32;
    let larger = left.len().max(right.len()) as u32;
    shared >= settings.near_min_shared_words
        && smaller > 0
        && (shared as u64) * 100 >= (smaller as u64) * (settings.near_overlap_percent as u64)
        && (smaller as u64) * 100 >= (larger as u64) * (settings.near_size_ratio_percent as u64)
}

/// One memory's use score (MemoryUse.score in the
/// original): (1 + ln(1 + use count)) faded by the half
/// life since it was last used, or since it was created
/// when it was never used. Unused memories fade over
/// about a month at the default half life; nothing is
/// deleted by the score itself.
pub fn use_score(
    last_used_unix: i64,
    created_unix: i64,
    use_count: u64,
    now_unix: i64,
    settings: &HygieneSettings,
) -> f64 {
    let last = last_used_unix.max(created_unix);
    let age_days = (now_unix.saturating_sub(last).max(0) as f64) / 86_400.0;
    let half_life = settings.decay_half_life_days.max(1) as f64;
    (1.0 + (1.0 + use_count as f64).ln()) * 0.5_f64.powf(age_days / half_life)
}

impl Store {
    /// Save a memory through the hygiene checks, or update
    /// one when `memory_id` is set.
    ///
    /// New write: an exact duplicate (same match key as a
    /// stored memory) returns that memory unchanged; a
    /// near duplicate is refused unless `allow_similar`.
    /// Update: `previous_text` must equal the stored text
    /// exactly, and the replacement must not collide with
    /// a different memory's key. After a save, the decay
    /// trim runs and its disabled count rides the outcome.
    #[allow(clippy::too_many_arguments)]
    pub fn write_checked(
        &self,
        kind: &str,
        text: &str,
        source_chat: &str,
        source_kind: &str,
        memory_id: Option<u64>,
        previous_text: Option<&str>,
        allow_similar: bool,
        settings: &HygieneSettings,
        now_unix: i64,
    ) -> Result<WriteOutcome, MemoryError> {
        self.write_checked_inner(
            kind,
            text,
            source_chat,
            source_kind,
            memory_id,
            previous_text,
            allow_similar,
            settings,
            now_unix,
            None,
        )
    }

    /// A checked write whose insert step is supplied by
    /// the caller (see [`CheckedSaver`]): the hygiene
    /// checks, the stale update rule, and the decay trim
    /// are identical to [`Store::write_checked`]; the
    /// supplied insert is what stores a new memory, so
    /// the caller's organisation, section, and owner land
    /// on the row with it. Updates ignore the saver: an
    /// update changes only the text, and the row keeps
    /// the fields it already carries.
    #[allow(clippy::too_many_arguments)]
    pub fn write_checked_saving(
        &self,
        kind: &str,
        text: &str,
        source_chat: &str,
        source_kind: &str,
        memory_id: Option<u64>,
        previous_text: Option<&str>,
        allow_similar: bool,
        settings: &HygieneSettings,
        now_unix: i64,
        saver: &CheckedSaver<'_>,
    ) -> Result<WriteOutcome, MemoryError> {
        self.write_checked_inner(
            kind,
            text,
            source_chat,
            source_kind,
            memory_id,
            previous_text,
            allow_similar,
            settings,
            now_unix,
            Some(saver),
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn write_checked_inner(
        &self,
        kind: &str,
        text: &str,
        source_chat: &str,
        source_kind: &str,
        memory_id: Option<u64>,
        previous_text: Option<&str>,
        allow_similar: bool,
        settings: &HygieneSettings,
        now_unix: i64,
        saver: Option<&CheckedSaver<'_>>,
    ) -> Result<WriteOutcome, MemoryError> {
        if !settings.enabled {
            // The named opt-out: pre-NG27 behavior, a plain
            // insert or a plain update by id.
            if let Some(id) = memory_id {
                self.update_text(id, text, now_unix)?;
                let memory = self.get(id)?.ok_or(MemoryError::NotThere(id))?;
                return Ok(WriteOutcome {
                    memory,
                    action: WriteAction::Updated,
                    decayed: 0,
                });
            }
            let id = match saver {
                Some(save) => save(self, kind, text, source_chat, source_kind, now_unix)?,
                None => self.add(kind, text, source_chat, source_kind, now_unix)?,
            };
            let memory = self.get(id)?.ok_or(MemoryError::NotThere(id))?;
            return Ok(WriteOutcome {
                memory,
                action: WriteAction::Saved,
                decayed: 0,
            });
        }
        let all = self.list()?;
        if let Some(id) = memory_id {
            return self.update_checked(id, text, previous_text, &all, settings, now_unix);
        }
        let key = match_key(text);
        if let Some(dup) = all.iter().find(|m| match_key(&m.text) == key) {
            if !dup.org.enabled {
                return Err(MemoryError::DuplicateDisabled {
                    existing_id: dup.id,
                });
            }
            return Ok(WriteOutcome {
                memory: dup.clone(),
                action: WriteAction::Unchanged,
                decayed: 0,
            });
        }
        if !allow_similar {
            if let Some(near) = all
                .iter()
                .find(|m| match_key(&m.text) != key && similar(&m.text, text, settings))
            {
                return Err(MemoryError::NearDuplicate {
                    existing_id: near.id,
                });
            }
        }
        let id = match saver {
            Some(save) => save(self, kind, text, source_chat, source_kind, now_unix)?,
            None => self.add(kind, text, source_chat, source_kind, now_unix)?,
        };
        let decayed = self.decay_trim(settings, now_unix)?;
        let memory = self.get(id)?.ok_or(MemoryError::NotThere(id))?;
        Ok(WriteOutcome {
            memory,
            action: WriteAction::Saved,
            decayed,
        })
    }

    /// The update half of [`Store::write_checked`], split
    /// out so the stale rule reads on its own: the stored
    /// text must equal `previous_text` exactly, or the
    /// update is refused as stale.
    fn update_checked(
        &self,
        id: u64,
        text: &str,
        previous_text: Option<&str>,
        all: &[Memory],
        settings: &HygieneSettings,
        now_unix: i64,
    ) -> Result<WriteOutcome, MemoryError> {
        let current = all
            .iter()
            .find(|m| m.id == id)
            .ok_or(MemoryError::NotThere(id))?;
        if previous_text != Some(current.text.as_str()) {
            return Err(MemoryError::StaleUpdate);
        }
        if !current.org.enabled {
            return Err(MemoryError::UpdateDisabled { existing_id: id });
        }
        let key = match_key(text);
        if let Some(conflict) = all.iter().find(|m| m.id != id && match_key(&m.text) == key) {
            return Err(MemoryError::ReplacementExists {
                existing_id: conflict.id,
            });
        }
        if current.text == text {
            return Ok(WriteOutcome {
                memory: current.clone(),
                action: WriteAction::Unchanged,
                decayed: 0,
            });
        }
        self.update_text(id, text, now_unix)?;
        let decayed = self.decay_trim(settings, now_unix)?;
        let memory = self.get(id)?.ok_or(MemoryError::NotThere(id))?;
        Ok(WriteOutcome {
            memory,
            action: WriteAction::Updated,
            decayed,
        })
    }

    /// Mark memories as used at `now_unix`: last used time
    /// set, use count raised by one. Recall calls this for
    /// the memories that matched the query only, so a
    /// memory that merely rides along in a fallback block
    /// does not keep itself alive.
    pub fn mark_used(&self, ids: &[u64], now_unix: i64) -> Result<(), MemoryError> {
        for id in ids {
            self.conn.execute(
                "UPDATE memories SET last_used_unix = ?1, use_count = use_count + 1 \
                 WHERE id = ?2",
                params![now_unix, *id as i64],
            )?;
        }
        Ok(())
    }

    /// The decay trim (the original's trim): when the
    /// enabled count passes the cap, disable the lowest
    /// use score memories, oldest update first on ties,
    /// until the count is back at the cap. Pinned
    /// memories are never disabled by the trim. Nothing
    /// is deleted. Returns how many were disabled.
    pub fn decay_trim(
        &self,
        settings: &HygieneSettings,
        now_unix: i64,
    ) -> Result<u32, MemoryError> {
        let all = self.list()?;
        // Pinned memories are exempt from the trim, as
        // in the original: a pin is the owner's word
        // that this memory stays live (NG24 organisation,
        // which landed ahead of this release).
        let enabled: Vec<&Memory> = all
            .iter()
            .filter(|m| m.org.enabled && !m.org.pinned)
            .collect();
        if enabled.len() as u32 <= settings.max_enabled {
            return Ok(0);
        }
        let mut scored: Vec<(f64, i64, u64)> = enabled
            .iter()
            .map(|m| {
                (
                    use_score(
                        m.last_used_unix,
                        m.created_unix,
                        m.use_count,
                        now_unix,
                        settings,
                    ),
                    m.updated_unix,
                    m.id,
                )
            })
            .collect();
        scored.sort_by(|a, b| {
            a.0.partial_cmp(&b.0)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| a.1.cmp(&b.1))
                .then_with(|| a.2.cmp(&b.2))
        });
        let excess = enabled.len() as u32 - settings.max_enabled;
        let mut disabled = 0;
        for (_, _, id) in scored.iter().take(excess as usize) {
            if self.set_enabled(*id, false, now_unix)? {
                disabled += 1;
            }
        }
        Ok(disabled)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn store() -> Store {
        Store::open_in_memory(&[7u8; 32]).unwrap()
    }

    fn settings() -> HygieneSettings {
        HygieneSettings::default()
    }

    #[test]
    fn match_key_matches_the_original_normalization() {
        assert_eq!(
            match_key("  David   likes\n black coffee. "),
            match_key("david likes black coffee")
        );
        assert_eq!(match_key("Tea!"), "tea");
        assert_ne!(match_key("tea"), match_key("coffee"));
    }

    #[test]
    fn similar_uses_the_original_thresholds() {
        let s = settings();
        // Five content words, four shared: 80 percent of
        // the smaller, ratio 1.0. Similar.
        assert!(similar(
            "David drinks black coffee every morning",
            "David drinks black coffee every evening",
            &s
        ));
        // Only two shared content words: under the count.
        assert!(!similar("David drinks coffee", "David drinks tea", &s));
        // A short note inside a long one: the size ratio
        // refuses it.
        assert!(!similar(
            "David drinks black coffee",
            "David drinks black coffee every single morning before driving to the office in Kentucky",
            &s
        ));
        // Filler words do not count as content.
        assert!(!similar("the user is a user", "the user is the user", &s));
    }

    #[test]
    fn use_score_fades_with_the_half_life() {
        let s = settings();
        let fresh = use_score(0, 1_000, 0, 1_000, &s);
        let month = use_score(0, 1_000, 0, 1_000 + 30 * 86_400, &s);
        assert!((month - fresh * 0.5).abs() < 1e-9);
        // Use lifts the score: a used memory outranks an
        // unused twin of the same age.
        let used = use_score(1_000, 1_000, 3, 1_000, &s);
        assert!(used > fresh);
    }

    #[test]
    fn exact_duplicate_is_unchanged_not_saved_twice() {
        let s = store();
        let first = s
            .write_checked(
                "fact",
                "David drinks black coffee.",
                "c",
                "typed",
                None,
                None,
                false,
                &settings(),
                100,
            )
            .unwrap();
        assert_eq!(first.action, WriteAction::Saved);
        let again = s
            .write_checked(
                "fact",
                "david drinks black coffee",
                "c",
                "typed",
                None,
                None,
                false,
                &settings(),
                200,
            )
            .unwrap();
        assert_eq!(again.action, WriteAction::Unchanged);
        assert_eq!(again.memory.id, first.memory.id);
        assert_eq!(s.list().unwrap().len(), 1);
    }

    #[test]
    fn near_duplicate_is_refused_unless_allowed() {
        let s = store();
        s.write_checked(
            "fact",
            "David drinks black coffee every morning",
            "c",
            "typed",
            None,
            None,
            false,
            &settings(),
            100,
        )
        .unwrap();
        let err = s
            .write_checked(
                "fact",
                "David drinks black coffee every evening",
                "c",
                "typed",
                None,
                None,
                false,
                &settings(),
                200,
            )
            .unwrap_err();
        assert!(matches!(err, MemoryError::NearDuplicate { .. }));
        assert!(err
            .to_string()
            .contains("Recall it and update by memory_id"));
        // The error never carries memory text.
        assert!(!err.to_string().contains("coffee"));
        let allowed = s
            .write_checked(
                "fact",
                "David drinks black coffee every evening",
                "c",
                "typed",
                None,
                None,
                true,
                &settings(),
                200,
            )
            .unwrap();
        assert_eq!(allowed.action, WriteAction::Saved);
        assert_eq!(s.list().unwrap().len(), 2);
    }

    #[test]
    fn stale_update_is_refused_and_fresh_update_lands() {
        let s = store();
        let saved = s
            .write_checked(
                "fact",
                "David drinks black coffee",
                "c",
                "typed",
                None,
                None,
                false,
                &settings(),
                100,
            )
            .unwrap();
        let id = saved.memory.id;
        // Missing previous text: stale.
        let err = s
            .write_checked(
                "fact",
                "David drinks green tea",
                "c",
                "typed",
                Some(id),
                None,
                false,
                &settings(),
                200,
            )
            .unwrap_err();
        assert!(matches!(err, MemoryError::StaleUpdate));
        assert_eq!(
            err.to_string(),
            "Memory changed or previous_text is missing. Recall it again before updating."
        );
        // Wrong previous text: stale.
        let err = s
            .write_checked(
                "fact",
                "David drinks green tea",
                "c",
                "typed",
                Some(id),
                Some("David drinks decaf"),
                false,
                &settings(),
                200,
            )
            .unwrap_err();
        assert!(matches!(err, MemoryError::StaleUpdate));
        // The stored text is untouched by both refusals.
        assert_eq!(
            s.get(id).unwrap().unwrap().text,
            "David drinks black coffee"
        );
        // Exact previous text: the update lands.
        let updated = s
            .write_checked(
                "fact",
                "David drinks green tea",
                "c",
                "typed",
                Some(id),
                Some("David drinks black coffee"),
                false,
                &settings(),
                300,
            )
            .unwrap();
        assert_eq!(updated.action, WriteAction::Updated);
        assert_eq!(updated.memory.text, "David drinks green tea");
    }

    #[test]
    fn update_to_an_existing_text_is_refused() {
        let s = store();
        s.write_checked(
            "fact",
            "David likes tea",
            "c",
            "typed",
            None,
            None,
            false,
            &settings(),
            100,
        )
        .unwrap();
        let second = s
            .write_checked(
                "fact",
                "David likes coffee",
                "c",
                "typed",
                None,
                None,
                false,
                &settings(),
                110,
            )
            .unwrap();
        let err = s
            .write_checked(
                "fact",
                "David likes tea.",
                "c",
                "typed",
                Some(second.memory.id),
                Some("David likes coffee"),
                false,
                &settings(),
                200,
            )
            .unwrap_err();
        assert!(matches!(err, MemoryError::ReplacementExists { .. }));
    }

    #[test]
    fn decay_trim_disables_the_lowest_scoring_and_recall_skips_it() {
        let s = store();
        let tight = HygieneSettings {
            max_enabled: 2,
            ..HygieneSettings::default()
        };
        let old = s
            .write_checked(
                "fact",
                "old unused note about zebras",
                "c",
                "typed",
                None,
                None,
                false,
                &tight,
                100,
            )
            .unwrap();
        let used = s
            .write_checked(
                "fact",
                "fresh used note about coffee",
                "c",
                "typed",
                None,
                None,
                false,
                &tight,
                200,
            )
            .unwrap();
        // The used memory earns score before the trim.
        s.mark_used(&[used.memory.id], 200).unwrap();
        let third = s
            .write_checked(
                "fact",
                "third note about gardening tools",
                "c",
                "typed",
                None,
                None,
                false,
                &tight,
                300,
            )
            .unwrap();
        assert_eq!(third.decayed, 1);
        let old_now = s.get(old.memory.id).unwrap().unwrap();
        assert!(
            !old_now.org.enabled,
            "the oldest unused memory decays first"
        );
        // Nothing was deleted, and re-enabling restores it.
        assert_eq!(s.list().unwrap().len(), 3);
        assert!(s.set_enabled(old.memory.id, true, 350).unwrap());
        assert!(s.get(old.memory.id).unwrap().unwrap().org.enabled);
        // An exact re-save of a disabled memory is refused
        // with the original's disabled wording.
        s.set_enabled(old.memory.id, false, 360).unwrap();
        let err = s
            .write_checked(
                "fact",
                "old unused note about zebras",
                "c",
                "typed",
                None,
                None,
                false,
                &tight,
                400,
            )
            .unwrap_err();
        assert!(matches!(err, MemoryError::DuplicateDisabled { .. }));
    }

    #[test]
    fn decay_trim_never_disables_a_pinned_memory() {
        let s = store();
        let tight = HygieneSettings {
            max_enabled: 2,
            ..HygieneSettings::default()
        };
        let pinned = s
            .write_checked(
                "fact",
                "pinned note about the apiary",
                "c",
                "typed",
                None,
                None,
                false,
                &tight,
                100,
            )
            .unwrap();
        s.set_pinned(pinned.memory.id, true, 110).unwrap();
        s.write_checked(
            "fact",
            "second note about coffee",
            "c",
            "typed",
            None,
            None,
            false,
            &tight,
            200,
        )
        .unwrap();
        let third = s
            .write_checked(
                "fact",
                "third note about gardening tools",
                "c",
                "typed",
                None,
                None,
                false,
                &tight,
                300,
            )
            .unwrap();
        // The trimmable pool is the two unpinned notes,
        // at the cap: nothing decays, and the pinned
        // memory is untouched either way.
        assert_eq!(third.decayed, 0);
        assert!(s.get(pinned.memory.id).unwrap().unwrap().org.enabled);
        assert!(s.get(pinned.memory.id).unwrap().unwrap().org.pinned);
    }

    #[test]
    fn hygiene_off_keeps_the_plain_write_behavior() {
        let s = store();
        let off = HygieneSettings {
            enabled: false,
            ..HygieneSettings::default()
        };
        for _ in 0..2 {
            s.write_checked(
                "fact",
                "David drinks black coffee",
                "c",
                "typed",
                None,
                None,
                false,
                &off,
                100,
            )
            .unwrap();
        }
        assert_eq!(s.list().unwrap().len(), 2);
    }
}
