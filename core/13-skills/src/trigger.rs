//! Deciding which skills a moment calls for: the app in
//! front, a /name mention in the words, or a trigger keyword.
//! Matching is plain and deterministic so the same moment
//! always picks the same skills.

use crate::model::Skill;

/// Words of a query: split on anything that is not a letter
/// or digit, lowercased, empties dropped.
fn query_words(query: &str) -> Vec<String> {
    query
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(|w| w.to_lowercase())
        .collect()
}

/// True when the query holds `/{name}` with a non-name
/// character (or the string edge) on both sides. Name
/// characters are lowercase letters, digits and dashes.
fn has_mention(query: &str, name: &str) -> bool {
    let needle = format!("/{name}");
    let lower = query.to_lowercase();
    let bytes = lower.as_bytes();
    let mut start = 0usize;
    while let Some(pos) = lower[start..].find(&needle) {
        let at = start + pos;
        let before_ok = at == 0 || {
            let c = bytes[at - 1] as char;
            !(c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
        };
        let after = at + needle.len();
        let after_ok = after >= bytes.len() || {
            let c = bytes[after] as char;
            !(c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
        };
        if before_ok && after_ok {
            return true;
        }
        start = at + 1;
    }
    false
}

/// How one skill matches this moment, if it does: "app" for
/// the foreground app, "mention" for a /name mention, "words"
/// for a trigger keyword. App wins over mention, mention over
/// words. Used by the index ranking and by diagnostics.
pub fn match_kind(skill: &Skill, foreground: Option<&str>, query: &str) -> Option<&'static str> {
    if let Some(app) = foreground {
        if skill.apps.iter().any(|a| a == app) {
            return Some("app");
        }
    }
    if has_mention(query, &skill.name) {
        return Some("mention");
    }
    let words = query_words(query);
    let hit = skill
        .keywords
        .iter()
        .map(|k| k.to_lowercase())
        .any(|k| k.chars().count() >= 3 && words.contains(&k));
    if hit {
        return Some("words");
    }
    None
}

/// Every skill this moment calls for, best first: foreground
/// app matches, then /name mentions, then keyword matches.
/// Name ascending inside each group, no duplicates.
pub fn match_triggers<'a>(
    skills: &'a [Skill],
    foreground: Option<&str>,
    query: &str,
) -> Vec<&'a Skill> {
    let mut groups: [Vec<&Skill>; 3] = [Vec::new(), Vec::new(), Vec::new()];
    for skill in skills {
        match match_kind(skill, foreground, query) {
            Some("app") => groups[0].push(skill),
            Some("mention") => groups[1].push(skill),
            Some("words") => groups[2].push(skill),
            _ => {}
        }
    }
    let mut out = Vec::new();
    for group in groups.iter_mut() {
        group.sort_by(|a, b| a.name.cmp(&b.name));
        out.append(group);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Source;

    fn skill(name: &str, apps: &[&str], keywords: &[&str]) -> Skill {
        Skill {
            name: name.to_owned(),
            description: format!("The {name} skill"),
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

    #[test]
    fn app_mention_and_keyword_groups_come_in_order() {
        let skills = vec![
            skill("zeta-words", &[], &["laundry"]),
            skill("alpha-app", &["com.example.app"], &[]),
            skill("mid-mention", &[], &[]),
        ];
        let hits = match_triggers(
            &skills,
            Some("com.example.app"),
            "please run /mid-mention after the laundry",
        );
        let names: Vec<&str> = hits.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(names, vec!["alpha-app", "mid-mention", "zeta-words"]);
    }

    #[test]
    fn mention_needs_name_boundaries() {
        let s = skill("maps", &[], &[]);
        assert_eq!(match_kind(&s, None, "open /maps now"), Some("mention"));
        assert_eq!(match_kind(&s, None, "open /maps-extra"), None);
        assert_eq!(match_kind(&s, None, "the maps are here"), None);
    }

    #[test]
    fn short_keywords_never_match() {
        let s = skill("tiny", &[], &["go", "do"]);
        assert_eq!(match_kind(&s, None, "go do it"), None);
    }

    #[test]
    fn keyword_match_is_a_whole_word() {
        let s = skill("mail", &[], &["email"]);
        assert_eq!(match_kind(&s, None, "check my email"), Some("words"));
        assert_eq!(match_kind(&s, None, "check my emails"), None);
    }

    #[test]
    fn no_match_means_no_triggers() {
        let skills = vec![skill("one", &["com.a"], &["alpha"])];
        assert!(match_triggers(&skills, Some("com.b"), "nothing here").is_empty());
        assert!(match_triggers(&skills, None, "").is_empty());
    }
}
