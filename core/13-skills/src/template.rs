//! Slash command templating for skills written for Claude
//! Code and Gemini CLI, ported from the original's
//! CommandTemplate. Arguments are filled in exactly, and
//! shell output and file contents are put in place before
//! the model reads the command, as those harnesses do.
//!
//! Claude Code: $ARGUMENTS, $1 to $9, !`command`, @path.
//! Gemini CLI: {{args}}, !{command}, @{path}.
//!
//! The matchers are hand-rolled scanners: the Claude file
//! pattern carries a negative lookbehind no Rust regex
//! engine offers, and the rest are small enough that a
//! scanner says exactly what matches. This file is pure
//! text work: it runs nothing and reads nothing. Execution
//! and file reads live with the caller, and the one
//! deliberate divergence lives there too: allowed-tools is
//! preserved data and its matcher is ported below, but it
//! never authorizes a run by itself in this app (David's
//! ruling: a skill can never create an approval).

use std::collections::BTreeMap;

/// One pattern match: the byte range of the whole match
/// and the byte range of its captured group.
struct Match {
    whole: (usize, usize),
    group: (usize, usize),
}

/// Find every match of a delimited pattern: an opener, then
/// one or more chars that are neither the closer nor a
/// newline, then the closer. Used for the two shell forms
/// and the Gemini file form, which share that one shape.
fn delimited(text: &str, opener: &str, closer: char) -> Vec<Match> {
    let bytes = text.as_bytes();
    let mut out = Vec::new();
    let mut i = 0usize;
    while i + opener.len() <= bytes.len() {
        if bytes[i..].starts_with(opener.as_bytes()) {
            let start = i + opener.len();
            let mut j = start;
            while j < bytes.len() && bytes[j] != closer as u8 && bytes[j] != b'\n' {
                j += 1;
            }
            if j > start && j < bytes.len() && bytes[j] == closer as u8 {
                out.push(Match {
                    whole: (i, j + 1),
                    group: (start, j),
                });
                i = j + 1;
                continue;
            }
        }
        i += 1;
    }
    out
}

/// Claude shell matches: !`...` with no backtick or newline
/// inside.
fn claude_shell_matches(text: &str) -> Vec<Match> {
    delimited(text, "!`", '`')
}

/// Gemini shell matches: !{...} with no } or newline inside.
fn gemini_shell_matches(text: &str) -> Vec<Match> {
    delimited(text, "!{", '}')
}

/// Gemini file matches: @{...} with no } or newline inside.
fn gemini_file_matches(text: &str) -> Vec<Match> {
    delimited(text, "@{", '}')
}

/// Claude file matches: @path where the char before the @
/// is not a word char, @, /, ., or backtick (the original's
/// negative lookbehind, which keeps email addresses and
/// @mentions from matching), and the path is an optional
/// ./ or ../ prefix, then a word char, then word chars,
/// dots, dashes, and slashes, ending in a word char or /.
fn claude_file_matches(text: &str) -> Vec<Match> {
    let bytes = text.as_bytes();
    let is_word = |b: u8| b.is_ascii_alphanumeric() || b == b'_';
    let mut out = Vec::new();
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] != b'@' {
            i += 1;
            continue;
        }
        let before_ok = i == 0 || {
            let b = bytes[i - 1];
            !(is_word(b) || b == b'@' || b == b'/' || b == b'.' || b == b'`')
        };
        if !before_ok {
            i += 1;
            continue;
        }
        let mut j = i + 1;
        // The optional .{0,2}/ prefix: "./" or "../".
        if text[j..].starts_with("../") {
            j += 3;
        } else if text[j..].starts_with("./") {
            j += 2;
        }
        let path_start = j;
        // First char must be a word char.
        if j >= bytes.len() || !is_word(bytes[j]) {
            i += 1;
            continue;
        }
        // The greedy run of path chars.
        let mut k = j;
        while k < bytes.len()
            && (is_word(bytes[k]) || bytes[k] == b'.' || bytes[k] == b'-' || bytes[k] == b'/')
        {
            k += 1;
        }
        // Backtrack so the last char is a word char or /.
        let mut end = k;
        while end > path_start && !(is_word(bytes[end - 1]) || bytes[end - 1] == b'/') {
            end -= 1;
        }
        // The pattern needs the first char plus a distinct
        // final char, so the path is at least two chars.
        // The captured group is the whole path, dot prefix
        // included, as the original's group 1 is.
        if end - path_start >= 2 {
            out.push(Match {
                whole: (i, end),
                group: (i + 1, end),
            });
            i = end;
            continue;
        }
        let _ = j;
        i += 1;
    }
    out
}

/// Positional matches: $1 to $9 where the $ is not followed
/// by a digit after the number (so $10 is not $1 then 0).
fn positional_matches(text: &str) -> Vec<Match> {
    let bytes = text.as_bytes();
    let mut out = Vec::new();
    let mut i = 0usize;
    while i + 1 < bytes.len() {
        if bytes[i] == b'$' && (b'1'..=b'9').contains(&bytes[i + 1]) {
            let after_ok = i + 2 >= bytes.len() || !bytes[i + 2].is_ascii_digit();
            if after_ok {
                out.push(Match {
                    whole: (i, i + 2),
                    group: (i + 1, i + 2),
                });
                i += 2;
                continue;
            }
        }
        i += 1;
    }
    out
}

/// Replace every match in `text` with the string `f` makes
/// from the match's captured group.
fn replace_matches(text: &str, matches: &[Match], f: impl Fn(&str) -> String) -> String {
    if matches.is_empty() {
        return text.to_owned();
    }
    let mut out = String::with_capacity(text.len());
    let mut cursor = 0usize;
    for m in matches {
        out.push_str(&text[cursor..m.whole.0]);
        out.push_str(&f(&text[m.group.0..m.group.1]));
        cursor = m.whole.1;
    }
    out.push_str(&text[cursor..]);
    out
}

/// True when the body needs filling in: it takes
/// arguments, runs commands, or reads files. A @path
/// alone does not make a command.
pub fn applies(fields: &BTreeMap<String, String>, body: &str) -> bool {
    fields.get("command").map(String::as_str) == Some("true")
        || body.contains("$ARGUMENTS")
        || body.contains("{{args}}")
        || !claude_shell_matches(body).is_empty()
        || !gemini_shell_matches(body).is_empty()
}

/// The note skill_view prepends when the model loads a
/// command-style skill itself, the original's words: nobody
/// filled its placeholders in, so it is told what they mean.
pub fn command_note(fields: &BTreeMap<String, String>, body: &str) -> &'static str {
    if applies(fields, body) {
        "This skill is a slash command. $ARGUMENTS and {{args}} stand for the input of the task at hand, and $1, $2 for its words. A !`command` or !{command} is a shell command whose output belongs in its place: run it first. @path or @{path} names a file to read.\n\n"
    } else {
        ""
    }
}

/// Split an argument string into words: single and double
/// quotes group words and are stripped. The original's
/// splitter, exactly.
pub fn words(arguments: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut word = String::new();
    let mut quote: Option<char> = None;
    for c in arguments.chars() {
        match quote {
            Some(q) if c == q => quote = None,
            Some(_) => word.push(c),
            None if c == '"' || c == '\'' => quote = Some(c),
            None if c.is_whitespace() => {
                if !word.is_empty() {
                    out.push(std::mem::take(&mut word));
                }
            }
            None => word.push(c),
        }
    }
    if !word.is_empty() {
        out.push(word);
    }
    out
}

/// The body with the arguments in place. $ARGUMENTS and
/// {{args}} take the whole trimmed argument string; $1 to
/// $9 take its words, missing words becoming empty.
/// Arguments a command has no placeholder for are added at
/// the end, as Claude Code does.
pub fn fill_arguments(body: &str, arguments: &str) -> String {
    let args = arguments.trim();
    let list = words(args);
    let placeholders = body.contains("$ARGUMENTS")
        || body.contains("{{args}}")
        || !positional_matches(body).is_empty();
    let staged = body.replace("$ARGUMENTS", args).replace("{{args}}", args);
    let matches = positional_matches(&staged);
    let filled = replace_matches(&staged, &matches, |digit| {
        let n: usize = digit.parse().unwrap_or(0);
        list.get(n.wrapping_sub(1)).cloned().unwrap_or_default()
    });
    if placeholders || args.is_empty() {
        filled
    } else {
        format!("{filled}\n\nARGUMENTS: {args}")
    }
}

/// The shell commands the text runs before it is sent:
/// Claude form first, then Gemini, each trimmed,
/// de-duplicated, in order.
pub fn shell_commands(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for m in claude_shell_matches(text)
        .iter()
        .chain(gemini_shell_matches(text).iter())
    {
        let cmd = text[m.group.0..m.group.1].trim().to_owned();
        if !out.contains(&cmd) {
            out.push(cmd);
        }
    }
    out
}

/// The text with each shell pattern replaced by the output
/// `f` gives for its trimmed command: Claude form first,
/// then Gemini over the result, the original's order.
pub fn with_shell_output(text: &str, f: impl Fn(&str) -> String) -> String {
    let claude = claude_shell_matches(text);
    let staged = replace_matches(text, &claude, |cmd| f(cmd.trim()));
    let gemini = gemini_shell_matches(&staged);
    replace_matches(&staged, &gemini, |cmd| f(cmd.trim()))
}

/// Paths the text names with @path or @{path}: Gemini form
/// first (trimmed), then Claude, filtered to non-blank, no
/// leading /, and no ".." segment, de-duplicated.
pub fn file_references(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for m in gemini_file_matches(text).iter() {
        let path = text[m.group.0..m.group.1].trim().to_owned();
        if keep_reference(&path) && !out.contains(&path) {
            out.push(path);
        }
    }
    for m in claude_file_matches(text).iter() {
        let path = text[m.group.0..m.group.1].to_owned();
        if keep_reference(&path) && !out.contains(&path) {
            out.push(path);
        }
    }
    out
}

/// The reference filter: non-blank, no leading slash, no
/// ".." path segment.
fn keep_reference(path: &str) -> bool {
    !path.is_empty() && !path.starts_with('/') && !path.split('/').any(|part| part == "..")
}

/// Put the read files in place. A Gemini @{path} with
/// contents is replaced in place by a fenced block; every
/// other read file is appended at the end as a
/// "Contents of <path>:" block. References with no
/// contents stay exactly as written. `contents` is an
/// ordered list of (path, text) pairs, in reference order.
/// With no contents the text comes back unchanged.
pub fn with_files(text: &str, contents: &[(String, String)]) -> String {
    if contents.is_empty() {
        return text.to_owned();
    }
    let lookup = |path: &str| {
        contents
            .iter()
            .find(|(p, _)| p == path)
            .map(|(_, body)| body.clone())
    };
    let gemini = gemini_file_matches(text);
    let inlined = replace_matches(text, &gemini, |path| {
        match lookup(path.trim()) {
            Some(body) => format!("\n```\n{body}\n```\n"),
            None => {
                // Rebuild the match verbatim: the closure
                // only sees the group, so the caller shape
                // is reconstructed from the group.
                format!("@{{{}}}", path)
            }
        }
    });
    let gemini_paths: Vec<String> = gemini_file_matches(text)
        .iter()
        .map(|m| text[m.group.0..m.group.1].trim().to_owned())
        .collect();
    let rest: Vec<&(String, String)> = contents
        .iter()
        .filter(|(path, _)| !gemini_paths.contains(path))
        .collect();
    if rest.is_empty() {
        return inlined;
    }
    let blocks: Vec<String> = rest
        .iter()
        .map(|(path, body)| format!("Contents of {path}:\n```\n{body}\n```"))
        .collect();
    format!("{inlined}\n\n{}", blocks.join("\n\n"))
}

/// Whether an allowed-tools field lets a command run
/// without asking, the original's matcher, ported as data
/// only: in this app the field is preserved and this
/// matcher is tested, but the answer never authorizes a
/// run by itself (David's ruling: a skill can never create
/// an approval; only the owner's own grants do).
pub fn shell_allowed(allowed_tools: Option<&str>, command: &str) -> bool {
    let field = allowed_tools.unwrap_or("");
    // Split on commas that are not inside parentheses.
    let mut rules: Vec<String> = Vec::new();
    let mut depth = 0i32;
    let mut current = String::new();
    for c in field.chars() {
        match c {
            '(' => {
                depth += 1;
                current.push(c);
            }
            ')' => {
                depth -= 1;
                current.push(c);
            }
            ',' if depth == 0 => {
                rules.push(current.trim().to_owned());
                current = String::new();
            }
            _ => current.push(c),
        }
    }
    rules.push(current.trim().to_owned());
    let command = command.trim();
    rules.iter().filter(|r| !r.is_empty()).any(|rule| {
        if rule == "Bash" || rule == "Bash(*)" || rule == "Bash(:*)" {
            return true;
        }
        let Some(inner) = rule.strip_prefix("Bash(").and_then(|r| r.strip_suffix(')')) else {
            return false;
        };
        let pattern = inner;
        let prefix = pattern
            .strip_suffix(":*")
            .unwrap_or(pattern)
            .strip_suffix('*')
            .unwrap_or(pattern.strip_suffix(":*").unwrap_or(pattern))
            .trim()
            .to_owned();
        if pattern.ends_with('*') {
            command.starts_with(&prefix)
        } else {
            command == prefix
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fields_with_command() -> BTreeMap<String, String> {
        let mut f = BTreeMap::new();
        f.insert("command".to_owned(), "true".to_owned());
        f
    }

    #[test]
    fn applies_rules() {
        let none = BTreeMap::new();
        assert!(applies(&fields_with_command(), "plain body"));
        assert!(applies(&none, "do $ARGUMENTS now"));
        assert!(applies(&none, "do {{args}} now"));
        assert!(applies(&none, "run !`echo hi` first"));
        assert!(applies(&none, "run !{echo hi} first"));
        // A @path alone is not a command.
        assert!(!applies(&none, "read @notes.txt please"));
        assert!(!applies(&none, "plain body"));
        assert_ne!(command_note(&none, "do $ARGUMENTS"), "");
        assert_eq!(command_note(&none, "plain body"), "");
    }

    #[test]
    fn words_split_with_quotes() {
        assert_eq!(
            words("build \"release build\" now"),
            vec!["build", "release build", "now"]
        );
        assert_eq!(words("  a  b "), vec!["a", "b"]);
        // An unmatched quote groups to the end of the string.
        assert_eq!(words("it's fine"), vec!["its fine"]);
        assert_eq!(words("'single quoted' x"), vec!["single quoted", "x"]);
    }

    #[test]
    fn arguments_fill_exactly() {
        let body = "Do $1 then $2 with $ARGUMENTS and {{args}} and $9";
        let out = fill_arguments(body, "build \"release build\" now");
        assert_eq!(
            out,
            "Do build then release build with build \"release build\" now and build \"release build\" now and "
        );
        // No placeholder: arguments ride at the end.
        let out = fill_arguments("Just do it.", "extra words");
        assert_eq!(out, "Just do it.\n\nARGUMENTS: extra words");
        // $10 is not $1 followed by 0.
        let out = fill_arguments("costs $10 total", "x");
        assert_eq!(out, "costs $10 total\n\nARGUMENTS: x");
        // Empty arguments change nothing.
        assert_eq!(fill_arguments("Body.", ""), "Body.");
    }

    #[test]
    fn shell_commands_collect_in_order() {
        let text = "a !`echo ONE` b !{echo TWO} c !`echo ONE`";
        assert_eq!(shell_commands(text), vec!["echo ONE", "echo TWO"]);
        let out = with_shell_output(text, |cmd| format!("<{cmd}>"));
        assert_eq!(out, "a <echo ONE> b <echo TWO> c <echo ONE>");
    }

    #[test]
    fn file_references_and_inlining() {
        let text = "Read @notes.txt and @{data.json}; mail me@example.com; skip @missing.txt and @../secret.txt";
        let refs = file_references(text);
        assert_eq!(refs, vec!["data.json", "notes.txt", "missing.txt"]);
        let contents = vec![
            ("notes.txt".to_owned(), "NOTE BODY".to_owned()),
            ("data.json".to_owned(), "{ \"a\": 1 }".to_owned()),
        ];
        let out = with_files(text, &contents);
        // Gemini form inlined in place.
        assert!(out.contains("\n```\n{ \"a\": 1 }\n```\n"), "{out}");
        // Claude form appended as a Contents block.
        assert!(
            out.contains("Contents of notes.txt:\n```\nNOTE BODY\n```"),
            "{out}"
        );
        // Missing stays literal, the email is untouched.
        assert!(out.contains("@missing.txt"), "{out}");
        assert!(out.contains("me@example.com"), "{out}");
        // No contents, no change.
        assert_eq!(with_files(text, &[]), text);
    }

    #[test]
    fn shell_allowed_matches_the_original_rules() {
        assert!(shell_allowed(Some("Bash"), "anything"));
        assert!(shell_allowed(Some("Bash(*)"), "anything"));
        assert!(shell_allowed(Some("Bash(echo:*)"), "echo hello"));
        assert!(!shell_allowed(Some("Bash(echo:*)"), "rm hello"));
        assert!(shell_allowed(Some("Bash(echo hello)"), "echo hello"));
        assert!(!shell_allowed(Some("Bash(echo hello)"), "echo hello there"));
        assert!(shell_allowed(Some("Read, Bash(git *)"), "git status"));
        assert!(!shell_allowed(None, "echo hi"));
        assert!(!shell_allowed(Some("Read"), "echo hi"));
    }
}
