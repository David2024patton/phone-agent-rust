//! Snippet validation, ported from the original's
//! one validation shape: SnippetBackupMerge.normalize
//! in its backup code. Name and body are trimmed
//! first; a name must then hold 1 to name-max
//! characters and a body 1 to body-max characters,
//! with the limits read from the named settings
//! through SnippetConfig. The refusal strings are
//! plain words for the management surface's popup.

use crate::config::SnippetConfig;

/// A name and body after trimming, ready to store.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NormalizedSnippet {
    /// The trimmed name.
    pub name: String,
    /// The trimmed body.
    pub body: String,
}

/// Trim and check a name and body against the
/// configured limits. The first failing rule's plain
/// refusal is the error.
pub fn normalize(
    name: &str,
    body: &str,
    config: &SnippetConfig,
) -> Result<NormalizedSnippet, String> {
    let name = name.trim().to_owned();
    let body = body.trim().to_owned();
    if name.is_empty() {
        return Err("Give the snippet a name: the name is its slash command.".to_owned());
    }
    if name.chars().count() > config.name_max_chars {
        return Err(format!(
            "That name is too long: a snippet name holds at most {} characters.",
            config.name_max_chars
        ));
    }
    if name.chars().any(char::is_whitespace) || name.contains('/') {
        return Err(
            "A snippet name is one word: no spaces and no slashes, since it is typed after a slash."
                .to_owned(),
        );
    }
    if body.is_empty() {
        return Err("Write the prompt text the snippet expands to.".to_owned());
    }
    if body.chars().count() > config.body_max_chars {
        return Err(format!(
            "That prompt is too long: a snippet holds at most {} characters.",
            config.body_max_chars
        ));
    }
    Ok(NormalizedSnippet { name, body })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config() -> SnippetConfig {
        SnippetConfig::from_settings(10, 20, 12)
    }

    #[test]
    fn trims_like_the_original() {
        let out = normalize("  standup ", "  Body text  ", &config()).unwrap();
        assert_eq!(out.name, "standup");
        assert_eq!(out.body, "Body text");
    }

    #[test]
    fn blank_name_and_body_are_refused() {
        assert!(normalize("  ", "Body", &config()).is_err());
        assert!(normalize("name", "  ", &config()).is_err());
    }

    #[test]
    fn over_limit_name_and_body_are_refused() {
        assert!(normalize("a name too long", "Body", &config()).is_err());
        assert!(normalize("name", "a body that is far too long to fit", &config()).is_err());
    }

    #[test]
    fn spaced_or_slashed_names_are_refused() {
        assert!(normalize("two words", "Body", &config()).is_err());
        assert!(normalize("a/b", "Body", &config()).is_err());
    }

    #[test]
    fn exact_limits_pass() {
        let out = normalize("1234567890", "12345678901234567890", &config()).unwrap();
        assert_eq!(out.name.len(), 10);
        assert_eq!(out.body.len(), 20);
    }
}
