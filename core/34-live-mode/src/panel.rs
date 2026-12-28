//! The floating assistant panel and the assistant
//! availability check.
//!
//! The original's panel (assistant/AssistantPanel.kt)
//! is a VoiceInteractionSession window shown over the
//! current app, not a draw-over-other-apps overlay:
//! no SYSTEM_ALERT_WINDOW is requested anywhere. It
//! carries a drag handle, suggestions, a text input,
//! a voice line, a model line, the running turn, the
//! answer, and a screen preview. This file holds the
//! panel's decision state: what a send does, when the
//! screen rides along, and how the panel opens and
//! closes. The session window itself is the shell's.
//!
//! The availability half is the original's
//! AssistantCheck: device facts in, a verdict out,
//! plus the plain-English report that goes into bug
//! reports.

/// What the phone says about letting this app be its
/// digital assistant. The original's AssistantFacts.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct AssistantFacts {
    /// The app currently holds the assistant role.
    pub active: bool,
    /// The phone declares the voice recognizers
    /// feature; Android starts a voice assistant
    /// service only when it does.
    pub voice_feature: bool,
    /// Whether the assistant role can be held on this
    /// phone; None before Android 10, which has no
    /// roles.
    pub role_available: Option<bool>,
    /// False inside a work profile, a secure folder,
    /// or a second space.
    pub main_profile: bool,
    /// A low RAM phone.
    pub low_ram: bool,
    /// Device maker, for the report.
    pub manufacturer: String,
    /// Device brand, for the report.
    pub brand: String,
    /// Device model, for the report.
    pub model: String,
    /// Android release, for the report.
    pub release: String,
    /// Android API level, for the report.
    pub sdk: i64,
}

/// The availability verdict. The original's
/// AssistantAvailability, same five outcomes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum AssistantAvailability {
    /// The app is the chosen assistant.
    Active,
    /// The phone does not let other apps be the
    /// assistant.
    Unsupported,
    /// Installed outside the main profile, where no
    /// app can be the assistant.
    OtherProfile,
    /// Supported and not picked yet, on a Samsung
    /// phone whose path we know.
    PickSamsung,
    /// Supported and not picked yet, anywhere else.
    Pick,
}

impl AssistantAvailability {
    /// The plain spelling for the report and the
    /// surface.
    pub fn as_str(&self) -> &'static str {
        match self {
            AssistantAvailability::Active => "active",
            AssistantAvailability::Unsupported => "unsupported",
            AssistantAvailability::OtherProfile => "other_profile",
            AssistantAvailability::PickSamsung => "pick_samsung",
            AssistantAvailability::Pick => "pick",
        }
    }
}

/// The verdict for one set of facts. A profile cannot
/// hold the role either, so that explanation wins
/// over the plain unsupported one, the original's
/// order.
pub fn availability(facts: &AssistantFacts) -> AssistantAvailability {
    if facts.active {
        return AssistantAvailability::Active;
    }
    if !facts.main_profile {
        return AssistantAvailability::OtherProfile;
    }
    if !facts.voice_feature || facts.role_available == Some(false) {
        return AssistantAvailability::Unsupported;
    }
    if facts.manufacturer.eq_ignore_ascii_case("samsung") {
        return AssistantAvailability::PickSamsung;
    }
    AssistantAvailability::Pick
}

/// The plain-English report, pasted into bug reports
/// on purpose, the original's shape with our name.
pub fn report(facts: &AssistantFacts, app_version: &str) -> String {
    fn yes_no(value: bool) -> &'static str {
        if value {
            "yes"
        } else {
            "no"
        }
    }
    let role = match facts.role_available {
        Some(value) => yes_no(value).to_owned(),
        None => "not on this Android version".to_owned(),
    };
    format!(
        "Alpha83 assistant check\n\
         App version: {app_version}\n\
         Phone: {} {} (brand {})\n\
         Android: {} (API {})\n\
         Result: {}\n\
         Set as assistant: {}\n\
         Voice assistant feature: {}\n\
         Assistant role available: {}\n\
         Main profile: {}\n\
         Low RAM phone: {}",
        facts.manufacturer,
        facts.model,
        facts.brand,
        facts.release,
        facts.sdk,
        availability(facts).as_str(),
        yes_no(facts.active),
        yes_no(facts.voice_feature),
        role,
        yes_no(facts.main_profile),
        yes_no(facts.low_ram),
    )
}

/// The panel's decision state.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct PanelState {
    /// The panel window is on screen.
    pub visible: bool,
    /// The draft in the panel's text field.
    pub draft: String,
    /// The voice line is listening.
    pub listening: bool,
    /// The screen rides along with the next send.
    pub with_screen: bool,
    /// The last line the panel sent, if any.
    pub last_sent: Option<String>,
    /// How many lines this panel showing has sent.
    pub sent_count: u32,
}

impl Default for PanelState {
    fn default() -> Self {
        Self::new()
    }
}

/// What a panel send does, decided here so the shell
/// only carries it out.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct PanelSend {
    /// The line to send.
    pub text: String,
    /// The line was spoken rather than typed.
    pub spoken: bool,
    /// The screen rides along as context.
    pub with_screen: bool,
}

impl PanelState {
    /// A fresh, hidden panel.
    pub fn new() -> Self {
        Self {
            visible: false,
            draft: String::new(),
            listening: false,
            with_screen: false,
            last_sent: None,
            sent_count: 0,
        }
    }

    /// The assistant was invoked: show the panel with
    /// a clean count for this showing.
    pub fn show(&mut self) {
        self.visible = true;
        self.sent_count = 0;
    }

    /// The panel was dismissed: hide it and stop
    /// listening.
    pub fn hide(&mut self) {
        self.visible = false;
        self.listening = false;
    }

    /// Set the draft as the user types or dictates.
    pub fn set_draft(&mut self, text: &str) {
        self.draft = text.to_owned();
    }

    /// The voice line started or stopped listening.
    pub fn set_listening(&mut self, on: bool) {
        self.listening = on;
    }

    /// The screen context toggle for the next send.
    pub fn set_with_screen(&mut self, on: bool) {
        self.with_screen = on;
    }

    /// Send the current draft. An empty draft sends
    /// nothing, the panel's rule. A spoken send is
    /// one whose text came from the voice line.
    pub fn send(&mut self, spoken: bool) -> Option<PanelSend> {
        let text = self.draft.trim().to_owned();
        if text.is_empty() || !self.visible {
            return None;
        }
        let send = PanelSend {
            text: text.clone(),
            spoken,
            with_screen: self.with_screen,
        };
        self.last_sent = Some(text);
        self.sent_count += 1;
        self.draft = String::new();
        self.listening = false;
        Some(send)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn facts() -> AssistantFacts {
        AssistantFacts {
            active: false,
            voice_feature: true,
            role_available: Some(true),
            main_profile: true,
            low_ram: false,
            manufacturer: "Google".to_owned(),
            brand: "google".to_owned(),
            model: "Pixel".to_owned(),
            release: "14".to_owned(),
            sdk: 34,
        }
    }

    #[test]
    fn verdicts_follow_the_original_order() {
        let mut f = facts();
        assert_eq!(availability(&f), AssistantAvailability::Pick);
        f.manufacturer = "samsung".to_owned();
        assert_eq!(availability(&f), AssistantAvailability::PickSamsung);
        f.main_profile = false;
        assert_eq!(availability(&f), AssistantAvailability::OtherProfile);
        f.main_profile = true;
        f.voice_feature = false;
        assert_eq!(availability(&f), AssistantAvailability::Unsupported);
        f.active = true;
        f.voice_feature = true;
        assert_eq!(availability(&f), AssistantAvailability::Active);
    }

    #[test]
    fn report_is_plain_and_complete() {
        let text = report(&facts(), "0.36.89");
        assert!(text.starts_with("Alpha83 assistant check"));
        assert!(text.contains("Result: pick"));
        assert!(text.contains("Android: 14 (API 34)"));
    }

    #[test]
    fn panel_send_rules() {
        let mut panel = PanelState::new();
        assert!(panel.send(false).is_none());
        panel.show();
        panel.set_draft("  hello there ");
        panel.set_with_screen(true);
        let send = panel.send(true).expect("send");
        assert_eq!(send.text, "hello there");
        assert!(send.spoken);
        assert!(send.with_screen);
        assert_eq!(panel.sent_count, 1);
        assert!(panel.draft.is_empty());
        panel.hide();
        assert!(!panel.visible);
        assert!(!panel.listening);
    }
}
