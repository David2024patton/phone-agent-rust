//! Parsing the ecosystem-standard MCP config shape, a
//! port of the original's McpConfigParser:
//! `{"mcpServers": {"name": {...}}}` for stdio servers
//! and `{"name": {"type": "http", "url": "...",
//! "headers": {...}}}` for remote ones, the format Claude
//! Desktop, Claude Code, and Cursor use, so their server
//! definitions work as-is. Also accepts a bare
//! single-server object or an array of them, and, for
//! user paste, a `claude mcp add ...` command line.
//!
//! Parsing never invents a server: an entry with neither
//! a command nor a URL is dropped, and text that parses
//! as nothing yields an empty list, never a guess.

use serde_json::Value;

use crate::models::McpServerConfig;

/// Parse config file text (strict JSON, no command-line
/// fallback). Empty when the text holds no usable
/// server.
pub fn parse_config(text: &str) -> Vec<McpServerConfig> {
    parse_json(text).unwrap_or_default()
}

/// Parse user paste in the add dialog: the wrapper JSON,
/// a single-server JSON object or array, or a
/// `claude mcp add ...` command line.
pub fn parse_paste(text: &str) -> Vec<McpServerConfig> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Vec::new();
    }
    if let Some(list) = parse_json(trimmed) {
        return list;
    }
    if let Some(list) = parse_claude_command(trimmed) {
        return list;
    }
    Vec::new()
}

fn parse_json(text: &str) -> Option<Vec<McpServerConfig>> {
    let root: Value = serde_json::from_str(text).ok()?;
    if let Some(servers) = root.get("mcpServers").and_then(|v| v.as_object()) {
        return Some(
            servers
                .iter()
                .filter_map(|(name, el)| entry(name, el))
                .collect(),
        );
    }
    if let Some(obj) = root.as_object() {
        let name = obj
            .get("name")
            .and_then(|v| v.as_str())
            .unwrap_or("server")
            .to_string();
        if let Some(one) = entry(&name, &root) {
            return Some(vec![one]);
        }
    }
    if let Some(arr) = root.as_array() {
        return Some(
            arr.iter()
                .filter_map(|el| {
                    let name = el
                        .get("name")
                        .and_then(|v| v.as_str())
                        .unwrap_or("server")
                        .to_string();
                    entry(&name, el)
                })
                .collect(),
        );
    }
    None
}

fn entry(name: &str, el: &Value) -> Option<McpServerConfig> {
    let obj = el.as_object()?;
    let enabled = obj
        .get("disabled")
        .and_then(|v| v.as_bool())
        .map(|disabled| !disabled)
        .unwrap_or(true);
    let command = obj.get("command").and_then(|v| v.as_str());
    let url = obj.get("url").and_then(|v| v.as_str());
    let kind = obj
        .get("type")
        .and_then(|v| v.as_str())
        .map(|t| t.to_lowercase())
        .filter(|t| t == "http" || t == "sse" || t == "stdio");
    match (command, url) {
        (Some(command), _) => Some(McpServerConfig {
            name: name.to_string(),
            command: command.to_string(),
            args: obj
                .get("args")
                .and_then(|v| v.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|a| a.as_str().map(str::to_string))
                        .collect()
                })
                .unwrap_or_default(),
            env: string_pairs(obj.get("env")),
            enabled,
            kind: kind.unwrap_or_else(|| "stdio".to_string()),
            url: None,
            headers: Vec::new(),
        }),
        (None, Some(url)) => Some(McpServerConfig {
            name: name.to_string(),
            command: String::new(),
            args: Vec::new(),
            env: Vec::new(),
            enabled,
            // Unqualified remote entries are Streamable
            // HTTP; legacy SSE servers declare
            // "type": "sse".
            kind: kind.unwrap_or_else(|| "http".to_string()),
            url: Some(url.to_string()),
            headers: string_pairs(obj.get("headers")),
        }),
        (None, None) => None,
    }
}

fn string_pairs(el: Option<&Value>) -> Vec<(String, String)> {
    el.and_then(|v| v.as_object())
        .map(|obj| {
            obj.iter()
                .filter_map(|(k, v)| v.as_str().map(|s| (k.clone(), s.to_string())))
                .collect()
        })
        .unwrap_or_default()
}

/// Parse `claude mcp add [--scope project]
/// [--transport http|sse|stdio] [--env K=V]
/// [--header "K: V"] [--] <name> <urlOrCommand> [args...]`
/// so a command copied from Claude Code's docs works as
/// paste input.
pub fn parse_claude_command(text: &str) -> Option<Vec<McpServerConfig>> {
    let tokens = tokenize_cli(text.trim());
    if tokens.len() < 3 || tokens[0] != "claude" || tokens[1] != "mcp" || tokens[2] != "add" {
        return None;
    }
    let value_flags = [
        "--scope",
        "-s",
        "--transport",
        "-t",
        "--env",
        "-e",
        "--header",
    ];
    let mut transport: Option<String> = None;
    let mut env: Vec<(String, String)> = Vec::new();
    let mut headers: Vec<(String, String)> = Vec::new();
    let mut positional: Vec<String> = Vec::new();
    let mut i = 3;
    while i < tokens.len() {
        let t = tokens[i].as_str();
        if t == "--" {
            positional.extend(tokens.iter().skip(i + 1).cloned());
            i = tokens.len();
        } else if value_flags.contains(&t) {
            let value = tokens.get(i + 1).cloned().unwrap_or_default();
            match t {
                "--transport" | "-t" => transport = Some(value.to_lowercase()),
                "--env" | "-e" => {
                    if let Some((k, v)) = value.split_once('=') {
                        env.push((k.trim().to_string(), v.to_string()));
                    }
                }
                "--header" => {
                    if let Some((k, v)) = value.split_once(':') {
                        headers.push((k.trim().to_string(), v.trim().to_string()));
                    }
                }
                _ => {}
            }
            i += 2;
        } else if t.starts_with('-') && t.len() > 1 {
            i += 1;
        } else {
            positional.push(t.to_string());
            i += 1;
        }
    }
    if positional.len() < 2 {
        return None;
    }
    let name = positional[0].clone();
    let target = positional[1].clone();
    let effective = transport.unwrap_or_else(|| {
        if target.starts_with("http") {
            "http".to_string()
        } else {
            "stdio".to_string()
        }
    });
    let server = match effective.as_str() {
        "http" | "sse" => McpServerConfig {
            name,
            command: String::new(),
            args: Vec::new(),
            env: Vec::new(),
            enabled: true,
            kind: effective,
            url: Some(target),
            headers,
        },
        _ => McpServerConfig {
            name,
            command: target,
            args: positional.iter().skip(2).cloned().collect(),
            env,
            enabled: true,
            kind: "stdio".to_string(),
            url: None,
            headers: Vec::new(),
        },
    };
    Some(vec![server])
}

/// Split a command line into tokens, honoring single and
/// double quoting with backslash escapes, the original's
/// tokenizer rule for rule.
pub fn tokenize_cli(text: &str) -> Vec<String> {
    let chars: Vec<char> = text.chars().collect();
    let mut out: Vec<String> = Vec::new();
    let mut sb = String::new();
    let mut quote: Option<char> = None;
    let mut in_token = false;
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        match quote {
            Some(q) => {
                if c == '\\' && i + 1 < chars.len() && chars[i + 1] == q {
                    sb.push(q);
                    in_token = true;
                    i += 2;
                } else if c == q {
                    quote = None;
                    i += 1;
                } else {
                    sb.push(c);
                    i += 1;
                }
            }
            None => {
                if c == '\\' && i + 1 < chars.len() && (chars[i + 1] == '\'' || chars[i + 1] == '"')
                {
                    quote = Some(chars[i + 1]);
                    in_token = true;
                    i += 2;
                } else if c == '\'' || c == '"' {
                    quote = Some(c);
                    in_token = true;
                    i += 1;
                } else if c.is_whitespace() {
                    if in_token {
                        out.push(std::mem::take(&mut sb));
                        in_token = false;
                    }
                    i += 1;
                } else {
                    sb.push(c);
                    in_token = true;
                    i += 1;
                }
            }
        }
    }
    if in_token {
        out.push(sb);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wrapper_json_parses_stdio_and_remote() {
        let text = r#"{"mcpServers": {
            "files": {"command": "mcp-files", "args": ["--root", "/tmp"], "env": {"A": "1"}},
            "docs": {"type": "sse", "url": "https://example.invalid/sse", "headers": {"X-Key": "k"}},
            "plain": {"url": "https://example.invalid/mcp"},
            "empty": {"nothing": true},
            "off": {"command": "x", "disabled": true}
        }}"#;
        let servers = parse_config(text);
        assert_eq!(servers.len(), 4);
        let by_name = |name: &str| servers.iter().find(|s| s.name == name).expect("named");
        let files = by_name("files");
        assert_eq!(files.kind, "stdio");
        assert_eq!(files.args, vec!["--root".to_string(), "/tmp".to_string()]);
        assert_eq!(files.env, vec![("A".to_string(), "1".to_string())]);
        let docs = by_name("docs");
        assert_eq!(docs.kind, "sse");
        assert_eq!(docs.headers, vec![("X-Key".to_string(), "k".to_string())]);
        assert_eq!(by_name("plain").kind, "http");
        assert!(!by_name("off").enabled);
    }

    #[test]
    fn single_object_and_array_forms_parse() {
        let one = parse_config(r#"{"name": "solo", "command": "run-me"}"#);
        assert_eq!(one.len(), 1);
        assert_eq!(one[0].name, "solo");
        let many = parse_config(
            r#"[{"name": "a", "command": "x"}, {"name": "b", "url": "https://e.invalid/m"}]"#,
        );
        assert_eq!(many.len(), 2);
        assert_eq!(many[1].kind, "http");
    }

    #[test]
    fn garbage_parses_as_nothing() {
        assert!(parse_config("not json").is_empty());
        assert!(parse_paste("").is_empty());
        assert!(parse_paste("hello world").is_empty());
    }

    #[test]
    fn claude_command_line_parses() {
        let servers = parse_paste(
            "claude mcp add --transport http --header \"X-A: 1\" docs https://e.invalid/mcp",
        );
        assert_eq!(servers.len(), 1);
        assert_eq!(servers[0].name, "docs");
        assert_eq!(servers[0].kind, "http");
        assert_eq!(
            servers[0].headers,
            vec![("X-A".to_string(), "1".to_string())]
        );
        // Unknown flags are skipped by the original's
        // parser, so "--root" drops out and only its
        // value rides as an argument. Parity keeps the
        // quirk; the JSON form carries flags properly.
        let stdio =
            parse_claude_command("claude mcp add files mcp-files --root /tmp").unwrap_or_default();
        assert_eq!(stdio[0].kind, "stdio");
        assert_eq!(stdio[0].args, vec!["/tmp".to_string()]);
        let dashed = parse_claude_command("claude mcp add files mcp-files -- --root /tmp")
            .unwrap_or_default();
        assert_eq!(
            dashed[0].args,
            vec!["--root".to_string(), "/tmp".to_string()]
        );
        assert!(parse_claude_command("npm install x").is_none());
    }

    #[test]
    fn tokenizer_honors_quotes() {
        assert_eq!(
            tokenize_cli("a 'b c' \"d e\" f"),
            vec!["a", "b c", "d e", "f"]
        );
    }
}
