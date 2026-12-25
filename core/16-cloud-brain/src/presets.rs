//! The shipped provider preset catalog, as data.
//!
//! A preset is one ready-made door: a display name, the base
//! URL of an OpenAI-compatible endpoint, an optional alternate
//! base URL (the same door reached another way), whether that
//! door needs an API key, the model to preselect, and a plain
//! rate line for free doors. The Java shell renders this list;
//! it owns no copy of the values.

/// Whether a door needs an API key before it will answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyPolicy {
    /// No request goes out without a key.
    Required,
    /// A key is accepted but the door also answers without one.
    Optional,
    /// The door takes no key at all.
    None,
}

impl KeyPolicy {
    /// The wire word the shell switches on:
    /// "required", "optional", or "none".
    pub fn as_str(&self) -> &'static str {
        match self {
            KeyPolicy::Required => "required",
            KeyPolicy::Optional => "optional",
            KeyPolicy::None => "none",
        }
    }
}

/// One shipped provider preset. Empty strings mean "no value":
/// no alternate door, no preselected model, no rate line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Preset {
    /// Stable id the shell stores with a saved provider.
    pub id: &'static str,
    /// Display name.
    pub name: &'static str,
    /// Base URL of the OpenAI-compatible endpoint.
    pub base_url: &'static str,
    /// The same door at another address, or "".
    pub alt_base_url: &'static str,
    /// Whether this door needs a key.
    pub key_policy: KeyPolicy,
    /// The request wire this door speaks, as a
    /// [`crate::wire::Wire`] pin name (NG10 R3: the wire
    /// is a property of the provider, chosen by preset or
    /// in the provider form). Every shipped preset today
    /// is a chat door; the field exists so a preset can
    /// ship typed the day a native door joins the catalog,
    /// and so the shell's form can carry the word through.
    pub wire: &'static str,
    /// Model preselected for this door, or "".
    pub default_model: &'static str,
    /// Plain-words rate line for free doors, or "".
    pub rate_line: &'static str,
    /// Context window, in tokens, of the preset's default
    /// model when a window is published for it; 0 means
    /// unknown, and an unknown window is never treated as
    /// too small by the router.
    pub default_model_window: u32,
    /// True when this preset is one of the free doors the
    /// router walks as the free shelf.
    pub free_shelf: bool,
}

/// The shipped catalog, in display order.
pub const PRESETS: &[Preset] = &[
    Preset {
        id: "server-door",
        name: "AlphaFlux server door",
        base_url: "https://ai.itak.live/v1",
        alt_base_url: "http://100.69.46.95:18090/v1",
        key_policy: KeyPolicy::Required,
        wire: "CHAT_COMPLETIONS",
        default_model: "",
        rate_line: "",
        default_model_window: 0,
        free_shelf: false,
    },
    Preset {
        id: "custom",
        name: "Custom endpoint",
        base_url: "",
        alt_base_url: "",
        key_policy: KeyPolicy::Optional,
        wire: "CHAT_COMPLETIONS",
        default_model: "",
        rate_line: "",
        default_model_window: 0,
        free_shelf: false,
    },
    Preset {
        id: "ollama",
        name: "Ollama (local)",
        base_url: "http://localhost:11434/v1",
        alt_base_url: "",
        key_policy: KeyPolicy::None,
        wire: "CHAT_COMPLETIONS",
        default_model: "",
        rate_line: "",
        default_model_window: 0,
        free_shelf: false,
    },
    Preset {
        id: "lmstudio",
        name: "LM Studio",
        base_url: "http://localhost:1234/v1",
        alt_base_url: "",
        key_policy: KeyPolicy::None,
        wire: "CHAT_COMPLETIONS",
        default_model: "",
        rate_line: "",
        default_model_window: 0,
        free_shelf: false,
    },
    Preset {
        id: "harness",
        name: "Harness",
        base_url: "https://opencode.ai/zen/v1",
        alt_base_url: "",
        key_policy: KeyPolicy::Optional,
        wire: "CHAT_COMPLETIONS",
        default_model: "kilo-auto/free",
        rate_line: "",
        default_model_window: 256_000,
        free_shelf: true,
    },
];

/// The whole shipped catalog, in display order.
pub fn presets() -> &'static [Preset] {
    PRESETS
}

/// One preset by id, or `None` for an id we do not ship.
pub fn by_id(id: &str) -> Option<&'static Preset> {
    PRESETS.iter().find(|p| p.id == id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_has_the_five_shipped_presets_in_order() {
        let ids: Vec<&str> = presets().iter().map(|p| p.id).collect();
        assert_eq!(
            ids,
            ["server-door", "custom", "ollama", "lmstudio", "harness"]
        );
    }

    #[test]
    fn server_door_points_at_both_addresses() {
        let p = by_id("server-door").expect("server door ships");
        assert_eq!(p.name, "AlphaFlux server door");
        assert_eq!(p.base_url, "https://ai.itak.live/v1");
        assert_eq!(p.alt_base_url, "http://100.69.46.95:18090/v1");
        assert_eq!(p.key_policy, KeyPolicy::Required);
        assert_eq!(p.default_model, "");
    }

    #[test]
    fn harness_preset_is_the_pooled_free_door() {
        // Kilo and Pollinations stopped being separate
        // presets in 0.36.12: the harness pool (harness_pool)
        // routes between them behind this one door.
        let harness = by_id("harness").expect("harness ships");
        assert_eq!(harness.name, "Harness");
        assert_eq!(harness.base_url, "https://opencode.ai/zen/v1");
        assert_eq!(harness.alt_base_url, "");
        assert_eq!(harness.key_policy, KeyPolicy::Optional);
        assert_eq!(harness.default_model, "kilo-auto/free");
        assert_eq!(harness.rate_line, "");
        assert_eq!(by_id("kilo"), None);
        assert_eq!(by_id("pollinations"), None);
    }

    #[test]
    fn local_doors_need_no_key() {
        for id in ["ollama", "lmstudio"] {
            let p = by_id(id).expect("local door ships");
            assert_eq!(p.key_policy, KeyPolicy::None, "{id}");
            assert!(p.base_url.starts_with("http://localhost:"), "{id}");
        }
        assert_eq!(by_id("custom").unwrap().key_policy, KeyPolicy::Optional);
        assert_eq!(by_id("nope"), None);
    }

    #[test]
    fn free_shelf_marks_only_harness() {
        let shelf: Vec<&str> = presets()
            .iter()
            .filter(|p| p.free_shelf)
            .map(|p| p.id)
            .collect();
        assert_eq!(shelf, ["harness"]);
        for id in ["server-door", "custom", "ollama", "lmstudio"] {
            assert!(!by_id(id).unwrap().free_shelf, "{id}");
        }
    }

    #[test]
    fn default_model_windows_only_where_published() {
        // The plan names kilo-auto/free as a 256K window.
        assert_eq!(by_id("harness").unwrap().default_model_window, 256_000);
        // No other preset publishes a window: 0 means unknown,
        // never an invented number.
        for id in ["server-door", "custom", "ollama", "lmstudio"] {
            assert_eq!(by_id(id).unwrap().default_model_window, 0, "{id}");
        }
    }

    #[test]
    fn key_policy_wire_words() {
        assert_eq!(KeyPolicy::Required.as_str(), "required");
        assert_eq!(KeyPolicy::Optional.as_str(), "optional");
        assert_eq!(KeyPolicy::None.as_str(), "none");
    }
}
