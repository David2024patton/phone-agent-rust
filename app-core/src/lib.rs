#![recursion_limit = "256"]
//! App core: the Android cdylib (`libphoneagent.so`) for the
//! Phone Agent Rust rebuild.
//!
//! This crate replaces the old C++ JNI bridge
//! (`app-android/jni/bridge.cpp`) and exposes the ported Rust
//! crates to the thin Java shell. It owns no logic of its own
//! beyond wiring: settings come from pa-config, the model
//! catalog and selection rules from pa-model-store, downloads
//! from pa-downloader, inference sessions from pa-inference,
//! the diagnostic log and step marker from pa-diagnostics, and
//! telemetry pulses from pa-telemetry.
//!
//! File map, one job per file:
//!
//! - `state` holds the global app state and the inference
//!   session slot.
//! - `step_mirror` holds the step-text mirror and the crash
//!   handlers, mirroring the C bridge's globals.
//! - `poster` holds the production telemetry `Poster` (ureq).
//! - `bridge_jni` holds the four `LlamaBridge` JNI exports.
//! - `catalog_jni` holds the model catalog `Core` JNI exports.
//! - `core_jni` holds the setup, diag, pulse, settings, and
//!   chooser `Core` JNI exports.
//! - `download_jni` holds the download and self-update `Core`
//!   JNI exports.
//! - `chooser` builds the model chooser JSON.
//! - `update_info` parses the self-update feed JSON.
//! - `json_help` holds small shared JNI string helpers.
//! - `threads` and `threads_jni` hold the chat thread store
//!   and its `Core` JNI exports.
//! - `saved` and `saved_jni` hold the saved-answers store
//!   and its `Core` JNI exports.
//! - `pals_jni` holds the Pals `Core` JNI exports; the Pal
//!   logic and built-in data live in pa-pals.
//! - `github_workspace_jni` holds the GitHub workspace
//!   `Core` JNI exports (NG28): the one action entry the
//!   workspace screen drives, the settings mapping into
//!   pa-github-workspace's config, and the publish flow's
//!   grant state for the life of the app.
//! - `crew_roster_jni` holds the crew roster and pull-in
//!   `Crews` JNI exports (Phase 22 addendum two); the
//!   roster logic lives in pa-pals and the pull-in logic
//!   in pa-crew-roster.
//! - `crew_link` is the landing join between the two
//!   Phase 22 releases: pa-crew-roster's crew seam traits
//!   implemented over the crews core's crew store and
//!   the real thread store.
//! - `github_jni` holds the GitHub connector `Core` JNI
//!   exports, the ureq `Http` transport the connector runs
//!   over, and the tool registry that routes GitHub tool
//!   names to pa-connector-github during an agent run.
//! - `gitlab_jni`, `forgejo_jni`, `bitbucket_jni`,
//!   `azuredevops_jni`, and `sourcehut_jni` hold the same
//!   shape for the five later forge connectors: their
//!   `Core` JNI exports, their ureq `Http` transports, and
//!   their per-family tool registries. `agent_jni` routes
//!   between all six registries with one composite
//!   registry.
//! - `tools_jni` holds the chat tools `Core` JNI exports
//!   (Phase 6): the ureq `Net` transport, the `IntentHost`
//!   bridge to the Java `ToolHost`, the settings mapping
//!   into pa-tools-chat's config, and the per-run chat
//!   tools registry `agent_jni` installs beside the forge
//!   registries.
//! - `approvals_jni` holds the approvals `Core` JNI exports
//!   (Phase 7): the approvals settings read and save, the
//!   tiers and standing state the approvals screens render,
//!   per-package classification, and the override and
//!   revoke commands, all over pa-approvals' persisted
//!   stores (tier overrides, standing answers, approval
//!   log) rooted under the app files dir.
//! - `hub_jni` holds the Hugging Face hub search `Core` JNI
//!   exports (NG12): the hub settings read, the search URL
//!   build, the response parse with the fit estimate, and
//!   the status wording, all thin wires over pa-model-store.
//! - `multimodal_config` builds the multimodal config JSON
//!   from pa-config settings, `library` builds the model
//!   library JSON (tiers plus library-only extras), and
//!   `multimodal_config_jni` holds their `Core` JNI exports
//!   plus the companion pairing export (0.20.0) and the
//!   multimodal master switch save (0.21.0).
//! - `local_limits` builds the per-model local limits JSON
//!   (U5) from pa-config's record, and `local_limits_jni`
//!   holds its `Core` JNI exports: the sheet read, the
//!   validated save into the settings file, and the last
//!   refusal text.
//! - `perception_jni` holds the perception `Core` JNI
//!   exports (Phase 8): the `ScreenHost` bridge to the Java
//!   `ToolHost`, the settings mapping into pa-perception's
//!   config, the per-run perception tools registry
//!   `agent_jni` installs beside the chat tools registry
//!   in its composite registry, and the mask and summarize
//!   reads the settings surfaces use.
//! - `actions_jni` holds the actions `Core` JNI exports
//!   (Phase 8): the `ActionHost` bridge to the Java
//!   `ToolHost`, the settings mapping into pa-actions'
//!   config, the per-run actions tools registry
//!   `agent_jni` installs beside the perception registry
//!   in its composite registry, the settings sheet reads
//!   and saves, the test tap, and the hands emergency
//!   stop latch exports.
//! - `memory_jni` holds the memory `Core` JNI exports
//!   (Phase 9): the store open and close, the memory
//!   screen seam (list, add, edit, forget, clear, export,
//!   import), the recall block for the plain chat seam,
//!   the checkpoint reads for the resume seam, the two
//!   memory switch saves, and the per-run memory tools
//!   registry `agent_jni` installs beside the other
//!   family registries in its composite registry.
//! - `skills_jni` holds the skills (playbooks) `Core` JNI
//!   exports (Phase 10): the store open, the catalog and
//!   manifest reads the Playbooks screen renders, the
//!   install ask and answer over pa-approvals, the remove
//!   and import commands, the index and playbook block
//!   prep for a run, and the per-run skills tools registry
//!   `agent_jni` installs beside the other family
//!   registries in its composite registry.
//! - `virtual_display_jni` holds the virtual display
//!   `Core` JNI export (Phase 8): one thin wire that
//!   hands a state word, an event word, and the shell's
//!   measured facts to pa-virtual-display's session
//!   policy and hands its step back as JSON.
//! - `privilege_jni` holds the privilege bridge
//!   `Core` JNI exports (0.36.60): the step wire that
//!   hands a state word, an event word, and the
//!   shell's measured facts to pa-privilege-bridge's
//!   start flow policy, the config read the flow
//!   surface renders from, and the starter command
//!   builder. The pairing code never crosses this
//!   wire: it is not a fact and no export here takes
//!   it.
//! - `telegram_jni` holds the Telegram remote control
//!   `Core` JNI exports (KG27): the settings read and
//!   save, the token validation wire, the pairing scan,
//!   and the gateway step (poll, process, deliver) over
//!   pa-telegram (core/32-telegram), with the bot token
//!   handed in from KeyVault by the shell one call at a
//!   time and never logged or stored here.
//! - `output_rules_jni` holds the output rules `Core`
//!   JNI exports (Phase 17): the completed assistant text
//!   filter wire over pa-output-rules, plus the two
//!   output rule switch saves and their state reads.
//! - `checks_jni` holds the run checks `Core` JNI
//!   exports (Phase 16, 0.36.125): the check settings
//!   reads and saves (master switch, auto-run switch,
//!   fail severity, pack toggles) over pa-config, with
//!   the pack list read over pa-run-checks.
//! - `custom_sections_jni` holds the custom settings
//!   sections `Core` JNI exports (NG31): the list read,
//!   the validated bulk apply, and the keyed get, set,
//!   and remove access over pa-config custom_sections.
//! - `model_visibility_jni` holds the model visibility
//!   `Core` JNI exports (KG10): the state read, one
//!   provider's save and reset, and the ensure-visible
//!   wire over pa-config model_visibility.
//! - `documents_jni` holds the documents `Core` JNI
//!   exports: the PDF extract wire (classify, extract,
//!   and OCR when a models dir is given) and the PDF
//!   write wire, both thin wires over pa-documents
//!   (core/27-documents).
//! - `jobs_jni` holds the standing jobs `Core` JNI
//!   exports (Phase 21 step 3): the jobs list state, the
//!   plain-words parse and create wires, the picker
//!   create wire, pause, resume, and delete, the due
//!   launch wire, the run link and outcome wires, and
//!   the morning brief read, all thin wires over
//!   pa-standing-jobs (core/29-standing-jobs).
//! - `image_text_jni` holds the image text `Core` JNI
//!   exports (KG28): the Read text in images settings
//!   wires, the one-image read wire (cache beside the
//!   image, the documents OCR engine behind the
//!   pa-image-text recognizer seam), and the
//!   view_image_ocr tool wire, all thin wires over
//!   pa-image-text (core/33-image-text).
//! - `automations_jni` holds the scheduled automations
//!   `Core` JNI exports (parity KG35): the workflows list
//!   state, the create and edit save, pause, resume, and
//!   delete, the manual and due run starts, the step link,
//!   and the step outcome wires over pa-automations
//!   (core/29-automations).
//! - `settings_search_jni` holds the settings search
//!   depth `Core` JNI export (0.36.96, KG40): the named
//!   config values the Java settings search index and
//!   anchor landing run on, as one JSON reply.
//! - `voice_config` builds the voice config JSON from
//!   pa-config settings, `voice_config_jni` holds its
//!   `Core` JNI exports plus the voice setting saves and
//!   the device gate read, and `voice_jni` holds the
//!   voice session, transcription door, and speech text
//!   `Core` JNI exports (Phase 13 part one), all thin
//!   wires over pa-voice-in and pa-voice-out.

mod actions_jni;
mod agent_jni;
mod approvals_jni;
mod automations_jni;
mod azuredevops_jni;
mod backup_jni;
mod bitbucket_jni;
mod bridge_jni;
mod brief_jni;
mod browser_jni;
mod catalog_jni;
mod chatgpt_jni;
mod checks_jni;
mod chooser;
mod core_jni;
mod crew_link;
mod crew_roster_jni;
mod crews_jni;
mod custom_sections_jni;
mod device_link_jni;
mod documents_jni;
mod download_jni;
mod drafts_jni;
mod envdiag_jni;
mod first_run_jni;
mod forgejo_jni;
mod git_jni;
mod github_jni;
mod github_provision_jni;
mod github_workspace_jni;
mod gitlab_jni;
mod hub_jni;
mod image_text_jni;
mod jobs_jni;
mod json_help;
mod key_pool_jni;
mod library;
mod linux_env_jni;
mod live_jni;
mod local_limits;
mod local_limits_jni;
mod marketplace_jni;
mod mcp_jni;
mod memory_jni;
mod message_edit;
mod model_visibility_jni;
mod multimodal_config;
mod multimodal_config_jni;
mod multimodal_jni;
mod output_rules_jni;
mod pals_jni;
mod perception_jni;
mod plain_compact_jni;
mod poster;
mod privilege_jni;
mod pro_creation_jni;
mod projects_jni;
mod provider_jni;
mod reopen;
mod reopen_jni;
mod return_jni;
mod router_jni;
mod safetensors_jni;
mod saved;
mod saved_jni;
mod settings_jni;
mod settings_search_jni;
mod shell_jni;
mod skill_attach_jni;
mod skill_command;
mod skills_jni;
mod snippets_jni;
mod sourcehut_jni;
mod state;
mod step_mirror;
mod subagent_jni;
mod telegram_jni;
mod thread_fork;
mod threads;
mod threads_jni;
mod tools_jni;
mod transfer_jni;
mod update_info;
mod usage_jni;
mod versions;
mod versions_jni;
mod virtual_display_jni;
mod voice_config;
mod voice_config_jni;
mod voice_jni;
mod workspace_config_jni;
mod workspace_jni;
