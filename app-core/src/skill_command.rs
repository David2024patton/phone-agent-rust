//! Slash-command expansion for one run: when the owner's
//! message opens with `/name` for a command-style skill,
//! its arguments are filled in exactly, its inline shell
//! slots are put in their deferred form, and the files it
//! names are read and inlined, before the model sees the
//! text. The text work itself is module 13-skills'
//! template module (pure text); the file reads live here
//! because they belong to the workspace side, as in the
//! original (CommandTemplate is pure, expansion lives in
//! the chat layer).
//!
//! The one deliberate divergence from the original lives
//! here: the original runs an inline shell line before the
//! model sees it when the skill's allowed-tools field
//! permits it (or at Full access). David's ruling
//! (2026-12-22) is that a skill can never create an
//! approval, so no line ever runs pre-model here: every
//! shell slot becomes the original's own deferral text,
//! "(Run `<line>` and use its output.)", and the model
//! runs it later under the normal approvals ladder.

use std::path::Path;

use pa_skills::Skill;

/// Split a query into a slash invocation: the lowercased
/// skill name after the leading "/", and the rest of the
/// message as the argument. None when the message does
/// not open with a slash name.
pub(crate) fn slash_invocation(query: &str) -> Option<(String, String)> {
    let trimmed = query.trim();
    if !trimmed.starts_with('/') {
        return None;
    }
    let mut parts = trimmed.splitn(2, |c: char| c.is_whitespace());
    let word = parts.next()?;
    let name = word[1..].to_lowercase();
    if name.is_empty() {
        return None;
    }
    let argument = parts.next().unwrap_or("").to_owned();
    Some((name, argument))
}

/// Expand one command-style skill for a slash invocation:
/// variables first (the original expands the body when the
/// command is resolved), then argument filling, then the
/// shell slots in their deferred form, then the named
/// files read and inlined. File reads try the workspace
/// root first (under the size cap), then the skill's own
/// folder (the original's fallback, which carries no cap
/// there); a file that cannot be read is dropped silently
/// and its reference stays as written, the original's
/// failure shape.
pub(crate) fn expand_command(
    skill: &Skill,
    argument: &str,
    workspace_root: &Path,
    compat: bool,
    file_max_bytes: u64,
) -> String {
    let skill_dir = skill.skill_folder.as_ref().map(|p| p.display().to_string());
    let project = workspace_root.display().to_string();
    let body = if compat {
        pa_skills::variables::expand(&skill.body, skill_dir.as_deref(), None, Some(&project))
    } else {
        skill.body.clone()
    };
    let filled = pa_skills::template::fill_arguments(&body, argument);
    let with_shell = pa_skills::template::with_shell_output(&filled, |line| {
        format!("(Run `{line}` and use its output.)")
    });
    let references = pa_skills::template::file_references(&with_shell);
    let mut contents: Vec<(String, String)> = Vec::new();
    for path in references {
        if let Some(text) = read_command_file(&path, workspace_root, skill, file_max_bytes) {
            contents.push((path, text));
        }
    }
    pa_skills::template::with_files(&with_shell, &contents)
}

/// Read one file a command names: the workspace root
/// first (a real file under the byte cap), then the
/// skill's own folder. None when neither yields it, the
/// silent drop the original specifies.
fn read_command_file(
    path: &str,
    workspace_root: &Path,
    skill: &Skill,
    file_max_bytes: u64,
) -> Option<String> {
    let in_workspace = workspace_root.join(path);
    if in_workspace.is_file() {
        let len = std::fs::metadata(&in_workspace).ok()?.len();
        if len > file_max_bytes {
            return None;
        }
        return std::fs::read_to_string(&in_workspace).ok();
    }
    if let Some(folder) = &skill.skill_folder {
        let in_skill = folder.join(path);
        if in_skill.is_file() {
            return std::fs::read_to_string(&in_skill).ok();
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use pa_skills::Source;
    use std::collections::BTreeMap;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU32, Ordering};

    static COUNTER: AtomicU32 = AtomicU32::new(0);

    fn temp_dir(tag: &str) -> PathBuf {
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir =
            std::env::temp_dir().join(format!("pa-skill-command-{}-{tag}-{n}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn command_skill(body: &str) -> Skill {
        Skill {
            name: "args-demo".to_owned(),
            description: "demo".to_owned(),
            when: String::new(),
            apps: Vec::new(),
            tools: Vec::new(),
            keywords: Vec::new(),
            category: "general".to_owned(),
            fields: BTreeMap::new(),
            model_invocable: true,
            user_invocable: true,
            enabled: true,
            source: Source::User,
            folder: "args-demo".to_owned(),
            body: body.to_owned(),
            body_bytes: body.len() as u64,
            hash: String::new(),
            raw: body.to_owned(),
            support: BTreeMap::new(),
            linked_files: Vec::new(),
            directory: None,
            skill_folder: None,
        }
    }

    #[test]
    fn slash_invocation_splits_name_and_argument() {
        assert_eq!(
            slash_invocation("/args-demo build \"release build\" now"),
            Some((
                "args-demo".to_owned(),
                "build \"release build\" now".to_owned()
            ))
        );
        assert_eq!(
            slash_invocation("/ARGS-DEMO"),
            Some(("args-demo".to_owned(), String::new()))
        );
        assert_eq!(slash_invocation("plain words"), None);
        assert_eq!(slash_invocation("/"), None);
        assert_eq!(
            slash_invocation("  /demo x"),
            Some(("demo".to_owned(), "x".to_owned()))
        );
    }

    #[test]
    fn expansion_fills_arguments_defers_shell_and_inlines_files() {
        let ws = temp_dir("ws");
        std::fs::write(ws.join("notes.txt"), "NOTE BODY").unwrap();
        std::fs::write(ws.join("appendix.txt"), "APPENDIX BODY").unwrap();
        let skill = command_skill(
            "Do $1 then $2 with $ARGUMENTS. Run !`echo MARKER42` and read @notes.txt and @{notes.txt} and @appendix.txt and @missing.txt. Mail me@example.com.",
        );
        let out = expand_command(&skill, "build \"release build\" now", &ws, true, 4_194_304);
        assert!(out.contains("Do build then release build"), "{out}");
        // The shell slot is deferred, never run.
        assert!(
            out.contains("(Run `echo MARKER42` and use its output.)"),
            "{out}"
        );
        assert!(!out.contains("!`echo"), "{out}");
        // Gemini form inlined in place. A path named in
        // both forms is inlined once and not appended (the
        // original's distinct-plus-rest rule); a Claude-only
        // path is appended as a Contents block.
        assert!(out.contains("\n```\nNOTE BODY\n```\n"), "{out}");
        assert!(!out.contains("Contents of notes.txt:"), "{out}");
        assert!(
            out.contains("Contents of appendix.txt:\n```\nAPPENDIX BODY\n```"),
            "{out}"
        );
        // Missing file stays literal; the email is untouched.
        assert!(out.contains("@missing.txt"), "{out}");
        assert!(out.contains("me@example.com"), "{out}");
        std::fs::remove_dir_all(&ws).unwrap();
    }
}
