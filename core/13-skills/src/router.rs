//! The capability router: given a described situation,
//! name the skill, MCP server, or tool family that fits,
//! with the human decision points in it, and stop. It
//! recommends; it never invokes.
//!
//! The router is built against the pattern David named
//! (Matt Pocock's ask-matt) with its two documented bugs
//! designed out. The map is generated from the real
//! registries by the caller (the full skills catalog, the
//! MCP server registry, the tool family registry), never
//! hand-written here. Every answer carries the
//! capability's full definition text, read from the real
//! definition (a SKILL.md, a server's schemas, a family's
//! registration), never the one-line summary alone, and
//! the step records the definition's size as the trace of
//! that read. Presence is judged from the full registries
//! the caller passes in, so a capability that is installed
//! but not auto-surfaced (not in the model index, waiting
//! for approval, turned off) still routes, with its state
//! named on the step.

use crate::model::Skill;
use crate::pins::PinState;

/// Which registry a capability came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CapabilityKind {
    Skill,
    McpServer,
    ToolFamily,
}

impl CapabilityKind {
    /// Plain words for the router's answer lines.
    pub fn words(&self) -> &'static str {
        match self {
            CapabilityKind::Skill => "skill",
            CapabilityKind::McpServer => "MCP server",
            CapabilityKind::ToolFamily => "tool family",
        }
    }
}

/// One routable capability, generated from a real
/// registry entry: its name, its one-line summary, its
/// FULL definition text, match keywords, the human
/// decision points inside it, and a note on its state
/// when it is not plainly loadable.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Capability {
    pub kind: CapabilityKind,
    pub name: String,
    pub summary: String,
    pub definition: String,
    pub keywords: Vec<String>,
    pub decision_points: Vec<String>,
    pub state_note: String,
}

/// One step of a routing answer: the capability that
/// fits, why it scored, its decision points, its state,
/// and its full definition with the character count as
/// the trace that the real definition was opened.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RouteStep {
    pub kind: CapabilityKind,
    pub name: String,
    pub summary: String,
    pub score: u32,
    pub decision_points: Vec<String>,
    pub state_note: String,
    pub definition: String,
    pub definition_chars: usize,
}

/// Words of a text for matching: lowercase, split on
/// anything that is not a letter or digit, three or more
/// chars, de-duplicated in order.
fn match_words(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for word in text
        .split(|c: char| !c.is_alphanumeric())
        .map(|w| w.to_lowercase())
        .filter(|w| w.chars().count() >= 3)
    {
        if !out.contains(&word) {
            out.push(word);
        }
    }
    out
}

/// The name's own match words: the full name plus its
/// parts, split on dashes, underscores, and spaces.
fn name_words(name: &str) -> Vec<String> {
    let mut out = vec![name.to_lowercase()];
    for part in name
        .split(['-', '_', ' '])
        .map(|p| p.to_lowercase())
        .filter(|p| !p.is_empty())
    {
        if !out.contains(&part) {
            out.push(part);
        }
    }
    out
}

/// Route a described situation over the full capability
/// list. Deterministic word-overlap scoring: a situation
/// word matching a name word weighs 3, a keyword 2, a
/// summary word 1. Steps come back best first, name
/// ascending on ties, at most five. A step is returned
/// only when it scored, so an empty answer honestly means
/// nothing in the registries fits.
pub fn route(situation: &str, capabilities: &[Capability]) -> Vec<RouteStep> {
    let words = match_words(situation);
    let lowered = situation.to_lowercase();
    let mut steps: Vec<RouteStep> = Vec::new();
    for cap in capabilities {
        let mut score: u32 = 0;
        let names = name_words(&cap.name);
        if lowered.contains(&cap.name.to_lowercase()) {
            score += 3;
        }
        let summary_words = match_words(&cap.summary);
        for word in &words {
            if names.iter().any(|n| n == word) {
                score += 3;
            }
            if cap.keywords.iter().any(|k| k.to_lowercase() == *word) {
                score += 2;
            }
            if summary_words.iter().any(|s| s == word) {
                score += 1;
            }
        }
        if score == 0 {
            continue;
        }
        steps.push(RouteStep {
            kind: cap.kind,
            name: cap.name.clone(),
            summary: cap.summary.clone(),
            score,
            decision_points: cap.decision_points.clone(),
            state_note: cap.state_note.clone(),
            definition_chars: cap.definition.chars().count(),
            definition: cap.definition.clone(),
        });
    }
    steps.sort_by(|a, b| b.score.cmp(&a.score).then_with(|| a.name.cmp(&b.name)));
    steps.truncate(5);
    steps
}

/// The human decision points inside one skill, read from
/// its real definition: up to three body lines that name
/// a decision (ask, approval, confirm, decide, choose,
/// permission), plus the line naming the tools it
/// declares and that each runs under the approvals
/// ladder, since a skill itself grants nothing.
pub fn decision_points_for(skill: &Skill) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for line in skill.body.lines().map(|l| l.trim()) {
        if out.len() >= 3 {
            break;
        }
        let lower = line.to_lowercase();
        if [
            "ask",
            "approval",
            "confirm",
            "decide",
            "choose",
            "permission",
        ]
        .iter()
        .any(|w| lower.split(|c: char| !c.is_alphanumeric()).any(|p| p == *w))
            && !line.is_empty()
            && line.chars().count() <= 200
        {
            out.push(line.to_owned());
        }
    }
    if !skill.tools.is_empty() {
        out.push(format!(
            "It names these tools: {}. Each runs under the approvals ladder; the skill itself grants nothing.",
            skill.tools.join(", ")
        ));
    }
    out
}

/// The state note for one catalog skill, from its enabled
/// stamp and pin state: plain words naming why it is not
/// plainly loadable, or empty when it is.
pub fn skill_state_note(skill: &Skill, pin: PinState) -> String {
    if !skill.enabled {
        return "installed but turned off in the Playbooks screen".to_owned();
    }
    match pin {
        PinState::NeedsApproval => {
            "installed but waiting for owner approval; it cannot load until the owner approves it"
                .to_owned()
        }
        PinState::Changed => {
            "installed but changed since the owner approved it; it cannot load until the new text is approved"
                .to_owned()
        }
        PinState::BuiltIn | PinState::Approved => {
            if !skill.model_invocable {
                "installed and loadable by name, but not in the model index (the skill is user-invocable only)"
                    .to_owned()
            } else {
                String::new()
            }
        }
    }
}

/// Build the router's capability for one catalog skill:
/// the definition is the skill's full SKILL.md text, so
/// a routing answer quotes the real definition, never
/// the summary alone. Called for EVERY winner in the
/// catalog, whatever its pin state, invocable flags, or
/// enabled stamp, so presence is judged from the full
/// registry.
pub fn skill_capability(skill: &Skill, pin: PinState) -> Capability {
    let mut keywords = skill.keywords.clone();
    keywords.push(skill.category.clone());
    Capability {
        kind: CapabilityKind::Skill,
        name: skill.name.clone(),
        summary: skill.description.clone(),
        definition: skill.raw.clone(),
        keywords,
        decision_points: decision_points_for(skill),
        state_note: skill_state_note(skill, pin),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frontmatter::parse_skill;
    use crate::model::Source;

    fn skill(name: &str, description: &str, extra: &str, body: &str) -> Skill {
        let text = format!("---\nname: {name}\ndescription: {description}\n{extra}---\n{body}\n");
        parse_skill(&text, Source::User, name, 100_000).unwrap()
    }

    #[test]
    fn a_bundled_playbook_situation_routes_to_it_with_its_definition() {
        let photos = skill(
            "app-photos",
            "Guides work inside the Google Photos app: browsing the photo grid, searching by place, date, or thing, viewing photos full screen, and selecting photos to share or put in an album. Use when the user asks for a photo, wants to see one, or wants one shared or put in an album.",
            "keywords: photo, share, album\n",
            "Open the photo. Ask the user before sharing anything.",
        );
        let caps = vec![skill_capability(&photos, PinState::BuiltIn)];
        let steps = route("I want to find a photo and share it", &caps);
        assert_eq!(steps.len(), 1);
        assert_eq!(steps[0].name, "app-photos");
        // The trace: the full definition rode along, not
        // the summary alone.
        assert!(steps[0].definition.contains("Ask the user before sharing"));
        assert_eq!(
            steps[0].definition_chars,
            steps[0].definition.chars().count()
        );
        assert!(steps[0]
            .decision_points
            .iter()
            .any(|d| d.contains("Ask the user before sharing")));
    }

    #[test]
    fn a_non_indexed_skill_still_routes() {
        // disable-model-invocation keeps a skill out of the
        // model index; the router judges presence from the
        // full registry, so it still routes, with its state
        // named.
        let hidden = skill(
            "deep-research",
            "Runs a long research job over many sources. Use when the user asks for deep research.",
            "disable-model-invocation: true\nkeywords: research, sources\n",
            "Gather sources.",
        );
        assert!(!hidden.model_invocable);
        let caps = vec![skill_capability(&hidden, PinState::Approved)];
        let steps = route("please do deep research on this topic", &caps);
        assert_eq!(steps.len(), 1);
        assert_eq!(steps[0].name, "deep-research");
        assert!(steps[0].state_note.contains("not in the model index"));
    }

    #[test]
    fn a_rename_shows_up_with_no_router_change() {
        // The map is generated from the registry: renaming
        // the skill in the catalog renames it in the
        // router's answer, because the answer is built from
        // the capability list handed in.
        let renamed = skill(
            "photo-finder",
            "Finds photos in the library. Use when the user asks for a photo.",
            "keywords: photo\n",
            "Find the photo.",
        );
        let caps = vec![skill_capability(&renamed, PinState::Approved)];
        let steps = route("find me that photo from the lake", &caps);
        assert_eq!(steps[0].name, "photo-finder");
    }

    #[test]
    fn no_fit_is_an_empty_answer_and_kinds_mix() {
        let tool_cap = Capability {
            kind: CapabilityKind::ToolFamily,
            name: "workspace".to_owned(),
            summary: "Read and write files in the workspace".to_owned(),
            definition: "Tools: Glob, Read, Write, Edit, Bash, MakePdf.".to_owned(),
            keywords: vec!["file".to_owned(), "write".to_owned()],
            decision_points: vec!["Write tools ask before acting.".to_owned()],
            state_note: String::new(),
        };
        assert!(route("quantum chromodynamics lecture notes", &[tool_cap.clone()]).is_empty());
        let steps = route("write this into a file", &[tool_cap]);
        assert_eq!(steps.len(), 1);
        assert_eq!(steps[0].kind, CapabilityKind::ToolFamily);
    }

    #[test]
    fn waiting_and_disabled_states_are_named() {
        let waiting = skill("w", "desc", "", "body");
        assert!(skill_state_note(&waiting, PinState::NeedsApproval)
            .contains("waiting for owner approval"));
        let mut off = skill("w", "desc", "", "body");
        off.enabled = false;
        assert!(skill_state_note(&off, PinState::Approved).contains("turned off"));
    }
}
