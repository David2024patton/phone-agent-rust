//! Memory sections and per-agent private memory (NG25).
//!
//! The original AndroidHarness separates memory into three
//! sections, CHAT, CODE, and SHARED (its MemoryPolicy), and
//! a memory may carry an owning agent id: a private memory
//! is recalled only by the Pro that owns it. A memory with
//! no owner is in the shared pool and follows the section
//! rules alone. A stored value that names no section is
//! SHARED, which is also the migration default, so every
//! memory saved before sections existed stays available
//! exactly as before.
//!
//! Section access follows the original's MemoryAccess:
//! SHARED is enabled whenever memory itself is; CHAT and
//! CODE have their own switches. Recall from one section
//! reaches that section and SHARED, plus the other named
//! section only when the matching cross-recall switch is
//! on. The switches and caps arrive as plain values in
//! [`SectionAccess`]; the named settings live in
//! core/01-config.
//!
//! One part of the original's belongsTo rule is not
//! reproduced here: its folder-agent limits ride on the
//! NG24 folder organisation, which is not in this branch's
//! base. When that work lands, folder limits compose with
//! the owner check below in the same place. See
//! docs/DRIFT-0.36.41.md.
//!
//! Telemetry: this module names its events here so every
//! caller reports the same words. Events carry section
//! names, owner presence, and counts only, never memory
//! text, and ride the Beacon collector through the shell's
//! diag channel like every other module.

use crate::error::MemoryError;
use crate::model::Memory;

/// Telemetry event name for a scoped recall selection.
pub const EVENT_SECTION_RECALL: &str = "memory.section_recall";
/// Telemetry event name for a sectioned save.
pub const EVENT_SECTION_SAVE: &str = "memory.section_save";
/// Telemetry event name for a private memory save.
pub const EVENT_PRIVATE_SAVE: &str = "memory.private_save";

/// One memory section: where a memory belongs and which
/// mode may recall it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MemorySection {
    /// Memories saved and recalled in Assistant (chat) mode.
    Chat,
    /// Memories saved and recalled in Code mode.
    Code,
    /// Memories every mode may recall. The default for
    /// anything stored before sections existed.
    Shared,
}

impl MemorySection {
    /// The stored wire word for this section.
    pub fn wire(self) -> &'static str {
        match self {
            MemorySection::Chat => "CHAT",
            MemorySection::Code => "CODE",
            MemorySection::Shared => "SHARED",
        }
    }

    /// The section a stored value names, in any case, or
    /// SHARED when it names none (the original's
    /// fromStored default).
    pub fn from_stored(value: Option<&str>) -> MemorySection {
        match value.map(|v| v.trim().to_ascii_uppercase()).as_deref() {
            Some("CHAT") => MemorySection::Chat,
            Some("CODE") => MemorySection::Code,
            _ => MemorySection::Shared,
        }
    }

    /// Every section, in display order.
    pub fn all() -> [MemorySection; 3] {
        [
            MemorySection::Chat,
            MemorySection::Code,
            MemorySection::Shared,
        ]
    }
}

/// The section switches, passed in by the caller from
/// settings. Defaults match the original's fresh-install
/// state: both sections on, both cross-recall switches
/// off.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SectionAccess {
    /// The memory master switch.
    pub memory_enabled: bool,
    /// The CHAT section switch.
    pub chat_enabled: bool,
    /// The CODE section switch.
    pub code_enabled: bool,
    /// From CHAT, recall may also reach CODE.
    pub chat_recall_code: bool,
    /// From CODE, recall may also reach CHAT.
    pub code_recall_chat: bool,
}

impl Default for SectionAccess {
    fn default() -> Self {
        SectionAccess {
            memory_enabled: true,
            chat_enabled: true,
            code_enabled: true,
            chat_recall_code: false,
            code_recall_chat: false,
        }
    }
}

impl SectionAccess {
    /// Whether one section is enabled at all (the
    /// original's MemoryAccess.enabled). SHARED follows
    /// the master switch alone.
    pub fn enabled(&self, section: MemorySection) -> bool {
        self.memory_enabled
            && match section {
                MemorySection::Chat => self.chat_enabled,
                MemorySection::Code => self.code_enabled,
                MemorySection::Shared => true,
            }
    }

    /// Whether a viewer in `from` may recall memories
    /// stored in `target` (the original's
    /// MemoryAccess.canRecall).
    pub fn can_recall(&self, from: MemorySection, target: MemorySection) -> bool {
        self.enabled(from)
            && (target == from
                || target == MemorySection::Shared
                || match from {
                    MemorySection::Chat => {
                        self.chat_recall_code && self.enabled(MemorySection::Code)
                    }
                    MemorySection::Code => {
                        self.code_recall_chat && self.enabled(MemorySection::Chat)
                    }
                    MemorySection::Shared => false,
                })
    }
}

/// Who is asking for recall: the mode's section and the
/// Pro in the conversation, if any. A `None` agent is the
/// owner-level view (the memory screen, a run with no Pro
/// selected): it sees the shared pool only, never a Pro's
/// private memories.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecallScope {
    /// The viewer's section.
    pub section: MemorySection,
    /// The viewer's agent (Pro) id, or None.
    pub agent_id: Option<String>,
    /// The section switches in force.
    pub access: SectionAccess,
}

impl RecallScope {
    /// A scope for one section with no Pro selected.
    pub fn shared(section: MemorySection, access: SectionAccess) -> RecallScope {
        RecallScope {
            section,
            agent_id: None,
            access,
        }
    }

    /// Whether this viewer may recall `memory`: the
    /// section rule first (the memory's section must be
    /// reachable from the viewer's), then the owner rule
    /// (a private memory answers only to its owner).
    pub fn visible(&self, memory: &Memory) -> bool {
        let stored = MemorySection::from_stored(Some(&memory.section));
        if !self.access.can_recall(self.section, stored) {
            return false;
        }
        match &memory.agent_id {
            None => true,
            Some(owner) => self.agent_id.as_deref() == Some(owner.as_str()),
        }
    }
}

/// Clean an agent id for storage: trimmed, empty becomes
/// None (the shared pool). Refuses control characters and
/// ids past the caller's cap, in plain words that carry
/// no memory text.
pub fn checked_agent_id(raw: Option<&str>, max_chars: u32) -> Result<Option<String>, MemoryError> {
    let Some(raw) = raw else {
        return Ok(None);
    };
    let id = raw.trim();
    if id.is_empty() {
        return Ok(None);
    }
    if id.chars().any(|c| c.is_control()) {
        return Err(MemoryError::BadSection(
            "Agent ids can't contain control characters.".to_owned(),
        ));
    }
    if id.chars().count() > max_chars as usize {
        return Err(MemoryError::BadSection(format!(
            "Keep agent ids within {max_chars} characters."
        )));
    }
    Ok(Some(id.to_owned()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn access() -> SectionAccess {
        SectionAccess::default()
    }

    fn memory(section: &str, agent_id: Option<&str>) -> Memory {
        Memory {
            id: 1,
            kind: "fact".to_owned(),
            text: "note".to_owned(),
            source_chat: "c".to_owned(),
            source_kind: "typed".to_owned(),
            created_unix: 1,
            updated_unix: 1,
            org: crate::org::Organisation::default(),
            section: section.to_owned(),
            agent_id: agent_id.map(str::to_owned),
            is_summary: false,
            consolidated_into: None,
            last_used_unix: 0,
            use_count: 0,
            project: String::new(),
            speaker_pro_id: String::new(),
        }
    }

    #[test]
    fn stored_values_default_to_shared() {
        assert_eq!(MemorySection::from_stored(None), MemorySection::Shared);
        assert_eq!(
            MemorySection::from_stored(Some("bogus")),
            MemorySection::Shared
        );
        assert_eq!(
            MemorySection::from_stored(Some(" chat ")),
            MemorySection::Chat
        );
        assert_eq!(
            MemorySection::from_stored(Some("CODE")),
            MemorySection::Code
        );
        assert_eq!(MemorySection::Chat.wire(), "CHAT");
    }

    #[test]
    fn recall_reaches_own_section_and_shared_only_by_default() {
        let a = access();
        assert!(a.can_recall(MemorySection::Chat, MemorySection::Chat));
        assert!(a.can_recall(MemorySection::Chat, MemorySection::Shared));
        assert!(!a.can_recall(MemorySection::Chat, MemorySection::Code));
        assert!(a.can_recall(MemorySection::Code, MemorySection::Code));
        assert!(!a.can_recall(MemorySection::Code, MemorySection::Chat));
        // From SHARED there is no cross reach at all.
        assert!(!a.can_recall(MemorySection::Shared, MemorySection::Chat));
        assert!(a.can_recall(MemorySection::Shared, MemorySection::Shared));
    }

    #[test]
    fn cross_recall_switches_open_the_other_section() {
        let mut a = access();
        a.chat_recall_code = true;
        assert!(a.can_recall(MemorySection::Chat, MemorySection::Code));
        assert!(!a.can_recall(MemorySection::Code, MemorySection::Chat));
        // A disabled target stays closed even with the switch on.
        a.code_enabled = false;
        assert!(!a.can_recall(MemorySection::Chat, MemorySection::Code));
    }

    #[test]
    fn disabled_sections_recall_nothing() {
        let mut a = access();
        a.chat_enabled = false;
        assert!(!a.can_recall(MemorySection::Chat, MemorySection::Chat));
        assert!(!a.can_recall(MemorySection::Chat, MemorySection::Shared));
        a = access();
        a.memory_enabled = false;
        assert!(!a.can_recall(MemorySection::Shared, MemorySection::Shared));
    }

    #[test]
    fn private_memory_answers_only_to_its_owner() {
        let scope = RecallScope {
            section: MemorySection::Chat,
            agent_id: Some("nova".to_owned()),
            access: access(),
        };
        assert!(scope.visible(&memory("CHAT", Some("nova"))));
        assert!(!scope.visible(&memory("CHAT", Some("vex"))));
        assert!(scope.visible(&memory("CHAT", None)));
        assert!(scope.visible(&memory("SHARED", Some("nova"))));
        assert!(!scope.visible(&memory("CODE", None)));
        // The owner-level view never sees a private memory.
        let owner_view = RecallScope::shared(MemorySection::Chat, access());
        assert!(!owner_view.visible(&memory("CHAT", Some("nova"))));
        assert!(owner_view.visible(&memory("SHARED", None)));
    }

    #[test]
    fn agent_ids_are_cleaned_and_capped() {
        assert_eq!(checked_agent_id(None, 64).unwrap(), None);
        assert_eq!(checked_agent_id(Some("  "), 64).unwrap(), None);
        assert_eq!(
            checked_agent_id(Some(" nova "), 64).unwrap(),
            Some("nova".to_owned())
        );
        assert!(checked_agent_id(Some("long-agent-id"), 4).is_err());
        assert!(checked_agent_id(Some("bad\nid"), 64).is_err());
    }
}
