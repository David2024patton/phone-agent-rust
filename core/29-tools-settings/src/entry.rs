//! One catalog row's value shape, and the type checking
//! that turns a model's string into a checked value.
//!
//! The refusal wordings are the original AndroidHarness
//! wordings from AgentSettingsCatalog.normalize, kept one
//! for one where the shape matches: the toggle wording, the
//! range wording, the choice wording, the text limit
//! wording, and the needs a value wording in change.rs.

use serde_json::Value;

/// How a setting's value is shaped. Values travel as JSON.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub enum SettingKind {
    /// An on or off switch.
    Toggle,
    /// A whole number. `signed` says whether a value below
    /// zero is allowed at all.
    Integer {
        /// True for signed integer settings.
        signed: bool,
    },
    /// Any finite number, fractions allowed.
    Number,
    /// Free text up to `max_chars` characters.
    Text {
        /// The character cap for a value set by the agent.
        max_chars: u32,
    },
    /// One of a fixed list of option words.
    Choice {
        /// The allowed values, in catalog order.
        options: Vec<String>,
    },
    /// A list, a map, or a nested record. The agent can
    /// read these in the catalog but can never set them;
    /// only the user changes them, on the Settings page.
    Structured,
}

impl SettingKind {
    /// The allowed values phrase a find line prints.
    pub fn allowed_words(&self) -> String {
        match self {
            SettingKind::Toggle => "true|false".to_string(),
            SettingKind::Integer { .. } => "a whole number".to_string(),
            SettingKind::Number => "a number".to_string(),
            SettingKind::Text { max_chars } => format!("text up to {max_chars} chars"),
            SettingKind::Choice { options } => options.join("|"),
            SettingKind::Structured => "only the user can change it".to_string(),
        }
    }
}

/// Format a stored value the way the catalog and the change
/// receipts print it: text as itself, everything else as
/// compact JSON, cut at `max_chars` with a marker when the
/// cut bites (0 means no cap).
pub fn display_value(value: &Value, max_chars: u32) -> String {
    let raw = match value {
        Value::String(text) => text.clone(),
        other => other.to_string(),
    };
    if max_chars == 0 {
        return raw;
    }
    let cap = max_chars as usize;
    if raw.chars().count() > cap {
        let head: String = raw.chars().take(cap).collect();
        format!("{head}...")
    } else {
        raw
    }
}

/// The canonical form of `input` for the row named `key`,
/// or the original's plain refusal wording for the shape.
///
/// Text settings keep the input trimmed, like the original.
/// Choice matching folds case, spaces, and dashes to
/// underscores, like the original, so "ask" and "ASK" name
/// the same option.
pub fn normalize(key: &str, kind: &SettingKind, input: &str) -> Result<Value, String> {
    let raw = input.trim();
    match kind {
        SettingKind::Toggle => match raw.to_ascii_lowercase().as_str() {
            "true" | "on" | "yes" | "1" | "enable" | "enabled" => Ok(Value::Bool(true)),
            "false" | "off" | "no" | "0" | "disable" | "disabled" => Ok(Value::Bool(false)),
            _ => Err(format!("{key} is on/off: use true or false.")),
        },
        SettingKind::Integer { signed } => {
            let number: f64 = raw
                .parse()
                .map_err(|_| format!("{key} must be a whole number."))?;
            if !number.is_finite() || number.fract() != 0.0 {
                return Err(format!("{key} must be a whole number."));
            }
            if !signed && number < 0.0 {
                return Err(format!("{key} must be a whole number from 0 up."));
            }
            if number >= i64::MIN as f64 && number <= i64::MAX as f64 {
                Ok(Value::from(number as i64))
            } else {
                Ok(Value::from(number))
            }
        }
        SettingKind::Number => {
            let number: f64 = raw
                .parse()
                .map_err(|_| format!("{key} must be a number."))?;
            if !number.is_finite() {
                return Err(format!("{key} must be a number."));
            }
            serde_json::Number::from_f64(number)
                .map(Value::Number)
                .ok_or_else(|| format!("{key} must be a number."))
        }
        SettingKind::Text { max_chars } => {
            if raw.chars().count() > *max_chars as usize {
                Err(format!("{key} is limited to {max_chars} characters."))
            } else {
                Ok(Value::String(raw.to_string()))
            }
        }
        SettingKind::Choice { options } => {
            let norm = |value: &str| value.to_ascii_lowercase().replace([' ', '-'], "_");
            options
                .iter()
                .find(|option| norm(option) == norm(raw))
                .map(|option| Value::String(option.clone()))
                .ok_or_else(|| format!("{key} must be one of: {}.", options.join(", ")))
        }
        SettingKind::Structured => Err(format!(
            "{key} can only be set by the user, never by the agent, so it was not changed."
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toggle_spellings_match_the_original() {
        let kind = SettingKind::Toggle;
        for word in ["true", "on", "YES", "1", "enable", "enabled"] {
            assert_eq!(
                normalize("k", &kind, word).unwrap(),
                Value::Bool(true),
                "{word}"
            );
        }
        for word in ["false", "off", "No", "0", "disable", "disabled"] {
            assert_eq!(
                normalize("k", &kind, word).unwrap(),
                Value::Bool(false),
                "{word}"
            );
        }
        assert_eq!(
            normalize("k", &kind, "maybe").unwrap_err(),
            "k is on/off: use true or false."
        );
    }

    #[test]
    fn integer_checks_whole_and_unsigned() {
        let kind = SettingKind::Integer { signed: false };
        assert_eq!(normalize("k", &kind, "42").unwrap(), Value::from(42));
        assert_eq!(
            normalize("k", &kind, "4.5").unwrap_err(),
            "k must be a whole number."
        );
        assert_eq!(
            normalize("k", &kind, "-1").unwrap_err(),
            "k must be a whole number from 0 up."
        );
        assert_eq!(
            normalize("k", &kind, "abc").unwrap_err(),
            "k must be a whole number."
        );
        let signed = SettingKind::Integer { signed: true };
        assert_eq!(normalize("k", &signed, "-7").unwrap(), Value::from(-7));
    }

    #[test]
    fn number_and_text_and_choice_wordings() {
        assert_eq!(
            normalize("k", &SettingKind::Number, "abc").unwrap_err(),
            "k must be a number."
        );
        let text = SettingKind::Text { max_chars: 3 };
        assert_eq!(
            normalize("k", &text, "abcd").unwrap_err(),
            "k is limited to 3 characters."
        );
        assert_eq!(
            normalize("k", &text, " abc ").unwrap(),
            Value::String("abc".to_string())
        );
        let choice = SettingKind::Choice {
            options: vec!["OFF".to_string(), "ASK".to_string(), "ALLOWED".to_string()],
        };
        assert_eq!(
            normalize("k", &choice, "ask").unwrap(),
            Value::String("ASK".to_string())
        );
        assert_eq!(
            normalize("k", &choice, "later").unwrap_err(),
            "k must be one of: OFF, ASK, ALLOWED."
        );
    }

    #[test]
    fn structured_values_are_user_only() {
        assert_eq!(
            normalize("k", &SettingKind::Structured, "x").unwrap_err(),
            "k can only be set by the user, never by the agent, so it was not changed."
        );
    }

    #[test]
    fn display_value_cuts_long_text_with_a_marker() {
        assert_eq!(display_value(&Value::String("abcdef".into()), 3), "abc...");
        assert_eq!(display_value(&Value::Bool(true), 80), "true");
        assert_eq!(display_value(&Value::from(7), 0), "7");
    }
}
