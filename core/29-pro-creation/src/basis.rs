//! The research basis of one proposal (Phase 22 addendum
//! three): the creation skill researches the specialty
//! first, distills the findings into the draft, and shows
//! the basis in the proposal or the creation note.
//!
//! Research rides the creating Pro's Web capability: the
//! "web" name in CAPABILITIES on the Pro record in
//! core/15-pals. A creator without it cannot research, and
//! the basis says so plainly: the proposal is marked
//! unresearched and the draft is presented as built from
//! the creator's own knowledge, nothing more. The skill
//! never presents an unresearched draft as a researched
//! one, so a creator with the capability but no findings
//! to show is marked unresearched too.

use pa_pals::Pal;

/// The Web capability name on a Pal record.
pub const WEB_CAPABILITY: &str = "web";

/// One proposal's research basis: whether research
/// happened, and the short note that rides with the
/// proposal. The basis is shown, not stored on the Pro.
#[derive(Debug, Clone, PartialEq)]
pub struct ResearchBasis {
    /// True only when the creator carried the Web
    /// capability and findings were supplied.
    pub researched: bool,
    /// The basis note, capped by the caller at the
    /// pro_creation_basis_max_chars setting.
    pub note: String,
}

impl ResearchBasis {
    /// Assess a basis from the creating Pro and the
    /// findings text the research produced (empty when
    /// the research produced nothing to show). The note
    /// is trimmed to `max_chars` characters.
    pub fn assess(creator: &Pal, findings: &str, max_chars: u32) -> ResearchBasis {
        let has_web = creator.capabilities.iter().any(|c| c == WEB_CAPABILITY);
        let findings = findings.trim();
        if has_web && !findings.is_empty() {
            ResearchBasis {
                researched: true,
                note: cap_chars(&format!("Researched: {findings}"), max_chars),
            }
        } else if has_web {
            ResearchBasis {
                researched: false,
                note: cap_chars(
                    "Unresearched: the creating Pro has Web access but the \
                     research produced no findings to show, so this draft \
                     is built from the creator's own knowledge, nothing more.",
                    max_chars,
                ),
            }
        } else {
            ResearchBasis {
                researched: false,
                note: cap_chars(
                    "Unresearched: the creating Pro has no Web capability, \
                     so the creation skill could not research this \
                     specialty. This draft is built from the creator's \
                     own knowledge, nothing more.",
                    max_chars,
                ),
            }
        }
    }

    /// The one-line marking the proposal and the creation
    /// note carry: the basis note itself, which already
    /// opens with Researched or Unresearched.
    pub fn marking(&self) -> &str {
        &self.note
    }
}

fn cap_chars(text: &str, max_chars: u32) -> String {
    let max = max_chars as usize;
    if max == 0 || text.chars().count() <= max {
        return text.to_owned();
    }
    text.chars().take(max).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn creator(capabilities: &[&str]) -> Pal {
        let mut pal = Pal::default();
        pal.capabilities = capabilities.iter().map(|s| s.to_string()).collect();
        pal
    }

    #[test]
    fn web_creator_with_findings_is_researched() {
        let basis = ResearchBasis::assess(
            &creator(&["web"]),
            "Good Rust reviewers check ownership first.",
            2000,
        );
        assert!(basis.researched);
        assert!(basis.note.contains("ownership first"));
    }

    #[test]
    fn creator_without_web_is_marked_unresearched() {
        let basis = ResearchBasis::assess(
            &creator(&["images"]),
            "findings that cannot exist without the web",
            2000,
        );
        assert!(!basis.researched);
        assert!(basis.note.starts_with("Unresearched:"));
        assert!(basis.note.contains("no Web capability"));
    }

    #[test]
    fn web_creator_without_findings_is_marked_unresearched() {
        let basis = ResearchBasis::assess(&creator(&["web"]), "  ", 2000);
        assert!(!basis.researched);
        assert!(basis.note.starts_with("Unresearched:"));
    }

    #[test]
    fn basis_note_is_capped() {
        let long = "x".repeat(5000);
        let basis = ResearchBasis::assess(&creator(&["web"]), &long, 100);
        assert_eq!(basis.note.chars().count(), 100);
    }
}
