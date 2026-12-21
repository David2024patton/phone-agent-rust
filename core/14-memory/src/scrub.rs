//! The forget scrub: dropping every line that carries a
//! forgotten memory out of text the run state still holds.
//!
//! A line is dropped when it contains the memory text, the
//! memory text's first line (a recall bullet quotes the whole
//! text on one line; a multiline memory can only be matched
//! by its first line inside other text), or the recall marker
//! `(#<id>)`. Matching is a plain contains check: the scrub
//! errs toward dropping a line, never toward keeping one
//! that carries the forgotten text.

use serde_json::Value;

/// The match targets for one forgotten memory: its full text,
/// its first line, and its recall marker. Empty targets are
/// dropped so an empty string can never match every line.
pub fn scrub_targets(text: &str, id: u64) -> Vec<String> {
    let mut targets = vec![format!("(#{id})")];
    if !text.is_empty() {
        targets.push(text.to_owned());
        if let Some(first) = text.lines().next() {
            if !first.is_empty() && first != text {
                targets.push(first.to_owned());
            }
        }
    }
    targets
}

/// Drop every line of `text` that contains any target.
/// Returns the rejoined text and whether anything changed.
pub fn scrub_lines(text: &str, targets: &[String]) -> (String, bool) {
    let mut kept = Vec::new();
    let mut changed = false;
    for line in text.lines() {
        if targets
            .iter()
            .any(|t| !t.is_empty() && line.contains(t.as_str()))
        {
            changed = true;
        } else {
            kept.push(line);
        }
    }
    (kept.join("\n"), changed)
}

/// True when `text` contains the memory text or its first
/// line. Used for todo items, which are dropped whole rather
/// than line-scrubbed.
pub fn text_carries(text: &str, targets: &[String]) -> bool {
    // The marker target never applies to a todo item; the
    // caller passes only the text targets for this check.
    targets
        .iter()
        .any(|t| !t.is_empty() && text.contains(t.as_str()))
}

/// Walk every string in a JSON value and line-scrub each one.
/// Returns whether any string changed.
pub fn scrub_json_value(value: &mut Value, targets: &[String]) -> bool {
    match value {
        Value::String(s) => {
            let (next, changed) = scrub_lines(s, targets);
            if changed {
                *s = next;
            }
            changed
        }
        Value::Array(items) => {
            let mut changed = false;
            for item in items {
                if scrub_json_value(item, targets) {
                    changed = true;
                }
            }
            changed
        }
        Value::Object(map) => {
            let mut changed = false;
            for (_, v) in map.iter_mut() {
                if scrub_json_value(v, targets) {
                    changed = true;
                }
            }
            changed
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn drops_only_the_carrying_lines() {
        let targets = scrub_targets("black coffee, no sugar", 4);
        let text = "first line stays\n- (#4) black coffee, no sugar\nlast line stays";
        let (out, changed) = scrub_lines(text, &targets);
        assert!(changed);
        assert_eq!(out, "first line stays\nlast line stays");
    }

    #[test]
    fn marker_alone_drops_a_line() {
        // A recall bullet whose text was edited still carries
        // the marker, and the marker alone is enough.
        let targets = scrub_targets("the original wording", 9);
        let (out, changed) = scrub_lines("keep\n- (#9) edited wording\nalso keep", &targets);
        assert!(changed);
        assert_eq!(out, "keep\nalso keep");
    }

    #[test]
    fn multiline_memory_matches_by_first_line() {
        let targets = scrub_targets("first part\nsecond part", 2);
        let (out, changed) = scrub_lines("he said: first part, loudly\nunrelated", &targets);
        assert!(changed);
        assert_eq!(out, "unrelated");
    }

    #[test]
    fn clean_text_is_unchanged() {
        let targets = scrub_targets("nothing alike", 1);
        let (out, changed) = scrub_lines("alpha\nbeta", &targets);
        assert!(!changed);
        assert_eq!(out, "alpha\nbeta");
    }

    #[test]
    fn json_walk_scrubs_nested_strings() {
        let targets = scrub_targets("black coffee, no sugar", 4);
        let mut value = json!({
            "summary": "likes tea\n- (#4) black coffee, no sugar\ndone",
            "steps": ["buy beans", "note: black coffee, no sugar", 3, true],
            "other": {"deep": "untouched"}
        });
        assert!(scrub_json_value(&mut value, &targets));
        assert_eq!(value["summary"], json!("likes tea\ndone"));
        assert_eq!(value["steps"][1], json!(""));
        assert_eq!(value["other"]["deep"], json!("untouched"));
        let rendered = value.to_string();
        assert!(!rendered.contains("black coffee"));
        assert!(!rendered.contains("(#4)"));
    }

    #[test]
    fn json_walk_reports_no_change_on_clean_payload() {
        let targets = scrub_targets("absent text", 5);
        let mut value = json!({"a": ["x", {"b": "y"}]});
        assert!(!scrub_json_value(&mut value, &targets));
    }
}
