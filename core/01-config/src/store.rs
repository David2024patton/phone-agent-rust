//! Loading and saving [`Settings`] as a JSON override file.

use std::path::Path;

use crate::settings::Settings;

impl Settings {
    /// Load settings from a JSON override file at `path`.
    ///
    /// A missing file, an unreadable file, or bad JSON all mean
    /// plain defaults; this never panics, matching the Java app,
    /// which always ran on its compiled-in values. Fields the file
    /// does name override the matching defaults; fields it leaves
    /// out keep their defaults.
    pub fn load_or_default(path: &Path) -> Settings {
        let Ok(text) = std::fs::read_to_string(path) else {
            return Settings::default();
        };
        serde_json::from_str(&text).unwrap_or_default()
    }

    /// Write the full settings set to `path` as pretty JSON, so a
    /// dashboard or settings screen can read and edit it.
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        let text = serde_json::to_string_pretty(self)
            .expect("Settings always serializes: it is plain data");
        std::fs::write(path, text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_path(tag: &str) -> std::path::PathBuf {
        std::env::temp_dir().join(format!(
            "pa-config-test-{}-{}.json",
            std::process::id(),
            tag
        ))
    }

    #[test]
    fn load_missing_file_gives_defaults() {
        let path = temp_path("missing");
        let _ = std::fs::remove_file(&path);
        assert_eq!(Settings::load_or_default(&path), Settings::default());
    }

    #[test]
    fn load_bad_json_gives_defaults() {
        let path = temp_path("bad");
        std::fs::write(&path, "{not json").unwrap();
        let loaded = Settings::load_or_default(&path);
        let _ = std::fs::remove_file(&path);
        assert_eq!(loaded, Settings::default());
    }

    #[test]
    fn load_partial_overrides_keep_other_defaults() {
        let path = temp_path("partial");
        std::fs::write(&path, r#"{"max_tokens": 2048, "sampler_temp": 0.2}"#).unwrap();
        let loaded = Settings::load_or_default(&path);
        let _ = std::fs::remove_file(&path);
        assert_eq!(loaded.max_tokens, 2048);
        assert_eq!(loaded.sampler_temp, 0.2);
        assert_eq!(loaded.n_ctx, Settings::default().n_ctx);
        assert_eq!(loaded.pulse_url, Settings::default().pulse_url);
    }

    #[test]
    fn save_then_load_round_trips() {
        let path = temp_path("roundtrip");
        let s = Settings {
            queue_cap: 7,
            system_prompt: "changed".to_owned(),
            ..Settings::default()
        };
        s.save(&path).unwrap();
        let loaded = Settings::load_or_default(&path);
        let _ = std::fs::remove_file(&path);
        assert_eq!(loaded, s);
    }

    #[test]
    fn save_writes_pretty_json() {
        let path = temp_path("pretty");
        Settings::default().save(&path).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        let _ = std::fs::remove_file(&path);
        assert!(text.contains("\n  \"pulse_url\": \"https://pulse.itak.live/pulse\""));
        assert!(text.contains("\"fit_comfort\": 0.55"));
    }
}
