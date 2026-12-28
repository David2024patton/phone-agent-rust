//! Plain values the shell passes in for the subagent
//! tools.
//!
//! This crate never reads files itself. The shell reads
//! the named settings in 01-config and hands this struct
//! in, so the defaults here mirror the 01-config defaults
//! for the same values, and every cap the tools honor is
//! a named setting there, never a literal buried in this
//! crate. Two values are deliberately absent: there is
//! no step cap and no run time limit, because a child
//! run ends finished, failed, stopped, or detected
//! interrupted, never killed by a clock (the original's
//! rule, and this tree's run record law).

use std::collections::HashMap;

use crate::contract::{class_default_on, TOOL_SPECS};

/// The system prompt for a read-only child, the original's
/// shape in plain words.
pub const SYSTEM_READ_ONLY: &str = "You are a read-only research subagent inside a coding harness. Explore with the tools you have to answer the task. You must not modify anything. You cannot ask questions or spawn subagents; if something is ambiguous, state your assumption and continue. Finish with a complete, self-contained answer: your final message is the ONLY thing returned to the caller, so include concrete details and no meta-commentary.";

/// The system prompt for a child with action tools, the
/// original's shape in plain words.
pub const SYSTEM_ACTION: &str = "You are a coding subagent inside a coding harness. You may use the tools you have, including ones that change files and act, to complete the delegated task, under the parent run's own tool classes. You cannot ask questions or spawn subagents; if something is ambiguous, state your assumption and continue. Finish with a complete, self-contained answer: your final message is the ONLY thing returned to the caller, so include concrete details and no meta-commentary.";

/// The nudge appended when a child's reply is empty, the
/// original's one retry before the child must answer.
pub const EMPTY_REPLY_NUDGE: &str =
    "Your last reply was empty. Answer the task directly this time, in plain words, with what you already know.";

/// The settings the subagent tools run under.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct SubagentsConfig {
    /// Master switch for the whole family.
    pub master_enabled: bool,
    /// Per tool toggles by tool name. A tool with no entry
    /// falls back to its class default.
    pub enabled: HashMap<String, bool>,
    /// Whether a task call may run in the background. The
    /// original's Allow background delegation, default off.
    pub background_allowed: bool,
    /// Whether a foreground delegate may use action tools.
    /// Default off; background delegates never may.
    pub action_tools_allowed: bool,
    /// U6: the global override provider id, or empty for
    /// none. The shell builds the door for this provider
    /// when it is set.
    pub model_override_provider_id: String,
    /// U6: the global override model id, or empty for
    /// none. Wins over a task call's own model argument.
    pub model_override: String,
    /// Cap on characters in a delegate's name.
    pub name_max_chars: u32,
    /// Cap on characters of a finished child's output kept
    /// on its run record.
    pub output_max_chars: u32,
    /// Cap on prompt characters a status report prints.
    pub report_prompt_chars: u32,
    /// Cap on result characters a status report prints.
    pub report_output_chars: u32,
    /// Cap on characters in one kept step line.
    pub step_max_chars: u32,
    /// How many step lines a child record keeps.
    pub steps_kept: u32,
    /// Cap on preview characters kept on a child record.
    pub preview_max_chars: u32,
    /// Finished child records kept per parent beside the
    /// live ones.
    pub finished_kept: u32,
    /// Rows one status list prints.
    pub status_list_cap: u32,
    /// Default seconds one wait call waits.
    pub wait_default_seconds: u32,
    /// Most seconds one wait call may ask for. Caps the
    /// wait call only, never the child run.
    pub wait_max_seconds: u32,
    /// Background delegates allowed to run at once.
    pub background_parallelism: u32,
    /// Catalog ids an unknown model refusal lists before
    /// the rest is counted.
    pub catalog_list_cap: u32,
    /// The read-only child's system prompt.
    pub system_read_only: String,
    /// The action child's system prompt.
    pub system_action: String,
    /// The nudge for an empty child reply.
    pub empty_reply_nudge: String,
}

impl SubagentsConfig {
    /// Whether one tool may run: its own toggle when it
    /// has one, otherwise its class default.
    pub fn enabled(&self, name: &str) -> bool {
        if let Some(value) = self.enabled.get(name) {
            return *value;
        }
        match crate::contract::spec_for(name) {
            Some(spec) => class_default_on(spec.class),
            None => false,
        }
    }
}

impl Default for SubagentsConfig {
    fn default() -> Self {
        let mut enabled = HashMap::new();
        for spec in TOOL_SPECS {
            enabled.insert(spec.name.to_string(), class_default_on(spec.class));
        }
        Self {
            master_enabled: true,
            enabled,
            background_allowed: false,
            action_tools_allowed: false,
            model_override_provider_id: String::new(),
            model_override: String::new(),
            name_max_chars: 40,
            output_max_chars: 32_000,
            report_prompt_chars: 1_000,
            report_output_chars: 16_000,
            step_max_chars: 240,
            steps_kept: 6,
            preview_max_chars: 360,
            finished_kept: 39,
            status_list_cap: 20,
            wait_default_seconds: 15,
            wait_max_seconds: 30,
            background_parallelism: 2,
            catalog_list_cap: 25,
            system_read_only: SYSTEM_READ_ONLY.to_string(),
            system_action: SYSTEM_ACTION.to_string(),
            empty_reply_nudge: EMPTY_REPLY_NUDGE.to_string(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_match_the_original_switches() {
        let config = SubagentsConfig::default();
        assert!(config.master_enabled);
        assert!(config.enabled("task"));
        assert!(config.enabled("subagent_status"));
        assert!(config.enabled("subagent_wait"));
        assert!(config.enabled("subagent_stop"));
        assert!(!config.enabled("unknown_tool"));
        assert!(!config.background_allowed);
        assert!(!config.action_tools_allowed);
        assert_eq!(config.name_max_chars, 40);
        assert_eq!(config.output_max_chars, 32_000);
        assert_eq!(config.wait_default_seconds, 15);
        assert_eq!(config.wait_max_seconds, 30);
        assert_eq!(config.background_parallelism, 2);
    }

    #[test]
    fn explicit_toggle_beats_class_default() {
        let mut config = SubagentsConfig::default();
        config.enabled.insert("task".to_string(), false);
        assert!(!config.enabled("task"));
    }
}
