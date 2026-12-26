//! Consolidation digests (NG26), a port of the
//! original's reviewed consolidation: related memories
//! are folded into one digest the owner reviews first.
//!
//! The shape, matched to the original:
//! - A plan is built, never stored. It clusters live,
//!   non-digest memories by the memory graph's links,
//!   batches a cluster oldest first under the digest
//!   character cap, and builds the digest text grouped
//!   under kind headings with one bullet per original,
//!   duplicates folded by normalized text.
//! - The owner sees the digest, may edit it, and
//!   approves. Approval re-reads the originals and
//!   compares the plan fingerprint: a memory that
//!   changed since the review refuses the whole
//!   consolidation with "Memories changed. Review the
//!   consolidation again." Nothing is folded on a
//!   stale review.
//! - Folding keeps the originals in the store with
//!   `consolidated_into` set to the digest. Lists and
//!   recall stop showing them; the digest stands in
//!   their place, in their category, folder, section,
//!   and owner. Restoring clears the fold, and an
//!   unedited digest is deleted on restore, exactly
//!   like the original; an edited digest stays as a
//!   memory, disabled for later review, so the owner's
//!   words survive without re-entering recall.
//! - Forgetting a digest takes its originals with it,
//!   as the original's remove does (see forget.rs).
//!
//! Periodicity is a due check, not a timer: the shell
//! owns the clock and asks [`consolidation_due`] with
//! the last approval stamp from settings.

use std::collections::HashMap;

use rusqlite::params;

use crate::crypto;
use crate::error::MemoryError;
use crate::graph::build_graph;
use crate::model::{ConsolidationCaps, ConsolidationPlan, DigestInfo, Memory, RestoreReport};
use crate::store::{memory_from_row, row_tuple, Store, MEMORY_COLUMNS};

/// The refusal every stale review earns, the original's
/// wording. It names the fix: review again.
const CHANGED_REFUSAL: &str = "Memories changed. Review the consolidation again.";

/// True when a consolidation pass is due: the period
/// has elapsed since the last approved consolidation
/// (or none ever ran) and at least one plan exists.
/// Pure, so the shell's cadence and this rule can be
/// tested apart.
pub fn consolidation_due(
    last_run_unix: i64,
    now_unix: i64,
    period_hours: u64,
    plans_available: bool,
) -> bool {
    if !plans_available {
        return false;
    }
    if last_run_unix <= 0 {
        return true;
    }
    now_unix - last_run_unix >= (period_hours as i64).saturating_mul(3600)
}

/// The fingerprint over a set of originals: a text hash
/// of one "id:hash" line per original, in id order. Any
/// text change, addition, or removal moves it.
pub fn plan_fingerprint(originals: &[Memory]) -> String {
    let mut lines: Vec<String> = originals
        .iter()
        .map(|m| format!("{}:{}", m.id, crypto::text_hash(&m.text)))
        .collect();
    lines.sort();
    crypto::text_hash(&lines.join("\n"))
}

/// Build the digest text for a batch of originals,
/// oldest first: one section per kind present, headed
/// by the kind's heading from settings, one bullet per
/// original, duplicates folded by normalized text.
/// The original's digest shape, with kinds standing in
/// for its categories.
pub fn build_digest_text(originals: &[Memory], caps: &ConsolidationCaps) -> String {
    let mut sections: Vec<String> = Vec::new();
    for (kind, heading) in [
        ("fact", caps.fact_heading.as_str()),
        ("experience", caps.experience_heading.as_str()),
    ] {
        let mut seen: Vec<String> = Vec::new();
        let mut bullets: Vec<String> = Vec::new();
        for m in originals.iter().filter(|m| m.kind == kind) {
            let hash = crypto::text_hash(&m.text);
            if seen.contains(&hash) {
                continue;
            }
            seen.push(hash);
            bullets.push(format!("\u{2022} {}", m.text));
        }
        if !bullets.is_empty() {
            sections.push(format!("{heading}:\n{}", bullets.join("\n")));
        }
    }
    // Any other kind rides under its own name rather
    // than being dropped from the digest.
    let mut other_kinds: Vec<&str> = Vec::new();
    for m in originals {
        if m.kind != "fact" && m.kind != "experience" && !other_kinds.contains(&m.kind.as_str()) {
            other_kinds.push(m.kind.as_str());
        }
    }
    for kind in other_kinds {
        let bullets: Vec<String> = originals
            .iter()
            .filter(|m| m.kind == kind)
            .map(|m| format!("\u{2022} {}", m.text))
            .collect();
        sections.push(format!("{kind}:\n{}", bullets.join("\n")));
    }
    sections.join("\n\n")
}

impl Store {
    /// The originals folded into `summary_id`, oldest
    /// first. Empty when the digest is not there or
    /// nothing is folded into it.
    pub fn originals_of(&self, summary_id: u64) -> Result<Vec<Memory>, MemoryError> {
        let sql = format!(
            "SELECT {MEMORY_COLUMNS} FROM memories \
             WHERE consolidated_into = ?1 \
             ORDER BY created_unix ASC, id ASC"
        );
        let mut stmt = self.conn.prepare(&sql)?;
        let rows = stmt.query_map(params![summary_id as i64], row_tuple)?;
        let mut out = Vec::new();
        for row in rows {
            out.push(memory_from_row(self, row?)?);
        }
        Ok(out)
    }

    /// Every live digest with its originals, newest
    /// digest first.
    pub fn digests(&self) -> Result<Vec<DigestInfo>, MemoryError> {
        let mut out = Vec::new();
        for memory in self.list()? {
            if memory.is_summary {
                let originals = self.originals_of(memory.id)?;
                out.push(DigestInfo {
                    summary: memory,
                    originals,
                });
            }
        }
        Ok(out)
    }

    /// Build the consolidation plans ready for review:
    /// one per cluster of related live memories. Related
    /// means linked in the memory graph; a cluster is a
    /// connected set of links at or over the minimum
    /// cluster size. Plans are built inside one place at
    /// a time, the original's grouping: a plan never
    /// mixes sections, owners, categories, or folders,
    /// because the digest has to stand where its
    /// originals stood. Plans come back ordered by their
    /// oldest original.
    pub fn consolidation_plans(
        &self,
        caps: &ConsolidationCaps,
    ) -> Result<Vec<ConsolidationPlan>, MemoryError> {
        let live: Vec<Memory> = self.list()?.into_iter().filter(|m| !m.is_summary).collect();
        // Group by place: section, owner, category, and
        // folder, in first-appearance order.
        let mut groups: Vec<Vec<Memory>> = Vec::new();
        for memory in live {
            let key = (
                memory.section.clone(),
                memory.agent_id.clone(),
                memory.org.category.clone(),
                memory.org.folder.clone(),
            );
            let found = groups.iter_mut().find(|g| {
                let first = &g[0];
                (
                    first.section.clone(),
                    first.agent_id.clone(),
                    first.org.category.clone(),
                    first.org.folder.clone(),
                ) == key
            });
            match found {
                Some(group) => group.push(memory),
                None => groups.push(vec![memory]),
            }
        }
        let mut plans: Vec<ConsolidationPlan> = Vec::new();
        for group in &groups {
            plans.extend(plans_for_group(group, caps));
        }
        plans.sort_by_key(|plan| plan.original_ids.first().copied().unwrap_or(0));
        Ok(plans)
    }
}

/// Build the plans inside one place group: clusters of
/// graph-linked memories at or over the minimum cluster
/// size, each batched oldest first under the digest cap.
fn plans_for_group(live: &[Memory], caps: &ConsolidationCaps) -> Vec<ConsolidationPlan> {
    if (live.len() as u32) < caps.min_cluster.max(2) {
        return Vec::new();
    }
    let graph = build_graph(live, caps);
    // Connected components over the graph links.
    let mut parent: Vec<usize> = (0..live.len()).collect();
    fn find(parent: &mut [usize], mut x: usize) -> usize {
        while parent[x] != x {
            parent[x] = parent[parent[x]];
            x = parent[x];
        }
        x
    }
    for link in &graph.links {
        let (ra, rb) = (find(&mut parent, link.a), find(&mut parent, link.b));
        if ra != rb {
            parent[ra] = rb;
        }
    }
    let mut components: HashMap<usize, Vec<usize>> = HashMap::new();
    for i in 0..live.len() {
        let root = find(&mut parent, i);
        components.entry(root).or_default().push(i);
    }
    let mut plans: Vec<ConsolidationPlan> = Vec::new();
    for members in components.values() {
        if (members.len() as u32) < caps.min_cluster.max(2) {
            continue;
        }
        let mut originals: Vec<Memory> = members.iter().map(|&i| live[i].clone()).collect();
        originals.sort_by(|a, b| {
            a.created_unix
                .cmp(&b.created_unix)
                .then_with(|| a.id.cmp(&b.id))
        });
        // Batch oldest first under the digest cap,
        // the original's rule: stop before the entry
        // that would pass the cap.
        let mut batch: Vec<Memory> = Vec::new();
        for entry in originals {
            let mut trial = batch.clone();
            trial.push(entry);
            if build_digest_text(&trial, caps).chars().count() > caps.max_digest_chars as usize {
                break;
            }
            batch = trial;
        }
        if (batch.len() as u32) < caps.min_cluster.max(2) {
            continue;
        }
        plans.push(ConsolidationPlan {
            original_ids: batch.iter().map(|m| m.id).collect(),
            text: build_digest_text(&batch, caps),
            fingerprint: plan_fingerprint(&batch),
        });
    }
    plans
}

impl Store {
    /// Approve one reviewed plan: save the digest with
    /// the reviewed text and fold the originals into
    /// it. The originals are re-read and the plan
    /// fingerprint re-checked first; any change since
    /// the review refuses the whole thing and folds
    /// nothing. The digest takes the originals' kind
    /// when they share one, and "fact" when mixed, the
    /// original's mixed-digest rule in kind terms.
    pub fn consolidate(
        &self,
        plan: &ConsolidationPlan,
        reviewed_text: &str,
        caps: &ConsolidationCaps,
        now_unix: i64,
    ) -> Result<Memory, MemoryError> {
        if plan.original_ids.len() < 2 {
            return Err(MemoryError::Refused(
                "Choose at least two memories to consolidate.".to_string(),
            ));
        }
        let mut originals: Vec<Memory> = Vec::new();
        for id in &plan.original_ids {
            match self.get(*id)? {
                Some(m) if m.consolidated_into.is_none() && !m.is_summary => originals.push(m),
                _ => {
                    return Err(MemoryError::Refused(CHANGED_REFUSAL.to_string()));
                }
            }
        }
        if plan_fingerprint(&originals) != plan.fingerprint {
            return Err(MemoryError::Refused(CHANGED_REFUSAL.to_string()));
        }
        let text = reviewed_text.trim();
        if text.is_empty() {
            return Err(MemoryError::Refused(
                "The digest text is empty. Write the digest, or cancel the review.".to_string(),
            ));
        }
        if text.chars().count() > caps.max_digest_chars as usize {
            return Err(MemoryError::Refused(format!(
                "Keep the digest within {} characters.",
                caps.max_digest_chars
            )));
        }
        let first = &originals[0];
        let kind = if originals.iter().all(|m| m.kind == first.kind) {
            first.kind.clone()
        } else {
            "fact".to_string()
        };
        let summary_id = self.add(&kind, text, &first.source_chat, "consolidation", now_unix)?;
        // The digest stands where its originals stood:
        // same category, folder, section, and owner, so
        // the place the plan was grouped by keeps the
        // digest in the same recall reach as the
        // memories it replaced.
        self.conn.execute(
            "UPDATE memories SET is_summary = 1, category = ?2, folder = ?3, \
             section = ?4, agent_id = ?5 WHERE id = ?1",
            params![
                summary_id as i64,
                first.org.category,
                first.org.folder,
                first.section,
                first.agent_id
            ],
        )?;
        for original in &originals {
            self.conn.execute(
                "UPDATE memories SET consolidated_into = ?1 WHERE id = ?2",
                params![summary_id as i64, original.id as i64],
            )?;
        }
        self.get(summary_id)?
            .ok_or_else(|| MemoryError::StoreFailed("the digest vanished after saving".to_string()))
    }

    /// Restore one digest's originals so they stand on
    /// their own again. An unedited digest is deleted;
    /// an edited one stays as a memory but is disabled
    /// for later review, the original's rule, now that
    /// the organisation work's enabled flag is in the
    /// store.
    pub fn restore_originals(
        &self,
        summary_id: u64,
        caps: &ConsolidationCaps,
    ) -> Result<RestoreReport, MemoryError> {
        let summary = match self.get(summary_id)? {
            Some(m) if m.is_summary => m,
            _ => {
                return Err(MemoryError::Refused(
                    "This consolidation is no longer available.".to_string(),
                ))
            }
        };
        let originals = self.originals_of(summary_id)?;
        if originals.is_empty() {
            return Err(MemoryError::Refused(
                "The original entries have already been restored.".to_string(),
            ));
        }
        self.conn.execute(
            "UPDATE memories SET consolidated_into = NULL WHERE consolidated_into = ?1",
            params![summary_id as i64],
        )?;
        let unedited = summary.text == build_digest_text(&originals, caps);
        let mut digest_deleted = false;
        if unedited {
            self.conn.execute(
                "DELETE FROM memories WHERE id = ?1",
                params![summary_id as i64],
            )?;
            digest_deleted = true;
        } else {
            // An edited digest stays, disabled, so its
            // words survive without re-entering recall
            // until the owner reviews and enables it.
            self.conn.execute(
                "UPDATE memories SET enabled = 0 WHERE id = ?1",
                params![summary_id as i64],
            )?;
        }
        Ok(RestoreReport {
            restored: originals.len() as u64,
            digest_deleted,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn caps() -> ConsolidationCaps {
        ConsolidationCaps {
            min_cluster: 3,
            max_digest_chars: 20_000,
            fact_heading: "Facts".to_string(),
            experience_heading: "Experiences".to_string(),
            graph_max_links_per_node: 3,
            graph_min_strength: 0.14,
            graph_common_word_fraction: 0.25,
            graph_common_word_floor: 8,
        }
    }

    fn store() -> Store {
        Store::open_in_memory(&[7u8; 32]).unwrap()
    }

    /// Seed a cluster of related bee memories plus one
    /// unrelated memory; returns the bee ids.
    fn seed_bees(s: &Store) -> Vec<u64> {
        let texts = [
            "the bees need sugar water before winter",
            "sugar water keeps the bees fed through winter",
            "winter feeding keeps bees alive until spring",
        ];
        let mut ids = Vec::new();
        for (i, text) in texts.iter().enumerate() {
            ids.push(
                s.add("fact", text, "chat-1", "typed", 100 + i as i64)
                    .unwrap(),
            );
        }
        s.add(
            "fact",
            "the truck needs new brakes soon",
            "chat-1",
            "typed",
            200,
        )
        .unwrap();
        ids
    }

    #[test]
    fn due_check_honours_period_and_plans() {
        assert!(consolidation_due(0, 1000, 24, true));
        assert!(!consolidation_due(0, 1000, 24, false));
        assert!(!consolidation_due(1000, 1000 + 3600, 24, true));
        assert!(consolidation_due(1000, 1000 + 24 * 3600, 24, true));
    }

    #[test]
    fn plans_cluster_related_memories_only() {
        let s = store();
        let bees = seed_bees(&s);
        let plans = s.consolidation_plans(&caps()).unwrap();
        assert_eq!(plans.len(), 1);
        let plan = &plans[0];
        assert_eq!(plan.original_ids, bees);
        assert!(plan.text.starts_with("Facts:\n"));
        assert!(plan.text.contains("sugar water"));
        assert!(!plan.text.contains("brakes"));
        // Nothing was folded by planning alone.
        assert_eq!(s.list().unwrap().len(), 4);
    }

    #[test]
    fn plans_never_mix_sections() {
        let s = store();
        let bees = seed_bees(&s);
        // The same related texts saved again in the CHAT
        // section form their own plan, never one mixed
        // plan of six.
        let texts = [
            "the bees need sugar water before winter",
            "sugar water keeps the bees fed through winter",
            "winter feeding keeps bees alive until spring",
        ];
        let mut chat_ids = Vec::new();
        for (i, text) in texts.iter().enumerate() {
            chat_ids.push(
                s.add_sectioned(
                    "fact",
                    text,
                    "chat-2",
                    "typed",
                    300 + i as i64,
                    crate::section::MemorySection::Chat,
                    None,
                )
                .unwrap(),
            );
        }
        let plans = s.consolidation_plans(&caps()).unwrap();
        assert_eq!(plans.len(), 2);
        assert!(plans.iter().any(|p| p.original_ids == bees));
        assert!(plans.iter().any(|p| p.original_ids == chat_ids));
    }

    #[test]
    fn small_clusters_make_no_plan() {
        let s = store();
        s.add("fact", "coffee beans roast dark", "c", "typed", 100)
            .unwrap();
        s.add("fact", "dark roast coffee beans", "c", "typed", 110)
            .unwrap();
        assert!(s.consolidation_plans(&caps()).unwrap().is_empty());
    }

    #[test]
    fn approve_folds_originals_and_restore_undoes_it() {
        let s = store();
        let bees = seed_bees(&s);
        let plan = s.consolidation_plans(&caps()).unwrap().remove(0);
        let summary = s
            .consolidate(&plan, &plan.text.clone(), &caps(), 500)
            .unwrap();
        assert!(summary.is_summary);
        assert_eq!(summary.kind, "fact");

        // The list shows the digest and the unrelated
        // memory; the originals are folded away.
        let list = s.list().unwrap();
        assert_eq!(list.len(), 2);
        assert!(list.iter().any(|m| m.id == summary.id));
        for id in &bees {
            assert!(list.iter().all(|m| m.id != *id));
            let folded = s.get(*id).unwrap().unwrap();
            assert_eq!(folded.consolidated_into, Some(summary.id));
        }

        // The digest view names the originals.
        let digests = s.digests().unwrap();
        assert_eq!(digests.len(), 1);
        assert_eq!(digests[0].originals.len(), 3);

        // Restore: originals stand again, unedited digest
        // is deleted.
        let report = s.restore_originals(summary.id, &caps()).unwrap();
        assert_eq!(report.restored, 3);
        assert!(report.digest_deleted);
        assert_eq!(s.list().unwrap().len(), 4);
        assert!(s.get(summary.id).unwrap().is_none());
    }

    #[test]
    fn edited_digest_survives_restore() {
        let s = store();
        seed_bees(&s);
        let plan = s.consolidation_plans(&caps()).unwrap().remove(0);
        let edited = "Facts:\n\u{2022} the bees need feeding all winter";
        let summary = s.consolidate(&plan, edited, &caps(), 500).unwrap();
        let report = s.restore_originals(summary.id, &caps()).unwrap();
        assert_eq!(report.restored, 3);
        assert!(!report.digest_deleted);
        let kept = s.get(summary.id).unwrap().unwrap();
        assert_eq!(kept.text, edited);
        // The kept digest is disabled for later review,
        // the original's rule.
        assert!(!kept.org.enabled);
    }

    #[test]
    fn changed_original_refuses_consolidation() {
        let s = store();
        let bees = seed_bees(&s);
        let plan = s.consolidation_plans(&caps()).unwrap().remove(0);
        s.update_text(bees[0], "the bees need pollen patties now", 400)
            .unwrap();
        let err = s
            .consolidate(&plan, &plan.text.clone(), &caps(), 500)
            .unwrap_err();
        assert!(matches!(err, MemoryError::Refused(_)));
        assert!(err.to_string().contains("Review the consolidation again"));
        // Nothing folded.
        assert_eq!(s.list().unwrap().len(), 4);
    }

    #[test]
    fn forgetting_a_digest_takes_its_originals() {
        let s = store();
        let bees = seed_bees(&s);
        let plan = s.consolidation_plans(&caps()).unwrap().remove(0);
        let summary = s
            .consolidate(&plan, &plan.text.clone(), &caps(), 500)
            .unwrap();
        let report = s.forget(summary.id).unwrap();
        assert!(report.forgotten);
        for id in &bees {
            assert!(s.get(*id).unwrap().is_none());
        }
        // Only the unrelated memory remains.
        assert_eq!(s.list().unwrap().len(), 1);
    }

    #[test]
    fn empty_reviewed_text_is_refused() {
        let s = store();
        seed_bees(&s);
        let plan = s.consolidation_plans(&caps()).unwrap().remove(0);
        let err = s.consolidate(&plan, "  ", &caps(), 500).unwrap_err();
        assert!(matches!(err, MemoryError::Refused(_)));
    }
}
