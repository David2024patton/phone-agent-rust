//! Variable expansion and host notes for skills written
//! for other harnesses, ported from the original's
//! SkillVariables and SkillHostNotes.
//!
//! Skills written for Claude Code name their own folder
//! with ${CLAUDE_SKILL_DIR}, their plugin with
//! ${CLAUDE_PLUGIN_ROOT}, and the open project with
//! ${CLAUDE_PROJECT_DIR}. Expanding them to real paths
//! when a skill is loaded lets the original SKILL.md run
//! unedited from where it is installed. A variable with no
//! known value stays as written, so the model sees what
//! the skill asked for instead of an empty path.

/// The three variable names, the whole set that expands.
const NAMES: [&str; 3] = [
    "CLAUDE_SKILL_DIR",
    "CLAUDE_PLUGIN_ROOT",
    "CLAUDE_PROJECT_DIR",
];

/// Expand the three variables in `text`, in both spellings,
/// $NAME and ${NAME}. The bare form does not match when
/// followed by a letter, digit, or underscore, so it never
/// swallows a longer name such as $CLAUDE_SKILL_DIRECTORY.
/// A name whose value is unknown stays exactly as written.
/// Text with no "$" comes back untouched.
pub fn expand(
    text: &str,
    skill_dir: Option<&str>,
    plugin_root: Option<&str>,
    project_dir: Option<&str>,
) -> String {
    if !text.contains('$') {
        return text.to_owned();
    }
    let bytes = text.as_bytes();
    let mut out = String::with_capacity(text.len());
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] != b'$' {
            // Copy one whole char; i is always on a boundary
            // because matches below are pure ASCII.
            let ch_len = text[i..].chars().next().map(|c| c.len_utf8()).unwrap_or(1);
            out.push_str(&text[i..i + ch_len]);
            i += ch_len;
            continue;
        }
        let rest = &text[i + 1..];
        let mut matched: Option<(&str, usize)> = None;
        if let Some(braced) = rest.strip_prefix('{') {
            for name in NAMES {
                if let Some(after) = braced.strip_prefix(name) {
                    if after.starts_with('}') {
                        matched = Some((name, 1 + 1 + name.len() + 1));
                        break;
                    }
                }
            }
        } else {
            for name in NAMES {
                if let Some(after) = rest.strip_prefix(name) {
                    let next_ok = after
                        .chars()
                        .next()
                        .is_none_or(|c| !(c.is_ascii_alphanumeric() || c == '_'));
                    if next_ok {
                        matched = Some((name, 1 + name.len()));
                        break;
                    }
                }
            }
        }
        match matched {
            Some((name, width)) => {
                let value = match name {
                    "CLAUDE_SKILL_DIR" => skill_dir,
                    "CLAUDE_PLUGIN_ROOT" => plugin_root,
                    _ => project_dir,
                };
                match value {
                    Some(value) => out.push_str(value),
                    None => out.push_str(&text[i..i + width]),
                }
                i += width;
            }
            None => {
                out.push('$');
                i += 1;
            }
        }
    }
    out
}

/// The host note for a body written for another agent host.
/// The detection is the original's (subagent_type, or the
/// words Agent tool or Task tool, case-insensitive); the
/// note's words are adapted to this app, which has no
/// separate subagent tool: the work a third-party skill
/// hands to a subagent is work the model does itself here.
pub fn host_note_for_body(body: &str) -> &'static str {
    if mentions_delegation(body) {
        "Note: where this skill says the Agent tool or Task tool, do that work yourself in this run: this app has no separate subagent tool, so a brief written for a subagent is a brief for you, worked step by step with the tools this run already has.\n\n"
    } else {
        ""
    }
}

/// The original's detection: `subagent_type` anywhere, or
/// the phrases "Agent tool" / "Task tool" at word
/// boundaries, all case-insensitive.
fn mentions_delegation(body: &str) -> bool {
    let lower = body.to_lowercase();
    if lower.contains("subagent_type") {
        return true;
    }
    for phrase in ["agent tool", "task tool"] {
        let mut start = 0usize;
        while let Some(pos) = lower[start..].find(phrase) {
            let at = start + pos;
            let before_ok = at == 0 || {
                let c = lower.as_bytes()[at - 1] as char;
                !(c.is_ascii_alphanumeric() || c == '_')
            };
            let after = at + phrase.len();
            let after_ok = after >= lower.len() || {
                let c = lower.as_bytes()[after] as char;
                !(c.is_ascii_alphanumeric() || c == '_')
            };
            if before_ok && after_ok {
                return true;
            }
            start = at + 1;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_spellings_expand_and_unknowns_stay() {
        let text = "dir is $CLAUDE_SKILL_DIR and ${CLAUDE_SKILL_DIR}; project $CLAUDE_PROJECT_DIR; plugin $CLAUDE_PLUGIN_ROOT stays";
        let out = expand(text, Some("/skills/demo"), None, Some("/ws"));
        assert_eq!(
            out,
            "dir is /skills/demo and /skills/demo; project /ws; plugin $CLAUDE_PLUGIN_ROOT stays"
        );
    }

    #[test]
    fn the_bare_form_never_swallows_a_longer_name() {
        let out = expand(
            "$CLAUDE_SKILL_DIRECTORY and $CLAUDE_SKILL_DIR2",
            Some("/x"),
            None,
            None,
        );
        assert_eq!(out, "$CLAUDE_SKILL_DIRECTORY and $CLAUDE_SKILL_DIR2");
    }

    #[test]
    fn no_dollar_no_change_and_braced_unknown_stays() {
        assert_eq!(expand("plain text", Some("/x"), None, None), "plain text");
        assert_eq!(
            expand("${CLAUDE_PLUGIN_ROOT}", Some("/x"), None, None),
            "${CLAUDE_PLUGIN_ROOT}"
        );
        assert_eq!(
            expand("cost is $5 today", None, None, None),
            "cost is $5 today"
        );
    }

    #[test]
    fn host_note_detection() {
        assert_ne!(host_note_for_body("use subagent_type here"), "");
        assert_ne!(host_note_for_body("call the Agent tool now"), "");
        assert_ne!(host_note_for_body("the TASK TOOL does it"), "");
        assert_eq!(host_note_for_body("an agent toolkit is different"), "");
        assert_eq!(host_note_for_body("nothing relevant"), "");
    }
}
