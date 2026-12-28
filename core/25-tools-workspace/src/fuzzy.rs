//! Whitespace tolerant string replacement, ported from
//! the original's FuzzyEdit. Three levels: exact, line
//! endings (trailing space and terminators ignored), and
//! indentation (leading space ignored too). A stricter
//! level that is ambiguous is an error; tolerance never
//! covers different words.

/// How loose the match that succeeded was.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    /// Plain substring.
    Exact,
    /// Trailing space and line terminators ignored.
    LineEndings,
    /// Leading space ignored as well.
    Indentation,
}

/// The outcome of one fuzzy replace.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FuzzyResult {
    /// Replacement applied with the new text and level.
    Ok {
        /// The full new file text.
        new_text: String,
        /// How many replacements were made.
        count: usize,
        /// The level that matched.
        level: Level,
    },
    /// No level found the old string.
    NotFound(String),
    /// More than one match and replace_all was off.
    Ambiguous(usize),
}

fn split_lines(text: &str) -> Vec<String> {
    text.lines().map(|s| s.to_string()).collect()
}

fn line_starts(text: &str) -> Vec<usize> {
    let mut starts = vec![0usize];
    let bytes = text.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'\r' {
            if i + 1 < bytes.len() && bytes[i + 1] == b'\n' {
                i += 1;
            }
            starts.push(i + 1);
        } else if bytes[i] == b'\n' {
            starts.push(i + 1);
        }
        i += 1;
    }
    starts
}

fn norm(line: &str, level: Level) -> String {
    match level {
        Level::LineEndings => line.trim_end().to_string(),
        Level::Indentation => line.trim().to_string(),
        Level::Exact => line.to_string(),
    }
}

fn find_normalized(text: &str, old: &str, level: Level) -> Vec<(usize, usize)> {
    let text_lines = split_lines(text);
    let old_lines = split_lines(old);
    if old_lines.is_empty() || old_lines.len() > text_lines.len() {
        return Vec::new();
    }
    let starts = line_starts(text);
    let norm_old: Vec<String> = old_lines.iter().map(|l| norm(l, level)).collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i + old_lines.len() <= text_lines.len() {
        let mut matched = true;
        for j in 0..old_lines.len() {
            if norm(&text_lines[i + j], level) != norm_old[j] {
                matched = false;
                break;
            }
        }
        if matched {
            let start = starts[i];
            let last = i + old_lines.len() - 1;
            let mut end = starts[last] + text_lines[last].len();
            if old.ends_with('\n') || old.ends_with('\r') {
                let bytes = text.as_bytes();
                if end < bytes.len() && bytes[end] == b'\r' {
                    end += 1;
                }
                if end < bytes.len() && bytes[end] == b'\n' {
                    end += 1;
                }
            }
            out.push((start, end));
            i += old_lines.len();
        } else {
            i += 1;
        }
    }
    out
}

fn finish(
    text: &str,
    matches: &[(usize, usize)],
    new: &str,
    replace_all: bool,
    level: Level,
) -> FuzzyResult {
    if matches.len() > 1 && !replace_all {
        return FuzzyResult::Ambiguous(matches.len());
    }
    let use_count = if replace_all { matches.len() } else { 1 };
    let mut out = String::new();
    let mut cursor = 0;
    for &(start, end) in matches.iter().take(use_count) {
        out.push_str(&text[cursor..start]);
        out.push_str(new);
        cursor = end;
    }
    out.push_str(&text[cursor..]);
    FuzzyResult::Ok {
        new_text: out,
        count: use_count,
        level,
    }
}

/// Replace `old` with `new` in `text`, trying exact first,
/// then the tolerant levels. Port of FuzzyEdit.replace.
pub fn replace(text: &str, old: &str, new: &str, replace_all: bool) -> FuzzyResult {
    if old.is_empty() {
        return FuzzyResult::NotFound("old_string is empty".to_string());
    }
    let mut exact = Vec::new();
    let mut from = 0;
    while let Some(idx) = text[from..].find(old) {
        let start = from + idx;
        exact.push((start, start + old.len()));
        from = start + old.len().max(1);
    }
    if !exact.is_empty() {
        return finish(text, &exact, new, replace_all, Level::Exact);
    }
    let l1 = find_normalized(text, old, Level::LineEndings);
    if l1.is_empty() {
        let l2 = find_normalized(text, old, Level::Indentation);
        if l2.is_empty() {
            return FuzzyResult::NotFound(
                "old_string not found (exact or whitespace-tolerant). Re-read the file and retry with the current contents."
                    .to_string(),
            );
        }
        return finish(text, &l2, new, replace_all, Level::Indentation);
    }
    finish(text, &l1, new, replace_all, Level::LineEndings)
}

/// True when two lines match at `level`, used by the
/// patch applier's position search.
pub fn line_equals(a: &str, b: &str, level: Level) -> bool {
    match level {
        Level::Exact => a == b,
        other => norm(a, other) == norm(b, other),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_ambiguous_and_missing() {
        match replace("cat and cat", "cat", "dog", false) {
            FuzzyResult::Ambiguous(2) => {}
            other => panic!("{other:?}"),
        }
        match replace("cat and cat", "cat", "dog", true) {
            FuzzyResult::Ok {
                new_text,
                count,
                level,
            } => {
                assert_eq!(new_text, "dog and dog");
                assert_eq!(count, 2);
                assert_eq!(level, Level::Exact);
            }
            other => panic!("{other:?}"),
        }
        assert!(matches!(
            replace("hello", "bye", "x", false),
            FuzzyResult::NotFound(_)
        ));
    }

    #[test]
    fn trailing_space_drift_still_matches() {
        let text = "alpha  \nbeta\n";
        match replace(text, "alpha\nbeta", "gamma", false) {
            FuzzyResult::Ok {
                new_text, level, ..
            } => {
                assert_eq!(level, Level::LineEndings);
                assert!(new_text.starts_with("gamma"), "{new_text}");
            }
            other => panic!("{other:?}"),
        }
    }
}
