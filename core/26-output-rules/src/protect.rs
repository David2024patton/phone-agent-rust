//! Splitting assistant text into prose spans and
//! protected spans: the parts of the text the output
//! rules must never rewrite.
//!
//! Protected here: fenced code blocks (backtick and
//! tilde fences), inline code spans (backtick runs),
//! markdown link targets (the `(url)` part after a
//! `]`), and bare http and https URLs. File paths are
//! protected one level down, inside the prose filter,
//! because a path is a single whitespace-delimited
//! token rather than a delimited construct.

/// One span of assistant text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Span<'a> {
    /// Ordinary prose: the output rules may rewrite it.
    Prose(&'a str),
    /// A protected construct: copied through byte for
    /// byte, never rewritten.
    Protected(&'a str),
}

impl<'a> Span<'a> {
    /// The span's text, whichever kind it is.
    pub fn text(&self) -> &'a str {
        match self {
            Span::Prose(s) | Span::Protected(s) => s,
        }
    }
}

/// Split `text` into alternating prose and protected
/// spans. Joining the spans in order reproduces `text`
/// exactly.
pub fn split_spans(text: &str) -> Vec<Span<'_>> {
    let chars: Vec<(usize, char)> = text.char_indices().collect();
    let n = chars.len();
    let byte_at = |idx: usize| -> usize {
        if idx < n {
            chars[idx].0
        } else {
            text.len()
        }
    };
    let mut spans: Vec<Span> = Vec::new();
    let mut prose_start = 0usize;
    let mut i = 0usize;
    while i < n {
        // A fenced code block can only open at a line
        // start.
        if is_line_start(&chars, i) {
            if let Some(end) = fence_end(&chars, i) {
                push_span(&mut spans, text, prose_start, i, byte_at, false);
                push_span(&mut spans, text, i, end, byte_at, true);
                i = end;
                prose_start = end;
                continue;
            }
        }
        match chars[i].1 {
            '`' => {
                if let Some(end) = inline_code_end(&chars, i) {
                    push_span(&mut spans, text, prose_start, i, byte_at, false);
                    push_span(&mut spans, text, i, end, byte_at, true);
                    i = end;
                    prose_start = end;
                    continue;
                }
                i += 1;
            }
            ']' => {
                // A link target opens at the '(' right
                // after a ']'. The ']' itself stays
                // prose; the protected span starts at
                // the '('.
                if i + 1 < n && chars[i + 1].1 == '(' {
                    if let Some(end) = link_target_end(&chars, i + 1) {
                        push_span(&mut spans, text, prose_start, i + 1, byte_at, false);
                        push_span(&mut spans, text, i + 1, end, byte_at, true);
                        i = end;
                        prose_start = end;
                        continue;
                    }
                }
                i += 1;
            }
            'h' => {
                if let Some(end) = url_end(text, &chars, i) {
                    push_span(&mut spans, text, prose_start, i, byte_at, false);
                    push_span(&mut spans, text, i, end, byte_at, true);
                    i = end;
                    prose_start = end;
                    continue;
                }
                i += 1;
            }
            _ => {
                i += 1;
            }
        }
    }
    push_span(&mut spans, text, prose_start, n, byte_at, false);
    spans
}

/// Append the span covering char range `[start, end)`
/// when it is non-empty.
fn push_span<'a>(
    spans: &mut Vec<Span<'a>>,
    text: &'a str,
    start: usize,
    end: usize,
    byte_at: impl Fn(usize) -> usize,
    protected: bool,
) {
    if start >= end {
        return;
    }
    let slice = &text[byte_at(start)..byte_at(end)];
    spans.push(if protected {
        Span::Protected(slice)
    } else {
        Span::Prose(slice)
    });
}

/// True when char index `i` begins a line.
fn is_line_start(chars: &[(usize, char)], i: usize) -> bool {
    i == 0 || chars[i - 1].1 == '\n'
}

/// If a fenced code block opens at char index `start`
/// (a line start), return the char index just past the
/// closing fence line, or the end of the text when the
/// fence never closes. Returns None when no fence opens
/// here.
fn fence_end(chars: &[(usize, char)], start: usize) -> Option<usize> {
    let n = chars.len();
    let mut j = start;
    let mut spaces = 0;
    while j < n && chars[j].1 == ' ' && spaces < 3 {
        j += 1;
        spaces += 1;
    }
    if j >= n {
        return None;
    }
    let fence_char = chars[j].1;
    if fence_char != '`' && fence_char != '~' {
        return None;
    }
    let mut run = 0usize;
    while j < n && chars[j].1 == fence_char {
        j += 1;
        run += 1;
    }
    if run < 3 {
        return None;
    }
    // The rest of the opening line is the info string;
    // the block runs line by line from the next line.
    let mut line = skip_line(chars, j);
    while line < n {
        if is_closing_fence(chars, line, fence_char, run) {
            return Some(skip_line(chars, line));
        }
        line = skip_line(chars, line);
    }
    Some(n)
}

/// True when the line starting at char index `line`
/// closes a fence: up to three leading spaces, a run of
/// `fence_char` at least `min_run` long, and nothing
/// after the run but spaces and tabs.
fn is_closing_fence(
    chars: &[(usize, char)],
    line: usize,
    fence_char: char,
    min_run: usize,
) -> bool {
    let n = chars.len();
    let mut j = line;
    let mut spaces = 0;
    while j < n && chars[j].1 == ' ' && spaces < 3 {
        j += 1;
        spaces += 1;
    }
    let mut run = 0usize;
    while j < n && chars[j].1 == fence_char {
        j += 1;
        run += 1;
    }
    if run < min_run {
        return false;
    }
    while j < n && chars[j].1 != '\n' {
        if chars[j].1 != ' ' && chars[j].1 != '\t' {
            return false;
        }
        j += 1;
    }
    true
}

/// The char index just past the end of the line that
/// contains char index `i` (past its newline), or the
/// end of the text.
fn skip_line(chars: &[(usize, char)], mut i: usize) -> usize {
    let n = chars.len();
    while i < n && chars[i].1 != '\n' {
        i += 1;
    }
    if i < n {
        i + 1
    } else {
        i
    }
}

/// If an inline code span opens at char index `start`
/// (a run of backticks), return the char index just
/// past the closing run of exactly the same length.
/// An unmatched run is literal text, so None.
fn inline_code_end(chars: &[(usize, char)], start: usize) -> Option<usize> {
    let n = chars.len();
    let mut run = 0usize;
    while start + run < n && chars[start + run].1 == '`' {
        run += 1;
    }
    let mut j = start + run;
    while j < n {
        if chars[j].1 == '`' {
            let mut m = 0usize;
            while j + m < n && chars[j + m].1 == '`' {
                m += 1;
            }
            if m == run {
                return Some(j + m);
            }
            j += m;
        } else {
            j += 1;
        }
    }
    None
}

/// If a link target opens at char index `start` (the
/// '(' of a `](` pair), return the char index just past
/// its closing ')'. The first ')' closes it; a target
/// with an unescaped ')' inside is not valid markdown
/// anyway.
fn link_target_end(chars: &[(usize, char)], start: usize) -> Option<usize> {
    let n = chars.len();
    let mut j = start + 1;
    while j < n {
        if chars[j].1 == ')' {
            return Some(j + 1);
        }
        j += 1;
    }
    None
}

/// If a bare http or https URL starts at char index
/// `start`, return the char index just past it. The
/// URL runs until whitespace or one of the delimiters
/// `<`, `>`, `"`, `'`. A match in the middle of a word
/// (an alphanumeric or a '/' right before) is not a
/// bare URL.
fn url_end(text: &str, chars: &[(usize, char)], start: usize) -> Option<usize> {
    if start > 0 {
        let prev = chars[start - 1].1;
        if prev.is_alphanumeric() || prev == '/' {
            return None;
        }
    }
    let rest = &text[chars[start].0..];
    let scheme_len = if rest.starts_with("https://") {
        "https://".len()
    } else if rest.starts_with("http://") {
        "http://".len()
    } else {
        return None;
    };
    let mut j = start;
    let mut bytes = 0usize;
    while j < chars.len() && bytes < scheme_len {
        bytes += chars[j].1.len_utf8();
        j += 1;
    }
    // At least one character must follow the scheme.
    if j >= chars.len() {
        return None;
    }
    let mut end = j;
    while end < chars.len() {
        let c = chars[end].1;
        if c.is_whitespace() || c == '<' || c == '>' || c == '"' || c == '\'' {
            break;
        }
        end += 1;
    }
    if end == j {
        return None;
    }
    Some(end)
}
