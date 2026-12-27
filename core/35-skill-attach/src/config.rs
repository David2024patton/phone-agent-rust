//! The attach configuration: every limit the picker
//! sheet and the slash list honor, named in
//! core/01-config as the `skill_attach_*` settings and
//! passed in by the shell. The defaults here mirror
//! those settings' defaults so a caller with no
//! settings store still gets the shipped behavior.

/// The shipped default for `skill_attach_picker_cap`.
pub const DEFAULT_PICKER_CAP: u32 = 100;
/// The shipped default for `skill_attach_slash_cap`.
pub const DEFAULT_SLASH_CAP: u32 = 12;
/// The shipped default for
/// `skill_attach_token_max_chars`, the original's
/// menuQuery token cap.
pub const DEFAULT_TOKEN_MAX_CHARS: u32 = 48;
/// The shipped default for
/// `skill_attach_description_max_chars`.
pub const DEFAULT_DESCRIPTION_MAX_CHARS: u64 = 120;

/// The limits one attach surface run reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AttachConfig {
    /// Cap on rows the picker sheet lists at once.
    /// The search filter applies before the cap, so a
    /// skill past the cap stays reachable by searching.
    pub picker_cap: usize,
    /// Cap on rows the slash list shows at once, best
    /// matches first.
    pub slash_cap: usize,
    /// Cap on the slash token's length, in characters,
    /// for the slash list to treat it as a skill name
    /// being typed.
    pub token_max_chars: usize,
    /// Cap on a description as the surfaces show it,
    /// in characters.
    pub description_max_chars: usize,
}

impl Default for AttachConfig {
    fn default() -> Self {
        AttachConfig {
            picker_cap: DEFAULT_PICKER_CAP as usize,
            slash_cap: DEFAULT_SLASH_CAP as usize,
            token_max_chars: DEFAULT_TOKEN_MAX_CHARS as usize,
            description_max_chars: DEFAULT_DESCRIPTION_MAX_CHARS as usize,
        }
    }
}

impl AttachConfig {
    /// Build from the named settings' raw values. A
    /// zero cap would hide the surfaces entirely, so
    /// each value falls back to its shipped default
    /// instead of standing as an invisible off switch.
    pub fn from_settings(
        picker_cap: u32,
        slash_cap: u32,
        token_max_chars: u32,
        description_max_chars: u64,
    ) -> AttachConfig {
        AttachConfig {
            picker_cap: if picker_cap == 0 {
                DEFAULT_PICKER_CAP as usize
            } else {
                picker_cap as usize
            },
            slash_cap: if slash_cap == 0 {
                DEFAULT_SLASH_CAP as usize
            } else {
                slash_cap as usize
            },
            token_max_chars: if token_max_chars == 0 {
                DEFAULT_TOKEN_MAX_CHARS as usize
            } else {
                token_max_chars as usize
            },
            description_max_chars: if description_max_chars == 0 {
                DEFAULT_DESCRIPTION_MAX_CHARS as usize
            } else {
                description_max_chars as usize
            },
        }
    }

    /// Cut a description to the configured cap, the
    /// catalog's shape: at most the cap in characters
    /// total, ending in "..." when cut.
    pub fn cut_description(&self, text: &str) -> String {
        let cap = self.description_max_chars;
        if cap == 0 || text.chars().count() <= cap {
            return text.to_owned();
        }
        if cap <= 3 {
            return text.chars().take(cap).collect();
        }
        let mut out: String = text.chars().take(cap - 3).collect();
        out.push_str("...");
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_match_the_named_settings() {
        let c = AttachConfig::default();
        assert_eq!(c.picker_cap, 100);
        assert_eq!(c.slash_cap, 12);
        assert_eq!(c.token_max_chars, 48);
        assert_eq!(c.description_max_chars, 120);
    }

    #[test]
    fn zero_settings_fall_back_to_the_defaults() {
        let c = AttachConfig::from_settings(0, 0, 0, 0);
        assert_eq!(c, AttachConfig::default());
        let c = AttachConfig::from_settings(5, 3, 20, 40);
        assert_eq!(c.picker_cap, 5);
        assert_eq!(c.slash_cap, 3);
        assert_eq!(c.token_max_chars, 20);
        assert_eq!(c.description_max_chars, 40);
    }

    #[test]
    fn description_cut_ends_in_dots_at_the_cap() {
        let c = AttachConfig::from_settings(100, 12, 48, 10);
        assert_eq!(c.cut_description("short"), "short");
        let cut = c.cut_description("a much longer description");
        assert_eq!(cut.chars().count(), 10);
        assert!(cut.ends_with("..."));
    }
}
