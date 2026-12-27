//! The server provider shape (HARNESS-PLAN Phase 14, step 1).
//!
//! The user's home computer presents itself to the harness
//! as an API door: an OpenAI-style endpoint on the user's own
//! machine, reached over the user's own networks, with no
//! vendor cloud in the middle. This module owns the pure
//! shaping of that door into a provider catalog entry:
//!
//! - [`ServerConfig`]: the door's tunables, built from the
//!   `server_provider_*` named settings in pa-config. No
//!   address is a literal here or in the settings defaults:
//!   both doors start empty and the user names their own
//!   machine. (The shipped `server-door` preset is a
//!   different, older thing: David's own AlphaFlux front
//!   door, with his addresses as its data. This provider is
//!   the generic home computer door beside it.)
//! - [`shape`]: turns a config into a [`ServerPreset`], an
//!   owned mirror of [`crate::presets::Preset`], checking
//!   each door against the same URL rule every provider door
//!   obeys ([`crate::urlrule`]). A door the rule refuses is
//!   dropped to empty, never handed to the shell, and the
//!   refusal is reported as a diag line. The two standard
//!   doors are the public https door (base) and the tailnet
//!   door (alt); both carry the same header routing in the
//!   shell, exactly like the front door preset's pair.
//!
//! Debugging from birth: [`shape`] returns its diag lines
//! with the shape (plain words, counts and door slots only,
//! never an address, a key, or a payload), and the app core
//! writes them to the diag log when it renders the catalog.
//! Telemetry from birth: the caller emits the
//! [`TELEMETRY_EVENT_SHAPED`] pulse on the run's pulse
//! channel (Beacon, pulse.itak.live/pulse; event name and
//! counts only) beside those diag lines, the same split the
//! prices port uses.

use pa_config::Settings;

use crate::presets::KeyPolicy;
use crate::urlrule;

/// The preset id of the home computer door, stable so a
/// saved provider keeps pointing at it across releases.
pub const SERVER_PRESET_ID: &str = "my-server";

/// The Beacon pulse event name for one shaping of the
/// server provider (counts only beside it, never an
/// address or a payload).
pub const TELEMETRY_EVENT_SHAPED: &str = "server_provider_shaped";

/// The label a blank stored label reads as. It matches the
/// `server_provider_label` setting default, so a settings
/// file that predates Phase 14 still names the door the
/// same way.
pub const DEFAULT_LABEL: &str = "Use my server";

/// The server provider's tunables, read from the
/// `server_provider_*` settings. Built by the app core from
/// settings and handed in, so this crate's rules can be
/// tested without a settings file (the HarnessConfig habit).
#[derive(Debug, Clone, PartialEq)]
pub struct ServerConfig {
    /// The provider is on at all (the
    /// `server_provider_enabled` switch).
    pub enabled: bool,
    /// Display label for the door; blank reads as
    /// [`DEFAULT_LABEL`].
    pub label: String,
    /// The public door: an https base URL, or empty until
    /// the user names their machine.
    pub base_url: String,
    /// The tailnet door: the same machine at its tailnet
    /// address, or empty.
    pub alt_base_url: String,
    /// The stored key policy word: "required", "optional",
    /// or "none"; anything else reads as optional.
    pub key_policy: String,
    /// The model preselected for the door, or empty.
    pub default_model: String,
    /// Window carried for the default model when nothing
    /// publishes one; 0 means unknown.
    pub default_window: u32,
}

impl ServerConfig {
    /// Build the config from the app settings, the one
    /// place the `server_provider_*` names are read.
    pub fn from_settings(s: &Settings) -> ServerConfig {
        ServerConfig {
            enabled: s.server_provider_enabled,
            label: s.server_provider_label.clone(),
            base_url: s.server_provider_base_url.clone(),
            alt_base_url: s.server_provider_alt_base_url.clone(),
            key_policy: s.server_provider_key_policy.clone(),
            default_model: s.server_provider_default_model.clone(),
            default_window: s.server_provider_default_window,
        }
    }

    /// The key policy the stored word names. An unknown
    /// word reads as optional: a home door that turns out
    /// to need a key still works with one saved, and a
    /// keyless door is never blocked by a typo.
    pub fn key_policy(&self) -> KeyPolicy {
        match self.key_policy.trim().to_ascii_lowercase().as_str() {
            "required" => KeyPolicy::Required,
            "none" => KeyPolicy::None,
            _ => KeyPolicy::Optional,
        }
    }
}

/// One shaped server provider: the same fields, in the same
/// order of meaning, as a shipped [`crate::presets::Preset`],
/// but owned, because its values come from settings rather
/// than from shipped data. The app core renders it into the
/// preset catalog JSON beside the shipped presets, so the
/// shell's one preset habit lists it with no shell change.
#[derive(Debug, Clone, PartialEq)]
pub struct ServerPreset {
    /// Stable id ([`SERVER_PRESET_ID`]).
    pub id: &'static str,
    /// Display label (the configured label, never blank).
    pub name: String,
    /// The public door, or empty when unset or refused.
    pub base_url: String,
    /// The tailnet door, or empty when unset or refused.
    pub alt_base_url: String,
    /// Whether this door needs a key.
    pub key_policy: KeyPolicy,
    /// The request wire pin name; a home door speaks the
    /// OpenAI-style chat wire, like llama-server does.
    pub wire: &'static str,
    /// Model preselected for this door, or empty.
    pub default_model: String,
    /// Plain-words rate line; a home door has none.
    pub rate_line: &'static str,
    /// Window of the default model when configured; 0
    /// means unknown.
    pub default_model_window: u32,
    /// Never on the free shelf: the router never walks a
    /// user's own machine as a free door.
    pub free_shelf: bool,
}

/// The outcome of one shaping: the preset when the
/// provider is on, plus the diag lines the shaping
/// produced (door refusals and plaintext warnings, in
/// plain words, with no address in any line).
#[derive(Debug, Clone, PartialEq)]
pub struct ServerShape {
    /// The catalog entry, or `None` when the provider is
    /// switched off.
    pub preset: Option<ServerPreset>,
    /// Diag lines for the caller to log, in order.
    pub diag_lines: Vec<String>,
    /// How many of the two doors survived the URL rule
    /// (0, 1, or 2), for the telemetry count beside
    /// [`TELEMETRY_EVENT_SHAPED`].
    pub doors_kept: u32,
}

/// Check one configured door and keep it only if the URL
/// rule allows it. Returns the kept address (empty when
/// unset or refused) and pushes at most one diag line.
fn shape_door(raw: &str, slot: &str, diag_lines: &mut Vec<String>) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    let verdict = urlrule::check(trimmed);
    if !verdict.ok {
        diag_lines.push(format!(
            "server provider: the {slot} door was refused and left out of the catalog: {}",
            verdict.reason
        ));
        return String::new();
    }
    if verdict.plaintext_warning {
        diag_lines.push(format!(
            "server provider: the {slot} door uses plain HTTP on a trusted network: {}",
            verdict.reason
        ));
    }
    trimmed.to_owned()
}

/// Shape the server provider from its config. Pure: no
/// settings file, no socket, no clock.
pub fn shape(config: &ServerConfig) -> ServerShape {
    if !config.enabled {
        return ServerShape {
            preset: None,
            diag_lines: vec![
                "server provider: off by its named switch, left out of the catalog".to_owned(),
            ],
            doors_kept: 0,
        };
    }
    let mut diag_lines = Vec::new();
    let base_url = shape_door(&config.base_url, "public", &mut diag_lines);
    let alt_base_url = shape_door(&config.alt_base_url, "tailnet", &mut diag_lines);
    let doors_kept = u32::from(!base_url.is_empty()) + u32::from(!alt_base_url.is_empty());
    let name = {
        let label = config.label.trim();
        if label.is_empty() {
            DEFAULT_LABEL.to_owned()
        } else {
            label.to_owned()
        }
    };
    if doors_kept == 0 {
        diag_lines.push("server provider: listed in the catalog with no door address yet; the user names their home computer in the server address settings".to_owned());
    }
    ServerShape {
        preset: Some(ServerPreset {
            id: SERVER_PRESET_ID,
            name,
            base_url,
            alt_base_url,
            key_policy: config.key_policy(),
            wire: "CHAT_COMPLETIONS",
            default_model: config.default_model.trim().to_owned(),
            rate_line: "",
            default_model_window: config.default_window,
            free_shelf: false,
        }),
        diag_lines,
        doors_kept,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config() -> ServerConfig {
        ServerConfig {
            enabled: true,
            label: "Use my server".to_owned(),
            base_url: String::new(),
            alt_base_url: String::new(),
            key_policy: "optional".to_owned(),
            default_model: String::new(),
            default_window: 0,
        }
    }

    #[test]
    fn disabled_provider_shapes_to_nothing() {
        let mut c = config();
        c.enabled = false;
        let shaped = shape(&c);
        assert!(shaped.preset.is_none());
        assert_eq!(shaped.doors_kept, 0);
        assert_eq!(shaped.diag_lines.len(), 1);
    }

    #[test]
    fn unconfigured_provider_is_listed_with_no_doors() {
        // Like the shipped custom preset: a catalog entry
        // with empty doors is how the picker offers it
        // before the user names their machine.
        let shaped = shape(&config());
        let p = shaped.preset.expect("listed");
        assert_eq!(p.id, "my-server");
        assert_eq!(p.name, "Use my server");
        assert_eq!(p.base_url, "");
        assert_eq!(p.alt_base_url, "");
        assert_eq!(p.key_policy, KeyPolicy::Optional);
        assert_eq!(p.wire, "CHAT_COMPLETIONS");
        assert!(!p.free_shelf);
        assert_eq!(shaped.doors_kept, 0);
    }

    #[test]
    fn both_standard_doors_are_kept() {
        let mut c = config();
        c.base_url = "https://pc.example.org/v1".to_owned();
        c.alt_base_url = "http://100.69.46.95:18090/v1".to_owned();
        let shaped = shape(&c);
        let p = shaped.preset.expect("listed");
        assert_eq!(p.base_url, "https://pc.example.org/v1");
        assert_eq!(p.alt_base_url, "http://100.69.46.95:18090/v1");
        assert_eq!(shaped.doors_kept, 2);
        // The tailnet door carries the plaintext warning
        // line; the https door is silent. No line carries
        // an address.
        assert_eq!(shaped.diag_lines.len(), 1);
        assert!(shaped.diag_lines[0].contains("tailnet"));
        assert!(!shaped.diag_lines[0].contains("100.69"));
    }

    #[test]
    fn refused_door_is_dropped_not_handed_on() {
        let mut c = config();
        c.base_url = "http://example.com/v1".to_owned();
        let shaped = shape(&c);
        let p = shaped.preset.expect("listed");
        assert_eq!(p.base_url, "");
        assert_eq!(shaped.doors_kept, 0);
        assert!(shaped
            .diag_lines
            .iter()
            .any(|l| l.contains("public") && l.contains("refused")));
        assert!(shaped.diag_lines.iter().all(|l| !l.contains("example.com")));
    }

    #[test]
    fn key_policy_words_and_fallback() {
        let mut c = config();
        c.key_policy = "required".to_owned();
        assert_eq!(shape(&c).preset.unwrap().key_policy, KeyPolicy::Required);
        c.key_policy = "none".to_owned();
        assert_eq!(shape(&c).preset.unwrap().key_policy, KeyPolicy::None);
        c.key_policy = "bogus".to_owned();
        assert_eq!(shape(&c).preset.unwrap().key_policy, KeyPolicy::Optional);
    }

    #[test]
    fn blank_label_reads_as_the_shipped_label() {
        let mut c = config();
        c.label = "  ".to_owned();
        assert_eq!(shape(&c).preset.unwrap().name, "Use my server");
        c.label = "Garage PC".to_owned();
        assert_eq!(shape(&c).preset.unwrap().name, "Garage PC");
    }

    #[test]
    fn config_reads_the_named_settings() {
        let s = Settings {
            server_provider_label: "Den machine".to_owned(),
            server_provider_base_url: "https://den.example.org/v1".to_owned(),
            server_provider_default_window: 65_536,
            ..Settings::default()
        };
        let c = ServerConfig::from_settings(&s);
        let p = shape(&c).preset.unwrap();
        assert_eq!(p.name, "Den machine");
        assert_eq!(p.base_url, "https://den.example.org/v1");
        assert_eq!(p.default_model_window, 65_536);
    }
}
