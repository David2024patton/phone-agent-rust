//! The skills index page: the short list shown to the model
//! so it knows what playbooks exist. Only the skills that fit
//! the token cap are listed; the rest load when their job
//! comes up. Ranking puts the foreground app first, then the
//! skills the current words call for, then the rest.

use crate::model::Skill;
use crate::trigger::match_kind;

/// Rough token estimate: one token per four characters,
/// rounded up.
pub fn estimate_tokens(text: &str) -> usize {
    text.chars().count().div_ceil(4)
}

/// One built index page.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IndexPage {
    pub text: String,
    pub listed: usize,
    pub total: usize,
}

/// Rank: foreground app matches, then trigger matches, then
/// the rest. Name ascending breaks every tie.
fn rank<'a>(skills: &'a [Skill], foreground: Option<&str>, query: &str) -> Vec<&'a Skill> {
    let mut keyed: Vec<(u8, &Skill)> = skills
        .iter()
        .map(|s| {
            let rank = match match_kind(s, foreground, query) {
                Some("app") => 0,
                Some(_) => 1,
                None => 2,
            };
            (rank, s)
        })
        .collect();
    keyed.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.name.cmp(&b.1.name)));
    keyed.into_iter().map(|(_, s)| s).collect()
}

fn header(listed: usize, total: usize) -> String {
    format!(
        "Skills on this phone (listed {listed} of {total}; the rest load when their job comes up):"
    )
}

fn skill_line(skill: &Skill) -> String {
    let mut line = format!("- {}: {}", skill.name, skill.description);
    if let Some(app) = skill.apps.first() {
        line.push_str(&format!(" [app: {app}]"));
    }
    line
}

/// Build the index page under a token cap. Lines are added in
/// rank order while the whole page estimate stays within the
/// cap; the estimate is computed on the full candidate text
/// each time, and the header is rendered with the final count.
/// A cap of zero, or a cap nothing fits under, gives an empty
/// page that still reports the total.
pub fn build_index(
    skills: &[Skill],
    cap_tokens: usize,
    foreground: Option<&str>,
    query: &str,
) -> IndexPage {
    let total = skills.len();
    if cap_tokens == 0 {
        return IndexPage {
            text: String::new(),
            listed: 0,
            total,
        };
    }
    let ranked = rank(skills, foreground, query);
    let mut lines: Vec<String> = Vec::new();
    for skill in ranked {
        let mut candidate_lines = lines.clone();
        candidate_lines.push(skill_line(skill));
        let candidate = format!(
            "{}\n{}",
            header(candidate_lines.len(), total),
            candidate_lines.join("\n")
        );
        if estimate_tokens(&candidate) <= cap_tokens {
            lines = candidate_lines;
        }
    }
    if lines.is_empty() {
        return IndexPage {
            text: String::new(),
            listed: 0,
            total,
        };
    }
    let listed = lines.len();
    IndexPage {
        text: format!("{}\n{}", header(listed, total), lines.join("\n")),
        listed,
        total,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Source;

    fn skill(name: &str, apps: &[&str], keywords: &[&str]) -> Skill {
        Skill {
            name: name.to_owned(),
            description: format!("Helps with the {name} job in a plain steady way"),
            when: String::new(),
            apps: apps.iter().map(|s| s.to_string()).collect(),
            tools: Vec::new(),
            keywords: keywords.iter().map(|s| s.to_string()).collect(),
            source: Source::BuiltIn,
            folder: name.to_owned(),
            body: String::new(),
            body_bytes: 0,
            hash: String::new(),
        }
    }

    fn fifty_skills() -> Vec<Skill> {
        (0..50)
            .map(|i| {
                let name = format!("skill-{i:02}");
                if i == 49 {
                    skill(&name, &["com.example.last"], &["zzlastword"])
                } else {
                    skill(&name, &[], &[])
                }
            })
            .collect()
    }

    #[test]
    fn estimate_rounds_up() {
        assert_eq!(estimate_tokens(""), 0);
        assert_eq!(estimate_tokens("abcd"), 1);
        assert_eq!(estimate_tokens("abcde"), 2);
    }

    #[test]
    fn fifty_skills_fit_the_cap_and_the_first_ranked_is_listed() {
        let skills = fifty_skills();
        let page = build_index(&skills, 150, Some("com.example.last"), "");
        assert_eq!(page.total, 50);
        assert!(page.listed < 50, "listed {}", page.listed);
        assert!(page.listed > 0);
        assert!(estimate_tokens(&page.text) <= 150);
        assert!(page.text.starts_with(&format!(
            "Skills on this phone (listed {} of 50;",
            page.listed
        )));
        // The foreground app skill ranks first, so it is the
        // first line and always listed.
        let first_line = page.text.lines().nth(1).unwrap();
        assert!(first_line.starts_with("- skill-49:"), "{first_line}");
        assert!(first_line.contains("[app: com.example.last]"));
    }

    #[test]
    fn zero_cap_lists_nothing_but_counts_all() {
        let skills = fifty_skills();
        let page = build_index(&skills, 0, None, "");
        assert_eq!(page.text, "");
        assert_eq!(page.listed, 0);
        assert_eq!(page.total, 50);
    }

    #[test]
    fn query_matches_rank_above_the_rest() {
        let skills = vec![
            skill("aaa-rest", &[], &[]),
            skill("zzz-match", &[], &["laundry"]),
        ];
        let page = build_index(&skills, 10_000, None, "time for laundry");
        let first_line = page.text.lines().nth(1).unwrap();
        assert!(first_line.starts_with("- zzz-match:"), "{first_line}");
        assert_eq!(page.listed, 2);
    }

    #[test]
    fn empty_catalog_is_an_empty_page() {
        let page = build_index(&[], 100, None, "");
        assert_eq!(page.text, "");
        assert_eq!(page.listed, 0);
        assert_eq!(page.total, 0);
    }
}
