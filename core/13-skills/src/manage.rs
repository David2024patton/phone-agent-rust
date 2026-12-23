//! Writing user skills: the create, patch, and delete
//! behind skill_manage and the editor, ported from the
//! original's SkillStore roads. Every write lands in the
//! user skills folder as `<name>/SKILL.md` holding the
//! validated, normalized text. Nothing here knows about
//! pins: whether a written skill is live immediately is
//! the caller's ruling to apply (David's: agent-authored
//! and editor-saved skills are pinned by their author
//! road, imported ones are not).

use std::path::Path;

use crate::frontmatter::{validate_user_content, ValidatedSkill};

/// The new-skill template, the original's skillTemplate()
/// with its defaults: name `my-skill`, the situation
/// description, `category: general`, and the five body
/// sections.
pub fn skill_template() -> String {
    "---\nname: my-skill\ndescription: When to load this skill, as a situation.\ncategory: general\n---\n\n# My skill\n\n## When to use\n-\n\n## When not to use\n-\n\n## Procedure\n1. \n2. \n\n## Pitfalls\n-\n\n## Verification\n-\n"
        .to_owned()
}

/// Create (or overwrite) a user skill from its full text:
/// validate the whole file, then write the normalized
/// text to `<user root>/<name>/SKILL.md`. The name comes
/// from the content's frontmatter, as in the original.
pub fn save_user(user_root: &Path, text: &str, max_chars: usize) -> Result<ValidatedSkill, String> {
    let parsed = validate_user_content(text, max_chars)?;
    write_validated(user_root, &parsed)?;
    Ok(parsed)
}

/// Write an already validated skill to its user folder.
pub fn write_validated(user_root: &Path, parsed: &ValidatedSkill) -> Result<(), String> {
    let dir = user_root.join(&parsed.name);
    std::fs::create_dir_all(&dir).map_err(|e| {
        format!(
            "the folder for the skill {} could not be made ({e})",
            parsed.name
        )
    })?;
    std::fs::write(dir.join("SKILL.md"), &parsed.raw).map_err(|e| {
        format!(
            "the skill {} could not be written to its folder ({e})",
            parsed.name
        )
    })
}

/// Count non-overlapping occurrences of `needle` in
/// `haystack`, the original's countOccurrences.
pub fn count_occurrences(haystack: &str, needle: &str) -> usize {
    if needle.is_empty() {
        return 0;
    }
    let mut count = 0usize;
    let mut from = 0usize;
    while let Some(found) = haystack[from..].find(needle) {
        count += 1;
        from += found + needle.len();
    }
    count
}

/// Patch the current winning text of a skill and save the
/// result as a user skill, the original's patchUserOrCopy:
/// identical strings refuse; the old string must occur
/// exactly once in the full current text; the replaced
/// result is re-validated whole; the write always lands
/// in the user folder under the parsed name, even when
/// the winner was bundled or project. On success the
/// message is the original's success string.
pub fn patch_user_or_copy(
    user_root: &Path,
    winner_name: &str,
    current_raw: &str,
    old_string: &str,
    new_string: &str,
    max_chars: usize,
) -> Result<(String, ValidatedSkill), String> {
    if old_string == new_string {
        return Err("old_string and new_string are identical.".to_owned());
    }
    let occurrences = count_occurrences(current_raw, old_string);
    if occurrences == 0 {
        return Err(format!("old_string was not found in {winner_name}."));
    }
    if occurrences > 1 {
        return Err(format!(
            "old_string appears {occurrences} times in {winner_name}; make it more specific."
        ));
    }
    let next = current_raw.replacen(old_string, new_string, 1);
    let parsed = validate_user_content(&next, max_chars)?;
    write_validated(user_root, &parsed)?;
    let message = format!("Patched {} (saved to your skills).", parsed.name);
    Ok((message, parsed))
}

/// Delete one user skill's folder, recursively. Only a
/// real folder under the user root with a valid skill
/// name deletes; anything else is false, the original's
/// deleteUser contract.
pub fn delete_user(user_root: &Path, name: &str) -> bool {
    if !crate::frontmatter::valid_name(name) {
        return false;
    }
    let dir = user_root.join(name);
    if !dir.is_dir() {
        return false;
    }
    std::fs::remove_dir_all(&dir).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU32, Ordering};

    static COUNTER: AtomicU32 = AtomicU32::new(0);

    fn temp_root(tag: &str) -> PathBuf {
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir =
            std::env::temp_dir().join(format!("pa-skills-manage-{}-{tag}-{n}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    const GOOD: &str =
        "---\nname: demo-skill\ndescription: The demo\n---\nBody line one.\nBody line two.\n";

    #[test]
    fn template_validates_and_names_my_skill() {
        let parsed = validate_user_content(&skill_template(), 20_000).unwrap();
        assert_eq!(parsed.name, "my-skill");
        assert_eq!(parsed.category, "general");
    }

    #[test]
    fn save_user_writes_the_normalized_text() {
        let root = temp_root("save");
        let parsed = save_user(&root, GOOD, 20_000).unwrap();
        assert_eq!(parsed.name, "demo-skill");
        let written = std::fs::read_to_string(root.join("demo-skill").join("SKILL.md")).unwrap();
        assert_eq!(written, GOOD);
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn save_user_refuses_bad_content_with_the_original_strings() {
        let root = temp_root("bad");
        assert_eq!(
            save_user(&root, "no fence", 20_000).unwrap_err(),
            "Skill must start with YAML frontmatter (---)."
        );
        assert_eq!(
            save_user(&root, GOOD, 10).unwrap_err(),
            "Skill is too long (max 10 characters)."
        );
        let bad_name = "---\nname: Bad Name\ndescription: x\n---\nbody\n";
        assert_eq!(
            save_user(&root, bad_name, 20_000).unwrap_err(),
            "Skill name must be lowercase letters, digits, and hyphens (max 64)."
        );
        let no_desc = "---\nname: demo-skill\n---\nbody\n";
        assert_eq!(
            save_user(&root, no_desc, 20_000).unwrap_err(),
            "Missing required field: description."
        );
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn patch_replaces_one_occurrence_and_saves_to_user() {
        let root = temp_root("patch");
        let (msg, _parsed) = patch_user_or_copy(
            &root,
            "demo-skill",
            GOOD,
            "Body line one.",
            "Body line ONE.",
            20_000,
        )
        .unwrap();
        assert_eq!(msg, "Patched demo-skill (saved to your skills).");
        let written = std::fs::read_to_string(root.join("demo-skill").join("SKILL.md")).unwrap();
        assert!(written.contains("Body line ONE."));
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn patch_refusals_are_the_original_strings() {
        let root = temp_root("patchbad");
        assert_eq!(
            patch_user_or_copy(&root, "demo-skill", GOOD, "same", "same", 20_000).unwrap_err(),
            "old_string and new_string are identical."
        );
        assert_eq!(
            patch_user_or_copy(&root, "demo-skill", GOOD, "missing", "x", 20_000).unwrap_err(),
            "old_string was not found in demo-skill."
        );
        assert_eq!(
            patch_user_or_copy(&root, "demo-skill", GOOD, "Body line", "x", 20_000).unwrap_err(),
            "old_string appears 2 times in demo-skill; make it more specific."
        );
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn delete_user_only_deletes_a_user_folder() {
        let root = temp_root("delete");
        save_user(&root, GOOD, 20_000).unwrap();
        assert!(delete_user(&root, "demo-skill"));
        assert!(!root.join("demo-skill").exists());
        assert!(!delete_user(&root, "demo-skill"));
        assert!(!delete_user(&root, "../escape"));
        assert!(!delete_user(&root, "app-maps"));
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn occurrences_count_non_overlapping() {
        assert_eq!(count_occurrences("aaaa", "aa"), 2);
        assert_eq!(count_occurrences("aaa", "aa"), 1);
        assert_eq!(count_occurrences("abc", ""), 0);
        assert_eq!(count_occurrences("", "x"), 0);
    }
}
