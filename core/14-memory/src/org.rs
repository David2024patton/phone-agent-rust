//! Memory organisation (NG24): category, folder, pinned,
//! enabled, keywords, and trigger-only, matching the
//! original AndroidHarness MemoryOrganization,
//! MemoryFolders, and MemoryKeywords behaviour.
//!
//! The five categories are the built-in folders. Any other
//! folder is one the owner or the agent created, held in
//! the store's memory_folders table so an empty folder
//! survives until it is deleted. Caps arrive as plain
//! values in [`OrgCaps`]; the named settings live in
//! core/01-config. Refusal strings are the original's own
//! words, because the shell and the tools surface them
//! unchanged.

use crate::error::MemoryError;

/// The organisation caps, passed in by the caller from
/// settings. Defaults match the original's constants:
/// folder names 40 characters, 50 folders, 12 keywords,
/// 40 characters per keyword.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OrgCaps {
    /// Longest folder name, in characters.
    pub folder_name_max_chars: usize,
    /// Most custom folders the store may hold.
    pub folder_max_count: usize,
    /// Most trigger keywords on one memory.
    pub keywords_max_count: usize,
    /// Longest single trigger keyword, in characters.
    pub keyword_max_chars: usize,
}

impl Default for OrgCaps {
    fn default() -> Self {
        OrgCaps {
            folder_name_max_chars: 40,
            folder_max_count: 50,
            keywords_max_count: 12,
            keyword_max_chars: 40,
        }
    }
}

/// The five memory categories, stored uppercase. These
/// are also the built-in folder names.
pub const CATEGORIES: [&str; 5] = ["PROFILE", "PREFERENCE", "PROJECT", "DECISION", "FACT"];

/// The category a stored value names, or FACT when the
/// value names none of them (the original's fromStored).
pub fn category_from_stored(value: &str) -> String {
    let up = value.trim().to_uppercase();
    if CATEGORIES.contains(&up.as_str()) {
        up
    } else {
        "FACT".to_owned()
    }
}

/// The matching key the original compares with: trimmed,
/// whitespace collapsed, lowercased.
pub fn match_key(text: &str) -> String {
    text.split_whitespace()
        .collect::<Vec<&str>>()
        .join(" ")
        .to_lowercase()
}

/// The built-in category a folder name names, singular or
/// plural, in any case, or None for a custom folder name.
pub fn built_in_category(name: &str) -> Option<&'static str> {
    match match_key(name).as_str() {
        "profile" | "profiles" => Some("PROFILE"),
        "preference" | "preferences" => Some("PREFERENCE"),
        "project" | "projects" => Some("PROJECT"),
        "decision" | "decisions" => Some("DECISION"),
        "fact" | "facts" => Some("FACT"),
        _ => None,
    }
}

fn bad(message: String) -> MemoryError {
    MemoryError::BadOrganisation(message)
}

/// A clean custom folder name, or the original's refusal
/// saying what to change. Built-in names are refused.
pub fn checked_folder_name(raw: &str, caps: OrgCaps) -> Result<String, MemoryError> {
    let name = raw.split_whitespace().collect::<Vec<&str>>().join(" ");
    if name.is_empty() {
        return Err(bad("Enter a folder name.".to_owned()));
    }
    if name.chars().count() > caps.folder_name_max_chars {
        return Err(bad(format!(
            "Keep folder names within {} characters.",
            caps.folder_name_max_chars
        )));
    }
    if name.chars().any(|c| c.is_control() || c == ',') {
        return Err(bad(
            "Folder names can't contain commas or control characters.".to_owned(),
        ));
    }
    if built_in_category(&name).is_some() {
        return Err(bad(format!("\"{name}\" is already a built-in folder.")));
    }
    Ok(name)
}

/// Resolve a folder name from the agent, the shell, or an
/// import into (category, custom folder). A built-in name
/// maps to its category with no custom folder; an empty
/// name keeps the fallback category; any other name is a
/// checked custom folder and keeps the fallback category.
pub fn folder_target(
    raw: Option<&str>,
    fallback_category: &str,
    caps: OrgCaps,
) -> Result<(String, Option<String>), MemoryError> {
    let fallback = category_from_stored(fallback_category);
    let name = raw
        .unwrap_or("")
        .split_whitespace()
        .collect::<Vec<&str>>()
        .join(" ");
    if name.is_empty() {
        return Ok((fallback, None));
    }
    if let Some(cat) = built_in_category(&name) {
        return Ok((cat.to_owned(), None));
    }
    Ok((fallback, Some(checked_folder_name(&name, caps)?)))
}

/// True when two folder names name the same folder,
/// ignoring case and spacing.
pub fn same_folder(a: Option<&str>, b: Option<&str>) -> bool {
    match (a, b) {
        (Some(x), Some(y)) => match_key(x) == match_key(y),
        _ => false,
    }
}

/// The folder name shown for a memory: its custom folder,
/// or its category in lowercase when it has none.
pub fn folder_label(category: &str, folder: Option<&str>) -> String {
    match folder {
        Some(name) => name.to_owned(),
        None => category_from_stored(category).to_lowercase(),
    }
}

/// Split raw keyword text into cleaned words: split on
/// commas, newlines, and semicolons; lowercased and
/// whitespace collapsed; edge punctuation (. ! ?) trimmed;
/// duplicates dropped, first spelling wins.
pub fn parse_keywords(raw: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for part in raw.split([',', '\n', ';']) {
        let word = match_key(part)
            .trim_matches(['.', '!', '?', ' '])
            .to_owned();
        if !word.is_empty() && !out.contains(&word) {
            out.push(word);
        }
    }
    out
}

/// Keywords normalized for storage, joined with ", ".
/// Lenient: never refuses, used on the import road where
/// the original normalizes instead of refusing.
pub fn normalize_keywords(raw: &str) -> String {
    parse_keywords(raw).join(", ")
}

/// Keywords checked for storage, or the original's
/// refusal when the input would be silently cut.
pub fn checked_keywords(raw: &str, caps: OrgCaps) -> Result<String, MemoryError> {
    let words = parse_keywords(raw);
    if words.len() > caps.keywords_max_count {
        return Err(bad(format!(
            "Use at most {} trigger words.",
            caps.keywords_max_count
        )));
    }
    if words
        .iter()
        .any(|w| w.chars().count() > caps.keyword_max_chars)
    {
        return Err(bad(format!(
            "Keep each trigger word within {} characters.",
            caps.keyword_max_chars
        )));
    }
    Ok(words.join(", "))
}

/// True when a trigger word or phrase appears as whole
/// words in the query. A word that merely shares letters
/// with a query word does not hit.
pub fn keyword_hit(keywords: &str, query: &str) -> bool {
    if keywords.trim().is_empty() || query.trim().is_empty() {
        return false;
    }
    let text = match_key(query);
    let chars: Vec<char> = text.chars().collect();
    parse_keywords(keywords).iter().any(|word| {
        let w: Vec<char> = word.chars().collect();
        if w.is_empty() || w.len() > chars.len() {
            return false;
        }
        (0..=chars.len() - w.len()).any(|start| {
            if chars[start..start + w.len()] != w[..] {
                return false;
            }
            let before_ok = start == 0 || !chars[start - 1].is_alphanumeric();
            let after = start + w.len();
            let after_ok = after == chars.len() || !chars[after].is_alphanumeric();
            before_ok && after_ok
        })
    })
}

/// The trigger-only gate: a trigger-only memory with no
/// trigger words could never be supplied, so it is
/// refused with the original's words.
pub fn checked_trigger_only(trigger_only: bool, keywords: &str) -> Result<bool, MemoryError> {
    if trigger_only && keywords.trim().is_empty() {
        return Err(bad(
            "Add at least one trigger word, or turn off \"Only when triggered\".".to_owned(),
        ));
    }
    Ok(trigger_only)
}

/// One memory's organisation fields, as one value the
/// store validates and writes together. NG25 (sections
/// and per-agent private memory), NG26 (digests and the
/// graph), and NG27 (write hygiene) build on this shape:
/// they add their own fields beside it, never inside it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Organisation {
    /// One of the five categories, stored uppercase.
    pub category: String,
    /// A custom folder name, or None for the built-in
    /// folder named by the category.
    pub folder: Option<String>,
    /// Pinned memories rank first in recall.
    pub pinned: bool,
    /// Disabled memories are never recalled.
    pub enabled: bool,
    /// Trigger keywords, normalized and joined with ", ".
    pub keywords: String,
    /// When true, the memory enters a recall block only
    /// when one of its keywords hits the query. Explicit
    /// listing and search still find it.
    pub trigger_only: bool,
}

impl Default for Organisation {
    /// The organisation an existing flat memory gains on
    /// migration: the FACT category's built-in folder,
    /// unpinned, enabled, no keywords, not trigger-only.
    fn default() -> Self {
        Organisation {
            category: "FACT".to_owned(),
            folder: None,
            pinned: false,
            enabled: true,
            keywords: String::new(),
            trigger_only: false,
        }
    }
}

impl Organisation {
    /// Validate and normalize this organisation under the
    /// caps: the category canonicalized, a built-in folder
    /// name folded into its category, a custom folder name
    /// checked, keywords checked, and the trigger-only
    /// gate applied.
    pub fn checked(self, caps: OrgCaps) -> Result<Organisation, MemoryError> {
        let (category, folder) = folder_target(self.folder.as_deref(), &self.category, caps)?;
        let keywords = checked_keywords(&self.keywords, caps)?;
        let trigger_only = checked_trigger_only(self.trigger_only, &keywords)?;
        Ok(Organisation {
            category,
            folder,
            pinned: self.pinned,
            enabled: self.enabled,
            keywords,
            trigger_only,
        })
    }

    /// Normalize without refusing, for the import road:
    /// an invalid custom folder drops to the built-in
    /// folder, and a trigger-only memory with no keywords
    /// is turned off, as the original's backup merge does.
    pub fn normalized(self) -> Organisation {
        let (category, folder) =
            match folder_target(self.folder.as_deref(), &self.category, OrgCaps::default()) {
                Ok(pair) => pair,
                Err(_) => (category_from_stored(&self.category), None),
            };
        let keywords = normalize_keywords(&self.keywords);
        Organisation {
            category,
            folder,
            pinned: self.pinned,
            enabled: self.enabled,
            trigger_only: self.trigger_only && !keywords.is_empty(),
            keywords,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn caps() -> OrgCaps {
        OrgCaps::default()
    }

    #[test]
    fn built_in_names_map_in_either_form() {
        assert_eq!(built_in_category("Preferences"), Some("PREFERENCE"));
        assert_eq!(built_in_category(" fact "), Some("FACT"));
        assert_eq!(built_in_category("Termux"), None);
        assert_eq!(
            folder_target(Some("decisions"), "FACT", caps()).unwrap(),
            ("DECISION".to_owned(), None)
        );
        assert_eq!(
            folder_target(Some("  Lease   2027 "), "FACT", caps()).unwrap(),
            ("FACT".to_owned(), Some("Lease 2027".to_owned()))
        );
        assert_eq!(
            folder_target(None, "PROFILE", caps()).unwrap(),
            ("PROFILE".to_owned(), None)
        );
    }

    #[test]
    fn folder_names_are_checked_not_silently_changed() {
        assert_eq!(
            checked_folder_name(" Lease 2027 ", caps()).unwrap(),
            "Lease 2027"
        );
        for raw in ["   ", "Facts", "a,b"] {
            assert!(checked_folder_name(raw, caps()).is_err(), "{raw}");
        }
        assert!(checked_folder_name(&"x".repeat(41), caps()).is_err());
        assert_eq!(
            checked_folder_name("Facts", caps())
                .unwrap_err()
                .to_string(),
            "\"Facts\" is already a built-in folder."
        );
        assert!(same_folder(Some("Termux"), Some("termux")));
        assert!(!same_folder(Some("Termux"), None));
    }

    #[test]
    fn keywords_normalize_and_match_whole_words_only() {
        assert_eq!(
            normalize_keywords(" Termux ,dark mode,, TERMUX"),
            "termux, dark mode"
        );
        assert!(keyword_hit("termux", "How do I install Termux packages?"));
        assert!(keyword_hit(
            "dark mode",
            "switch the app to Dark Mode please"
        ));
        assert!(!keyword_hit("adb", "my badbeef build"));
        assert!(!keyword_hit("", "anything"));
        let thirteen = (1..=13)
            .map(|i| format!("w{i}"))
            .collect::<Vec<_>>()
            .join(",");
        assert_eq!(
            checked_keywords(&thirteen, caps()).unwrap_err().to_string(),
            "Use at most 12 trigger words."
        );
    }

    #[test]
    fn trigger_only_needs_a_trigger_word() {
        assert_eq!(
            checked_trigger_only(true, "").unwrap_err().to_string(),
            "Add at least one trigger word, or turn off \"Only when triggered\"."
        );
        assert!(checked_trigger_only(true, "dragon").unwrap());
        assert!(!checked_trigger_only(false, "").unwrap());
    }

    #[test]
    fn organisation_defaults_are_the_migration_defaults() {
        let org = Organisation::default();
        assert_eq!(org.category, "FACT");
        assert_eq!(org.folder, None);
        assert!(!org.pinned);
        assert!(org.enabled);
        assert_eq!(org.keywords, "");
        assert!(!org.trigger_only);
        assert_eq!(folder_label(&org.category, org.folder.as_deref()), "fact");
    }
}
