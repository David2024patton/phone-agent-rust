//! A skill's manifest: the plain facts about what a playbook
//! names, its declared tools and apps plus the tool-shaped
//! and package-shaped tokens written in its body. Fully
//! deterministic: the same skill in, the same manifest out.

use std::collections::BTreeSet;

use crate::model::{Skill, Source};

/// The manifest facts for one skill.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Manifest {
    pub name: String,
    pub source: Source,
    pub tools_named: Vec<String>,
    pub apps_named: Vec<String>,
    pub body_bytes: u64,
    pub hash: String,
}

/// A backticked token that looks like a tool name: starts
/// with a lowercase letter or underscore, uses only lowercase
/// letters, digits and underscores, is at least 3 chars, and
/// contains an underscore.
fn looks_like_tool(token: &str) -> bool {
    let mut chars = token.chars();
    match chars.next() {
        Some(c) if c.is_ascii_lowercase() || c == '_' => {}
        _ => return false,
    }
    token.chars().count() >= 3
        && token.contains('_')
        && token
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
}

/// A token of package shape: starts with a letter, holds at
/// least two dots, and neither starts nor ends with a dot.
/// Body tokens are split on any char that is not a letter,
/// digit, dot or underscore.
fn looks_like_package(token: &str) -> bool {
    if token.starts_with('.') || token.ends_with('.') {
        return false;
    }
    match token.chars().next() {
        Some(c) if c.is_alphabetic() => {}
        _ => return false,
    }
    token.matches('.').count() >= 2
}

/// Build the manifest for a skill.
pub fn manifest(skill: &Skill) -> Manifest {
    let mut tools: BTreeSet<String> = skill.tools.iter().cloned().collect();
    // Backticked spans in the body.
    let mut parts = skill.body.split('`');
    // parts alternate outside, inside, outside, inside...
    let _ = parts.next();
    for (i, part) in parts.enumerate() {
        if i % 2 == 0 && looks_like_tool(part) {
            tools.insert(part.to_owned());
        }
    }

    let mut apps: BTreeSet<String> = skill.apps.iter().cloned().collect();
    for token in skill
        .body
        .split(|c: char| !(c.is_ascii_alphanumeric() || c == '.' || c == '_'))
    {
        if looks_like_package(token) {
            apps.insert(token.to_owned());
        }
    }

    Manifest {
        name: skill.name.clone(),
        source: skill.source,
        tools_named: tools.into_iter().collect(),
        apps_named: apps.into_iter().collect(),
        body_bytes: skill.body_bytes,
        hash: skill.hash.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frontmatter::parse_skill;

    fn demo_skill() -> Skill {
        let text = "---\nname: demo-skill\ndescription: Demo\napps: com.example.declared\ntools: tap, screen_summary\n---\nUse `screen_capture` then `tap` on the row.\nThe `plainword` token and the `x` token are not tools.\nWorks with com.example.bodyapp and also com.example.declared daily.\nA version like 1.2.3 is not a package, and .com.example.bad is not either.\n";
        parse_skill(text, Source::User, "demo-skill", 4000).unwrap()
    }

    #[test]
    fn manifest_finds_declared_and_body_names() {
        let m = manifest(&demo_skill());
        assert_eq!(m.name, "demo-skill");
        assert_eq!(m.source, Source::User);
        assert_eq!(
            m.tools_named,
            vec!["screen_capture", "screen_summary", "tap"]
        );
        assert_eq!(
            m.apps_named,
            vec!["com.example.bodyapp", "com.example.declared"]
        );
        assert_eq!(m.body_bytes, demo_skill().body_bytes);
        assert_eq!(m.hash, demo_skill().hash);
    }

    #[test]
    fn manifest_is_deterministic() {
        let s = demo_skill();
        assert_eq!(manifest(&s), manifest(&s));
    }
}
