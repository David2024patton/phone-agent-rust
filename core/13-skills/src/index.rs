//! The skills index that rides in a run's standing
//! context: the original's catalog shape, grouped by
//! category with the catalog description truncated at the
//! named cap, under this app's token cap. Skills the
//! model may not invoke are left out of the list and out
//! of the total; turned-off skills are left out too. The
//! header line and the token cap are this app's own (the
//! original's catalog is uncapped); the grouping, the
//! indents, and the line shape are the original's.

use std::collections::BTreeMap;

use crate::model::Skill;

/// Rough token estimate: one token per four characters,
/// rounded up.
pub fn estimate_tokens(text: &str) -> usize {
    text.chars().count().div_ceil(4)
}

/// Truncate a catalog description the original's way: at
/// `max_chars` total, the first max-3 chars trimmed of
/// trailing space, plus "...".
pub fn truncate_catalog_description(description: &str, max_chars: usize) -> String {
    if description.chars().count() <= max_chars {
        return description.to_owned();
    }
    let keep = max_chars.saturating_sub(3);
    let head: String = description.chars().take(keep).collect();
    format!("{}...", head.trim_end())
}

/// One built index page.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IndexPage {
    pub text: String,
    pub listed: usize,
    pub total: usize,
}

fn header(listed: usize, total: usize) -> String {
    format!(
        "Skills on this phone (listed {listed} of {total}; the rest load when their job comes up):"
    )
}

/// Build the index page under a token cap. The visible
/// set is the enabled, model-invocable skills; groups run
/// in category order with skills name-sorted inside each
/// group, and lines are added in that order while the
/// whole page estimate stays within the cap. A cap of
/// zero, or a cap nothing fits under, gives an empty page
/// that still reports the total.
pub fn build_index(skills: &[Skill], cap_tokens: usize, description_max_chars: usize) -> IndexPage {
    let visible: Vec<&Skill> = skills
        .iter()
        .filter(|s| s.enabled && s.model_invocable)
        .collect();
    let total = visible.len();
    if cap_tokens == 0 || total == 0 {
        return IndexPage {
            text: String::new(),
            listed: 0,
            total,
        };
    }
    let mut groups: BTreeMap<&str, Vec<&Skill>> = BTreeMap::new();
    for skill in &visible {
        groups
            .entry(skill.category.as_str())
            .or_default()
            .push(skill);
    }
    for members in groups.values_mut() {
        members.sort_by(|a, b| a.name.cmp(&b.name));
    }

    // The candidate lines in print order: a two-space
    // category header whenever the category changes, then
    // the four-space skill lines.
    let mut ordered: Vec<(bool, String)> = Vec::new();
    for (category, members) in &groups {
        ordered.push((true, format!("  {category}:")));
        for skill in members {
            let description =
                truncate_catalog_description(&skill.description, description_max_chars);
            ordered.push((false, format!("    - {}: {}", skill.name, description)));
        }
    }

    let mut lines: Vec<String> = Vec::new();
    let mut listed = 0usize;
    for (is_header, line) in &ordered {
        let mut candidate = lines.clone();
        candidate.push(line.clone());
        let candidate_listed = if *is_header { listed } else { listed + 1 };
        let text = format!(
            "{}\n{}",
            header(candidate_listed, total),
            candidate.join("\n")
        );
        if estimate_tokens(&text) <= cap_tokens {
            lines = candidate;
            listed = candidate_listed;
        }
    }
    if listed == 0 {
        return IndexPage {
            text: String::new(),
            listed: 0,
            total,
        };
    }
    IndexPage {
        text: format!("{}\n{}", header(listed, total), lines.join("\n")),
        listed,
        total,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::tests::demo_skill;
    use crate::model::Source;

    fn with_category(name: &str, category: &str) -> Skill {
        let mut s = demo_skill(name, Source::BuiltIn);
        s.category = category.to_owned();
        s.description = format!("The {name} skill helps with its job in a plain steady way");
        s
    }

    #[test]
    fn estimate_rounds_up() {
        assert_eq!(estimate_tokens(""), 0);
        assert_eq!(estimate_tokens("abcd"), 1);
        assert_eq!(estimate_tokens("abcde"), 2);
    }

    #[test]
    fn groups_print_in_category_order_with_the_original_indents() {
        let skills = vec![
            with_category("zeta", "research"),
            with_category("alpha", "general"),
            with_category("beta", "demo"),
        ];
        let page = build_index(&skills, 10_000, 80);
        assert_eq!(page.total, 3);
        assert_eq!(page.listed, 3);
        let lines: Vec<&str> = page.text.lines().collect();
        assert_eq!(
            lines[0],
            "Skills on this phone (listed 3 of 3; the rest load when their job comes up):"
        );
        assert_eq!(lines[1], "  demo:");
        assert!(lines[2].starts_with("    - beta: "), "{}", lines[2]);
        assert_eq!(lines[3], "  general:");
        assert!(lines[4].starts_with("    - alpha: "));
        assert_eq!(lines[5], "  research:");
        assert!(lines[6].starts_with("    - zeta: "));
    }

    #[test]
    fn non_invocable_and_disabled_skills_are_out_of_list_and_total() {
        let mut hidden = with_category("hidden", "general");
        hidden.model_invocable = false;
        let mut off = with_category("off", "general");
        off.enabled = false;
        let shown = with_category("shown", "general");
        let page = build_index(&[hidden, off, shown], 10_000, 80);
        assert_eq!(page.total, 1);
        assert_eq!(page.listed, 1);
        assert!(page.text.contains("shown"));
        assert!(!page.text.contains("hidden"));
        assert!(!page.text.contains("off"));
    }

    #[test]
    fn descriptions_truncate_at_the_cap() {
        let long = "x".repeat(120);
        assert_eq!(truncate_catalog_description(&long, 80).chars().count(), 80);
        assert!(truncate_catalog_description(&long, 80).ends_with("..."));
        assert_eq!(truncate_catalog_description("short", 80), "short");
        let spaced = format!("{}   tail", "y".repeat(76));
        assert_eq!(
            truncate_catalog_description(&spaced, 80),
            format!("{}...", "y".repeat(76))
        );
    }

    #[test]
    fn the_cap_still_bounds_the_page() {
        let skills: Vec<Skill> = (0..50)
            .map(|i| with_category(&format!("skill-{i:02}"), "general"))
            .collect();
        let page = build_index(&skills, 150, 80);
        assert_eq!(page.total, 50);
        assert!(page.listed < 50, "listed {}", page.listed);
        assert!(page.listed > 0);
        assert!(estimate_tokens(&page.text) <= 150);
    }

    #[test]
    fn zero_cap_lists_nothing_but_counts_all() {
        let skills = vec![with_category("one", "general")];
        let page = build_index(&skills, 0, 80);
        assert_eq!(page.text, "");
        assert_eq!(page.listed, 0);
        assert_eq!(page.total, 1);
    }

    #[test]
    fn empty_catalog_is_an_empty_page() {
        let page = build_index(&[], 100, 80);
        assert_eq!(page.text, "");
        assert_eq!(page.listed, 0);
        assert_eq!(page.total, 0);
    }
}
