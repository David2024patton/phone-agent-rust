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
        default_model: "",
        rate_line: "",
        default_model_window: 0,
        free_shelf: false,
    },
    Preset {
        id: "kilo",
        name: "Kilo (free)",
        base_url: "https://api.kilo.ai/api/gateway",
        alt_base_url: "",
        key_policy: KeyPolicy::None,
        default_model: "kilo-auto/free",
        rate_line: "Free \u{b7} about 200 requests/hour per IP",
        default_model_window: 256_000,
        free_shelf: true,
    },
    Preset {
        id: "pollinations",
        name: "Pollinations (free)",
        base_url: "https://text.pollinations.ai/openai",
        alt_base_url: "",
        key_policy: KeyPolicy::None,
        default_model: "openai-fast",
        rate_line: "Free \u{b7} about 4 requests/minute per IP",
        default_model_window: 0,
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
    fn catalog_has_the_six_shipped_presets_in_order() {
        let ids: Vec<&str> = presets().iter().map(|p| p.id).collect();
        assert_eq!(
            ids,
            [
                "server-door",
                "custom",
                "ollama",
                "lmstudio",
                "kilo",
                "pollinations"
            ]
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
    fn free_doors_carry_model_and_rate_line() {
        let kilo = by_id("kilo").expect("kilo ships");
        assert_eq!(kilo.base_url, "https://api.kilo.ai/api/gateway");
        assert_eq!(kilo.key_policy, KeyPolicy::None);
        assert_eq!(kilo.default_model, "kilo-auto/free");
        assert!(kilo.rate_line.contains("200 requests/hour"));

        let poll = by_id("pollinations").expect("pollinations ships");
        assert_eq!(poll.base_url, "https://text.pollinations.ai/openai");
        assert_eq!(poll.default_model, "openai-fast");
        assert!(poll.rate_line.contains("4 requests/minute"));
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
    fn free_shelf_marks_only_the_two_free_doors() {
        let shelf: Vec<&str> = presets()
            .iter()
            .filter(|p| p.free_shelf)
            .map(|p| p.id)
            .collect();
        assert_eq!(shelf, ["kilo", "pollinations"]);
        for id in ["server-door", "custom", "ollama", "lmstudio"] {
            assert!(!by_id(id).unwrap().free_shelf, "{id}");
        }
    }

    #[test]
    fn default_model_windows_only_where_published() {
        // The plan names kilo-auto/free as a 256K window.
        assert_eq!(by_id("kilo").unwrap().default_model_window, 256_000);
        // Pollinations publishes no window for openai-fast, and
        // no other preset publishes one either: 0 means unknown,
        // never an invented number.
        for id in [
            "server-door",
            "custom",
            "ollama",
            "lmstudio",
            "pollinations",
        ] {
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
