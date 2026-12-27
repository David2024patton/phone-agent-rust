//! Recall of workspace notes into a run's context: the
//! core notes for the run's own workspace, loaded under
//! the core cap and line cap, followed by the topic file
//! names only. This mirrors the original's system prompt
//! load: the core file is always loaded for a workspace
//! run, topic bodies are not, and the agent retrieves a
//! topic with the note tools when it needs one. The
//! block is built from the one workspace root the config
//! carries, so a run in another workspace, or a chat
//! with no workspace, never sees these notes.

use crate::config::WorkspaceConfig;
use crate::notes::{core_rel, list_topics, load_core};

/// The recall block for one run in this workspace, or an
/// empty string when the notes switch is off or the
/// workspace holds no core notes and no topics.
pub fn recall_block(config: &WorkspaceConfig) -> String {
    if !config.notes_enabled {
        return String::new();
    }
    let raw = crate::notes::read_note(config, None).unwrap_or(None);
    let core = raw.as_deref().and_then(|text| {
        // The line cap applies on the prompt load, like
        // the original's configured load: first lines up
        // to the cap, then the char cap truncation.
        let capped: String = text
            .trim_end()
            .lines()
            .take(config.notes_core_max_lines as usize)
            .collect::<Vec<_>>()
            .join("\n");
        load_core(Some(&capped), config.notes_core_max_chars as usize)
    });
    let topics = list_topics(config);
    if core.is_none() && topics.is_empty() {
        return String::new();
    }
    let mut block = String::new();
    block.push_str(&format!("# Workspace notes ({})\n", core_rel(config)));
    block.push_str(
        "These notes live in this workspace only, as files the user can see and edit. \
         They are separate from the user's saved memories.\n\n",
    );
    block.push_str(core.as_deref().unwrap_or("(no core notes yet)"));
    block.push_str(&format!(
        "\n\n# Topic files ({}/{}/)\n",
        config.notes_dir, config.notes_topics_dir
    ));
    if topics.is_empty() {
        block.push_str("(none)");
    } else {
        for topic in &topics {
            block.push_str(&format!("- {topic}.md\n"));
        }
        block.push_str(
            "Topic bodies are not loaded here. Read one with NoteRead or find text with NoteSearch.",
        );
    }
    block
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::notes::write_note;
    use crate::test_support::{test_config, TempWorkspace};

    #[test]
    fn recall_carries_core_and_topic_names_only() {
        let ws = TempWorkspace::new();
        let config = test_config(&ws.root);
        write_note(&config, None, "Core fact: use the blue slot.", "append").unwrap();
        write_note(
            &config,
            Some("deploys"),
            "Topic secret body line.",
            "append",
        )
        .unwrap();
        let block = recall_block(&config);
        assert!(block.contains("use the blue slot"));
        assert!(block.contains("- deploys.md"));
        assert!(!block.contains("Topic secret body line"));
    }

    #[test]
    fn recall_is_empty_without_notes_or_when_switched_off() {
        let ws = TempWorkspace::new();
        let config = test_config(&ws.root);
        assert_eq!(recall_block(&config), "");
        write_note(&config, None, "a note", "append").unwrap();
        let mut off = config.clone();
        off.notes_enabled = false;
        assert_eq!(recall_block(&off), "");
    }

    #[test]
    fn recall_is_scoped_to_its_own_workspace() {
        let ws = TempWorkspace::new();
        let other = TempWorkspace::new();
        let config = test_config(&ws.root);
        write_note(&config, None, "workspace one only", "append").unwrap();
        let other_config = test_config(&other.root);
        assert_eq!(recall_block(&other_config), "");
        assert!(recall_block(&config).contains("workspace one only"));
    }
}
