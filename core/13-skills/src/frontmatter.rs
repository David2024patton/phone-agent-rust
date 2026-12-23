//! Parsing one SKILL.md file: a frontmatter block, then the
//! playbook body. Every refusal is a plain words reason that
//! names the problem, never a panic.
//!
//! The frontmatter reader is the tiny top-level scalar parser
//! the original harness uses (its parseSimpleYaml): every
//! top-level field is kept in a map, first occurrence winning,
//! with quoted values, block scalars, and plain continuations
//! read the same way. Nested maps and lists are ignored, the
//! way the original ignores them. On top of that map sit our
//! typed fields, and two intake roads: the strict road the
//! catalog scans use, and the lenient road (the original's
//! SkillParser.lenient) the import surface uses, which repairs
//! a missing name or description in memory and never rewrites
//! the file it read.

use std::collections::BTreeMap;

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

/// The name rule, the original's regex as a hand check:
/// `^[a-z0-9][a-z0-9-]{0,63}$`. A leading digit is allowed;
/// David settled that on 2026-12-22 (skill names allow a
/// leading digit, the original's rule).
pub fn valid_name(name: &str) -> bool {
    let count = name.chars().count();
    if count == 0 || count > 64 {
        return false;
    }
    let mut chars = name.chars();
    match chars.next() {
        Some(c) if c.is_ascii_lowercase() || c.is_ascii_digit() => {}
        _ => return false,
    }
    chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

/// The original's safeName: the part after the last "/",
/// lowercased, runs of non [a-z0-9] collapsed to one "-",
/// trimmed of "-", capped at 64 chars, "skill" when empty.
pub fn safe_name(raw: &str) -> String {
    let tail = raw.rsplit('/').next().unwrap_or(raw);
    let mut out = String::new();
    let mut last_dash = true; // trims leading dashes as we go
    for c in tail.chars() {
        let c = c.to_ascii_lowercase();
        if c.is_ascii_lowercase() || c.is_ascii_digit() {
            out.push(c);
            last_dash = false;
        } else if !last_dash {
            out.push('-');
            last_dash = true;
        }
    }
    while out.ends_with('-') {
        out.pop();
    }
    let capped: String = out.chars().take(64).collect();
    let capped = capped.trim_end_matches('-');
    if capped.is_empty() {
        "skill".to_owned()
    } else {
        capped.to_owned()
    }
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

/// The tiny top-level scalar YAML reader, ported from the
/// original's parseSimpleYaml. Skips blank lines, comments,
/// list items, and indented lines at the top level; splits on
/// the first ":"; reads double-quoted values (\" unescapes,
/// a literal \n becomes a space) and single-quoted values
/// ('' becomes '); reads | and > block scalars with optional
/// chomping marks; joins plain multi-line continuations with
/// a space unless the value starts with [ or {. Empty values
/// are dropped and the first occurrence of a key wins.
pub fn parse_simple_yaml(yaml: &str) -> BTreeMap<String, String> {
    let mut out: BTreeMap<String, String> = BTreeMap::new();
    let lines: Vec<&str> = yaml.lines().collect();
    let mut i = 0usize;
    while i < lines.len() {
        let line = lines[i];
        i += 1;
        let trimmed = line.trim();
        if trimmed.is_empty()
            || trimmed.starts_with('#')
            || trimmed.starts_with('-')
            || line.chars().next().is_some_and(|c| c.is_whitespace())
        {
            continue;
        }
        let Some(colon) = trimmed.find(':') else {
            continue;
        };
        if colon == 0 {
            continue;
        }
        let key = trimmed[..colon].trim().to_owned();
        let mut value = trimmed[colon + 1..].trim().to_owned();
        // Continuation lines: blank or indented lines that
        // follow the key line belong to its value.
        let mut continuation: Vec<&str> = Vec::new();
        while i < lines.len()
            && (lines[i].trim().is_empty()
                || lines[i].chars().next().is_some_and(|c| c.is_whitespace()))
        {
            continuation.push(lines[i]);
            i += 1;
        }
        if let Some(block) = block_scalar_mark(&value) {
            let mut body: Vec<&str> = continuation.clone();
            while body.last().is_some_and(|l| l.trim().is_empty()) {
                body.pop();
            }
            let indent = body
                .iter()
                .filter(|l| !l.trim().is_empty())
                .map(|l| l.len() - l.trim_start().len())
                .min()
                .unwrap_or(0);
            let stripped: Vec<String> = body
                .iter()
                .map(|l| {
                    if l.trim().is_empty() {
                        String::new()
                    } else {
                        l.get(indent..).unwrap_or("").to_owned()
                    }
                })
                .collect();
            if block == '|' {
                value = stripped.join("\n");
            } else {
                let joined = stripped.join("\n");
                value = joined
                    .split("\n\n")
                    .map(|part| part.replace('\n', " "))
                    .collect::<Vec<String>>()
                    .join("\n");
            }
        } else if continuation.iter().any(|l| !l.trim().is_empty())
            && !value.is_empty()
            && !value.starts_with('[')
            && !value.starts_with('{')
        {
            let mut parts = vec![value.clone()];
            parts.extend(
                continuation
                    .iter()
                    .map(|l| l.trim().to_owned())
                    .filter(|l| !l.is_empty()),
            );
            value = parts.join(" ");
        }
        if value.len() >= 2 && value.starts_with('"') && value.ends_with('"') {
            value = value[1..value.len() - 1]
                .replace("\\\"", "\"")
                .replace("\\n", " ");
        } else if value.len() >= 2 && value.starts_with('\'') && value.ends_with('\'') {
            value = value[1..value.len() - 1].replace("''", "'");
        }
        if !key.is_empty() && !value.is_empty() && !out.contains_key(&key) {
            out.insert(key, value.trim().to_owned());
        }
    }
    out
}

/// The block scalar mark when `value` is exactly | or >
/// with an optional + or - and one optional digit, the
/// original's `^([|>])[+-]?\d?$`.
fn block_scalar_mark(value: &str) -> Option<char> {
    let mut chars = value.chars();
    let mark = chars.next()?;
    if mark != '|' && mark != '>' {
        return None;
    }
    let rest: String = chars.collect();
    let rest = rest.strip_prefix(['+', '-']).unwrap_or(&rest);
    if rest.is_empty() || (rest.len() == 1 && rest.chars().all(|c| c.is_ascii_digit())) {
        Some(mark)
    } else {
        None
    }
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

/// Normalize line endings and drop a byte order mark, the
/// first step of both of the original's parse roads.
fn normalize(text: &str) -> String {
    let text = text.replace("\r\n", "\n");
    text.strip_prefix('\u{FEFF}')
        .map(str::to_owned)
        .unwrap_or(text)
}

/// Build a Skill from the parsed fields map and body. Shared
/// by the strict and lenient roads; `check_leaf` is the one
/// rule they differ on.
#[allow(clippy::too_many_arguments)]
fn build_skill(
    fields: BTreeMap<String, String>,
    body: String,
    raw: String,
    source: Source,
    folder: &str,
    body_max_bytes: u64,
    check_leaf: bool,
) -> Result<Skill, String> {
    let name = match fields.get("name") {
        Some(n) if valid_name(n) => n.clone(),
        Some(n) => {
            return Err(format!(
                "the skill name \"{n}\" is not a valid name: it must start with a lowercase letter or digit, use only lowercase letters, digits and dashes, and be at most 64 characters"
            ));
        }
        None => {
            return Err(
                "the frontmatter has no name field, so the skill cannot be listed".to_owned(),
            );
        }
    };

    if check_leaf {
        let leaf = folder_leaf(folder);
        if leaf != name {
            return Err(format!(
                "the folder is named {leaf} but the skill inside says its name is {name}; the two must match"
            ));
        }
    }

    let description = match fields.get("description") {
        Some(d) if !d.trim().is_empty() => d.clone(),
        _ => {
            return Err(format!(
                "the skill {name} has no description, so there is nothing to show in the list"
            ));
        }
    };

    let body_bytes = body.len() as u64;
    if body_bytes > body_max_bytes {
        return Err(format!(
            "the playbook text is {body_bytes} bytes, over the {body_max_bytes} byte limit; it is refused whole, never cut down"
        ));
    }

    let category = fields
        .get("category")
        .map(|c| c.trim().to_owned())
        .filter(|c| !c.is_empty())
        .unwrap_or_else(|| "general".to_owned());
    let model_invocable = fields
        .get("disable-model-invocation")
        .map(|v| v.trim().to_lowercase())
        .as_deref()
        != Some("true");
    let user_invocable = fields
        .get("user-invocable")
        .map(|v| v.trim().to_lowercase())
        .as_deref()
        != Some("false");

    Ok(Skill {
        name,
        description,
        when: fields.get("when").cloned().unwrap_or_default(),
        apps: split_list(fields.get("apps").map(String::as_str).unwrap_or("")),
        tools: split_list(fields.get("tools").map(String::as_str).unwrap_or("")),
        keywords: split_list(fields.get("keywords").map(String::as_str).unwrap_or("")),
        category,
        fields,
        model_invocable,
        user_invocable,
        enabled: true,
        source,
        folder: folder.to_owned(),
        hash: content_hash(&raw),
        body,
        body_bytes,
        raw,
        support: BTreeMap::new(),
        linked_files: Vec::new(),
        directory: None,
        skill_folder: None,
    })
}

/// Split a normalized text into its frontmatter fields and
/// its body, with our refusal wordings for a broken fence.
/// The body keeps the text after the closing fence with
/// leading blank lines trimmed, exactly as our loader has
/// always cut it.
fn split_fences(text: &str) -> Result<(BTreeMap<String, String>, String), String> {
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
    let mut offset = 4usize; // the opening "---" plus its newline slot
    let mut front: Vec<&str> = Vec::new();
    let mut closed = false;
    for line in lines {
        offset += line.len() + 1;
        if line == "---" {
            closed = true;
            break;
        }
        front.push(line);
    }
    if !closed {
        return Err(
            "the frontmatter block has no closing --- line, so the fields never end".to_owned(),
        );
    }
    let fields = parse_simple_yaml(&front.join("\n"));
    let raw_body = if offset <= text.len() {
        &text[offset..]
    } else {
        ""
    };
    let body = raw_body.trim_start_matches(['\n', '\r']).to_owned();
    Ok((fields, body))
}

/// Parse a whole SKILL.md text into a Skill. `folder` is the
/// folder the file lives in (its final component must match
/// the declared name). `body_max_bytes` caps the playbook
/// body; an oversize body is refused whole, never cut down.
pub fn parse_skill(
    text: &str,
    source: Source,
    folder: &str,
    body_max_bytes: u64,
) -> Result<Skill, String> {
    let text = normalize(text);
    let (fields, body) = split_fences(&text)?;
    build_skill(fields, body, text, source, folder, body_max_bytes, true)
}

/// Quote a value for the lenient road's rebuilt frontmatter:
/// wrap in double quotes, escape inner quotes, collapse
/// whitespace runs to one space. The original's `quoted`.
fn quoted(value: &str) -> String {
    let escaped = value.replace('"', "\\\"");
    let mut collapsed = String::with_capacity(escaped.len());
    let mut last_space = true;
    for c in escaped.chars() {
        if c.is_whitespace() {
            if !last_space {
                collapsed.push(' ');
                last_space = true;
            }
        } else {
            collapsed.push(c);
            last_space = false;
        }
    }
    let collapsed = collapsed.trim_end();
    format!("\"{collapsed}\"")
}

/// Parse a skill written for another harness without touching
/// its file: the original's lenient road. A missing or invalid
/// name falls back to the folder name (sanitized), a missing
/// description to the body's first paragraph, and every other
/// parsed field is kept. The normalized text rides on the
/// returned Skill as its raw text, in memory only; the file
/// on disk is never rewritten by this road.
pub fn parse_skill_lenient(
    text: &str,
    source: Source,
    folder: &str,
    body_max_bytes: u64,
) -> Result<Skill, String> {
    if let Ok(skill) = parse_inner_no_leaf(text, source, folder, body_max_bytes) {
        return Ok(skill);
    }
    let text = normalize(text);
    let folder_name = folder_leaf(folder).to_owned();
    let mut front = String::new();
    let mut body = text.clone();
    if text.starts_with("---") {
        let rest = &text[3..];
        if let Some(close) = rest.find("\n---") {
            front = rest[..close].to_owned();
            // The original: the body is what follows the
            // fence line's own newline; a fence with no
            // newline after it leaves an empty body here.
            let after = &rest[close + 4..];
            body = match after.find('\n') {
                Some(idx) => after[idx + 1..].to_owned(),
                None => String::new(),
            };
        }
    }
    let fields = parse_simple_yaml(&front);
    let name_candidate = match fields.get("name") {
        Some(n) if valid_name(n) => n.clone(),
        Some(n) => n.clone(),
        None => folder_name.clone(),
    };
    let name = safe_name(&name_candidate);
    let paragraph = {
        let mut kept: Vec<&str> = Vec::new();
        for line in body.lines().map(|l| l.trim()) {
            if kept.is_empty()
                && (line.is_empty() || line.starts_with('#') || line.starts_with('<'))
            {
                continue;
            }
            if line.is_empty() {
                break;
            }
            kept.push(line);
        }
        kept.join(" ").chars().take(1000).collect::<String>()
    };
    // The original's fallback order: the declared
    // description when the key exists at all, else the
    // first paragraph; a blank result in either case
    // becomes "Instructions from <folder>.".
    let description = match fields.get("description") {
        Some(d) => d.trim().to_owned(),
        None => paragraph.clone(),
    };
    let description = if description.is_empty() {
        format!("Instructions from {folder_name}.")
    } else {
        description
    };
    let content = {
        let trimmed = body.trim();
        if trimmed.is_empty() {
            description.clone()
        } else {
            trimmed.to_owned()
        }
    };
    let mut normalized = String::new();
    normalized.push_str("---\nname: ");
    normalized.push_str(&name);
    normalized.push('\n');
    normalized.push_str("description: ");
    normalized.push_str(&quoted(&description));
    normalized.push('\n');
    for (key, value) in &fields {
        if key == "name" || key == "description" {
            continue;
        }
        if !key
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
            || key.is_empty()
        {
            continue;
        }
        normalized.push_str(key);
        normalized.push_str(": ");
        normalized.push_str(&quoted(value));
        normalized.push('\n');
    }
    normalized.push_str("---\n\n");
    normalized.push_str(&content);
    normalized.push('\n');
    parse_inner_no_leaf(&normalized, source, folder, body_max_bytes)
}

/// A user-authored skill that passed whole-file
/// validation: the shape skill_manage create, patch, the
/// editor save, and the import road all write from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ValidatedSkill {
    pub name: String,
    pub description: String,
    pub category: String,
    pub body: String,
    /// The normalized text to write: line endings
    /// normalized, byte order mark dropped, trailing
    /// whitespace trimmed, exactly one final newline.
    pub raw: String,
    pub fields: BTreeMap<String, String>,
}

/// The original's strict parse with its own error strings,
/// the road user-authored content travels (its
/// SkillParser.parse). Kept separate from `parse_skill`
/// above, whose refusal wordings are this app's own for
/// the catalog scans: the strings here are the ones the
/// original shows its authors, and the create, patch, and
/// editor surfaces promise them verbatim.
pub fn parse_user_content(text: &str) -> Result<ValidatedSkill, String> {
    let text = normalize(text);
    if !text.starts_with("---") {
        return Err("Skill must start with YAML frontmatter (---).".to_owned());
    }
    let rest = &text[3..];
    let Some(close) = rest.find("\n---") else {
        return Err("Frontmatter is not closed with ---.".to_owned());
    };
    let yaml = rest[..close].trim();
    let body = rest[close + 4..].trim().to_owned();
    if body.is_empty() {
        return Err("Skill body is empty.".to_owned());
    }
    let fields = parse_simple_yaml(yaml);
    let name = fields
        .get("name")
        .map(|n| n.trim().to_owned())
        .unwrap_or_default();
    let description = fields
        .get("description")
        .map(|d| d.trim().to_owned())
        .unwrap_or_default();
    let category = fields
        .get("category")
        .map(|c| c.trim().to_owned())
        .filter(|c| !c.is_empty())
        .unwrap_or_else(|| "general".to_owned());
    if name.is_empty() {
        return Err("Missing required field: name.".to_owned());
    }
    if name.contains("..") || name.contains('/') || name.contains('\\') {
        return Err("Skill name cannot contain path separators or ..".to_owned());
    }
    if !valid_name(&name) {
        return Err(
            "Skill name must be lowercase letters, digits, and hyphens (max 64).".to_owned(),
        );
    }
    if description.is_empty() {
        return Err("Missing required field: description.".to_owned());
    }
    let raw = format!("{}\n", text.trim_end());
    Ok(ValidatedSkill {
        name,
        description,
        category,
        body,
        raw,
        fields,
    })
}

/// Validate a whole user-authored SKILL.md: the character
/// cap first (the original's MAX_USER_CHARS check, with
/// the cap as a named setting on our side), then the
/// strict parse above.
pub fn validate_user_content(text: &str, max_chars: usize) -> Result<ValidatedSkill, String> {
    if text.chars().count() > max_chars {
        return Err(format!("Skill is too long (max {max_chars} characters)."));
    }
    parse_user_content(text)
}

/// The strict parse without the folder leaf rule, the road
/// the lenient parse and its normalized text travel.
fn parse_inner_no_leaf(
    text: &str,
    source: Source,
    folder: &str,
    body_max_bytes: u64,
) -> Result<Skill, String> {
    let text = normalize(text);
    let (fields, body) = split_fences(&text)?;
    build_skill(fields, body, text, source, folder, body_max_bytes, false)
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
        assert_eq!(s.category, "general");
        assert!(s.model_invocable);
        assert!(s.user_invocable);
        assert!(s.enabled);
        assert_eq!(s.raw, good_text());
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
        for bad in ["Demo", "demo_skill", "-demo"] {
            let text = format!("---\nname: {bad}\ndescription: x\n---\nbody\n");
            let err = parse_skill(&text, Source::User, bad, LIMIT).unwrap_err();
            assert!(err.contains("not a valid name"), "{bad}: {err}");
            assert!(err.contains(bad), "{err}");
        }
        // An empty name value drops out of the fields map,
        // so it reads as a missing name instead.
        let text = "---\nname: \ndescription: x\n---\nbody\n";
        let err = parse_skill(text, Source::User, "demo-skill", LIMIT).unwrap_err();
        assert!(err.contains("no name field"), "{err}");
    }

    #[test]
    fn leading_digit_names_are_allowed() {
        // David's settled rule: the original's name rule,
        // which allows a leading digit.
        let text = "---\nname: 1demo\ndescription: x\n---\nbody\n";
        let s = parse_skill(text, Source::User, "1demo", LIMIT).unwrap();
        assert_eq!(s.name, "1demo");
        assert!(valid_name("9lives"));
        assert!(!valid_name("has space"));
        assert!(!valid_name(&"a".repeat(65)));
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
    fn unknown_keys_are_kept_in_the_fields_map() {
        // The NG21 change: unknown keys are no longer thrown
        // away; they ride in the fields map the flags and the
        // command checks read from.
        let text = "---\nname: demo-skill\ndescription: x\nauthor: someone\nallowed-tools: Bash, Read\n---\nbody\n".to_owned();
        let s = parse_skill(&text, Source::User, "demo-skill", LIMIT).unwrap();
        assert_eq!(s.fields.get("author").map(String::as_str), Some("someone"));
        assert_eq!(
            s.fields.get("allowed-tools").map(String::as_str),
            Some("Bash, Read")
        );
        // The known keys are in the map too, as in the original.
        assert_eq!(s.fields.get("name").map(String::as_str), Some("demo-skill"));
    }

    #[test]
    fn invocation_flags_derive_from_the_fields() {
        let text = "---\nname: demo-skill\ndescription: x\ndisable-model-invocation: True\nuser-invocable: FALSE\ncategory: Demo Cat\n---\nbody\n";
        let s = parse_skill(text, Source::User, "demo-skill", LIMIT).unwrap();
        assert!(!s.model_invocable);
        assert!(!s.user_invocable);
        assert_eq!(s.category, "Demo Cat");
        // Any other value leaves the flags on.
        let text = "---\nname: demo-skill\ndescription: x\ndisable-model-invocation: false\nuser-invocable: yes\n---\nbody\n";
        let s = parse_skill(text, Source::User, "demo-skill", LIMIT).unwrap();
        assert!(s.model_invocable);
        assert!(s.user_invocable);
    }

    #[test]
    fn yaml_quotes_blocks_and_continuations() {
        let text = "---\nname: demo-skill\ndescription: \"A \\\"quoted\\\" job\"\nwhen: 'it''s time'\nmotto: >\n  folded line one\n  folded line two\n\n  second para\nnote: plain start\n  continued here\n---\nbody\n";
        let s = parse_skill(text, Source::User, "demo-skill", LIMIT).unwrap();
        assert_eq!(s.description, "A \"quoted\" job");
        assert_eq!(s.when, "it's time");
        assert_eq!(
            s.fields.get("motto").map(String::as_str),
            Some("folded line one folded line two\nsecond para")
        );
        assert_eq!(
            s.fields.get("note").map(String::as_str),
            Some("plain start continued here")
        );
    }

    #[test]
    fn yaml_first_occurrence_wins_and_empties_drop() {
        let fields = parse_simple_yaml("name: first\nname: second\nblank:\n# comment\n- list item\nnested:\n  inner: ignored\n");
        assert_eq!(fields.get("name").map(String::as_str), Some("first"));
        assert!(!fields.contains_key("blank"));
        assert!(!fields.contains_key("nested"));
        assert!(!fields.contains_key("inner"));
    }

    #[test]
    fn lenient_repairs_a_missing_name_and_description() {
        let text = "# Heading\n\nThe first real paragraph explains the job.\nMore of it.\n\nSecond paragraph.\n";
        let s = parse_skill_lenient(text, Source::User, "/root/My Cool Skill", LIMIT).unwrap();
        assert_eq!(s.name, "my-cool-skill");
        assert_eq!(
            s.description,
            "The first real paragraph explains the job. More of it."
        );
        // The file on disk is untouched by the road; only the
        // returned raw is normalized.
        assert!(s.raw.contains("name: my-cool-skill"));
    }

    #[test]
    fn lenient_keeps_extra_fields() {
        let text = "---\ndescription: Named job\nallowed-tools: Bash\n---\nBody text.\n";
        let s = parse_skill_lenient(text, Source::User, "named-job", LIMIT).unwrap();
        assert_eq!(s.name, "named-job");
        assert_eq!(s.description, "Named job");
        assert_eq!(
            s.fields.get("allowed-tools").map(String::as_str),
            Some("Bash")
        );
    }

    #[test]
    fn lenient_falls_back_when_nothing_reads() {
        let s = parse_skill_lenient("", Source::User, "empty-one", LIMIT).unwrap();
        assert_eq!(s.name, "empty-one");
        assert_eq!(s.description, "Instructions from empty-one.");
    }

    #[test]
    fn safe_name_matches_the_original() {
        assert_eq!(safe_name("My Cool Skill"), "my-cool-skill");
        assert_eq!(safe_name("a/b/Cats & Dogs"), "cats-dogs");
        assert_eq!(safe_name(""), "skill");
        assert_eq!(safe_name("---"), "skill");
        assert_eq!(safe_name("under_score"), "under-score");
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
