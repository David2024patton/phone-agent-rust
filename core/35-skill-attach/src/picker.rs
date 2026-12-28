//! The picker sheet's shape, ported from the
//! original's SkillsPickerSheet.
//!
//! The sheet lists the attachable skills grouped by
//! category: category headers in sorted order, rows
//! inside a group in the catalog's order, each row
//! "/name" over its description. The search field
//! filters before grouping: a skill stays when its
//! name, description, or category contains the
//! trimmed, lowercased query. The picker cap applies
//! after filtering, counting rows across groups in
//! order, so a skill past the cap stays reachable by
//! searching for it.

use serde::Serialize;

use crate::config::AttachConfig;
use crate::model::AttachEntry;

/// One category group on the picker sheet.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PickerGroup {
    /// The category header text.
    pub category: String,
    /// The group's rows, in order.
    pub skills: Vec<AttachEntry>,
}

/// Filter, group, and cap the picker rows for one
/// query. An empty query lists everything (up to the
/// cap).
pub fn grouped_picker(
    entries: &[AttachEntry],
    query: &str,
    config: &AttachConfig,
) -> Vec<PickerGroup> {
    let q = query.trim().to_lowercase();
    let filtered: Vec<&AttachEntry> = entries
        .iter()
        .filter(|e| {
            q.is_empty()
                || e.name.to_lowercase().contains(&q)
                || e.description.to_lowercase().contains(&q)
                || e.category.to_lowercase().contains(&q)
        })
        .collect();
    // Group by category in the order the filtered rows
    // arrive, then sort the headers, the original's
    // groupBy plus toSortedMap shape. Rows keep their
    // arrival order inside a group.
    let mut categories: Vec<String> = Vec::new();
    for e in &filtered {
        if !categories.contains(&e.category) {
            categories.push(e.category.clone());
        }
    }
    categories.sort();
    let mut left = config.picker_cap;
    let mut groups: Vec<PickerGroup> = Vec::new();
    for category in categories {
        if left == 0 {
            break;
        }
        let mut rows: Vec<AttachEntry> = Vec::new();
        for e in filtered.iter().filter(|e| e.category == category) {
            if left == 0 {
                break;
            }
            rows.push((*e).clone());
            left -= 1;
        }
        if !rows.is_empty() {
            groups.push(PickerGroup {
                category,
                skills: rows,
            });
        }
    }
    groups
}

/// The picker's empty text, the original's words: one
/// line when nothing is attachable at all, another
/// when a search matched nothing.
pub fn picker_empty_text(query: &str) -> String {
    let q = query.trim();
    if q.is_empty() {
        "No skills enabled.".to_owned()
    } else {
        format!("No skills match \"{q}\".")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::tests::demo_entry;

    fn entries() -> Vec<AttachEntry> {
        vec![
            demo_entry("plan", "writing"),
            demo_entry("alpha", "general"),
            demo_entry("beta", "writing"),
        ]
    }

    #[test]
    fn groups_sort_by_category_and_keep_row_order() {
        let groups = grouped_picker(&entries(), "", &AttachConfig::default());
        let cats: Vec<&str> = groups.iter().map(|g| g.category.as_str()).collect();
        assert_eq!(cats, vec!["general", "writing"]);
        let writing = &groups[1];
        let names: Vec<&str> = writing.skills.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(names, vec!["plan", "beta"]);
    }

    #[test]
    fn filter_matches_name_description_and_category() {
        let cfg = AttachConfig::default();
        let by_name = grouped_picker(&entries(), "ALP", &cfg);
        assert_eq!(by_name.len(), 1);
        assert_eq!(by_name[0].skills[0].name, "alpha");
        // Description: every demo description reads
        // "The <name> skill", so "the beta" finds beta.
        let by_desc = grouped_picker(&entries(), "the beta", &cfg);
        assert_eq!(by_desc[0].skills[0].name, "beta");
        let by_cat = grouped_picker(&entries(), "writing", &cfg);
        assert_eq!(by_cat.len(), 1);
        assert_eq!(by_cat[0].skills.len(), 2);
        assert!(grouped_picker(&entries(), "zzz", &cfg).is_empty());
    }

    #[test]
    fn the_cap_counts_rows_across_groups_after_filtering() {
        let cfg = AttachConfig::from_settings(2, 12, 48, 120);
        let groups = grouped_picker(&entries(), "", &cfg);
        let total: usize = groups.iter().map(|g| g.skills.len()).sum();
        assert_eq!(total, 2);
        // A search narrows first, so a capped-out skill
        // is still reachable by name.
        let found = grouped_picker(&entries(), "beta", &cfg);
        assert_eq!(found[0].skills[0].name, "beta");
    }

    #[test]
    fn empty_texts_are_the_originals_words() {
        assert_eq!(picker_empty_text(""), "No skills enabled.");
        assert_eq!(picker_empty_text("  "), "No skills enabled.");
        assert_eq!(picker_empty_text("zzz"), "No skills match \"zzz\".");
    }
}
