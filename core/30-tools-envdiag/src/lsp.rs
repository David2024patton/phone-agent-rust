//! The lsp tool: diagnostics, definition, references,
//! hover, and symbols over the workspace index. This is
//! a built-in index language server; it does not spawn
//! an external language server process.

use crate::config::EnvDiagConfig;
use crate::index::{contains_word, index_for_read};

pub fn run(
    cfg: &EnvDiagConfig,
    operation: &str,
    path: &str,
    line: u32,
    column: u32,
) -> (String, bool) {
    let _ = column;
    let full = cfg.root.join(path);
    if !full.is_file() {
        return (format!("File not found: {path}"), true);
    }
    let Ok(text) = std::fs::read_to_string(&full) else {
        return (format!("File is not readable text: {path}"), true);
    };
    let idx = index_for_read(cfg);
    match operation {
        "diagnostics" => {
            let mut issues = Vec::new();
            let (mut braces, mut parens) = (0i64, 0i64);
            for (i, l) in text.lines().enumerate() {
                braces += l.matches('{').count() as i64 - l.matches('}').count() as i64;
                parens += l.matches('(').count() as i64 - l.matches(')').count() as i64;
                if l.len() > 1000 { issues.push(format!("{}:{} info: very long line ({} chars)", path, i + 1, l.len())); }
            }
            if braces != 0 { issues.push(format!("{path} error: unbalanced braces (net {braces})")); }
            if parens != 0 { issues.push(format!("{path} error: unbalanced parentheses (net {parens})")); }
            let mut seen = std::collections::HashSet::new();
            for s in idx.symbols.iter().filter(|s| s.file == path) {
                if !seen.insert(s.name.clone()) {
                    issues.push(format!("{}:{} warning: duplicate symbol definition {}", path, s.line, s.name));
                }
            }
            (if issues.is_empty() { "No problems reported.".to_string() } else { issues.join("\n") }, false)
        }
        "symbols" => {
            let rows: Vec<String> = idx.symbols.iter().filter(|s| s.file == path)
                .map(|s| format!("{} {} {}:{}", s.kind, s.name, path, s.line)).collect();
            (if rows.is_empty() { "Nothing found.".to_string() } else { rows.join("\n") }, false)
        }
        "definition" | "references" | "hover" => {
            let word = word_at(&text, line, column);
            let Some(word) = word else { return ("No symbol at that position.".to_string(), false) };
            match operation {
                "definition" => match idx.symbols.iter().find(|s| s.name == word) {
                    Some(s) => (format!("{}:{} {}", s.file, s.line, s.signature), false),
                    None => ("Nothing found.".to_string(), false),
                },
                "references" => {
                    let mut rows = Vec::new();
                    for f in &idx.files {
                        if let Ok(t) = std::fs::read_to_string(cfg.root.join(f)) {
                            for (i, l) in t.lines().enumerate() {
                                if contains_word(l, &word) { rows.push(format!("{f}:{}", i + 1)); }
                            }
                        }
                    }
                    rows.sort(); rows.dedup();
                    (if rows.is_empty() { "Nothing found.".to_string() } else { rows.join("\n") }, false)
                }
                _ => match idx.symbols.iter().find(|s| s.name == word) {
                    Some(s) => (format!("{} {}\n{}", s.kind, s.name, s.signature), false),
                    None => (format!("{word}: no indexed declaration found."), false),
                },
            }
        }
        other => (format!("Unknown operation '{other}'. Use diagnostics, definition, references, hover or symbols."), true),
    }
}

fn word_at(text: &str, line: u32, column: u32) -> Option<String> {
    let l = text.lines().nth((line.saturating_sub(1)) as usize)?;
    let col = (column.saturating_sub(1)) as usize;
    let chars: Vec<char> = l.chars().collect();
    if chars.is_empty() {
        return None;
    }
    let mut i = col.min(chars.len() - 1);
    if !(chars[i].is_alphanumeric() || chars[i] == '_') {
        // Step left to the nearest identifier character.
        while i > 0 && !(chars[i].is_alphanumeric() || chars[i] == '_') {
            i -= 1;
        }
    }
    let mut start = i;
    while start > 0 && (chars[start - 1].is_alphanumeric() || chars[start - 1] == '_') {
        start -= 1;
    }
    let mut end = i;
    while end + 1 < chars.len() && (chars[end + 1].is_alphanumeric() || chars[end + 1] == '_') {
        end += 1;
    }
    let word: String = chars[start..=end].iter().collect();
    if word.is_empty() {
        None
    } else {
        Some(word)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn operations_work() {
        let dir = std::env::temp_dir().join(format!("envdiag-lsp-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("a.rs"),
            "pub fn alpha() { beta(); }\nfn beta() {}\n",
        )
        .unwrap();
        let mut c = EnvDiagConfig::default();
        c.root = dir.clone();
        let (t, e) = run(&c, "symbols", "a.rs", 1, 1);
        assert!(!e && t.contains("alpha"), "{t}");
        let (t, e) = run(&c, "definition", "a.rs", 1, 20);
        assert!(!e && t.contains("beta"), "{t}");
        let (t, e) = run(&c, "diagnostics", "a.rs", 1, 1);
        assert!(!e && t.contains("No problems"), "{t}");
        let (t, e) = run(&c, "bogus", "a.rs", 1, 1);
        assert!(e);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
