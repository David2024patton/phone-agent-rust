//! The honesty rule for text-form tool calls. A model
//! sometimes ends a run by announcing tool calls as
//! plain text in its final reply (a "Tool call: Name"
//! heading with a JSON block under it) instead of
//! issuing real structured calls. Nothing executes
//! those: the tools never ran. This module only detects
//! that shape and names the tools the run did not offer;
//! the session rides a plain line about it on the
//! finished action instead of closing as a clean
//! success. It never tries to run a text-form call.

use std::collections::HashSet;

/// The leading characters stripped from a line before
/// the heading check: markdown heading, quote, emphasis,
/// list, and code marks, plus blanks.
const LEADING_MARKS: &[char] = &['#', '>', '*', '-', '`', ' ', '\t'];

/// The heading words a text-form announcement starts
/// with, matched case-insensitively.
const HEADING: &str = "tool call";

/// The tool names a reply announces in text form (the
/// "Tool call: Name" heading shape) that are not in
/// `offered`, deduplicated, in first-seen order. The
/// offered comparison is exact-case: a name the run did
/// not offer in exactly that spelling counts as
/// unoffered. Lines that merely mention tools in prose
/// do not match; only the heading form counts.
pub fn text_announced_unoffered(text: &str, offered: &HashSet<String>) -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    for line in text.lines() {
        if let Some(name) = announced_name(line) {
            if !offered.contains(&name) && !found.contains(&name) {
                found.push(name);
            }
        }
    }
    found
}

/// The plain line that rides a finished action when the
/// final reply announced tool calls as text for tools
/// the run did not offer.
pub fn unoffered_line(names: &[String]) -> String {
    format!(
        "The model asked for tools this app does not have ({}), written as text in its reply instead of real tool calls, so that work did not run.",
        names.join(", ")
    )
}

/// The tool name one line announces in text form, or
/// `None` when the line is not a "Tool call:" heading.
fn announced_name(line: &str) -> Option<String> {
    let mut rest = line.trim();
    while let Some(stripped) = rest.strip_prefix(|c| LEADING_MARKS.contains(&c)) {
        rest = stripped;
    }
    let heading = rest.get(..HEADING.len())?;
    if !heading.eq_ignore_ascii_case(HEADING) {
        return None;
    }
    let after = &rest[HEADING.len()..];
    // The colon must follow the heading words directly,
    // or after optional spaces. Anything else (a plural
    // "Tool calls:", a sentence using the words) is not
    // the heading form.
    let after = match after.strip_prefix(':') {
        Some(tail) => tail,
        None => {
            let spaced = after.trim_start_matches([' ', '\t']);
            if spaced.len() == after.len() {
                return None;
            }
            spaced.strip_prefix(':')?
        }
    };
    let after = after.trim_start_matches([' ', '\t', '`', '*']);
    let name: String = after
        .chars()
        .take_while(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
        .collect();
    if name.chars().next().is_some_and(|c| c.is_ascii_alphabetic()) {
        Some(name)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn offered_set(names: &[&str]) -> HashSet<String> {
        names.iter().map(|n| n.to_string()).collect()
    }

    #[test]
    fn david_case_grep_announced_but_not_offered() {
        // The shape seen on David's phone: the final reply
        // announced a call as text and the run still
        // closed as a clean success.
        let text = "Tool call: Grep\n{\"pattern\": \"x\"}\n\nLet me run this.";
        let got = text_announced_unoffered(
            text,
            &offered_set(&["Bash", "Glob", "Read", "Write", "Edit"]),
        );
        assert_eq!(got, vec!["Grep".to_string()]);
    }

    #[test]
    fn markdown_heading_forms_are_detected() {
        let offered = offered_set(&["Bash", "Glob"]);
        assert_eq!(
            text_announced_unoffered("## Tool call: **Grep**", &offered),
            vec!["Grep".to_string()]
        );
        assert_eq!(
            text_announced_unoffered("> Tool call: `Grep`", &offered),
            vec!["Grep".to_string()]
        );
        // The offered comparison is exact-case, so a
        // differently spelled name is unoffered even when
        // a similar one is offered.
        assert_eq!(
            text_announced_unoffered("- tool call: grep_tool", &offered_set(&["Grep"])),
            vec!["grep_tool".to_string()]
        );
    }

    #[test]
    fn announced_offered_tool_returns_empty() {
        let text = "Tool call: Bash\n{\"command\": \"ls\"}";
        assert!(text_announced_unoffered(text, &offered_set(&["Bash", "Glob"])).is_empty());
    }

    #[test]
    fn prose_mentions_do_not_match() {
        let offered = offered_set(&["Glob"]);
        assert!(
            text_announced_unoffered("I would use the Bash tool for this.", &offered).is_empty()
        );
        // "Tool call:" mid-sentence, after other words, is
        // prose, not the heading form.
        assert!(
            text_announced_unoffered("Then I wrote Tool call: Grep in the reply.", &offered)
                .is_empty()
        );
        // A plural or colon-free use of the words is not
        // the heading form either.
        assert!(text_announced_unoffered("Tool calls: Grep", &offered).is_empty());
        assert!(text_announced_unoffered("Tool call Grep next", &offered).is_empty());
    }

    #[test]
    fn multiple_unoffered_names_dedupe_in_order() {
        let text = "Tool call: Grep\n{}\nTool call: WebFetch\n{}\nTool call: Grep\n{}";
        let got = text_announced_unoffered(text, &offered_set(&["Bash"]));
        assert_eq!(got, vec!["Grep".to_string(), "WebFetch".to_string()]);
    }

    #[test]
    fn empty_text_returns_empty() {
        assert!(text_announced_unoffered("", &offered_set(&[])).is_empty());
    }

    #[test]
    fn unoffered_line_wording_is_exact() {
        assert_eq!(
            unoffered_line(&["Grep".to_string()]),
            "The model asked for tools this app does not have (Grep), written as text in its reply instead of real tool calls, so that work did not run."
        );
        assert_eq!(
            unoffered_line(&["Grep".to_string(), "WebFetch".to_string()]),
            "The model asked for tools this app does not have (Grep, WebFetch), written as text in its reply instead of real tool calls, so that work did not run."
        );
    }
}
