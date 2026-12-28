//! The transcription road choice: which door turns speech
//! into text.
//!
//! Two roads exist on paper. The server road is built in
//! this release: David's own whisper.cpp door. The on-device
//! road is Phase 13 part two and is not built; it is a real
//! value here so the setting, the gate, and the surfaces can
//! all name it honestly today.

use pa_config::Settings;

/// Which transcription road a setting value names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Road {
    /// The whisper.cpp server door (tailnet or its public
    /// twin). Built in Phase 13 part one.
    Server,
    /// Offline Whisper on the phone itself. Phase 13 part
    /// two; not built in this release.
    OnDevice,
}

/// Read the `transcription_road` setting value. Returns the
/// road and whether the value was recognized: an unknown
/// value falls back to the server road with `false`, so the
/// caller can say the setting was not understood instead of
/// silently running with it.
pub fn road_from_setting(value: &str) -> (Road, bool) {
    match value.trim() {
        "server" => (Road::Server, true),
        "on_device" => (Road::OnDevice, true),
        _ => (Road::Server, false),
    }
}

/// The door address in effect: the public twin when
/// `transcription_use_public` is on, the tailnet door
/// otherwise.
pub fn active_url(s: &Settings) -> &str {
    if s.transcription_use_public {
        &s.transcription_public_url
    } else {
        &s.transcription_server_url
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_values_are_recognized() {
        assert_eq!(road_from_setting("server"), (Road::Server, true));
        assert_eq!(road_from_setting("on_device"), (Road::OnDevice, true));
    }

    #[test]
    fn unknown_value_falls_back_to_server_unrecognized() {
        assert_eq!(road_from_setting("carrier_pigeon"), (Road::Server, false));
        assert_eq!(road_from_setting(""), (Road::Server, false));
    }

    #[test]
    fn active_url_follows_the_public_switch() {
        let mut s = Settings::default();
        assert_eq!(active_url(&s), "http://100.69.46.95:19417");
        s.transcription_use_public = true;
        assert_eq!(active_url(&s), "https://omi.itak.live");
    }
}
