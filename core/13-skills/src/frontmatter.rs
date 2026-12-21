//! Parsing one SKILL.md file: a frontmatter block, then the
//! playbook body. Every refusal is a plain words reason that
//! names the problem, never a panic.

use sha2::{Digest, Sha256};

use crate::model::{Skill, Source};

/// SHA-256 of the text, as lowercase hex.
pub fn content_hash(text: &str) -> String {
    let digest = Sha256::digest(text.as_bytes());
    let mut out = String::with_capacity(64);
    for byte in digest {
        out.push_str(&format!("{byte:02x}"));
    }
    out
}

/// The slug rule, checked by hand: first char a-z, the rest
/// a-z, 0-9 or -, at most 64 chars, never empty.
fn valid_name(name: &str) -> bool {
    if name.is_empty() || name.chars().count() > 64 {
        return false;
    }
    let mut chars = name.chars();
    match chars.next() {
        Some(c) if c.is_ascii_lowercase() => {}
        _ => return false,
    }
    chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

/// The final path component of a folder string.
fn folder_leaf(folder: &str) -> &str {
    let trimmed = folder.trim_end_matches(['/', '\\']);
    match trimmed.rfind(['/', '\\']) {
        Some(idx) => &trimmed[idx + 1..],
        None => trimmed,
    }
}

/// Split a comma separated field into trimmed, non-empty items.
fn split_list(value: &str) -> Vec<String> {
    value
        .split(',')
        .map(|item| item.trim().to_owned())
        .filter(|item| !item.is_empty())
        .collect()
}

/// Read just the `name` field from a well-formed fence. Lenient
/// by design: this is for the import road, where the caller
/// wants the declared name before deciding anything else.
/// Returns None when the fence is not well-formed or the name
/// field is missing or empty.
pub fn declared_name(text: &str) -> Option<String> {
    let mut lines = text.lines();
    if lines.next()? != "---" {
        return None;
    }
    let mut found: Option<String> = None;
    for line in lines {
        if line == "---" {
            // The fence closed, so it was well-formed; only
            // now is the name read from it trustworthy.
            return found;
        }
        if found.is_none() {
            if let Some((key, value)) = line.split_once(':') {
                if key.trim() == "name" {
                    let value = value.trim();
                    if !value.is_empty() {
                        found = Some(value.to_owned());
                    }
                }
            }
        }
    }
    None
}

/// Parse a whole SKILL.md text into a Skill. `folder` is the
/// folder the file lives in (its final component must match the
/// declared name). `body_max_bytes` caps the playbook body; an
/// oversize body is refused whole, never cut down.
pub fn parse_skill(
    text: &str,
    source: Source,
    folder: &str,
    body_max_bytes: u64,
) -> Result<Skill, String> {
    let mut lines = text.lines();
    match lines.next() {
        Some("---") => {}
        _ => {
            return Err(
                "the file does not start with a frontmatter block (a --- line, the fields, then a closing --- line)"
                    .to_owned(),
            );
        }
    }

    let mut name: Option<String> = None;
    let mut description: Option<String> = None;
    let mut when = String::new();
    let mut apps: Vec<String> = Vec::new();
    let mut tools: Vec<String> = Vec::new();
    let mut keywords: Vec<String> = Vec::new();

    // Byte offset just past the closing fence line, so the body
    // can be sliced out of the original text unchanged.
    let mut offset = 4usize; // the opening "---" plus its newline slot
    let mut closed = false;
    for line in lines {
        offset += line.len() + 1;
        if line == "---" {
            closed = true;
            break;
        }
        if let Some((key, value)) = line.split_once(':') {
            let value = value.trim();
            match key.trim() {
                "name" => name = Some(value.to_owned()),
                "description" => description = Some(value.to_owned()),
                "when" => when = value.to_owned(),
                "apps" => apps = split_list(value),
                "tools" => tools = split_list(value),
                "keywords" => keywords = split_list(value),
                _ => {}
            }
        }
    }
    if !closed {
        return Err(
            "the frontmatter block has no closing --- line, so the fields never end".to_owned(),
        );
    }

    let name = match name {
        Some(n) if valid_name(&n) => n,
        Some(n) => {
            return Err(format!(
                "the skill name \"{n}\" is not a valid name: it must start with a lowercase letter, use only lowercase letters, digits and dashes, and be at most 64 characters"
            ));
        }
        None => {
            return Err(
                "the frontmatter has no name field, so the skill cannot be listed".to_owned(),
            );
        }
    };

    let leaf = folder_leaf(folder);
    if leaf != name {
        return Err(format!(
            "the folder is named {leaf} but the skill inside says its name is {name}; the two must match"
        ));
    }

    let description = match description {
        Some(d) if !d.is_empty() => d,
        _ => {
            return Err(format!(
                "the skill {name} has no description, so there is nothing to show in the list"
            ));
        }
    };

    let raw_body = if offset <= text.len() {
        &text[offset..]
    } else {
        ""
    };
    // Trim leading blank lines only; the rest of the body is
    // kept exactly as written.
    let body = raw_body.trim_start_matches(['\n', '\r']).to_owned();
    let body_bytes = body.len() as u64;
    if body_bytes > body_max_bytes {
        return Err(format!(
            "the playbook text is {body_bytes} bytes, over the {body_max_bytes} byte limit; it is refused whole, never cut down"
        ));
    }

    Ok(Skill {
        name,
        description,
        when,
        apps,
        tools,
        keywords,
        source,
        folder: folder.to_owned(),
        hash: content_hash(text),
        body,
        body_bytes,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIMIT: u64 = 2000;

    fn good_text() -> String {
        "---\nname: demo-skill\ndescription: Does the demo job\nwhen: When a demo is asked for\napps: com.example.demo, com.example.other\ntools: tap, screen_summary\nkeywords: demo, sample, test\n---\n\nFirst line of guidance.\nSecond line.\n"
            .to_owned()
    }

    #[test]
    fn happy_path_parses_everything() {
        let s = parse_skill(&good_text(), Source::User, "demo-skill", LIMIT).unwrap();
        assert_eq!(s.name, "demo-skill");
        assert_eq!(s.description, "Does the demo job");
        assert_eq!(s.when, "When a demo is asked for");
        assert_eq!(s.apps, vec!["com.example.demo", "com.example.other"]);
        assert_eq!(s.tools, vec!["tap", "screen_summary"]);
        assert_eq!(s.keywords, vec!["demo", "sample", "test"]);
        assert_eq!(s.source, Source::User);
        assert!(s.body.starts_with("First line of guidance."));
        assert_eq!(s.body_bytes, s.body.len() as u64);
        assert_eq!(s.hash, content_hash(&good_text()));
        assert_eq!(s.hash.len(), 64);
    }

    #[test]
    fn folder_path_leaf_is_what_must_match() {
        let s = parse_skill(&good_text(), Source::User, "/some/root/demo-skill", LIMIT).unwrap();
        assert_eq!(s.folder, "/some/root/demo-skill");
        assert_eq!(s.name, "demo-skill");
    }

    #[test]
    fn missing_opening_fence_is_refused() {
        let err = parse_skill("name: demo-skill\n", Source::User, "demo-skill", LIMIT).unwrap_err();
        assert!(
            err.contains("does not start with a frontmatter block"),
            "{err}"
        );
    }

    #[test]
    fn missing_closing_fence_is_refused() {
        let text = "---\nname: demo-skill\ndescription: x\nbody with no fence\n";
        let err = parse_skill(text, Source::User, "demo-skill", LIMIT).unwrap_err();
        assert!(err.contains("no closing --- line"), "{err}");
    }

    #[test]
    fn bad_names_are_refused_and_named() {
        for bad in ["Demo", "1demo", "demo_skill", "-demo", ""] {
            let text = format!("---\nname: {bad}\ndescription: x\n---\nbody\n");
            let folder = if bad.is_empty() { "demo-skill" } else { bad };
            let err = parse_skill(&text, Source::User, folder, LIMIT).unwrap_err();
            assert!(err.contains("not a valid name"), "{bad}: {err}");
            if !bad.is_empty() {
                assert!(err.contains(bad), "{err}");
            }
        }
    }

    #[test]
    fn missing_name_is_refused() {
        let text = "---\ndescription: x\n---\nbody\n";
        let err = parse_skill(text, Source::User, "demo-skill", LIMIT).unwrap_err();
        assert!(err.contains("no name field"), "{err}");
    }

    #[test]
    fn folder_name_mismatch_is_refused() {
        let err = parse_skill(&good_text(), Source::User, "other-folder", LIMIT).unwrap_err();
        assert_eq!(
            err,
            "the folder is named other-folder but the skill inside says its name is demo-skill; the two must match"
        );
    }

    #[test]
    fn missing_description_is_refused() {
        let text = "---\nname: demo-skill\n---\nbody\n";
        let err = parse_skill(text, Source::User, "demo-skill", LIMIT).unwrap_err();
        assert!(err.contains("no description"), "{err}");
    }

    #[test]
    fn empty_description_is_refused() {
        let text = "---\nname: demo-skill\ndescription:   \n---\nbody\n";
        let err = parse_skill(text, Source::User, "demo-skill", LIMIT).unwrap_err();
        assert!(err.contains("no description"), "{err}");
    }

    #[test]
    fn oversize_body_is_refused_whole() {
        let err = parse_skill(&good_text(), Source::User, "demo-skill", 5).unwrap_err();
        assert!(err.contains("over the 5 byte limit"), "{err}");
        assert!(err.contains("refused whole, never cut down"), "{err}");
    }

    #[test]
    fn unknown_keys_are_ignored() {
        let text = "---\nname: demo-skill\ndescription: x\nauthor: someone\n---\nbody\n".to_owned();
        let s = parse_skill(&text, Source::User, "demo-skill", LIMIT).unwrap();
        assert_eq!(s.name, "demo-skill");
    }

    #[test]
    fn hash_changes_when_text_changes() {
        let a = content_hash(&good_text());
        let mut changed = good_text();
        changed.push('x');
        assert_ne!(a, content_hash(&changed));
        assert_eq!(a, content_hash(&good_text()));
    }

    #[test]
    fn declared_name_reads_only_the_name() {
        assert_eq!(declared_name(&good_text()).as_deref(), Some("demo-skill"));
        assert_eq!(declared_name("no fence here"), None);
        assert_eq!(declared_name("---\ndescription: x\n---\n"), None);
        assert_eq!(declared_name("---\nname: \n---\n"), None);
        assert_eq!(declared_name("---\nname: demo-skill\n"), None);
    }
}
