//! Truthful capability self-description (0.36.63).
//!
//! The line the model may use to answer "what can
//! you do" or "what access do you have" is built
//! here, from the tool families actually installed
//! for this run and from the availability flags the
//! shell reports at begin. Nothing else may source
//! a capability claim: a family that is not in the
//! run is not named, and the phone acting families
//! (perception, actions) are claimed only when
//! their live availability flag says the surface is
//! actually up in this run. An app name (Gmail,
//! WhatsApp, Maps, and the rest) is never a
//! capability by itself: opening an app is claimed
//! only as the generic open_app or launch_app tool
//! wording, only when that tool family is present
//! and, for launch_app, only when the actions
//! surface is available.

/// Live availability the shell reports at begin.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Availability {
    /// The accessibility eyes are on, so the
    /// perception surface can read the screen.
    pub perception_available: bool,
    /// The actions surface can act (its host read
    /// answered and the surface is not the capsule
    /// without its transport), so launch_app and the
    /// gestures are live.
    pub actions_available: bool,
    /// A virtual display session is active in this
    /// run, so background work on the second screen
    /// is live.
    pub virtual_display_available: bool,
}

/// One family's plain capability phrase, or None
/// when the family names no claimable capability.
/// Unknown families return None: they are never
/// claimed from a guess.
fn phrase_for(family: &str, availability: Availability) -> Option<String> {
    match family {
        "chat_tools" => Some(
            "chat tools (drafts unsent, alarms, reminders, clock, location, and open_app, which verifies the foreground before claiming an app open)"
                .to_string(),
        ),
        "perception" if availability.perception_available => Some(
            "perception tools (read the screen, name the app in front)".to_string(),
        ),
        "perception" => None,
        "actions" if availability.actions_available => Some(
            "action tools (tap, scroll, swipe, type, system buttons, launch_app with foreground verification)".to_string(),
        ),
        "actions" => None,
        "virtual_display" if availability.virtual_display_available => Some(
            "the active virtual display session (second screen work)".to_string(),
        ),
        "virtual_display" => None,
        "workspace" => Some(
            "workspace tools (files)".to_string(),
        ),
        "memory" => Some("memory tools".to_string()),
        "skills" => Some("playbook tools".to_string()),
        "github" => Some("GitHub tools".to_string()),
        "gitlab" => Some("GitLab tools".to_string()),
        "forgejo" => Some("Forgejo tools".to_string()),
        "bitbucket" => Some("Bitbucket tools".to_string()),
        "azuredevops" => Some("Azure DevOps tools".to_string()),
        "sourcehut" => Some("SourceHut tools".to_string()),
        _ => None,
    }
}

/// Build the self-description line for one run from
/// its installed tool families (the begin call's
/// tool_families names) and its live availability.
/// The line always carries the honesty rule itself,
/// so a model answering from it cannot promote an
/// unlisted app or ability into a claim.
pub fn capability_line(families: &[(String, u64)], availability: Availability) -> String {
    let mut phrases: Vec<String> = Vec::new();
    for (name, _) in families {
        if let Some(phrase) = phrase_for(name, availability) {
            if !phrases.contains(&phrase) {
                phrases.push(phrase);
            }
        }
    }
    if phrases.is_empty() {
        return "Capabilities in this run: none. No tool families are installed, so you can only talk. Do not claim you can open or use any app, send anything, or change anything.".to_string();
    }
    format!(
        "Capabilities in this run (only these, from the tools installed for this run): {}. Do not claim any other app, ability, or access, and claim an action done only when its tool result verified it.",
        phrases.join("; ")
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fams(names: &[&str]) -> Vec<(String, u64)> {
        names.iter().map(|n| (n.to_string(), 100)).collect()
    }

    #[test]
    fn no_families_means_no_capability_claims() {
        let line = capability_line(&[], Availability::default());
        assert!(line.contains("only talk"), "{line}");
        assert!(
            line.contains("Do not claim you can open or use any app"),
            "{line}"
        );
    }

    #[test]
    fn chat_only_run_names_no_unbacked_apps() {
        let line = capability_line(&fams(&["chat_tools"]), Availability::default());
        assert!(line.contains("open_app"), "{line}");
        for banned in ["WhatsApp", "Gmail", "send messages", "perception tools"] {
            assert!(!line.contains(banned), "{banned} in: {line}");
        }
    }

    #[test]
    fn perception_and_actions_claim_only_when_available() {
        let off = capability_line(&fams(&["perception", "actions"]), Availability::default());
        assert!(!off.contains("read the screen"), "{off}");
        assert!(!off.contains("action tools"), "{off}");
        let on = capability_line(
            &fams(&["perception", "actions"]),
            Availability {
                perception_available: true,
                actions_available: true,
                virtual_display_available: false,
            },
        );
        assert!(on.contains("read the screen"), "{on}");
        assert!(
            on.contains("launch_app with foreground verification"),
            "{on}"
        );
        assert!(!on.contains("second screen"), "{on}");
    }

    #[test]
    fn unknown_families_are_never_claimed() {
        let line = capability_line(&fams(&["teleportation"]), Availability::default());
        assert!(line.contains("only talk"), "{line}");
    }

    #[test]
    fn virtual_display_claims_only_when_a_session_is_active() {
        let off = capability_line(&fams(&["virtual_display"]), Availability::default());
        assert!(off.contains("only talk"), "{off}");
        let on = capability_line(
            &fams(&["virtual_display"]),
            Availability {
                virtual_display_available: true,
                ..Availability::default()
            },
        );
        assert!(on.contains("second screen"), "{on}");
    }
}
