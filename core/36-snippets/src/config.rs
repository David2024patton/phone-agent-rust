//! The snippets configuration: every limit the store
//! and the slash list honor, named in core/01-config
//! as the `snippets_*` settings and passed in by the
//! shell. The defaults here mirror those settings'
//! defaults so a caller with no settings store still
//! gets the shipped behavior. The name and body
//! defaults are the original's own validation numbers
//! (its backup merge caps: name 200, body 100,000).

/// The shipped default for
/// `snippets_name_max_chars`, the original's MAX_NAME.
pub const DEFAULT_NAME_MAX_CHARS: u32 = 200;
/// The shipped default for
/// `snippets_body_max_chars`, the original's MAX_BODY.
pub const DEFAULT_BODY_MAX_CHARS: u32 = 100_000;
/// The shipped default for `snippets_slash_cap`.
pub const DEFAULT_SLASH_CAP: u32 = 12;

/// The limits one snippets run reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SnippetConfig {
    /// Cap on a snippet name's length, in characters.
    /// A name is the slash command, so it is also the
    /// identity the store matches on.
    pub name_max_chars: usize,
    /// Cap on a snippet body's length, in characters.
    pub body_max_chars: usize,
    /// Cap on rows the slash list shows at once, best
    /// matches first.
    pub slash_cap: usize,
}

impl Default for SnippetConfig {
    fn default() -> Self {
        SnippetConfig {
            name_max_chars: DEFAULT_NAME_MAX_CHARS as usize,
            body_max_chars: DEFAULT_BODY_MAX_CHARS as usize,
            slash_cap: DEFAULT_SLASH_CAP as usize,
        }
    }
}

impl SnippetConfig {
    /// Build from the named settings' raw values. A
    /// zero limit would refuse every snippet, so each
    /// value falls back to its shipped default instead
    /// of standing as an invisible off switch.
    pub fn from_settings(
        name_max_chars: u32,
        body_max_chars: u32,
        slash_cap: u32,
    ) -> SnippetConfig {
        SnippetConfig {
            name_max_chars: if name_max_chars == 0 {
                DEFAULT_NAME_MAX_CHARS as usize
            } else {
                name_max_chars as usize
            },
            body_max_chars: if body_max_chars == 0 {
                DEFAULT_BODY_MAX_CHARS as usize
            } else {
                body_max_chars as usize
            },
            slash_cap: if slash_cap == 0 {
                DEFAULT_SLASH_CAP as usize
            } else {
                slash_cap as usize
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_carry_the_originals_validation_numbers() {
        let config = SnippetConfig::default();
        assert_eq!(config.name_max_chars, 200);
        assert_eq!(config.body_max_chars, 100_000);
        assert_eq!(config.slash_cap, 12);
    }

    #[test]
    fn zero_settings_fall_back_to_defaults() {
        let config = SnippetConfig::from_settings(0, 0, 0);
        assert_eq!(config, SnippetConfig::default());
    }

    #[test]
    fn settings_pass_through() {
        let config = SnippetConfig::from_settings(40, 500, 5);
        assert_eq!(config.name_max_chars, 40);
        assert_eq!(config.body_max_chars, 500);
        assert_eq!(config.slash_cap, 5);
    }
}
