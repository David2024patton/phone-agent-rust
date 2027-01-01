//! The agent loop `Core` JNI exports: the native agent
//! methods declared in
//! `app-android/src/net/itak/phoneagent/Core.java`.
//!
//! Every export is a thin wire like the ones in
//! `crate::router_jni`: gather the arguments, call
//! pa-agent-loop (module 07-agent-loop, which owns the
//! behavior), and hand the result back as JSON. No agent
//! logic lives here.
//!
//! Agent sessions are stateful like router sessions: a
//! session is created with `nativeAgentBegin`, fed outcome
//! reports as steps finish, steered with commands, and
//! closed with `nativeAgentEnd`. Sessions live in a static
//! map keyed by an opaque `jlong` handle the shell holds.
//! An unknown handle is a plain fail action JSON (or "{}"
//! for the assembly read, or a no-op on end), never a
//! panic, exactly like a missing setup elsewhere in this
//! crate.

use std::collections::HashMap;
use std::io::Read as _;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Mutex, OnceLock};

use jni::objects::{JClass, JString};
use jni::sys::jlong;
use jni::JNIEnv;
use pa_agent_loop::{
    read_tool_output_schema, AgentSession, EmptyRegistry, ToolInfo, ToolOutcome, ToolRegistry,
};
use pa_config::Settings;

use crate::actions_jni::ActionsRegistry;
use crate::azuredevops_jni::AzureToolRegistry;
use crate::bitbucket_jni::BitbucketToolRegistry;
use crate::browser_jni::BrowserRegistry;
use crate::envdiag_jni::EnvDiagRegistry;
use crate::forgejo_jni::ForgejoToolRegistry;
use crate::git_jni::GitRegistry;
use crate::github_jni::GithubToolRegistry;
use crate::gitlab_jni::GitlabToolRegistry;
use crate::json_help::{jstring_to_string, string_to_jstring};
use crate::mcp_jni::McpRegistry;
use crate::memory_jni::MemoryRegistry;
use crate::perception_jni::PerceptionRegistry;
use crate::settings_jni::SettingsToolsRegistry;
use crate::shell_jni::ShellToolsRegistry;
use crate::skills_jni::SkillsRegistry;
use crate::sourcehut_jni::SourcehutToolRegistry;
use crate::state;
use crate::subagent_jni::SubagentRegistry;
use crate::tools_jni::ChatToolsRegistry;
use crate::transfer_jni::TransferRegistry;
use crate::workspace_jni::WorkspaceRegistry;

/// Live agent sessions by handle.
static SESSIONS: OnceLock<Mutex<HashMap<jlong, AgentSession>>> = OnceLock::new();

/// Next agent handle to hand out. Handles start at 1 so 0
/// can mean "no session" on the Java side.
static NEXT_AGENT_ID: AtomicI64 = AtomicI64::new(1);

/// The composite tool registry installed on an agent run
/// that asked for one or more forge tool families. Each
/// family registry is present only when its begin flag
/// was set and its connector is switched on in settings.
/// A call is routed to the installed family whose
/// `is_<forge>_tool` check matches its name (GitHub
/// included, with its existing behavior), and every
/// other name falls to the empty registry's answer. A
/// name that belongs to a family that was not installed
/// also falls to the empty registry, exactly as it did
/// before that family existed.
///
/// Tokens live only in the family registries' memory for
/// the life of the run. They are never logged, never put
/// in an action JSON or a trail line, and dropped with
/// the registry when the session ends.
struct MultiRegistry {
    skills: Option<SkillsRegistry>,
    memory: Option<MemoryRegistry>,
    chat: Option<ChatToolsRegistry>,
    perception: Option<PerceptionRegistry>,
    actions: Option<ActionsRegistry>,
    github: Option<GithubToolRegistry>,
    gitlab: Option<GitlabToolRegistry>,
    forgejo: Option<ForgejoToolRegistry>,
    bitbucket: Option<BitbucketToolRegistry>,
    azure: Option<AzureToolRegistry>,
    sourcehut: Option<SourcehutToolRegistry>,
    workspace: Option<WorkspaceRegistry>,
    envdiag: Option<EnvDiagRegistry>,
    settings_tools: Option<SettingsToolsRegistry>,
    browser: Option<BrowserRegistry>,
    mcp: Option<McpRegistry>,
    git: Option<GitRegistry>,
    shell_tools: Option<ShellToolsRegistry>,
    transfer: Option<TransferRegistry>,
}

impl MultiRegistry {
    /// True when at least one family registry is
    /// installed, so the composite is worth installing on
    /// the session at all.
    fn any_installed(&self) -> bool {
        self.skills.is_some()
            || self.memory.is_some()
            || self.chat.is_some()
            || self.perception.is_some()
            || self.actions.is_some()
            || self.github.is_some()
            || self.gitlab.is_some()
            || self.forgejo.is_some()
            || self.bitbucket.is_some()
            || self.azure.is_some()
            || self.sourcehut.is_some()
            || self.workspace.is_some()
            || self.settings_tools.is_some()
            || self.browser.is_some()
            || self.mcp.is_some()
            || self.git.is_some()
            || self.shell_tools.is_some()
            || self.transfer.is_some()
            || self.envdiag.is_some()
    }
}

impl ToolRegistry for MultiRegistry {
    fn lookup(&self, name: &str, arguments: &serde_json::Value) -> ToolOutcome {
        // F-1 fence, registry layer: a name that matches
        // an installed family's tool predicate but has no
        // classification from tool_info is a registry
        // contract violation. It must not execute: the
        // family lookup never runs for it. Names matching
        // no installed family keep falling through to
        // EmptyRegistry below, exactly as before.
        let matches_installed_family = (crate::skills_jni::is_skills_tool(name)
            && self.skills.is_some())
            || (pa_memory::is_memory_tool(name) && self.memory.is_some())
            || (pa_tools_chat::is_chat_tool(name) && self.chat.is_some())
            || (pa_perception::is_perception_tool(name) && self.perception.is_some())
            || (pa_actions::contract::is_action_tool(name) && self.actions.is_some())
            || (pa_connector_github::is_github_tool(name) && self.github.is_some())
            || (pa_connector_gitlab::is_gitlab_tool(name) && self.gitlab.is_some())
            || (pa_connector_forgejo::is_forgejo_tool(name) && self.forgejo.is_some())
            || (pa_connector_bitbucket::is_bitbucket_tool(name) && self.bitbucket.is_some())
            || (pa_connector_azuredevops::is_azure_tool(name) && self.azure.is_some())
            || (pa_connector_sourcehut::is_sourcehut_tool(name) && self.sourcehut.is_some())
            || (pa_tools_workspace::is_workspace_tool(name) && self.workspace.is_some())
            || (pa_tools_settings::is_settings_tool(name) && self.settings_tools.is_some())
            || (pa_tools_browser::is_browser_tool(name) && self.browser.is_some())
            || (pa_mcp_client::is_mcp_tool_name(name) && self.mcp.is_some())
            || (pa_tools_git::is_git_tool(name) && self.git.is_some())
            || (pa_tools_shell::is_shell_tool(name) && self.shell_tools.is_some())
            || (pa_tools_transfer::is_transfer_tool(name) && self.transfer.is_some())
            || (pa_tools_envdiag::is_envdiag_tool(name) && self.envdiag.is_some());
        if matches_installed_family && self.tool_info(name).is_none() {
            return ToolOutcome::error(format!(
                "The tool {name} did not run: the registry lists it for an installed family but gives it no classification, which is a registry contract violation. Every tool a registry can run must have a class, so the approvals fence can decide it."
            ))
            .with_proof("refused");
        }
        if crate::skills_jni::is_skills_tool(name) {
            if let Some(registry) = &self.skills {
                return registry.lookup(name, arguments);
            }
        } else if pa_memory::is_memory_tool(name) {
            if let Some(registry) = &self.memory {
                return registry.lookup(name, arguments);
            }
        } else if pa_tools_chat::is_chat_tool(name) {
            if let Some(registry) = &self.chat {
                return registry.lookup(name, arguments);
            }
        } else if pa_perception::is_perception_tool(name) {
            if let Some(registry) = &self.perception {
                return registry.lookup(name, arguments);
            }
        } else if pa_actions::contract::is_action_tool(name) {
            if let Some(registry) = &self.actions {
                return registry.lookup(name, arguments);
            }
        } else if pa_connector_github::is_github_tool(name) {
            if let Some(registry) = &self.github {
                return registry.lookup(name, arguments);
            }
        } else if pa_connector_gitlab::is_gitlab_tool(name) {
            if let Some(registry) = &self.gitlab {
                return registry.lookup(name, arguments);
            }
        } else if pa_connector_forgejo::is_forgejo_tool(name) {
            if let Some(registry) = &self.forgejo {
                return registry.lookup(name, arguments);
            }
        } else if pa_connector_bitbucket::is_bitbucket_tool(name) {
            if let Some(registry) = &self.bitbucket {
                return registry.lookup(name, arguments);
            }
        } else if pa_connector_azuredevops::is_azure_tool(name) {
            if let Some(registry) = &self.azure {
                return registry.lookup(name, arguments);
            }
        } else if pa_connector_sourcehut::is_sourcehut_tool(name) {
            if let Some(registry) = &self.sourcehut {
                return registry.lookup(name, arguments);
            }
        } else if pa_tools_workspace::is_workspace_tool(name) {
            if let Some(registry) = &self.workspace {
                return registry.lookup(name, arguments);
            }
        } else if pa_tools_settings::is_settings_tool(name) {
            if let Some(registry) = &self.settings_tools {
                return registry.lookup(name, arguments);
            }
        } else if pa_tools_browser::is_browser_tool(name) {
            if let Some(registry) = &self.browser {
                return registry.lookup(name, arguments);
            }
        } else if pa_mcp_client::is_mcp_tool_name(name) {
            if let Some(registry) = &self.mcp {
                return registry.lookup(name, arguments);
            }
        } else if pa_tools_git::is_git_tool(name) {
            if let Some(registry) = &self.git {
                return registry.lookup(name, arguments);
            }
        } else if pa_tools_shell::is_shell_tool(name) {
            if let Some(registry) = &self.shell_tools {
                return registry.lookup(name, arguments);
            }
        } else if pa_tools_transfer::is_transfer_tool(name) {
            if let Some(registry) = &self.transfer {
                return registry.lookup(name, arguments);
            }
        } else if pa_tools_envdiag::is_envdiag_tool(name) {
            if let Some(registry) = &self.envdiag {
                return registry.lookup(name, arguments);
            }
        }
        EmptyRegistry.lookup(name, arguments)
    }

    fn tool_schemas(&self) -> serde_json::Value {
        let mut merged: Vec<serde_json::Value> = Vec::new();
        let mut extend = |schemas: serde_json::Value| {
            if let serde_json::Value::Array(rows) = schemas {
                merged.extend(rows);
            }
        };
        if let Some(registry) = &self.skills {
            extend(registry.tool_schemas());
        }
        if let Some(registry) = &self.memory {
            extend(registry.tool_schemas());
        }
        if let Some(registry) = &self.chat {
            extend(registry.tool_schemas());
        }
        if let Some(registry) = &self.perception {
            extend(registry.tool_schemas());
        }
        if let Some(registry) = &self.actions {
            extend(registry.tool_schemas());
        }
        if let Some(registry) = &self.github {
            extend(registry.tool_schemas());
        }
        if let Some(registry) = &self.gitlab {
            extend(registry.tool_schemas());
        }
        if let Some(registry) = &self.forgejo {
            extend(registry.tool_schemas());
        }
        if let Some(registry) = &self.bitbucket {
            extend(registry.tool_schemas());
        }
        if let Some(registry) = &self.azure {
            extend(registry.tool_schemas());
        }
        if let Some(registry) = &self.sourcehut {
            extend(registry.tool_schemas());
        }
        if let Some(registry) = &self.workspace {
            extend(registry.tool_schemas());
        }
        if let Some(registry) = &self.settings_tools {
            extend(registry.tool_schemas());
        }
        if let Some(registry) = &self.browser {
            extend(registry.tool_schemas());
        }
        if let Some(registry) = &self.mcp {
            extend(registry.tool_schemas());
        }
        if let Some(registry) = &self.git {
            extend(registry.tool_schemas());
        }
        if let Some(registry) = &self.shell_tools {
            extend(registry.tool_schemas());
        }
        if let Some(registry) = &self.transfer {
            extend(registry.tool_schemas());
        }
        if let Some(registry) = &self.envdiag {
            extend(registry.tool_schemas());
        }
        serde_json::Value::Array(merged)
    }

    fn tool_info(&self, name: &str) -> Option<ToolInfo> {
        if let Some(registry) = &self.skills {
            if let Some(info) = registry.tool_info(name) {
                return Some(info);
            }
        }
        if let Some(registry) = &self.memory {
            if let Some(info) = registry.tool_info(name) {
                return Some(info);
            }
        }
        if let Some(registry) = &self.chat {
            if let Some(info) = registry.tool_info(name) {
                return Some(info);
            }
        }
        if let Some(registry) = &self.perception {
            if let Some(info) = registry.tool_info(name) {
                return Some(info);
            }
        }
        if let Some(registry) = &self.actions {
            if let Some(info) = registry.tool_info(name) {
                return Some(info);
            }
        }
        if let Some(registry) = &self.github {
            if let Some(info) = registry.tool_info(name) {
                return Some(info);
            }
        }
        if let Some(registry) = &self.gitlab {
            if let Some(info) = registry.tool_info(name) {
                return Some(info);
            }
        }
        if let Some(registry) = &self.forgejo {
            if let Some(info) = registry.tool_info(name) {
                return Some(info);
            }
        }
        if let Some(registry) = &self.bitbucket {
            if let Some(info) = registry.tool_info(name) {
                return Some(info);
            }
        }
        if let Some(registry) = &self.azure {
            if let Some(info) = registry.tool_info(name) {
                return Some(info);
            }
        }
        if let Some(registry) = &self.sourcehut {
            if let Some(info) = registry.tool_info(name) {
                return Some(info);
            }
        }
        if let Some(registry) = &self.workspace {
            if let Some(info) = registry.tool_info(name) {
                return Some(info);
            }
        }
        if let Some(registry) = &self.settings_tools {
            if let Some(info) = registry.tool_info(name) {
                return Some(info);
            }
        }
        if let Some(registry) = &self.browser {
            if let Some(info) = registry.tool_info(name) {
                return Some(info);
            }
        }
        if let Some(registry) = &self.mcp {
            if let Some(info) = registry.tool_info(name) {
                return Some(info);
            }
        }
        if let Some(registry) = &self.git {
            if let Some(info) = registry.tool_info(name) {
                return Some(info);
            }
        }
        if let Some(registry) = &self.shell_tools {
            if let Some(info) = registry.tool_info(name) {
                return Some(info);
            }
        }
        if let Some(registry) = &self.transfer {
            if let Some(info) = registry.tool_info(name) {
                return Some(info);
            }
        }
        if let Some(registry) = &self.envdiag {
            if let Some(info) = registry.tool_info(name) {
                return Some(info);
            }
        }
        None
    }

    /// The approval hook: only the GitHub family acts on
    /// it (its write tools match approvals against prepared
    /// writes), so the hook forwards to the GitHub registry
    /// when one is installed. Every other family ignores
    /// it, per the trait's default.
    fn note_tool_approval(
        &self,
        name: &str,
        arguments: &serde_json::Value,
        rung: u32,
        at_unix: i64,
    ) {
        if let Some(registry) = &self.github {
            registry.note_tool_approval(name, arguments, rung, at_unix);
        }
    }

    /// The budget seam (NG18): only the chat tools
    /// family owns a per-turn budget, so the snapshot
    /// forwards to it when one is installed.
    fn search_budget_snapshot(&self) -> Option<serde_json::Value> {
        self.chat
            .as_ref()
            .and_then(|registry| registry.search_budget_snapshot())
    }

    /// The ask-detail seam (0.36.143): only the shell
    /// family acts on it (its pkg_install ask carries
    /// the install closure), so the hook forwards to
    /// the shell registry when one is installed. Every
    /// other family ignores it, per the trait's
    /// default.
    fn ask_detail(&self, name: &str, arguments: &serde_json::Value) -> Vec<String> {
        if pa_tools_shell::is_shell_tool(name) {
            if let Some(registry) = &self.shell_tools {
                return registry.ask_detail(name, arguments);
            }
        }
        Vec::new()
    }
}

/// The subagent family's inner tools seam (KG26): a
/// child agent runs its tools through the parent run's
/// own composite registry, so the child holds exactly
/// the parent's schemas, classifications, and lookups.
/// pa-subagents filters that set down to the child's
/// shape; nothing here adds a tool.
impl pa_subagents::InnerTools for MultiRegistry {
    fn schemas(&self) -> Vec<serde_json::Value> {
        match self.tool_schemas() {
            serde_json::Value::Array(rows) => rows,
            _ => Vec::new(),
        }
    }

    fn class_of(&self, name: &str) -> Option<String> {
        self.tool_info(name)
            .map(|info| info.class.as_str().to_owned())
    }

    fn call(&self, name: &str, arguments: &serde_json::Value) -> (String, bool) {
        let outcome = self.lookup(name, arguments);
        (outcome.text, outcome.is_error)
    }
}

/// The root registry installed on a run that asked for
/// the subagent family: the subagent tools route to the
/// subagent registry, and every other name routes to the
/// parent composite exactly as before. When no subagent
/// registry is installed this is a transparent wrapper
/// over the composite alone.
struct RootRegistry {
    inner: std::sync::Arc<MultiRegistry>,
    subagents: Option<SubagentRegistry>,
}

impl ToolRegistry for RootRegistry {
    fn lookup(&self, name: &str, arguments: &serde_json::Value) -> ToolOutcome {
        if pa_subagents::is_subagent_tool(name) {
            if let Some(registry) = &self.subagents {
                return registry.lookup(name, arguments);
            }
        }
        self.inner.lookup(name, arguments)
    }

    fn tool_schemas(&self) -> serde_json::Value {
        let mut merged: Vec<serde_json::Value> = Vec::new();
        if let serde_json::Value::Array(rows) = self.inner.tool_schemas() {
            merged.extend(rows);
        }
        if let Some(registry) = &self.subagents {
            if let serde_json::Value::Array(rows) = registry.tool_schemas() {
                merged.extend(rows);
            }
        }
        serde_json::Value::Array(merged)
    }

    fn tool_info(&self, name: &str) -> Option<ToolInfo> {
        if let Some(registry) = &self.subagents {
            if let Some(info) = registry.tool_info(name) {
                return Some(info);
            }
        }
        self.inner.tool_info(name)
    }

    fn note_tool_approval(
        &self,
        name: &str,
        arguments: &serde_json::Value,
        rung: u32,
        at_unix: i64,
    ) {
        self.inner
            .note_tool_approval(name, arguments, rung, at_unix);
    }

    fn search_budget_snapshot(&self) -> Option<serde_json::Value> {
        self.inner.search_budget_snapshot()
    }

    fn ask_detail(&self, name: &str, arguments: &serde_json::Value) -> Vec<String> {
        self.inner.ask_detail(name, arguments)
    }
}

/// Read a bool flag out of the begin JSON. Absent or not
/// a bool counts as false.
fn begin_flag(begin_value: &serde_json::Value, key: &str) -> bool {
    begin_value
        .get(key)
        .and_then(|flag| flag.as_bool())
        .unwrap_or(false)
}

/// Read a string value out of the begin JSON. Absent or
/// not a string counts as not carried.
fn begin_string(begin_value: &serde_json::Value, key: &str) -> Option<String> {
    begin_value
        .get(key)
        .and_then(|value| value.as_str())
        .map(str::to_owned)
}

/// The fail action handed back when a call names a handle
/// whose session is gone (ended, or never begun).
const GONE_ACTION: &str = "{\"action\":\"failed\",\"state\":\"failed\",\"class\":\"failure\",\"message\":\"The agent session is gone.\",\"trail\":[],\"pulses\":[]}";

/// Lock the session map, building it on first use. A
/// poisoned lock still yields its contents; one bad agent
/// call must not wedge the rest.
fn sessions() -> std::sync::MutexGuard<'static, HashMap<jlong, AgentSession>> {
    SESSIONS
        .get_or_init(|| Mutex::new(HashMap::new()))
        .lock()
        .unwrap_or_else(|e| e.into_inner())
}

/// Begin times by agent handle (Phase 9): the `now_unix`
/// the shell stamped on the begin call, updated by any
/// later command that carries its own `at_unix`. The
/// checkpoint persist helper reads it, because a
/// checkpoint needs a real updated time for the resume
/// dialog's date line and the report and command calls do
/// not reliably carry one.
static HANDLE_NOW: OnceLock<Mutex<HashMap<jlong, i64>>> = OnceLock::new();

/// Thread ids by agent handle (Phase 9): the begin call's
/// `thread_id`, which the checkpoint persist helper keys
/// saved checkpoints by. An absent thread id records an
/// empty string and checkpoint persistence skips the run.
static HANDLE_THREAD: OnceLock<Mutex<HashMap<jlong, String>>> = OnceLock::new();

/// Lock the handle times map, building it on first use.
fn handle_now_map() -> std::sync::MutexGuard<'static, HashMap<jlong, i64>> {
    HANDLE_NOW
        .get_or_init(|| Mutex::new(HashMap::new()))
        .lock()
        .unwrap_or_else(|e| e.into_inner())
}

/// Lock the handle thread map, building it on first use.
fn handle_thread_map() -> std::sync::MutexGuard<'static, HashMap<jlong, String>> {
    HANDLE_THREAD
        .get_or_init(|| Mutex::new(HashMap::new()))
        .lock()
        .unwrap_or_else(|e| e.into_inner())
}

/// Workspace roots by agent handle (run checks, Phase
/// 16, 0.36.125): the root of the WorkspaceConfig
/// `nativeAgentBegin` built for the run's workspace
/// registry, retained beside the handle times and thread
/// ids so the finish time run checks stamp reads each
/// changed file from the same root the run's tools used.
static HANDLE_WORKSPACE_ROOT: OnceLock<Mutex<HashMap<jlong, PathBuf>>> = OnceLock::new();

/// Lock the handle workspace root map, building it on
/// first use.
fn handle_workspace_root_map() -> std::sync::MutexGuard<'static, HashMap<jlong, PathBuf>> {
    HANDLE_WORKSPACE_ROOT
        .get_or_init(|| Mutex::new(HashMap::new()))
        .lock()
        .unwrap_or_else(|e| e.into_inner())
}

/// The workspace root retained for one handle, or the
/// current workspace root when the handle retained none
/// (a run whose workspace family never installed: its
/// changed list is empty in practice, so the stamp is a
/// pass through either way).
fn handle_workspace_root(handle: jlong) -> PathBuf {
    handle_workspace_root_map()
        .get(&handle)
        .cloned()
        .unwrap_or_else(crate::workspace_jni::workspace_root)
}

/// The best known time for one handle: its begin time,
/// updated by any command that carried an `at_unix`.
fn handle_now(handle: jlong) -> i64 {
    handle_now_map().get(&handle).copied().unwrap_or(0)
}

/// Note a time a report or command carried for one
/// handle, when it carried one at all.
fn note_handle_time(handle: jlong, input_text: &str) {
    if let Some(at) = serde_json::from_str::<serde_json::Value>(input_text)
        .ok()
        .and_then(|value| value.get("at_unix").and_then(|v| v.as_i64()))
    {
        handle_now_map().insert(handle, at);
    }
}

/// Persist one action's checkpoint object (Phase 9),
/// beside `persist_emitted_standing`: when an action JSON
/// from begin, report, or command carries a "checkpoint"
/// object, the run's saved state moves with it. A
/// checkpoint with "clear": true drops the thread's saved
/// checkpoint; any other checkpoint is saved under the
/// run's thread id with its "state" word and the best
/// known time for the handle. Persistence is skipped in
/// plain diag words when the checkpoint switch is off,
/// memory is off, the run named no thread, or the store
/// is not open: a skipped checkpoint never blocks the run.
fn persist_checkpoint(handle: jlong, action_json: &str) {
    let Some(checkpoint) = serde_json::from_str::<serde_json::Value>(action_json)
        .ok()
        .and_then(|value| value.get("checkpoint").cloned())
        .filter(|value| value.is_object())
    else {
        return;
    };
    let settings = state::settings_or_default();
    if !settings.memory_checkpoint_enabled {
        state::diag_log("memory: checkpoint not saved, memory_checkpoint_enabled is false");
        return;
    }
    if !settings.memory_enabled {
        state::diag_log("memory: checkpoint not saved, memory is switched off");
        return;
    }
    let thread_id = handle_thread_map()
        .get(&handle)
        .cloned()
        .unwrap_or_default();
    if thread_id.is_empty() {
        state::diag_log("memory: checkpoint not saved, the run named no thread");
        return;
    }
    let now = handle_now(handle);
    let clear = checkpoint
        .get("clear")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    let mut guard = state::MEMORY.lock();
    let Some(store) = guard.as_mut() else {
        state::diag_log("memory: checkpoint not saved, the store is not open");
        return;
    };
    if clear {
        let _ = store.clear_checkpoint(&thread_id);
        state::diag_log(&format!(
            "memory: checkpoint cleared for thread {thread_id}"
        ));
        return;
    }
    let state_word = checkpoint
        .get("state")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_owned();
    match store.save_checkpoint(&thread_id, &checkpoint.to_string(), &state_word, now) {
        Ok(()) => state::diag_log(&format!(
            "memory: checkpoint saved for thread {thread_id} with state {state_word}"
        )),
        Err(_) => state::diag_log(&format!(
            "memory: checkpoint save failed for thread {thread_id} in the store"
        )),
    }
}

/// The text of the last user message in a begin messages
/// array: a string content as it stands, or the text
/// parts of an array content joined. Empty when the
/// messages carry no user message.
fn last_user_text(messages: &serde_json::Value) -> String {
    let Some(rows) = messages.as_array() else {
        return String::new();
    };
    let mut text = String::new();
    for row in rows {
        if row.get("role").and_then(|v| v.as_str()) != Some("user") {
            continue;
        }
        match row.get("content") {
            Some(serde_json::Value::String(s)) => text = s.clone(),
            Some(serde_json::Value::Array(parts)) => {
                let joined: Vec<String> = parts
                    .iter()
                    .filter_map(|part| part.get("text").and_then(|v| v.as_str()).map(str::to_owned))
                    .collect();
                if !joined.is_empty() {
                    text = joined.join("\n");
                }
            }
            _ => {}
        }
    }
    text
}

/// One tool family a resume can reinstate: the begin
/// flag that installs it, the family name the begin's
/// "tool_families" list charges it under, and its schema
/// token estimate from settings.
struct ResumeFamily {
    flag: &'static str,
    name: &'static str,
    estimate: u64,
}

/// The family that owns one tool name, in the same order
/// the composite registry routes names to families: the
/// first family whose tool predicate claims the name is
/// its owner. `None` when no family owns the name.
fn resume_family_for_tool(name: &str, settings: &Settings) -> Option<ResumeFamily> {
    let (flag, family_name, estimate) = if crate::skills_jni::is_skills_tool(name) {
        (
            "skills_tools",
            "skills",
            settings.skills_family_token_estimate,
        )
    } else if pa_memory::is_memory_tool(name) {
        (
            "memory_tools",
            "memory",
            settings.memory_family_token_estimate,
        )
    } else if pa_tools_chat::is_chat_tool(name) {
        (
            "chat_tools",
            "chat_tools",
            settings.chat_family_token_estimate,
        )
    } else if pa_perception::is_perception_tool(name) {
        (
            "perception_tools",
            "perception",
            settings.perception_family_token_estimate,
        )
    } else if pa_actions::contract::is_action_tool(name) {
        (
            "action_tools",
            "actions",
            settings.actions_family_token_estimate,
        )
    } else if pa_connector_github::is_github_tool(name) {
        (
            "github_tools",
            "github",
            settings.github_family_token_estimate,
        )
    } else if pa_connector_gitlab::is_gitlab_tool(name) {
        (
            "gitlab_tools",
            "gitlab",
            settings.gitlab_family_token_estimate,
        )
    } else if pa_connector_forgejo::is_forgejo_tool(name) {
        (
            "forgejo_tools",
            "forgejo",
            settings.forgejo_family_token_estimate,
        )
    } else if pa_connector_bitbucket::is_bitbucket_tool(name) {
        (
            "bitbucket_tools",
            "bitbucket",
            settings.bitbucket_family_token_estimate,
        )
    } else if pa_connector_azuredevops::is_azure_tool(name) {
        (
            "azure_tools",
            "azure",
            settings.azuredevops_family_token_estimate,
        )
    } else if pa_connector_sourcehut::is_sourcehut_tool(name) {
        (
            "sourcehut_tools",
            "sourcehut",
            settings.sourcehut_family_token_estimate,
        )
    } else if pa_tools_git::is_git_tool(name) {
        ("git_tools", "git_tools", settings.git_family_token_estimate)
    } else if pa_tools_shell::is_shell_tool(name) {
        (
            "shell_tools",
            "shell_tools",
            settings.shell_family_token_estimate,
        )
    } else if pa_subagents::is_subagent_tool(name) {
        (
            "subagent_tools",
            "subagents",
            settings.subagents_family_token_estimate,
        )
    } else if pa_tools_settings::is_settings_tool(name) {
        (
            "settings_tools",
            "settings_tools",
            settings.settings_family_token_estimate,
        )
    } else if pa_tools_transfer::is_transfer_tool(name) {
        (
            "transfer_tools",
            "transfer_tools",
            settings.transfer_family_token_estimate,
        )
    } else if pa_tools_envdiag::is_envdiag_tool(name) {
        (
            "envdiag_tools",
            "envdiag",
            settings.envdiag_family_token_estimate,
        )
    } else if pa_tools_workspace::is_workspace_tool(name) {
        (
            "workspace_tools",
            "workspace",
            settings.workspace_family_token_estimate,
        )
    } else if pa_tools_browser::is_browser_tool(name) {
        (
            "browser_tools",
            "browser",
            settings.browser_family_token_estimate,
        )
    } else if pa_mcp_client::is_mcp_tool_name(name) {
        ("mcp_tools", "mcp", settings.mcp_family_token_estimate)
    } else {
        return None;
    };
    Some(ResumeFamily {
        flag,
        name: family_name,
        estimate,
    })
}

/// One tool family's begin shape: the begin flag that
/// installs it, the name the begin's "tool_families" list
/// charges it under, the family id a Pal's tool set names
/// it by (module 15-pals' known family list), and the
/// extra begin keys that belong to the family alone (its
/// credential and address keys), which a restriction
/// removes with the flag. The flag and charge name match
/// `resume_family_for_tool`'s pairs and the shell's
/// addFamily keys; the family id matches
/// `pa_pals::known_families`. The enumeration test at the
/// bottom of this file pins this table against the known
/// family list, so a family added there without a row
/// here fails the build's tests instead of slipping past
/// the restriction.
struct FamilyBeginShape {
    flag: &'static str,
    charge_name: &'static str,
    family_id: &'static str,
    extra_keys: &'static [&'static str],
}

const FAMILY_BEGIN_SHAPES: &[FamilyBeginShape] = &[
    FamilyBeginShape {
        flag: "skills_tools",
        charge_name: "skills",
        family_id: "skills",
        extra_keys: &[],
    },
    FamilyBeginShape {
        flag: "memory_tools",
        charge_name: "memory",
        family_id: "memory",
        extra_keys: &[],
    },
    FamilyBeginShape {
        flag: "chat_tools",
        charge_name: "chat_tools",
        family_id: "chat_tools",
        extra_keys: &[],
    },
    FamilyBeginShape {
        flag: "perception_tools",
        charge_name: "perception",
        family_id: "perception",
        extra_keys: &[],
    },
    FamilyBeginShape {
        flag: "action_tools",
        charge_name: "actions",
        family_id: "actions",
        extra_keys: &[],
    },
    FamilyBeginShape {
        flag: "github_tools",
        charge_name: "github",
        family_id: "github_read",
        extra_keys: &["github_token"],
    },
    FamilyBeginShape {
        flag: "gitlab_tools",
        charge_name: "gitlab",
        family_id: "gitlab_read",
        extra_keys: &["gitlab_token", "gitlab_base"],
    },
    FamilyBeginShape {
        flag: "forgejo_tools",
        charge_name: "forgejo",
        family_id: "forgejo_read",
        extra_keys: &["forgejo_token", "forgejo_instance"],
    },
    FamilyBeginShape {
        flag: "bitbucket_tools",
        charge_name: "bitbucket",
        family_id: "bitbucket_read",
        extra_keys: &["bitbucket_token", "bitbucket_email"],
    },
    FamilyBeginShape {
        flag: "azure_tools",
        charge_name: "azure",
        family_id: "azuredevops_read",
        extra_keys: &["azure_token", "azure_org"],
    },
    FamilyBeginShape {
        flag: "sourcehut_tools",
        charge_name: "sourcehut",
        family_id: "sourcehut_read",
        extra_keys: &["sourcehut_token"],
    },
    FamilyBeginShape {
        flag: "workspace_tools",
        charge_name: "workspace",
        family_id: "workspace",
        extra_keys: &[],
    },
    FamilyBeginShape {
        flag: "settings_tools",
        charge_name: "settings_tools",
        family_id: "settings_tools",
        extra_keys: &[],
    },
    FamilyBeginShape {
        flag: "browser_tools",
        charge_name: "browser",
        family_id: "browser",
        extra_keys: &[],
    },
    FamilyBeginShape {
        flag: "mcp_tools",
        charge_name: "mcp",
        family_id: "mcp",
        extra_keys: &[],
    },
    FamilyBeginShape {
        flag: "git_tools",
        charge_name: "git_tools",
        family_id: "git_tools",
        extra_keys: &[],
    },
    FamilyBeginShape {
        flag: "shell_tools",
        charge_name: "shell_tools",
        family_id: "shell_tools",
        extra_keys: &[],
    },
    FamilyBeginShape {
        flag: "transfer_tools",
        charge_name: "transfer_tools",
        family_id: "transfer_tools",
        extra_keys: &[],
    },
    FamilyBeginShape {
        flag: "envdiag_tools",
        charge_name: "envdiag",
        family_id: "envdiag",
        extra_keys: &["github_token"],
    },
    FamilyBeginShape {
        flag: "subagent_tools",
        charge_name: "subagents",
        family_id: "subagents",
        extra_keys: &["subagent_door_base_url", "subagent_door_api_key"],
    },
];

/// Apply the active Pal's tool set restriction to a begin
/// value (U1): when the begin carries a "pal_tool_set"
/// whose value names a restricted set (module 15-pals'
/// `restriction_for`: anything but "none" or empty), every
/// family outside the set loses its install flag, its
/// charge entry, and its family-only keys, so the session
/// that begins from this value can neither install nor
/// charge for a family the Pal left out. This runs after
/// the begin preps, so families a resume reinstated from
/// the checkpoint ledger are intersected too, and before
/// the flags below are read, so the registry install sees
/// only the restricted begin. The shell applies the same
/// rule to its own family flags before the begin is built
/// (its offered tool list follows them); this pass is the
/// backstop that holds even for a begin the shell's pass
/// never saw, and it never adds a family: restriction
/// only removes. Returns the family ids removed, in table
/// order, for the caller's diagnostics and the tests.
fn apply_pal_tool_set_restriction(begin_value: &mut serde_json::Value) -> Vec<String> {
    let mut removed = Vec::new();
    let Some(stored) = begin_string(begin_value, "pal_tool_set") else {
        return removed;
    };
    let Some(allowed) = pa_pals::restriction_for(&stored) else {
        return removed;
    };
    let allowed: std::collections::HashSet<&str> = allowed.iter().map(String::as_str).collect();
    scrub_families_not_allowed(begin_value, &allowed, "the active Pal's tool set")
}

/// Remove every family outside `allowed` from a begin
/// value: its install flag, its charge entry, and its
/// family-only keys. Shared by the Pal restriction (U1)
/// and the workspace tool gate (U13); both only remove,
/// never add. `source` names the restriction in the diag
/// line. Returns the family ids removed, in table order.
fn scrub_families_not_allowed(
    begin_value: &mut serde_json::Value,
    allowed: &std::collections::HashSet<&str>,
    source: &str,
) -> Vec<String> {
    let mut removed = Vec::new();
    let Some(obj) = begin_value.as_object_mut() else {
        return removed;
    };
    for shape in FAMILY_BEGIN_SHAPES {
        if allowed.contains(shape.family_id) {
            continue;
        }
        let had_flag = obj.remove(shape.flag).is_some();
        for key in shape.extra_keys {
            obj.remove(*key);
        }
        let mut had_charge = false;
        if let Some(rows) = obj
            .get_mut("tool_families")
            .and_then(|value| value.as_array_mut())
        {
            let before = rows.len();
            rows.retain(|row| {
                row.get("name").and_then(|name| name.as_str()) != Some(shape.charge_name)
            });
            had_charge = rows.len() != before;
        }
        if had_flag || had_charge {
            removed.push(shape.family_id.to_owned());
            state::diag_log(&format!(
                "agent: {source} does not include the {} family, so it was removed from this run's begin",
                shape.family_id
            ));
        }
    }
    removed
}

/// Resolve the current workspace tool gate (U13): the
/// trusted workspace document for the single workspace
/// root the NG33 surface reads, parsed into a gate. An
/// absent, untrusted, changed, or refused document
/// exposes no extra map, so it gates nothing.
pub(crate) fn current_workspace_gate(settings: &Settings) -> pa_workspace_config::ToolGate {
    let known: Vec<String> = pa_pals::known_families()
        .iter()
        .map(|family| family.id.to_owned())
        .collect();
    let known_refs: Vec<&str> = known.iter().map(String::as_str).collect();
    let Some(files_dir) = state::with_state(|state| state.files_dir.clone()) else {
        return pa_workspace_config::ToolGate::inactive();
    };
    let workspace = crate::workspace_jni::workspace_root();
    let mut log = |line: &str| state::diag_log(line);
    let report = pa_workspace_config::resolve(&workspace, &files_dir, settings, &mut log);
    pa_workspace_config::ToolGate::from_extra(&report.extra, settings, &known_refs)
}

/// Apply one parsed workspace tool gate to a begin value
/// (U13): every family the gate does not allow loses its
/// flag, charge entry, and family-only keys, exactly as
/// the Pal restriction removes them. This runs after the
/// Pal restriction, so the two intersect and neither can
/// restore what the other removed. Returns the family
/// ids removed, in table order.
fn apply_workspace_tool_gate(
    begin_value: &mut serde_json::Value,
    gate: &pa_workspace_config::ToolGate,
    settings: &Settings,
) -> Vec<String> {
    if !gate.active {
        return Vec::new();
    }
    let before: Vec<String> = pa_pals::known_families()
        .iter()
        .map(|family| family.id.to_owned())
        .collect();
    let allowed = gate.allowed_families(&before, settings);
    state::diag_log(&format!(
        "{}: allowed={} can_edit={} unknown={} dropped={}",
        pa_workspace_config::EVENT_GATING_APPLIED,
        allowed.len(),
        gate.can_edit,
        gate.unknown_count,
        gate.dropped_count
    ));
    let allowed: std::collections::HashSet<&str> = allowed.iter().map(String::as_str).collect();
    scrub_families_not_allowed(begin_value, &allowed, "the workspace tool gate")
}

/// Reinstate the tool families a resumed run already
/// used (run survival): family selection for a fresh run
/// is keyword driven from the triggering message, so a
/// resume message like "continue" selects nothing, and
/// without this step the resumed session would run with
/// none of the families the earlier run had, its calls
/// answering that no tools are connected. For every tool
/// named in the checkpoint's seeded ledger, the family
/// that owns that tool is activated on the begin value:
/// its install flag is set, and a "tool_families" charge
/// entry rides beside the ones the fresh begin selected,
/// unless that family is already there. A family the
/// fresh begin already selected is left exactly as it
/// was. No family is special here: the rule is
/// family-from-ledger for any family.
fn activate_resume_families(
    begin_value: &mut serde_json::Value,
    tool_events: &[serde_json::Value],
    settings: &Settings,
) {
    let mut families: Vec<ResumeFamily> = Vec::new();
    for event in tool_events {
        let Some(name) = event.get("name").and_then(|n| n.as_str()) else {
            continue;
        };
        if let Some(family) = resume_family_for_tool(name, settings) {
            if !families.iter().any(|f| f.flag == family.flag) {
                families.push(family);
            }
        }
    }
    if families.is_empty() {
        return;
    }
    // Read the fresh begin's own selections first, so the
    // mutable pass below only adds what is missing.
    let already_active: Vec<bool> = families
        .iter()
        .map(|family| begin_flag(begin_value, family.flag))
        .collect();
    let already_charged: Vec<bool> = families
        .iter()
        .map(|family| {
            begin_value
                .get("tool_families")
                .and_then(|f| f.as_array())
                .map(|rows| {
                    rows.iter()
                        .any(|row| row.get("name").and_then(|n| n.as_str()) == Some(family.name))
                })
                .unwrap_or(false)
        })
        .collect();
    let Some(obj) = begin_value.as_object_mut() else {
        return;
    };
    for (index, family) in families.iter().enumerate() {
        if !already_active[index] {
            obj.insert(family.flag.to_owned(), serde_json::json!(true));
            state::diag_log(&format!(
                "agent: resume reinstated the {} tool family from the checkpoint tool ledger",
                family.name
            ));
        }
        if !already_charged[index] {
            let entry = serde_json::json!({
                "name": family.name,
                "tokens": family.estimate,
            });
            match obj
                .entry("tool_families".to_owned())
                .or_insert_with(|| serde_json::json!([]))
                .as_array_mut()
            {
                Some(rows) => rows.push(entry),
                None => {
                    obj.insert("tool_families".to_owned(), serde_json::json!([entry]));
                }
            }
        }
    }
}

/// Prepare a resume from a stored checkpoint (Phase 9):
/// when the begin JSON carries "resume_checkpoint": true
/// and a thread id and the store holds a checkpoint for
/// it, the begin messages are replaced by the payload's
/// messages and a "resume" object (steps_used,
/// current_step, plan_text, tool_events, step_records,
/// plan_claimed,
/// plan_proof, compaction_no_progress_count) from the
/// payload rides along. The tool events, plan proof, and
/// no-progress count are the run survival carry: absent
/// keys in an older checkpoint ride as empty or zero, so
/// the session falls back to today's fresh behavior for
/// them. The seeded ledger also reinstates the tool
/// families the earlier run used (see
/// `activate_resume_families`), so the resumed session
/// offers those families again no matter what the
/// triggering message says. Any other shape begins
/// unchanged, with the reason in plain diag words; a
/// resume problem never blocks the run.
fn prepare_resume(begin_value: &mut serde_json::Value) {
    if !begin_flag(begin_value, "resume_checkpoint") {
        return;
    }
    let settings = state::settings_or_default();
    if !settings.memory_checkpoint_enabled {
        state::diag_log("memory: run resume skipped, memory_checkpoint_enabled is false");
        return;
    }
    let Some(thread_id) = begin_string(begin_value, "thread_id") else {
        state::diag_log("memory: run resume skipped, the begin named no thread");
        return;
    };
    let checkpoint = {
        let mut guard = state::MEMORY.lock();
        match guard.as_mut() {
            Some(store) => store.load_checkpoint(&thread_id).ok().flatten(),
            None => None,
        }
    };
    let Some(checkpoint) = checkpoint else {
        state::diag_log(&format!(
            "memory: no checkpoint held for thread {thread_id}, the run begins fresh"
        ));
        return;
    };
    let payload: serde_json::Value = match serde_json::from_str(&checkpoint.payload_json) {
        Ok(value) => value,
        Err(_) => {
            state::diag_log(&format!(
                "memory: the checkpoint for thread {thread_id} could not be read, the run begins fresh"
            ));
            return;
        }
    };
    let Some(messages) = payload.get("messages").cloned() else {
        state::diag_log(&format!(
            "memory: the checkpoint for thread {thread_id} carried no messages, the run begins fresh"
        ));
        return;
    };
    let current_step = payload
        .get("current_step")
        .cloned()
        .unwrap_or(serde_json::Value::Null);
    let step_word = current_step
        .as_i64()
        .map(|n| n.to_string())
        .unwrap_or_else(|| "an unknown step".to_owned());
    let budget_record = payload
        .get("task_budget")
        .cloned()
        .unwrap_or(serde_json::json!({}));
    let resume = serde_json::json!({
        "steps_used": payload.get("steps_used").cloned().unwrap_or(serde_json::json!(0)),
        "current_step": current_step,
        "plan_text": payload.get("plan_text").cloned().unwrap_or(serde_json::json!("")),
        "tool_events": payload.get("tool_events").cloned().unwrap_or(serde_json::json!([])),
        "step_records": payload.get("step_records").cloned().unwrap_or(serde_json::json!([])),
        "plan_claimed": payload.get("plan_claimed").cloned().unwrap_or(serde_json::json!([])),
        "plan_proof": payload.get("plan_proof").cloned().unwrap_or(serde_json::json!([])),
        "compaction_no_progress_count": payload
            .get("compaction_no_progress_count")
            .cloned()
            .unwrap_or(serde_json::json!(0)),
        // NG15: the checkpoint's task budget record seeds
        // the resumed session's spent totals, so a resume
        // keeps what the earlier segment already used. An
        // older checkpoint without the record resumes with
        // zeroed budget usage.
        "budget_used_tokens": budget_record
            .get("used_tokens")
            .cloned()
            .unwrap_or(serde_json::json!(0)),
        "budget_used_cost_usd": budget_record
            .get("used_cost_usd")
            .cloned()
            .unwrap_or(serde_json::json!(0)),
        "budget_elapsed_ms": budget_record
            .get("elapsed_ms")
            .cloned()
            .unwrap_or(serde_json::json!(0)),
        // 0.36.145: the checkpoint's per-request usage
        // rows seed the resumed session's cache surface,
        // so a resumed run's pill covers the whole run,
        // not only the segment after the resume. An
        // older checkpoint without the array resumes
        // with no rows.
        "usage_rows": payload
            .get("usage_rows")
            .cloned()
            .unwrap_or(serde_json::json!([])),
    });
    if let Some(obj) = begin_value.as_object_mut() {
        obj.insert("messages".to_owned(), messages);
        obj.insert("resume".to_owned(), resume);
    }
    // The families the earlier run used come back with
    // the resume: the seeded ledger's tool names reinstate
    // their families on this begin, in addition to
    // whatever the fresh begin selected, so the resumed
    // session does not depend on the wording of the
    // message that triggered it.
    let seeded_events = payload
        .get("tool_events")
        .and_then(|t| t.as_array())
        .cloned()
        .unwrap_or_default();
    activate_resume_families(begin_value, &seeded_events, &settings);
    state::diag_log(&format!(
        "memory: run resume prepared for thread {thread_id} from checkpoint at step {step_word}"
    ));
}

/// Prepare the recall block for a begin (Phase 9): when
/// memory is enabled and the store is open, the recall
/// for the last user message (or the off notice when
/// personalization is off, both through
/// `crate::memory_jni::recall_block_json`, which logs
/// its own diag line with ids and counts only) is handed
/// to the session as content: the begin JSON carries the
/// block text itself under "memory_recall" and the
/// memory ids under "memory_ids". The prep inserts
/// nothing into the begin messages and states no token
/// count: the session derives the charge from the
/// content, applies any shed to it, and puts what loaded
/// on the wire as part of the lead system message. An
/// empty block changes nothing; any failure in the prep
/// is logged in plain words and the run begins unchanged,
/// never blocked on memory.
fn prepare_recall(begin_value: &mut serde_json::Value) {
    let settings = state::settings_or_default();
    if !settings.memory_enabled {
        return;
    }
    if state::MEMORY.lock().is_none() {
        return;
    }
    let thread_id = begin_string(begin_value, "thread_id").unwrap_or_default();
    let brain_class = begin_string(begin_value, "brain_class")
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "local".to_owned());
    let query = begin_value
        .get("messages")
        .map(last_user_text)
        .unwrap_or_default();
    let recall_json = crate::memory_jni::recall_block_json(&thread_id, &query, &brain_class);
    let recall: serde_json::Value = match serde_json::from_str(&recall_json) {
        Ok(value) => value,
        Err(_) => {
            state::diag_log("memory: recall prep failed, the recall answer did not parse; the run begins unchanged");
            return;
        }
    };
    let block = recall
        .get("block")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_owned();
    if block.is_empty() {
        return;
    }
    let ids = recall.get("ids").cloned().unwrap_or(serde_json::json!([]));
    let Some(obj) = begin_value.as_object_mut() else {
        state::diag_log(
            "memory: recall prep failed, the begin was not an object; the run begins unchanged",
        );
        return;
    };
    obj.insert("memory_recall".to_owned(), serde_json::json!(block));
    obj.insert("memory_ids".to_owned(), ids);
}

/// Prepare the workspace notes block for a begin
/// (KG30): when the begin asks for the workspace family
/// and workspace notes are switched on, the core notes
/// of the app's one workspace (plus its topic names) are
/// built by pa-tools-workspace from that workspace's
/// files only and handed to the session as content under
/// "workspace_notes". A chat begin (no workspace flag)
/// gets nothing, so notes never ride a run that is not
/// working in that workspace, and notes from any other
/// folder are never read: the block is rooted at the
/// workspace root alone. An empty block changes nothing;
/// any failure is logged in plain words and the run
/// begins unchanged.
fn prepare_workspace_notes(begin_value: &mut serde_json::Value) {
    if !begin_flag(begin_value, "workspace_tools") {
        return;
    }
    let settings = state::settings_or_default();
    if !settings.tools_workspace_enabled || !settings.workspace_notes_enabled {
        return;
    }
    let config = crate::workspace_jni::workspace_config(&settings);
    let block = pa_tools_workspace::recall_block(&config);
    if block.is_empty() {
        return;
    }
    state::diag_log(
        "workspace_notes: notes recalled for a workspace run (core and topic names only in the log)",
    );
    let Some(obj) = begin_value.as_object_mut() else {
        state::diag_log(
            "workspace_notes: recall prep failed, the begin was not an object; the run begins unchanged",
        );
        return;
    };
    obj.insert("workspace_notes".to_owned(), serde_json::json!(block));
}

/// Prepare the skills index and playbook block for a
/// begin (Phase 10): when skills are enabled, the index
/// for the last user message and the foreground app (both
/// through `crate::skills_jni::prepare_skills_json`,
/// which logs its own diag lines with names and counts
/// only) rides on the begin JSON as "skills_index", and a
/// non-empty playbook block is handed to the session as
/// content under "playbook", with the loaded playbook
/// names under "playbook_names". The prep inserts
/// nothing into the begin messages and states no token
/// count for the block: the session derives the charge
/// from the content, applies any shed to it, and puts
/// what loaded on the wire as part of the lead system
/// message. An empty index or block changes nothing for
/// its part; any failure in the prep is logged in plain
/// words and the run begins unchanged, never blocked on
/// playbooks.
fn prepare_skills(begin_value: &mut serde_json::Value) {
    let settings = state::settings_or_default();
    if !settings.skills_enabled {
        return;
    }
    let brain_class = begin_string(begin_value, "brain_class")
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "local".to_owned());
    let foreground = begin_string(begin_value, "foreground_package").filter(|s| !s.is_empty());
    let query = begin_value
        .get("messages")
        .map(last_user_text)
        .unwrap_or_default();
    let prepared_json =
        crate::skills_jni::prepare_skills_json(foreground.as_deref(), &query, &brain_class);
    let prepared: serde_json::Value = match serde_json::from_str(&prepared_json) {
        Ok(value) => value,
        Err(_) => {
            state::diag_log("skills: prepare prep failed, the prepare answer did not parse; the run begins unchanged");
            return;
        }
    };
    let index = prepared
        .get("index")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_owned();
    let block = prepared
        .get("block")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_owned();
    if index.is_empty() && block.is_empty() {
        return;
    }
    let Some(obj) = begin_value.as_object_mut() else {
        state::diag_log(
            "skills: prepare prep failed, the begin was not an object; the run begins unchanged",
        );
        return;
    };
    if !index.is_empty() {
        obj.insert("skills_index".to_owned(), serde_json::json!(index));
    }
    if !block.is_empty() {
        let names = prepared
            .get("names")
            .cloned()
            .unwrap_or(serde_json::json!([]));
        obj.insert("playbook".to_owned(), serde_json::json!(block));
        obj.insert("playbook_names".to_owned(), names);
    }
}

/// Drain an action JSON's "trail" lines into the
/// diagnostic log, one diag line per trail entry. Returns
/// false when the action JSON does not parse; the caller
/// then hands the raw string back unchanged.
fn log_trail(action_json: &str) -> bool {
    let parsed: serde_json::Value = match serde_json::from_str(action_json) {
        Ok(value) => value,
        Err(_) => {
            state::diag_log("agent: action JSON did not parse, trail not logged");
            return false;
        }
    };
    if let Some(trail) = parsed.get("trail").and_then(|t| t.as_array()) {
        for line in trail.iter().filter_map(|t| t.as_str()) {
            state::diag_log(line);
        }
    }
    true
}

/// The language word for one changed file, from its
/// extension, in the canonical ids the run checks
/// engine names (its ast_taint file_language table).
/// An extension the engine does not name rides as the
/// extension itself; no extension rides empty.
fn checks_language_for(path: &str) -> String {
    let ext = path
        .rsplit('/')
        .next()
        .and_then(|name| name.rsplit_once('.').map(|(_, ext)| ext))
        .unwrap_or("")
        .to_ascii_lowercase();
    match ext.as_str() {
        "rs" => "rust".to_owned(),
        "py" => "python".to_owned(),
        "js" | "jsx" | "mjs" | "cjs" => "javascript".to_owned(),
        "ts" | "tsx" => "typescript".to_owned(),
        other => other.to_owned(),
    }
}

/// Stamp the real run checks verification onto a
/// finished action (Phase 16, 0.36.125): when the checks
/// master switch and the auto run switch are both on and
/// the action carries changed files, read each file's
/// current content from the workspace `root`, run the
/// enabled packs through pa-run-checks, replace the
/// action's "verification" with the report's line, and
/// add the full report under "checks". Nothing else on
/// the action changes, and "changed_files" stays: it is
/// honest record data.
///
/// The record path this serves: the Java driver's
/// settleFinished copies "verification" (and "plan" and
/// "groups") out of this action into the stored run
/// record RunRender renders, so stamping here, inside
/// `next_action` before the action returns, is at or
/// before the record write.
///
/// A file that cannot be read, or whose path escapes
/// the root, is a diag line and a refusal entry in the
/// checks report, never a silent skip. The read side is
/// bounded by the crate's named caps: at most
/// `max_files_per_run` files, and at most
/// `max_file_bytes` bytes read from one file (content
/// past the cap is skipped with a diag line; the engine
/// truncates what it is handed to the same cap).
///
/// When the switches are off, the action is not a
/// finished action, or there are no changed files, the
/// input string passes through byte identical.
fn stamp_run_checks(action_json: &str, settings: &Settings, root: &Path) -> String {
    if !settings.checks_enabled || !settings.checks_auto_run {
        return action_json.to_owned();
    }
    let Ok(mut action) = serde_json::from_str::<serde_json::Value>(action_json) else {
        return action_json.to_owned();
    };
    if action.get("action").and_then(|v| v.as_str()) != Some("finished") {
        return action_json.to_owned();
    }
    let changed: Vec<String> = action
        .get("changed_files")
        .and_then(|v| v.as_array())
        .map(|rows| {
            rows.iter()
                .filter_map(|row| row.as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default();
    if changed.is_empty() {
        return action_json.to_owned();
    }
    let config = pa_run_checks::CheckConfig::default();
    if changed.len() > config.max_files_per_run {
        state::diag_log(&format!(
            "run checks: {} changed files exceed the cap of {}, so only the first {} are checked",
            changed.len(),
            config.max_files_per_run,
            config.max_files_per_run
        ));
    }
    let mut files: Vec<pa_run_checks::types::SnapFile> = Vec::new();
    let mut read_refusals: Vec<serde_json::Value> = Vec::new();
    for rel in changed.iter().take(config.max_files_per_run) {
        let resolved = match pa_tools_workspace::resolve_in_workspace(root, rel) {
            Ok(path) => path,
            Err(why) => {
                state::diag_log(&format!(
                    "run checks: changed file {rel} was not read: {why}"
                ));
                read_refusals.push(serde_json::json!({
                    "rule_id": "RUN-CHECKS-READ",
                    "primitive": "file_read",
                    "reason": format!("the changed file could not be read: {why}"),
                }));
                continue;
            }
        };
        let read = std::fs::File::open(&resolved).and_then(|file| {
            let mut buf = Vec::new();
            file.take(config.max_file_bytes as u64 + 1)
                .read_to_end(&mut buf)
                .map(|_| buf)
        });
        let mut buf = match read {
            Ok(buf) => buf,
            Err(error) => {
                state::diag_log(&format!(
                    "run checks: changed file {rel} was not read: {error}"
                ));
                read_refusals.push(serde_json::json!({
                    "rule_id": "RUN-CHECKS-READ",
                    "primitive": "file_read",
                    "reason": format!("the changed file could not be read: {error}"),
                }));
                continue;
            }
        };
        if buf.len() > config.max_file_bytes {
            state::diag_log(&format!(
                "run checks: changed file {rel} is larger than the {} byte cap, so only its first {} bytes are checked",
                config.max_file_bytes, config.max_file_bytes
            ));
            buf.truncate(config.max_file_bytes);
        }
        let content = String::from_utf8_lossy(&buf).into_owned();
        files.push(pa_run_checks::types::SnapFile {
            path: rel.clone(),
            language: checks_language_for(rel),
            size_bytes: content.len(),
            content,
        });
    }
    let pack_ids = pa_run_checks::packs::enabled_pack_ids(&settings.checks_disabled_packs);
    let report = pa_run_checks::check_files(
        files,
        &pack_ids,
        &settings.checks_fail_severity,
        &config,
        &|line| state::diag_log(line),
    );
    let counts = report.counts;
    state::diag_log(&format!(
        "run checks done: {} ({} findings: {} low, {} medium, {} high, {} critical, {} other; {} read refusals)",
        report.verification_line,
        counts.total(),
        counts.low,
        counts.medium,
        counts.high,
        counts.critical,
        counts.other,
        read_refusals.len()
    ));
    let mut checks = match serde_json::to_value(&report) {
        Ok(value) => value,
        Err(_) => {
            state::diag_log(
                "run checks: the check report could not be serialized, so the finished action keeps its plain verification line",
            );
            return action_json.to_owned();
        }
    };
    if !read_refusals.is_empty() {
        if let Some(rows) = checks.get_mut("refusals").and_then(|v| v.as_array_mut()) {
            let extra = read_refusals.len();
            rows.extend(read_refusals);
            if let Some(stats) = checks.get_mut("stats") {
                if let Some(n) = stats.get_mut("rules_refused").and_then(|v| v.as_u64()) {
                    stats["rules_refused"] = serde_json::json!(n + extra as u64);
                }
            }
        }
    }
    if let Some(obj) = action.as_object_mut() {
        obj.insert(
            "verification".to_owned(),
            serde_json::json!(report.verification_line),
        );
        obj.insert("checks".to_owned(), checks);
        // The pulse path the driver has outside a session
        // is the action's own "pulses" array: the stamp
        // appends the counts free pulse name to it (the
        // counts themselves ride the diag line above,
        // never file contents).
        if let Some(pulses) = obj.get_mut("pulses").and_then(|v| v.as_array_mut()) {
            pulses.push(serde_json::json!("run_checks_done"));
        }
    }
    action.to_string()
}

/// Run one step call (`report`, `report_compaction`, or
/// `command`) against the session under `handle` and
/// return its next action JSON, trail drained to the diag
/// log. An unknown handle returns the plain fail action
/// saying the session is gone, never a panic.
fn next_action(handle: jlong, input: &str, call: fn(&mut AgentSession, &str) -> String) -> String {
    let action_json = {
        let mut map = sessions();
        match map.get_mut(&handle) {
            Some(session) => call(session, input),
            None => return GONE_ACTION.to_string(),
        }
    };
    // Run checks stamp (Phase 16, 0.36.125): a finished
    // action is stamped here, the one funnel every step
    // call passes through, before the checkpoint persist
    // and before the action returns to the Java driver
    // that copies it into the stored run record.
    let action_json = stamp_run_checks(
        &action_json,
        &state::settings_or_default(),
        &handle_workspace_root(handle),
    );
    log_trail(&action_json);
    persist_checkpoint(handle, &action_json);
    persist_learned_context_limit(&action_json);
    action_json
}

/// Persist an overflow learned window (NG13) the moment
/// the session emits it. The compact action that starts
/// an overflow recovery's compaction carries the learned
/// limit as "learned_context_limit" {"key", "tokens"}:
/// the original persists inside compact() before the
/// compaction runs, so this merge into the settings
/// store happens here, before the shell acts on the
/// action at all. The merge is the settings store's own
/// one-key merge; the in-state settings and the file
/// both move, so the next run (and the shell's window
/// choice, which reads the same settings through the
/// agent config JSON) budgets against the learned
/// window. A malformed update is logged in plain words
/// and dropped; the run itself is unaffected.
fn persist_learned_context_limit(action_json: &str) {
    let Some(update) = serde_json::from_str::<serde_json::Value>(action_json)
        .ok()
        .and_then(|value| value.get("learned_context_limit").cloned())
    else {
        return;
    };
    let key = update
        .get("key")
        .and_then(|k| k.as_str())
        .unwrap_or("")
        .to_owned();
    let tokens = update.get("tokens").and_then(|t| t.as_u64()).unwrap_or(0);
    if key.is_empty() || tokens == 0 {
        state::diag_log(
            "agent: a learned context limit update carried no key or no tokens, so nothing was persisted",
        );
        return;
    }
    let saved = state::with_state(|s| {
        s.settings.learn_context_limit(&key, tokens);
        s.settings.save(&s.files_dir.join("settings.json")).is_ok()
    });
    match saved {
        Some(true) => state::diag_log(&format!(
            "agent: learned context limit persisted for {key}: {tokens} tokens"
        )),
        _ => state::diag_log(
            "agent: learned context limit could not be written to the settings file",
        ),
    }
}

/// `nativeAgentBegin(String beginJson)`: open an agent
/// session from the begin JSON and return `{"handle":N,
/// "action":..}` where the action is the loop's first
/// action JSON object. If that action JSON does not parse,
/// it is handed back raw, the router begin pattern.
///
/// The begin JSON may also carry a `"perception_tools"`
/// (bool) flag for the perception family (Phase 8), which
/// installs beside the chat tools when `perception_enabled`
/// is on in settings, an `"action_tools"` (bool) flag for
/// the actions family (Phase 8), which installs beside
/// the perception tools when `actions_enabled` is on in
/// settings, and one flag and credential
/// set per forge tool family: `"github_tools"` (bool) and
/// `"github_token"`, `"gitlab_tools"`, `"gitlab_token"`,
/// and `"gitlab_base"`, `"forgejo_tools"`,
/// `"forgejo_token"`, and `"forgejo_instance"`,
/// `"bitbucket_tools"`, `"bitbucket_token"`, and
/// `"bitbucket_email"`, `"azure_tools"`, `"azure_token"`,
/// and `"azure_org"`, and `"sourcehut_tools"` and
/// `"sourcehut_token"` (strings, may be absent). When a
/// family's flag is true and that connector is switched
/// on in settings, its registry is installed on the
/// session, inside one composite registry, before the
/// first action is handed back: that family's tool names
/// run through its connector crate, and every other name
/// falls through to the empty registry's answer. Each
/// family installs only when its own flag is set and its
/// own `*_enabled` setting is on. The tokens live only in
/// the registries' memory for the run; they are never
/// logged and never put in an action JSON or a trail
/// line. When no family flag is set, behavior is exactly
/// as before.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeAgentBegin<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    begin_json: JString<'local>,
) -> JString<'local> {
    let begin_text = jstring_to_string(&mut env, &begin_json);
    let settings = state::settings_or_default();
    let mut begin_value: serde_json::Value =
        serde_json::from_str(&begin_text).unwrap_or(serde_json::Value::Null);
    // Phase 9 begin prep, before the session begins: a
    // resume from a stored checkpoint replaces the begin
    // messages first, then the recall block is inserted
    // into the (possibly resumed) messages. Both preps
    // mutate only the parsed begin value; the text handed
    // to the loop is re-serialized from it. When the begin
    // did not parse at all, both preps are skipped and the
    // raw text goes to the loop exactly as before.
    if begin_value.is_object() {
        prepare_resume(&mut begin_value);
        prepare_recall(&mut begin_value);
        prepare_workspace_notes(&mut begin_value);
        prepare_skills(&mut begin_value);
        // U1: the Pal tool set restriction runs last among
        // the preps, over whatever the earlier preps left
        // or reinstated, so the flags read below and the
        // text the session begins from are already the
        // restricted ones.
        apply_pal_tool_set_restriction(&mut begin_value);
        // U13: the workspace tool gate runs after the Pal
        // restriction, over the same begin value, so a
        // family either restriction removes stays removed.
        let gate = current_workspace_gate(&settings);
        apply_workspace_tool_gate(&mut begin_value, &gate, &settings);
    }
    let effective_begin_text = if begin_value.is_object() {
        begin_value.to_string()
    } else {
        begin_text.clone()
    };
    let skills_tools = begin_flag(&begin_value, "skills_tools");
    let memory_tools = begin_flag(&begin_value, "memory_tools");
    let thread_id = begin_string(&begin_value, "thread_id").unwrap_or_default();
    let now_unix = begin_value
        .get("now_unix")
        .and_then(|v| v.as_i64())
        .unwrap_or(0);
    let chat_tools = begin_flag(&begin_value, "chat_tools");
    let perception_tools = begin_flag(&begin_value, "perception_tools");
    let action_tools = begin_flag(&begin_value, "action_tools");
    let github_tools = begin_flag(&begin_value, "github_tools");
    let gitlab_tools = begin_flag(&begin_value, "gitlab_tools");
    let forgejo_tools = begin_flag(&begin_value, "forgejo_tools");
    let bitbucket_tools = begin_flag(&begin_value, "bitbucket_tools");
    let azure_tools = begin_flag(&begin_value, "azure_tools");
    let sourcehut_tools = begin_flag(&begin_value, "sourcehut_tools");
    let workspace_tools = begin_flag(&begin_value, "workspace_tools");
    let settings_tools = begin_flag(&begin_value, "settings_tools");
    let browser_tools = begin_flag(&begin_value, "browser_tools");
    let mcp_tools = begin_flag(&begin_value, "mcp_tools");
    let git_tools = begin_flag(&begin_value, "git_tools");
    let shell_tools = begin_flag(&begin_value, "shell_tools");
    // A new run starts from a clear workspace stop latch
    // (KG17): a stop pressed against an earlier run can
    // never cut this run's first tool step.
    pa_tools_workspace::clear_run_cancel();
    let transfer_tools = begin_flag(&begin_value, "transfer_tools");
    let envdiag_tools = begin_flag(&begin_value, "envdiag_tools");
    let subagent_tools = begin_flag(&begin_value, "subagent_tools");
    let (mut session, action_json) = AgentSession::begin(&effective_begin_text, &settings);
    let mut registry = MultiRegistry {
        skills: None,
        memory: None,
        chat: None,
        perception: None,
        actions: None,
        github: None,
        gitlab: None,
        forgejo: None,
        bitbucket: None,
        azure: None,
        sourcehut: None,
        workspace: None,
        settings_tools: None,
        browser: None,
        mcp: None,
        git: None,
        shell_tools: None,
        transfer: None,
        envdiag: None,
    };
    if skills_tools && settings.skills_enabled {
        registry.skills = Some(SkillsRegistry);
        state::diag_log("agent: skills tool family installed for this run");
    } else if skills_tools {
        state::diag_log(
            "agent: skills tools were asked for but skills_enabled is false, so no skills registry was installed",
        );
    }
    if memory_tools && settings.memory_enabled {
        registry.memory = Some(MemoryRegistry {
            thread_id: thread_id.clone(),
            now_unix,
            // NG25: the begin may name the run's memory
            // section and Pro. Absent values keep the
            // SHARED section and the shared pool, the
            // behavior every existing begin gets.
            section: begin_string(&begin_value, "memory_section")
                .map(|word| pa_memory::MemorySection::from_stored(Some(&word)))
                .unwrap_or(pa_memory::MemorySection::Shared),
            agent_id: begin_string(&begin_value, "memory_agent_id").and_then(|raw| {
                pa_memory::checked_agent_id(Some(&raw), settings.memory_agent_id_max_chars)
                    .ok()
                    .flatten()
            }),
        });
        state::diag_log("agent: memory tool family installed for this run");
    } else if memory_tools {
        state::diag_log(
            "agent: memory tools were asked for but memory_enabled is false, so no memory registry was installed",
        );
    }
    if chat_tools && settings.tools_chat_enabled {
        registry.chat = Some(ChatToolsRegistry::new_for_depth(
            &settings,
            begin_string(&begin_value, "search_depth"),
        ));
        state::diag_log("agent: chat tools family installed for this run");
    } else if chat_tools {
        state::diag_log(
            "agent: chat tools were asked for but tools_chat_enabled is false, so no chat registry was installed",
        );
    }
    if perception_tools && settings.perception_enabled {
        registry.perception = Some(PerceptionRegistry::new(&settings));
        state::diag_log("agent: perception tool family installed for this run");
    } else if perception_tools {
        state::diag_log(
            "agent: perception tools were asked for but perception_enabled is false, so no perception registry was installed",
        );
    }
    if action_tools && settings.actions_enabled {
        registry.actions = Some(ActionsRegistry::new(&settings));
        state::diag_log("agent: actions tool family installed for this run");
    } else if action_tools {
        state::diag_log(
            "agent: action tools were asked for but actions_enabled is false, so no actions registry was installed",
        );
    }
    if github_tools && settings.github_enabled {
        registry.github = Some(GithubToolRegistry::new(
            &settings,
            begin_string(&begin_value, "github_token"),
        ));
        state::diag_log("agent: github tool family installed for this run");
    } else if github_tools {
        state::diag_log(
            "agent: github tools were asked for but github_enabled is false, so no github registry was installed",
        );
    }
    if gitlab_tools && settings.gitlab_enabled {
        registry.gitlab = Some(GitlabToolRegistry::new(
            &settings,
            begin_string(&begin_value, "gitlab_token"),
            begin_string(&begin_value, "gitlab_base"),
        ));
        state::diag_log("agent: gitlab tool family installed for this run");
    } else if gitlab_tools {
        state::diag_log(
            "agent: gitlab tools were asked for but gitlab_enabled is false, so no gitlab registry was installed",
        );
    }
    if forgejo_tools && settings.forgejo_enabled {
        registry.forgejo = Some(ForgejoToolRegistry::new(
            &settings,
            begin_string(&begin_value, "forgejo_token"),
            begin_string(&begin_value, "forgejo_instance"),
        ));
        state::diag_log("agent: forgejo tool family installed for this run");
    } else if forgejo_tools {
        state::diag_log(
            "agent: forgejo tools were asked for but forgejo_enabled is false, so no forgejo registry was installed",
        );
    }
    if bitbucket_tools && settings.bitbucket_enabled {
        registry.bitbucket = Some(BitbucketToolRegistry::new(
            &settings,
            begin_string(&begin_value, "bitbucket_email"),
            begin_string(&begin_value, "bitbucket_token"),
        ));
        state::diag_log("agent: bitbucket tool family installed for this run");
    } else if bitbucket_tools {
        state::diag_log(
            "agent: bitbucket tools were asked for but bitbucket_enabled is false, so no bitbucket registry was installed",
        );
    }
    if azure_tools && settings.azuredevops_enabled {
        registry.azure = Some(AzureToolRegistry::new(
            &settings,
            begin_string(&begin_value, "azure_token"),
            begin_string(&begin_value, "azure_org"),
        ));
        state::diag_log("agent: azure tool family installed for this run");
    } else if azure_tools {
        state::diag_log(
            "agent: azure tools were asked for but azuredevops_enabled is false, so no azure registry was installed",
        );
    }
    if sourcehut_tools && settings.sourcehut_enabled {
        registry.sourcehut = Some(SourcehutToolRegistry::new(
            &settings,
            begin_string(&begin_value, "sourcehut_token"),
        ));
        state::diag_log("agent: sourcehut tool family installed for this run");
    } else if sourcehut_tools {
        state::diag_log(
            "agent: sourcehut tools were asked for but sourcehut_enabled is false, so no sourcehut registry was installed",
        );
    }
    // Run checks (0.36.125): the workspace root this
    // run's registry is built with, retained per handle
    // below so the finish time checks stamp reads the
    // same root.
    let mut run_workspace_root: Option<PathBuf> = None;
    if workspace_tools && settings.tools_workspace_enabled {
        let config = crate::workspace_jni::workspace_config(&settings);
        let root = config.root.clone();
        run_workspace_root = Some(root.clone());
        if let Err(error) = std::fs::create_dir_all(&root) {
            state::diag_log(&format!(
                "agent: workspace root could not be created at {}: {error}",
                root.display()
            ));
        }
        registry.workspace = Some(
            WorkspaceRegistry::new(config, crate::approvals_jni::tier_book())
                .with_gate(current_workspace_gate(&settings), &settings),
        );
        state::diag_log(&format!(
            "agent: workspace tool family installed for this run at {}",
            root.display()
        ));
    } else if workspace_tools {
        state::diag_log(
            "agent: workspace_tools flag was requested but the tools_workspace_enabled setting is off, so no workspace tools were installed",
        );
    }
    if settings_tools && settings.tools_settings_enabled {
        registry.settings_tools = Some(SettingsToolsRegistry::new(&settings));
        state::diag_log("agent: settings tools family installed for this run");
    } else if settings_tools {
        state::diag_log(
            "agent: settings tools were asked for but tools_settings_enabled is false, so no settings registry was installed",
        );
    }
    if browser_tools && settings.tools_browser_enabled {
        registry.browser = Some(BrowserRegistry::new(&settings));
        state::diag_log("agent: browser tool family installed for this run");
    } else if browser_tools {
        state::diag_log(
            "agent: browser_tools flag was requested but the tools_browser_enabled setting is off, so no browser tools were installed",
        );
    }
    if mcp_tools && settings.tools_mcp_enabled {
        // The MCP family's discovery pass runs here, at
        // install time: every enabled server is connected
        // and asked for its tools, and only the servers
        // that answer contribute tools to this run. A
        // server that fails is skipped with its status
        // recorded in the manager; it never blocks the
        // run and never claims a tool.
        let config = crate::mcp_jni::mcp_config(&settings);
        let mut manager = pa_mcp_client::Manager::open(config.clone());
        let connected = manager.connect_enabled();
        let mut manager = manager;
        let notices = manager.take_notices();
        for notice in &notices {
            state::diag_log(notice);
        }
        registry.mcp = Some(McpRegistry::new(
            manager,
            config,
            crate::approvals_jni::tier_book(),
        ));
        state::diag_log(&format!(
            "agent: mcp tool family installed for this run with {connected} server(s) connected"
        ));
    } else if mcp_tools {
        state::diag_log(
            "agent: mcp_tools flag was requested but the tools_mcp_enabled setting is off, so no mcp registry was installed",
        );
    }
    if git_tools && settings.tools_git_enabled {
        registry.git = Some(GitRegistry::new(
            crate::git_jni::git_config(&settings),
            crate::approvals_jni::tier_book(),
        ));
        state::diag_log("agent: git tool family installed for this run");
    } else if git_tools {
        state::diag_log(
            "agent: git tools were asked for but tools_git_enabled is false, so no git registry was installed",
        );
    }
    if shell_tools && settings.tools_shell_enabled {
        let mut config = crate::shell_jni::shell_tools_config(&settings);
        if !thread_id.is_empty() {
            config.current_session = Some(thread_id.clone());
        }
        registry.shell_tools = Some(ShellToolsRegistry::new(
            config,
            crate::approvals_jni::tier_book(),
        ));
        state::diag_log("agent: shell tool family installed for this run");
    } else if shell_tools {
        state::diag_log(
            "agent: shell tools were asked for but tools_shell_enabled is false, so no shell registry was installed",
        );
    }
    if transfer_tools && settings.tools_transfer_enabled {
        registry.transfer = Some(TransferRegistry::new(
            crate::transfer_jni::transfer_config(&settings),
            crate::approvals_jni::tier_book(),
        ));
        state::diag_log("agent: transfer tool family installed for this run");
    } else if transfer_tools {
        state::diag_log(
            "agent: transfer tools were asked for but tools_transfer_enabled is false, so no transfer registry was installed",
        );
    }
    if envdiag_tools && settings.tools_envdiag_enabled {
        let config = crate::envdiag_jni::envdiag_config(
            &settings,
            begin_string(&begin_value, "github_token"),
        );
        registry.envdiag = Some(EnvDiagRegistry::new(config));
        state::diag_log("agent: envdiag tool family installed for this run");
    } else if envdiag_tools {
        state::diag_log(
            "agent: envdiag tools were asked for but tools_envdiag_enabled is false, so no envdiag registry was installed",
        );
    }
    // The subagent family (KG26) wraps the composite: its
    // registry needs the composite itself as the child's
    // inner tools seam, so the composite moves into an
    // Arc and a RootRegistry routes between the two. The
    // door keys ride the begin like the forge tokens: the
    // shell names the door of the provider serving the
    // child (the U6 override provider when one is set,
    // otherwise the parent run's provider).
    let any_families = registry.any_installed();
    if subagent_tools && settings.subagents_enabled {
        let inner = std::sync::Arc::new(registry);
        let door = crate::subagent_jni::HttpDoor::from_begin(
            &settings,
            begin_string(&begin_value, "subagent_door_base_url"),
            begin_string(&begin_value, "subagent_door_api_key"),
        );
        let subagents = SubagentRegistry::new(
            &settings,
            inner.clone(),
            door,
            thread_id.clone(),
            begin_string(&begin_value, "model").unwrap_or_default(),
            begin_string(&begin_value, "provider_id").unwrap_or_default(),
        );
        match subagents {
            Some(registry) => {
                state::diag_log("agent: subagent tool family installed for this run");
                session.set_registry(Box::new(RootRegistry {
                    inner,
                    subagents: Some(registry),
                }));
            }
            None => {
                state::diag_log(
                    "agent: subagent tools were asked for but the child run records could not be opened, so no subagent registry was installed",
                );
                if any_families {
                    session.set_registry(Box::new(RootRegistry {
                        inner,
                        subagents: None,
                    }));
                }
            }
        }
    } else {
        if subagent_tools {
            state::diag_log(
                "agent: subagent tools were asked for but subagents_enabled is false, so no subagent registry was installed",
            );
        }
        if any_families {
            session.set_registry(Box::new(registry));
        }
    }
    // The approvals fence for this run: the tier book
    // (bundled floor and tables plus David's persisted
    // overrides) and the persisted standing answers, both
    // loaded from the approvals stores in app-core state.
    // The session's own decision function governs the asks
    // from here; this wiring only hands it the stores.
    session.set_approvals(
        crate::approvals_jni::tier_book(),
        crate::approvals_jni::standing_answers(),
    );
    let id = NEXT_AGENT_ID.fetch_add(1, Ordering::Relaxed);
    sessions().insert(id, session);
    handle_now_map().insert(id, now_unix);
    handle_thread_map().insert(id, thread_id);
    if let Some(root) = run_workspace_root {
        handle_workspace_root_map().insert(id, root);
    }
    // A run killed before its first report still leaves
    // its checkpoint: the begin action is persisted too.
    persist_checkpoint(id, &action_json);
    if !log_trail(&action_json) {
        return string_to_jstring(&mut env, &action_json);
    }
    let action: serde_json::Value =
        serde_json::from_str(&action_json).unwrap_or(serde_json::Value::Null);
    let json = serde_json::json!({ "handle": id, "action": action }).to_string();
    string_to_jstring(&mut env, &json)
}

/// `nativeAgentReport(long handle, String outcomeJson)`:
/// report one step's outcome and return the loop's next
/// action JSON. An unknown handle returns a fail action
/// saying the session is gone, never a panic.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeAgentReport<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    handle: jlong,
    outcome_json: JString<'local>,
) -> JString<'local> {
    let outcome_text = jstring_to_string(&mut env, &outcome_json);
    note_handle_time(handle, &outcome_text);
    let action_json = next_action(handle, &outcome_text, AgentSession::report);
    string_to_jstring(&mut env, &action_json)
}

/// `nativeAgentReportCompaction(long handle, String
/// outcomeJson)`: report a compaction outcome and return
/// the loop's next action JSON. An unknown handle returns
/// a fail action saying the session is gone, never a
/// panic.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeAgentReportCompaction<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    handle: jlong,
    outcome_json: JString<'local>,
) -> JString<'local> {
    let outcome_text = jstring_to_string(&mut env, &outcome_json);
    let action_json = next_action(handle, &outcome_text, AgentSession::report_compaction);
    string_to_jstring(&mut env, &action_json)
}

/// After a `tool_ask_decision` command, persist any
/// standing answer the session emitted. The session's
/// action JSON carries the new answer as a
/// `standing_update` object (one `StandingAnswer` in
/// pa-approvals' own shape) when the user's decision was
/// "always allow" or "always deny" for that call. The
/// session does not expose its standing set back to
/// app-core, so the single emitted answer is what gets
/// persisted: it is added to the cached standing store
/// (same id replaces, per pa-approvals) and the store
/// file is saved. An update that does not parse as a
/// standing answer is logged in plain words and dropped;
/// the run itself is unaffected.
fn persist_emitted_standing(command_text: &str, action_json: &str) {
    let is_decision = serde_json::from_str::<serde_json::Value>(command_text)
        .ok()
        .and_then(|value| {
            value
                .get("command")
                .and_then(|name| name.as_str())
                .map(str::to_owned)
        })
        .as_deref()
        == Some("tool_ask_decision");
    if !is_decision {
        return;
    }
    let Some(update) = serde_json::from_str::<serde_json::Value>(action_json)
        .ok()
        .and_then(|value| value.get("standing_update").cloned())
    else {
        return;
    };
    match serde_json::from_value::<pa_approvals::StandingAnswer>(update) {
        Ok(answer) => crate::approvals_jni::persist_standing_update(answer),
        Err(_) => state::diag_log(
            "approvals: the session emitted a standing update that could not be read, so it was not saved",
        ),
    }
}

/// `nativeAgentCommand(long handle, String commandJson)`:
/// send one command (pause, resume, approve or reject the
/// plan, and the rest) and return the loop's next action
/// JSON. An unknown handle returns a fail action saying
/// the session is gone, never a panic.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeAgentCommand<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    handle: jlong,
    command_json: JString<'local>,
) -> JString<'local> {
    let command_text = jstring_to_string(&mut env, &command_json);
    note_handle_time(handle, &command_text);
    let action_json = next_action(handle, &command_text, AgentSession::command);
    persist_emitted_standing(&command_text, &action_json);
    string_to_jstring(&mut env, &action_json)
}

/// `nativeAgentAssembly(long handle)`: the context
/// assembly report from begin, as a JSON string. "{}" for
/// an unknown handle or a session with no assembly yet.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeAgentAssembly<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    handle: jlong,
) -> JString<'local> {
    let json = sessions()
        .get(&handle)
        .and_then(|session| session.last_assembly())
        .map(|assembly| assembly.to_string())
        .unwrap_or_else(|| "{}".to_string());
    string_to_jstring(&mut env, &json)
}

/// `nativeAgentConfigJson()`: the agent loop's standing
/// settings from the Rust config, as one JSON object. No
/// session handle: these are the loaded settings the
/// Context sheet's Recovery tab reads its compaction rule
/// rows from, not one run's state.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeAgentConfigJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
) -> JString<'local> {
    let settings = state::settings_or_default();
    let json = serde_json::json!({
        "agent_loop_enabled": settings.agent_loop_enabled,
        "plan_mode_enabled": settings.plan_mode_enabled,
        "dual_planning_enabled": settings.dual_planning_enabled,
        "chat_tool_call_grouping": settings.chat_tool_call_grouping,
        "compaction_enabled": settings.compaction_enabled,
        "assumed_window_unknown_tokens": settings.assumed_window_unknown_tokens,
        "agent_max_steps": settings.agent_max_steps,
        "agent_turn_token_budget": settings.agent_turn_token_budget,
        "task_budget_max_minutes": settings.task_budget_max_minutes,
        "task_usage_persist_interval_ms": settings.task_usage_persist_interval_ms,
        "compaction_trigger_fraction": settings.compaction_trigger_fraction,
        "compaction_summary_max_tokens": settings.compaction_summary_max_tokens,
        "compaction_max_input_chars": settings.compaction_max_input_chars,
        "compaction_output_window_divisor": settings.compaction_output_window_divisor,
        "compaction_context_reserve_tokens": settings.compaction_context_reserve_tokens,
        "compaction_chars_per_token": settings.compaction_chars_per_token,
        "compaction_min_input_chars": settings.compaction_min_input_chars,
        "compaction_max_summary_chars": settings.compaction_max_summary_chars,
        "compaction_max_reduction_rounds": settings.compaction_max_reduction_rounds,
        "compaction_keep_recent_messages": settings.compaction_keep_recent_messages,
        "compaction_no_progress_limit": settings.compaction_no_progress_limit,
        "overflow_max_recoveries": settings.overflow_max_recoveries,
        "overflow_min_limit_tokens": settings.overflow_min_limit_tokens,
        "overflow_max_estimate_scale": settings.overflow_max_estimate_scale,
        "learned_context_limits": settings.learned_context_limits,
        "tools_chat_enabled": settings.tools_chat_enabled,
        "chatgpt_usage_url": settings.chatgpt_usage_url,
        "chatgpt_sign_in_timeout_ms": settings.chatgpt_sign_in_timeout_ms,
        "chat_search_depth": settings.chat_search_depth,
        "chat_image_frequency": settings.chat_image_frequency,
        "research_min_reads_deep": settings.research_min_reads_deep,
        "research_min_reads_deep_research": settings.research_min_reads_deep_research,
        "research_min_reads_max_research": settings.research_min_reads_max_research,
        "chat_family_token_estimate": settings.chat_family_token_estimate,
        "memory_family_token_estimate": settings.memory_family_token_estimate,
        "skills_family_token_estimate": settings.skills_family_token_estimate,
        "perception_family_token_estimate": settings.perception_family_token_estimate,
        "actions_family_token_estimate": settings.actions_family_token_estimate,
        "local_tools_grammar_enabled": settings.local_tools_grammar_enabled,
        "github_family_token_estimate": settings.github_family_token_estimate,
        "gitlab_family_token_estimate": settings.gitlab_family_token_estimate,
        "forgejo_family_token_estimate": settings.forgejo_family_token_estimate,
        "bitbucket_family_token_estimate": settings.bitbucket_family_token_estimate,
        "azuredevops_family_token_estimate": settings.azuredevops_family_token_estimate,
        "sourcehut_family_token_estimate": settings.sourcehut_family_token_estimate,
        "workspace_family_token_estimate": settings.workspace_family_token_estimate,
    })
    .to_string();
    string_to_jstring(&mut env, &json)
}

/// `nativeReadToolOutputToolsJson()`: the read_tool_output
/// tool definition (NG17) as a one-element tools array
/// JSON, or an empty array when history hygiene is
/// switched off. The session executes the tool itself;
/// this export only offers its schema to the model.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeReadToolOutputToolsJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
) -> JString<'local> {
    let settings = state::settings_or_default();
    let json = if settings.context_hygiene_enabled {
        serde_json::json!([read_tool_output_schema(&settings)]).to_string()
    } else {
        "[]".to_owned()
    };
    string_to_jstring(&mut env, &json)
}

/// `nativeAgentEnd(long handle)`: close the session.
/// Ending an unknown handle is a no-op.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeAgentEnd(
    _env: JNIEnv,
    _class: JClass,
    handle: jlong,
) {
    sessions().remove(&handle);
    handle_now_map().remove(&handle);
    handle_thread_map().remove(&handle);
    handle_workspace_root_map().remove(&handle);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One executed ledger event in the shape a session
    /// checkpoint carries it.
    fn ledger_event(name: &str, arguments: serde_json::Value, result: &str) -> serde_json::Value {
        serde_json::json!({
            "name": name,
            "arguments": arguments,
            "result": result,
            "is_error": false,
            "proof": "executed",
            "rung": 2,
            "class": "world_acting",
            "approval": "not_asked",
        })
    }

    /// A begin carrying every family's flag and charge
    /// entry, the widest begin a shell can build.
    fn widest_begin(pal_tool_set: Option<&str>) -> serde_json::Value {
        let mut begin = serde_json::json!({
            "messages": [{ "role": "user", "content": "do everything" }],
            "skills_tools": true,
            "memory_tools": true,
            "chat_tools": true,
            "perception_tools": true,
            "action_tools": true,
            "github_tools": true,
            "github_token": "tok",
            "gitlab_tools": true,
            "gitlab_token": "tok",
            "gitlab_base": "https://gitlab.example",
            "forgejo_tools": true,
            "forgejo_token": "tok",
            "forgejo_instance": "https://forgejo.example",
            "bitbucket_tools": true,
            "bitbucket_token": "tok",
            "bitbucket_email": "a@example.com",
            "azure_tools": true,
            "azure_token": "tok",
            "azure_org": "org",
            "sourcehut_tools": true,
            "sourcehut_token": "tok",
            "workspace_tools": true,
            "settings_tools": true,
            "browser_tools": true,
            "mcp_tools": true,
            "git_tools": true,
            "shell_tools": true,
            "transfer_tools": true,
            "envdiag_tools": true,
            "subagent_tools": true,
            "subagent_door_base_url": "https://door.example",
            "subagent_door_api_key": "tok",
            "tool_families": [
                { "name": "skills", "tokens": 1 },
                { "name": "memory", "tokens": 1 },
                { "name": "chat_tools", "tokens": 1 },
                { "name": "perception", "tokens": 1 },
                { "name": "actions", "tokens": 1 },
                { "name": "github", "tokens": 1 },
                { "name": "gitlab", "tokens": 1 },
                { "name": "forgejo", "tokens": 1 },
                { "name": "bitbucket", "tokens": 1 },
                { "name": "azure", "tokens": 1 },
                { "name": "sourcehut", "tokens": 1 },
                { "name": "workspace", "tokens": 1 },
                { "name": "settings_tools", "tokens": 1 },
                { "name": "browser", "tokens": 1 },
                { "name": "mcp", "tokens": 1 },
                { "name": "git_tools", "tokens": 1 },
                { "name": "shell_tools", "tokens": 1 },
                { "name": "transfer_tools", "tokens": 1 },
                { "name": "envdiag", "tokens": 1 },
                { "name": "subagents", "tokens": 1 },
            ],
        });
        if let Some(stored) = pal_tool_set {
            begin["pal_tool_set"] = serde_json::json!(stored);
        }
        begin
    }

    #[test]
    fn begin_shapes_cover_every_known_family_exactly_once() {
        // The registry-level guard: the scrub table must
        // name every family the Pal resolver knows, once
        // each, under the flag the begin contract uses. A
        // family added to known_families without a row
        // here fails this test instead of slipping past
        // the restriction.
        let known = pa_pals::known_families();
        assert_eq!(FAMILY_BEGIN_SHAPES.len(), known.len());
        for family in &known {
            let rows: Vec<&FamilyBeginShape> = FAMILY_BEGIN_SHAPES
                .iter()
                .filter(|shape| shape.family_id == family.id)
                .collect();
            assert_eq!(rows.len(), 1, "{}", family.id);
        }
        let mut flags: Vec<&str> = FAMILY_BEGIN_SHAPES.iter().map(|s| s.flag).collect();
        flags.sort_unstable();
        flags.dedup();
        assert_eq!(flags.len(), FAMILY_BEGIN_SHAPES.len());
    }

    #[test]
    fn pal_tool_set_restriction_removes_unlisted_families() {
        let mut begin = widest_begin(Some("workspace"));
        let removed = apply_pal_tool_set_restriction(&mut begin);
        assert_eq!(removed.len(), FAMILY_BEGIN_SHAPES.len() - 1);
        assert!(!removed.contains(&"workspace".to_owned()));
        // Only the workspace flag, charge entry survive;
        // the GitHub credential key is gone with its flag.
        assert_eq!(begin["workspace_tools"], serde_json::json!(true));
        assert!(begin.get("github_tools").is_none());
        assert!(begin.get("github_token").is_none());
        assert!(begin.get("chat_tools").is_none());
        let families = begin["tool_families"].as_array().unwrap();
        assert_eq!(families.len(), 1);
        assert_eq!(families[0]["name"], "workspace");
    }

    #[test]
    fn pal_tool_set_none_and_absent_restrict_nothing() {
        for stored in [None, Some("none"), Some(""), Some("all")] {
            let mut begin = widest_begin(stored);
            let before = begin.clone();
            let removed = apply_pal_tool_set_restriction(&mut begin);
            assert!(removed.is_empty(), "{stored:?}");
            assert_eq!(begin, before, "{stored:?}");
        }
    }

    fn gate_from(json: serde_json::Value) -> pa_workspace_config::ToolGate {
        let settings = pa_config::Settings::default();
        let known: Vec<String> = pa_pals::known_families()
            .iter()
            .map(|family| family.id.to_owned())
            .collect();
        let known_refs: Vec<&str> = known.iter().map(String::as_str).collect();
        let mut extra = serde_json::Map::new();
        extra.insert("tools".to_owned(), json);
        pa_workspace_config::ToolGate::from_extra(&extra, &settings, &known_refs)
    }

    #[test]
    fn workspace_gate_removes_denied_families_from_the_begin() {
        let settings = pa_config::Settings::default();
        let gate = gate_from(serde_json::json!({ "deny": ["github_read"] }));
        let mut begin = widest_begin(None);
        let removed = apply_workspace_tool_gate(&mut begin, &gate, &settings);
        assert_eq!(removed, vec!["github_read".to_owned()]);
        assert!(begin.get("github_tools").is_none());
        assert!(begin.get("github_token").is_none());
        assert_eq!(begin["workspace_tools"], serde_json::json!(true));
    }

    #[test]
    fn workspace_gate_read_only_keeps_only_the_workspace_family() {
        let settings = pa_config::Settings::default();
        let gate = gate_from(serde_json::json!({ "can_edit": false }));
        let mut begin = widest_begin(None);
        let removed = apply_workspace_tool_gate(&mut begin, &gate, &settings);
        assert_eq!(removed.len(), FAMILY_BEGIN_SHAPES.len() - 1);
        assert!(!removed.contains(&"workspace".to_owned()));
        let families = begin["tool_families"].as_array().unwrap();
        assert_eq!(families.len(), 1);
        assert_eq!(families[0]["name"], "workspace");
    }

    #[test]
    fn workspace_gate_and_pal_restriction_intersect() {
        // The Pal allows workspace and GitHub; the gate
        // denies GitHub. Neither pass restores the other:
        // the run ends with workspace only.
        let settings = pa_config::Settings::default();
        let gate = gate_from(serde_json::json!({ "deny": ["github_read"] }));
        let mut begin = widest_begin(Some("workspace, github_read"));
        apply_pal_tool_set_restriction(&mut begin);
        let removed = apply_workspace_tool_gate(&mut begin, &gate, &settings);
        assert_eq!(removed, vec!["github_read".to_owned()]);
        assert_eq!(begin["workspace_tools"], serde_json::json!(true));
        assert!(begin.get("github_tools").is_none());
    }

    #[test]
    fn an_inactive_workspace_gate_removes_nothing() {
        let settings = pa_config::Settings::default();
        let gate = pa_workspace_config::ToolGate::inactive();
        let mut begin = widest_begin(None);
        let before = begin.clone();
        assert!(apply_workspace_tool_gate(&mut begin, &gate, &settings).is_empty());
        assert_eq!(begin, before);
    }

    #[test]
    fn pal_tool_set_of_unknown_ids_restricts_to_no_families() {
        let mut begin = widest_begin(Some("future_tools"));
        let removed = apply_pal_tool_set_restriction(&mut begin);
        assert_eq!(removed.len(), FAMILY_BEGIN_SHAPES.len());
        assert!(begin["tool_families"].as_array().unwrap().is_empty());
        assert!(begin.get("workspace_tools").is_none());
    }

    #[test]
    fn restriction_applies_after_resume_reinstatement() {
        // The fail-open the ordering exists to close: a
        // resume whose ledger reinstates a family the
        // Pal's tool set leaves out must still begin
        // restricted, because the scrub runs after the
        // reinstatement on the same begin value.
        let settings = pa_config::Settings::default();
        let mut begin = serde_json::json!({
            "messages": [{ "role": "user", "content": "continue" }],
            "tool_families": [],
            "pal_tool_set": "memory",
        });
        let events = vec![ledger_event(
            "Write",
            serde_json::json!({ "path": "a.txt", "content": "one" }),
            "Wrote 3 bytes to a.txt.",
        )];
        activate_resume_families(&mut begin, &events, &settings);
        assert_eq!(begin["workspace_tools"], serde_json::json!(true));
        let removed = apply_pal_tool_set_restriction(&mut begin);
        assert_eq!(removed, vec!["workspace".to_owned()]);
        assert!(begin.get("workspace_tools").is_none());
        assert!(begin["tool_families"].as_array().unwrap().is_empty());
    }

    #[test]
    fn resume_families_come_from_the_seeded_ledger_for_any_family() {
        let settings = pa_config::Settings::default();
        // A fresh begin that selected no families at all.
        let mut begin = serde_json::json!({
            "messages": [{ "role": "user", "content": "continue" }],
            "tool_families": [],
        });
        let events = vec![
            ledger_event(
                "Write",
                serde_json::json!({ "path": "a.txt", "content": "one" }),
                "Wrote 3 bytes to a.txt.",
            ),
            ledger_event("Read", serde_json::json!({ "path": "a.txt" }), "one"),
            ledger_event("github_list_repos", serde_json::json!({}), "repos"),
            ledger_event("not_a_tool", serde_json::json!({}), "nothing"),
        ];
        activate_resume_families(&mut begin, &events, &settings);
        // The workspace family comes back because the
        // ledger holds its Write and Read, and the GitHub
        // family comes back because the ledger holds one
        // of its tools: the rule is family-from-ledger,
        // not a workspace special case. An unknown name
        // activates nothing.
        assert_eq!(begin["workspace_tools"], serde_json::json!(true));
        assert_eq!(begin["github_tools"], serde_json::json!(true));
        let families = begin["tool_families"].as_array().unwrap();
        let names: Vec<&str> = families
            .iter()
            .filter_map(|row| row["name"].as_str())
            .collect();
        assert_eq!(names, vec!["workspace", "github"]);
        assert_eq!(
            families[0]["tokens"],
            serde_json::json!(settings.workspace_family_token_estimate)
        );

        // A family the fresh begin already selected is
        // left as it was: no duplicate charge entry.
        let mut begin = serde_json::json!({
            "messages": [{ "role": "user", "content": "continue the file job" }],
            "workspace_tools": true,
            "tool_families": [{ "name": "workspace", "tokens": 42 }],
        });
        activate_resume_families(&mut begin, &events[..1], &settings);
        assert_eq!(begin["workspace_tools"], serde_json::json!(true));
        assert_eq!(begin["tool_families"].as_array().unwrap().len(), 1);
        assert_eq!(begin["tool_families"][0]["tokens"], 42);
    }

    #[test]
    fn resumed_session_offers_workspace_tools_and_a_write_executes() {
        let settings = pa_config::Settings::default();
        let root =
            std::env::temp_dir().join(format!("alpha83-resume-families-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();

        // The checkpoint ledger: the earlier run executed
        // one workspace Write, then was killed. The resume
        // is triggered by the plain message "continue",
        // which selects no family on its own.
        let seeded = vec![ledger_event(
            "Write",
            serde_json::json!({
                "path": "killtest-step1.txt",
                "content": "alpha83 kill test step one\n",
            }),
            "Wrote 27 bytes to killtest-step1.txt.",
        )];
        let mut begin_value = serde_json::json!({
            "mode": "act",
            "brain_class": "local",
            "window_tokens": 8192,
            "messages": [{ "role": "user", "content": "continue" }],
            "thread_id": "t-resume-families",
            "approval_rung": 2,
            "tool_families": [],
            "resume": {
                "steps_used": 1,
                "current_step": 2,
                "plan_text": "",
                "tool_events": seeded,
                "plan_claimed": [],
                "plan_proof": [],
                "compaction_no_progress_count": 0,
            },
        });
        // The two steps prepare_resume runs once the
        // checkpoint is seeded: the resume object above
        // rides in, and the ledger reinstates its families.
        let seeded_events = begin_value["resume"]["tool_events"]
            .as_array()
            .unwrap()
            .clone();
        activate_resume_families(&mut begin_value, &seeded_events, &settings);
        assert!(begin_flag(&begin_value, "workspace_tools"));

        let (mut session, first) = AgentSession::begin(&begin_value.to_string(), &settings);
        let first: serde_json::Value = serde_json::from_str(&first).unwrap();
        assert_eq!(first["action"], "call_model");
        assert_eq!(first["step"], 2);

        // The registry installed the way nativeAgentBegin
        // installs it for the workspace flag, with the
        // workspace rooted at the test folder and every
        // workspace tool toggled on.
        let mut config = pa_tools_workspace::WorkspaceConfig {
            root: root.clone(),
            ..Default::default()
        };
        for spec in pa_tools_workspace::TOOL_SPECS {
            config.enabled.insert(spec.name.to_owned(), true);
        }
        let mut registry = MultiRegistry {
            skills: None,
            memory: None,
            chat: None,
            perception: None,
            actions: None,
            github: None,
            gitlab: None,
            forgejo: None,
            bitbucket: None,
            azure: None,
            sourcehut: None,
            workspace: None,
            settings_tools: None,
            browser: None,
            mcp: None,
            git: None,
            shell_tools: None,
            transfer: None,
            envdiag: None,
        };
        if begin_flag(&begin_value, "workspace_tools") && settings.tools_workspace_enabled {
            registry.workspace = Some(WorkspaceRegistry::new(
                config,
                pa_approvals::TierBook::new(),
            ));
        }
        // The resumed session offers the workspace tools.
        let schemas = registry.tool_schemas();
        let offered: Vec<&str> = schemas
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|row| row["function"]["name"].as_str())
            .collect();
        assert!(offered.contains(&"Write"), "{offered:?}");
        assert!(registry.any_installed());
        session.set_registry(Box::new(registry));

        // The scripted next step is the Write the run
        // existed to finish. It executes: the event proof
        // is "executed", its result is the write's own
        // answer (never the no-tools text), and the file
        // is on disk with the exact content.
        let outcome = serde_json::json!({
            "ok": true,
            "text": "",
            "thought": false,
            "tool_calls": [{
                "id": "c9",
                "name": "Write",
                "arguments": "{\"path\":\"resumed-step2.txt\",\"content\":\"step2 done\\n\"}",
            }],
            "finish_reason": "tool_calls",
            "error_code": "",
            "error_message": "",
            "usage": { "prompt": 10, "completion": 5, "total": 15 },
            "duration_ms": 5,
        });
        let action = session.report(&outcome.to_string());
        let action: serde_json::Value = serde_json::from_str(&action).unwrap();
        let events = action["tool_events"].as_array().unwrap();
        assert_eq!(events.len(), 1, "{action}");
        assert_eq!(events[0]["name"], "Write");
        assert_eq!(events[0]["proof"], "executed");
        let result = events[0]["result"].as_str().unwrap();
        assert!(result.contains("Wrote"), "{result}");
        assert!(!result.contains("No tools are connected yet"), "{result}");
        assert_eq!(
            std::fs::read_to_string(root.join("resumed-step2.txt")).unwrap(),
            "step2 done\n"
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    /// One finished action JSON in the shape session
    /// finish() emits, carrying one changed file.
    fn finished_action(changed: &[&str]) -> String {
        serde_json::json!({
            "action": "finished",
            "text": "done",
            "report": "",
            "plan": [],
            "groups": [],
            "verification": "Checks not run",
            "changed_files": changed,
            "steps_used": 2,
            "pulses": ["agent_run_done"],
            "trail": [],
        })
        .to_string()
    }

    #[test]
    fn run_checks_stamp_fails_a_run_that_wrote_an_exposed_key() {
        // The full drive shape: a workspace run whose
        // model stub Writes a file carrying the hygiene
        // pack's exposed key fixture (the sk-proj- filler
        // shape the pa-run-checks crate tests use, not a
        // real credential), finishes, and the stamp turns
        // its plain verification into the checks verdict.
        let settings = pa_config::Settings::default();
        assert!(settings.checks_enabled && settings.checks_auto_run);
        let root = std::env::temp_dir().join(format!("alpha83-run-checks-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();

        let begin_value = serde_json::json!({
            "mode": "act",
            "brain_class": "local",
            "window_tokens": 8192,
            "messages": [{ "role": "user", "content": "write the runner" }],
            "thread_id": "t-run-checks",
            "approval_rung": 2,
            "tool_families": [],
        });
        let (mut session, first) = AgentSession::begin(&begin_value.to_string(), &settings);
        let first: serde_json::Value = serde_json::from_str(&first).unwrap();
        assert_eq!(first["action"], "call_model");

        let mut config = pa_tools_workspace::WorkspaceConfig {
            root: root.clone(),
            ..Default::default()
        };
        for spec in pa_tools_workspace::TOOL_SPECS {
            config.enabled.insert(spec.name.to_owned(), true);
        }
        let registry = MultiRegistry {
            skills: None,
            memory: None,
            chat: None,
            perception: None,
            actions: None,
            github: None,
            gitlab: None,
            forgejo: None,
            bitbucket: None,
            azure: None,
            sourcehut: None,
            workspace: Some(WorkspaceRegistry::new(
                config,
                pa_approvals::TierBook::new(),
            )),
            settings_tools: None,
            browser: None,
            mcp: None,
            git: None,
            shell_tools: None,
            transfer: None,
            envdiag: None,
        };
        session.set_registry(Box::new(registry));

        let key = format!("sk-proj-{}", "B".repeat(24));
        let content = format!("KEY = \u{22}{key}\u{22}\n");
        let outcome = serde_json::json!({
            "ok": true,
            "text": "",
            "thought": false,
            "tool_calls": [{
                "id": "c1",
                "name": "Write",
                "arguments": serde_json::json!({
                    "path": "tools/run.py",
                    "content": content,
                }).to_string(),
            }],
            "finish_reason": "tool_calls",
            "error_code": "",
            "error_message": "",
            "usage": { "prompt": 10, "completion": 5, "total": 15 },
            "duration_ms": 5,
        });
        let action = session.report(&outcome.to_string());
        let action: serde_json::Value = serde_json::from_str(&action).unwrap();
        assert_eq!(action["tool_events"][0]["proof"], "executed", "{action}");

        let outcome = serde_json::json!({
            "ok": true,
            "text": "all done",
            "thought": false,
            "tool_calls": [],
            "finish_reason": "stop",
            "error_code": "",
            "error_message": "",
            "usage": { "prompt": 10, "completion": 5, "total": 15 },
            "duration_ms": 5,
        });
        let finished = session.report(&outcome.to_string());
        let finished_value: serde_json::Value = serde_json::from_str(&finished).unwrap();
        assert_eq!(finished_value["action"], "finished");
        assert_eq!(
            finished_value["changed_files"],
            serde_json::json!(["tools/run.py"])
        );
        assert_eq!(finished_value["verification"], "Checks not run");
        assert!(finished_value.get("checks").is_none());

        // The stamp the next_action funnel applies.
        let stamped = stamp_run_checks(&finished, &settings, &root);
        let stamped: serde_json::Value = serde_json::from_str(&stamped).unwrap();
        let verification = stamped["verification"].as_str().unwrap();
        assert!(verification.starts_with("Checks failed"), "{verification}");
        let findings = stamped["checks"]["findings"].as_array().unwrap();
        assert!(
            findings
                .iter()
                .any(|f| f["rule_id"] == "ENG-AI-LLMJACKING-EXPOSED-KEY"),
            "{findings:?}"
        );
        assert_eq!(
            stamped["changed_files"],
            serde_json::json!(["tools/run.py"])
        );
        assert!(
            stamped["pulses"]
                .as_array()
                .unwrap()
                .iter()
                .any(|p| p == "run_checks_done"),
            "{}",
            stamped["pulses"]
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn run_checks_stamp_passes_through_byte_identical_when_switched_off() {
        let root =
            std::env::temp_dir().join(format!("alpha83-run-checks-off-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join("a.py"), "x = 1\n").unwrap();
        let action = finished_action(&["a.py"]);

        let mut settings = pa_config::Settings::default();
        settings.checks_enabled = false;
        let stamped = stamp_run_checks(&action, &settings, &root);
        assert_eq!(stamped, action);
        let stamped: serde_json::Value = serde_json::from_str(&stamped).unwrap();
        assert_eq!(stamped["verification"], "Checks not run");
        assert!(stamped.get("checks").is_none());

        // Auto run off passes through the same way, and
        // so does a finished action with no changed files
        // under fully on settings.
        let mut settings = pa_config::Settings::default();
        settings.checks_auto_run = false;
        assert_eq!(stamp_run_checks(&action, &settings, &root), action);
        let settings = pa_config::Settings::default();
        let empty = finished_action(&[]);
        assert_eq!(stamp_run_checks(&empty, &settings, &root), empty);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn run_checks_stamp_records_a_refusal_for_an_unreadable_changed_file() {
        // A changed file that is gone by finish time is a
        // refusal entry in the checks report, never a
        // silent skip.
        let settings = pa_config::Settings::default();
        let root =
            std::env::temp_dir().join(format!("alpha83-run-checks-gone-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let action = finished_action(&["gone.py", "../escape.py"]);
        let stamped = stamp_run_checks(&action, &settings, &root);
        let stamped: serde_json::Value = serde_json::from_str(&stamped).unwrap();
        let refusals = stamped["checks"]["refusals"].as_array().unwrap();
        assert!(
            refusals.iter().any(|r| r["rule_id"] == "RUN-CHECKS-READ"),
            "{refusals:?}"
        );
        let _ = std::fs::remove_dir_all(&root);
    }
}
