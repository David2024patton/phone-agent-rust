//! The dash transform: rule one of the output rules.
//!
//! The replacement rules, deterministic by design:
//!
//! - A dash unit is a run of em dash characters
//!   (U+2014, any run length counts as one unit) or
//!   exactly two hyphens. Three or more hyphens in a
//!   row are markdown structure (a rule line) and pass
//!   through untouched, as do single hyphens, so
//!   hyphenated words, ranges, flags in prose like
//!   `-5`, and minus signs (U+2212, never matched) all
//!   survive.
//! - A dash unit between clauses becomes ", " (comma
//!   plus one space), whether it was spaced or not:
//!   the spaces around it are consumed and the
//!   replacement supplies its own, so no double space
//!   and no space before the comma survives. When the
//!   text before it already ends in terminal or clause
//!   punctuation (`.`, `!`, `?`, `,`, `;`, `:`), only a
//!   single space is supplied instead. A colon is never
//!   invented: whether a colon reads better than a
//!   comma is not mechanically decidable, so the rule
//!   always picks the comma and this choice is the
//!   documented contract.
//! - A dash unit that ends a paragraph or the text
//!   becomes "." when the text before it does not
//!   already end in terminal punctuation (`.`, `!`,
//!   `?`, `:`, `;`); the paragraph's newlines are kept.
//! - A dash unit at the very start of the text or of a
//!   line, with no prose before it on that line, is
//!   dropped along with the spaces after it.
//! - In the clause case a soft line break right after
//!   the dash is consumed with the other spaces, so
//!   the two sides join on one line.
//!
//! File paths are protected inside prose: a
//! whitespace-delimited token whose core (trimmed of
//! surrounding quotes and brackets) starts with `/`,
//! `~/`, `./`, or `../`, or contains a `/` with a word
//! character on both sides of it, is copied verbatim.
//! The rule is deliberately conservative: a token like
//! `and/or` is left alone rather than risk rewriting
//! something that was not prose punctuation.

use crate::protect::{split_spans, Span};
use crate::rules::OutputRules;

/// The em dash character, rule one's target.
const EM_DASH: char = '\u{2014}';

/// Filter one completed assistant text through the
/// output rules. When the master switch or the dash
/// rule switch is off, the input comes back unchanged,
/// byte for byte.
pub fn filter_assistant_text(text: &str, rules: &OutputRules) -> String {
    filter_assistant_text_with_log(text, rules, &|_| {})
}

/// [`filter_assistant_text`] with a diagnostics sink:
/// `log` receives one plain line when a pass rewrote
/// at least one dash, saying how many. This mirrors
/// the `log: &dyn Fn(&str)` diagnostics shape
/// core/03-downloader uses.
pub fn filter_assistant_text_with_log(
    text: &str,
    rules: &OutputRules,
    log: &dyn Fn(&str),
) -> String {
    if !rules.no_em_dash_active() {
        return text.to_owned();
    }
    let spans = split_spans(text);
    // suffix_content[i] is true when any span from i on
    // holds a non-whitespace character; the prose
    // filter needs it to tell a dash at the end of the
    // whole text from a dash right before a protected
    // span.
    let mut suffix_content = vec![false; spans.len() + 1];
    for (idx, span) in spans.iter().enumerate().rev() {
        suffix_content[idx] =
            suffix_content[idx + 1] || span.text().chars().any(|c| !c.is_whitespace());
    }
    let mut out = String::with_capacity(text.len());
    let mut replacements = 0usize;
    for (idx, span) in spans.iter().enumerate() {
        match span {
            Span::Protected(s) => out.push_str(s),
            Span::Prose(s) => filter_prose(s, suffix_content[idx + 1], &mut out, &mut replacements),
        }
    }
    if replacements > 0 {
        log(&format!(
            "output rules: rewrote {replacements} dash unit(s) in assistant prose"
        ));
    }
    out
}

/// Run the dash transform over one prose span,
/// appending to `out`. `more_content_follows` is true
/// when later spans hold non-whitespace content, so a
/// dash at this span's end is a clause dash, not the
/// end of the text.
fn filter_prose(
    segment: &str,
    more_content_follows: bool,
    out: &mut String,
    replacements: &mut usize,
) {
    let chars: Vec<char> = segment.chars().collect();
    let n = chars.len();
    let mut i = 0usize;
    while i < n {
        if is_token_start(&chars, i) {
            let end = token_end(&chars, i);
            if is_path_like(&chars[i..end]) {
                out.extend(&chars[i..end]);
                i = end;
                continue;
            }
        }
        if chars[i] == EM_DASH {
            let run = count_run(&chars, i, EM_DASH);
            i = replace_dash_unit(&chars, i + run, more_content_follows, out, replacements);
            continue;
        }
        if chars[i] == '-' {
            let run = count_run(&chars, i, '-');
            if run == 2 {
                i = replace_dash_unit(&chars, i + run, more_content_follows, out, replacements);
                continue;
            }
            // A single hyphen is word punctuation; a
            // run of three or more is markdown
            // structure. Both pass through untouched.
            out.extend(&chars[i..i + run]);
            i += run;
            continue;
        }
        out.push(chars[i]);
        i += 1;
    }
}

/// Replace one dash unit whose unit ends at char index
/// `unit_end` in `chars`, writing the replacement into
/// `out`. Returns the char index to resume from (past
/// the whitespace that followed the unit).
fn replace_dash_unit(
    chars: &[char],
    unit_end: usize,
    more_content_follows: bool,
    out: &mut String,
    replacements: &mut usize,
) -> usize {
    let n = chars.len();
    let mut run_end = unit_end;
    let mut newlines = 0usize;
    while run_end < n && chars[run_end].is_whitespace() {
        if chars[run_end] == '\n' {
            newlines += 1;
        }
        run_end += 1;
    }
    let paragraph_break = newlines >= 2;
    let terminal = paragraph_break || (run_end == n && !more_content_follows);
    *replacements += 1;
    match last_meaningful(out) {
        // No prose before the dash on this line: drop
        // the dash, keep the line's newlines.
        None | Some('\n') => {
            trim_out_spaces(out);
            push_newlines(out, &chars[unit_end..run_end]);
        }
        _ if terminal => {
            trim_out_spaces(out);
            match out.chars().last() {
                Some('.') | Some('!') | Some('?') | Some(':') | Some(';') => {}
                _ => out.push('.'),
            }
            push_newlines(out, &chars[unit_end..run_end]);
        }
        // Between clauses: a comma, or a bare space
        // when the text before already carries clause
        // or terminal punctuation.
        _ => {
            trim_out_spaces(out);
            match out.chars().last() {
                Some('.') | Some('!') | Some('?') | Some(',') | Some(';') | Some(':') => {
                    out.push(' ')
                }
                _ => out.push_str(", "),
            }
        }
    }
    run_end
}

/// The last character of `out` that is not a space or
/// a tab, or None when there is none.
fn last_meaningful(out: &str) -> Option<char> {
    out.chars().rev().find(|c| *c != ' ' && *c != '\t')
}

/// Drop trailing spaces and tabs from `out`.
fn trim_out_spaces(out: &mut String) {
    while matches!(out.chars().last(), Some(' ') | Some('\t')) {
        out.pop();
    }
}

/// Append one newline per newline in `ws`, dropping
/// its spaces, tabs, and carriage returns, so a
/// paragraph break survives a terminal replacement
/// without leaving stray spaces behind.
fn push_newlines(out: &mut String, ws: &[char]) {
    for c in ws {
        if *c == '\n' {
            out.push('\n');
        }
    }
}

/// The length of the run of `c` starting at `i`.
fn count_run(chars: &[char], i: usize, c: char) -> usize {
    let mut run = 0usize;
    while i + run < chars.len() && chars[i + run] == c {
        run += 1;
    }
    run
}

/// True when char index `i` starts a
/// whitespace-delimited token: the character is not
/// whitespace, and the one before it is whitespace, an
/// opening bracket or quote, an em dash, or nothing.
fn is_token_start(chars: &[char], i: usize) -> bool {
    if chars[i].is_whitespace() {
        return false;
    }
    if i == 0 {
        return true;
    }
    let prev = chars[i - 1];
    prev.is_whitespace() || matches!(prev, '(' | '[' | '{' | '"' | '\'' | '\u{2014}')
}

/// The char index just past the token starting at `i`.
fn token_end(chars: &[char], i: usize) -> usize {
    let mut j = i;
    while j < chars.len() && !chars[j].is_whitespace() {
        j += 1;
    }
    j
}

/// True when a token looks like a file path and must
/// be left alone. The token's core, trimmed of
/// surrounding quotes, brackets, and sentence
/// punctuation, is a path when it starts with `/`,
/// `~/`, `./`, or `../`, or when it holds a `/` with a
/// word character on both sides.
fn is_path_like(token: &[char]) -> bool {
    let lead = token
        .iter()
        .take_while(|c| matches!(c, '(' | '[' | '{' | '"' | '\''))
        .count();
    let trail = token
        .iter()
        .rev()
        .take_while(|c| {
            matches!(
                c,
                ')' | ']' | '}' | '.' | ',' | ';' | ':' | '!' | '?' | '"' | '\''
            )
        })
        .count();
    if lead + trail >= token.len() {
        return false;
    }
    let core = &token[lead..token.len() - trail];
    if core[0] == '/' {
        return true;
    }
    if core.len() >= 2 && core[0] == '~' && core[1] == '/' {
        return true;
    }
    if core.len() >= 2 && core[0] == '.' && core[1] == '/' {
        return true;
    }
    if core.len() >= 3 && core[0] == '.' && core[1] == '.' && core[2] == '/' {
        return true;
    }
    core.windows(3).any(|w| {
        w[1] == '/'
            && (w[0].is_alphanumeric() || matches!(w[0], '_' | '-' | '.'))
            && (w[2].is_alphanumeric() || matches!(w[2], '_' | '-' | '.' | '~'))
    })
}
