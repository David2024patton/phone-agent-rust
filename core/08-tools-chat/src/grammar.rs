//! Grammar constrained tool calls for the local brain.
//!
//! The grammar makes a reply either a tool call envelope or
//! plain text. The envelope shape is exact:
//! {"tool_call": {"name": <one of the given names>, "arguments": <a JSON object>}}
//! A plain reply is any text whose first character is not '{'.

use serde_json::Value;

/// The three ways a reply can read against the envelope.
#[derive(Debug, Clone, PartialEq)]
pub enum EnvelopeParse {
    /// The text is a plain reply, not a tool call.
    NotACall,
    /// The text is exactly one well formed envelope.
    Call {
        /// The tool name inside the envelope.
        name: String,
        /// The arguments object.
        arguments: Value,
    },
    /// The text starts with '{' but is not exactly one
    /// envelope. The string says what is wrong.
    Malformed(String),
}

/// Build the GBNF grammar for the given tool names.
pub fn build_gbnf(tool_names: &[String]) -> String {
    let alternatives = tool_names
        .iter()
        .map(|name| format!("\"\\\"{}\\\"\"", escape_gbnf(name)))
        .collect::<Vec<_>>()
        .join(" | ");
    let name_rule = if alternatives.is_empty() {
        "name ::= string".to_string()
    } else {
        format!("name ::= {alternatives}")
    };
    format!(
        r#"root ::= call | reply
call ::= "{{" ws "\"tool_call\"" ws ":" ws "{{" ws "\"name\"" ws ":" ws name ws "," ws "\"arguments\"" ws ":" ws object ws "}}" ws "}}"
{name_rule}
reply ::= reply-first reply-rest
reply-first ::= [\x09\x0A\x0D\x20-\x7A\x7C-\uFFFF]
reply-rest ::= char*
char ::= [\x09\x0A\x0D\x20-\uFFFF]
object ::= "{{" ws (string ws ":" ws value (ws "," ws string ws ":" ws value)*)? ws "}}"
array ::= "[" ws (value (ws "," ws value)*)? ws "]"
value ::= object | array | string | number | "true" | "false" | "null"
string ::= "\"" str-char* "\""
str-char ::= [^"\\\x00-\x1F] | "\\" (["\\/bfnrt] | "u" hex hex hex hex)
hex ::= [0-9a-fA-F]
number ::= "-"? ("0" | [1-9] [0-9]*) ("." [0-9]+)? ([eE] [-+]? [0-9]+)?
ws ::= [ \t\n]*
"#
    )
}

fn escape_gbnf(name: &str) -> String {
    name.replace('\\', "\\\\").replace('"', "\\\"")
}

/// Read a reply against the envelope shape.
pub fn parse_call_envelope(text: &str) -> EnvelopeParse {
    let trimmed = text.trim();
    if !trimmed.starts_with('{') {
        return EnvelopeParse::NotACall;
    }
    let value: Value = match serde_json::from_str(trimmed) {
        Ok(value) => value,
        Err(err) => {
            return EnvelopeParse::Malformed(format!(
                "The tool call could not be read as JSON: {err}"
            ))
        }
    };
    let Some(outer) = value.as_object() else {
        return EnvelopeParse::Malformed("The tool call is not a JSON object.".to_string());
    };
    if outer.len() != 1 {
        return EnvelopeParse::Malformed(
            "The tool call must hold exactly one tool_call entry.".to_string(),
        );
    }
    let Some(inner_value) = outer.get("tool_call") else {
        return EnvelopeParse::Malformed("The tool call has no tool_call entry.".to_string());
    };
    let Some(inner) = inner_value.as_object() else {
        return EnvelopeParse::Malformed("The tool_call entry is not an object.".to_string());
    };
    if inner.len() != 2 {
        return EnvelopeParse::Malformed(
            "The tool_call entry must hold exactly a name and arguments.".to_string(),
        );
    }
    let Some(name) = inner.get("name").and_then(Value::as_str) else {
        return EnvelopeParse::Malformed("The tool call has no tool name.".to_string());
    };
    if name.is_empty() {
        return EnvelopeParse::Malformed("The tool call name is empty.".to_string());
    }
    let Some(arguments) = inner.get("arguments") else {
        return EnvelopeParse::Malformed("The tool call has no arguments.".to_string());
    };
    if !arguments.is_object() {
        return EnvelopeParse::Malformed("The tool call arguments must be an object.".to_string());
    }
    EnvelopeParse::Call {
        name: name.to_string(),
        arguments: arguments.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names() -> Vec<String> {
        vec!["calculate".to_string(), "read_url".to_string()]
    }

    #[test]
    fn grammar_names_are_exactly_the_given_names() {
        let grammar = build_gbnf(&names());
        assert!(
            grammar.contains("name ::= \"\\\"calculate\\\"\" | \"\\\"read_url\\\"\""),
            "{grammar}"
        );
        assert!(!grammar.contains("web_search"));
        assert!(grammar.contains("root ::= call | reply"));
        // The arguments sub grammar is a JSON object grammar.
        assert!(grammar.contains("object ::="));
        assert!(grammar.contains("value ::= object | array | string | number"));
    }

    #[test]
    fn envelope_accepts_the_exact_shape() {
        let parsed = parse_call_envelope(
            "{\"tool_call\": {\"name\": \"calculate\", \"arguments\": {\"expression\": \"2+2\"}}}",
        );
        match parsed {
            EnvelopeParse::Call { name, arguments } => {
                assert_eq!(name, "calculate");
                assert_eq!(arguments["expression"], "2+2");
            }
            other => panic!("expected a call, got {other:?}"),
        }
    }

    #[test]
    fn envelope_rejects_bad_shapes() {
        // Missing name.
        assert!(matches!(
            parse_call_envelope("{\"tool_call\": {\"arguments\": {}}}"),
            EnvelopeParse::Malformed(_)
        ));
        // Non object arguments.
        assert!(matches!(
            parse_call_envelope("{\"tool_call\": {\"name\": \"calculate\", \"arguments\": [1]}}"),
            EnvelopeParse::Malformed(_)
        ));
        // Trailing junk.
        assert!(matches!(
            parse_call_envelope(
                "{\"tool_call\": {\"name\": \"calculate\", \"arguments\": {}}} extra"
            ),
            EnvelopeParse::Malformed(_)
        ));
        // Extra keys beside the envelope.
        assert!(matches!(
            parse_call_envelope(
                "{\"tool_call\": {\"name\": \"calculate\", \"arguments\": {}}, \"other\": 1}"
            ),
            EnvelopeParse::Malformed(_)
        ));
        // Not JSON at all.
        assert!(matches!(
            parse_call_envelope("{calculate please}"),
            EnvelopeParse::Malformed(_)
        ));
    }

    #[test]
    fn plain_prose_is_not_a_call() {
        assert_eq!(
            parse_call_envelope("The answer is 42."),
            EnvelopeParse::NotACall
        );
        assert_eq!(parse_call_envelope(""), EnvelopeParse::NotACall);
        assert_eq!(parse_call_envelope("  [1, 2, 3]"), EnvelopeParse::NotACall);
    }
}
