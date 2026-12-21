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
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Mutex, OnceLock};

use jni::objects::{JClass, JString};
use jni::sys::jlong;
use jni::JNIEnv;
use pa_agent_loop::{AgentSession, EmptyRegistry, ToolInfo, ToolOutcome, ToolRegistry};

use crate::actions_jni::ActionsRegistry;
use crate::azuredevops_jni::AzureToolRegistry;
use crate::bitbucket_jni::BitbucketToolRegistry;
use crate::forgejo_jni::ForgejoToolRegistry;
use crate::github_jni::GithubToolRegistry;
use crate::gitlab_jni::GitlabToolRegistry;
use crate::json_help::{jstring_to_string, string_to_jstring};
use crate::perception_jni::PerceptionRegistry;
use crate::sourcehut_jni::SourcehutToolRegistry;
use crate::state;
use crate::tools_jni::ChatToolsRegistry;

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
    chat: Option<ChatToolsRegistry>,
    perception: Option<PerceptionRegistry>,
    actions: Option<ActionsRegistry>,
    github: Option<GithubToolRegistry>,
    gitlab: Option<GitlabToolRegistry>,
    forgejo: Option<ForgejoToolRegistry>,
    bitbucket: Option<BitbucketToolRegistry>,
    azure: Option<AzureToolRegistry>,
    sourcehut: Option<SourcehutToolRegistry>,
}

impl MultiRegistry {
    /// True when at least one family registry is
    /// installed, so the composite is worth installing on
    /// the session at all.
    fn any_installed(&self) -> bool {
        self.chat.is_some()
            || self.perception.is_some()
            || self.actions.is_some()
            || self.github.is_some()
            || self.gitlab.is_some()
            || self.forgejo.is_some()
            || self.bitbucket.is_some()
            || self.azure.is_some()
            || self.sourcehut.is_some()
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
        let matches_installed_family = (pa_tools_chat::is_chat_tool(name) && self.chat.is_some())
            || (pa_perception::is_perception_tool(name) && self.perception.is_some())
            || (pa_actions::contract::is_action_tool(name) && self.actions.is_some())
            || (pa_connector_github::is_github_tool(name) && self.github.is_some())
            || (pa_connector_gitlab::is_gitlab_tool(name) && self.gitlab.is_some())
            || (pa_connector_forgejo::is_forgejo_tool(name) && self.forgejo.is_some())
            || (pa_connector_bitbucket::is_bitbucket_tool(name) && self.bitbucket.is_some())
            || (pa_connector_azuredevops::is_azure_tool(name) && self.azure.is_some())
            || (pa_connector_sourcehut::is_sourcehut_tool(name) && self.sourcehut.is_some());
        if matches_installed_family && self.tool_info(name).is_none() {
            return ToolOutcome::error(format!(
                "The tool {name} did not run: the registry lists it for an installed family but gives it no classification, which is a registry contract violation. Every tool a registry can run must have a class, so the approvals fence can decide it."
            ))
            .with_proof("refused");
        }
        if pa_tools_chat::is_chat_tool(name) {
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
        serde_json::Value::Array(merged)
    }

    fn tool_info(&self, name: &str) -> Option<ToolInfo> {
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
    log_trail(&action_json);
    action_json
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
    let begin_value: serde_json::Value =
        serde_json::from_str(&begin_text).unwrap_or(serde_json::Value::Null);
    let chat_tools = begin_flag(&begin_value, "chat_tools");
    let perception_tools = begin_flag(&begin_value, "perception_tools");
    let action_tools = begin_flag(&begin_value, "action_tools");
    let github_tools = begin_flag(&begin_value, "github_tools");
    let gitlab_tools = begin_flag(&begin_value, "gitlab_tools");
    let forgejo_tools = begin_flag(&begin_value, "forgejo_tools");
    let bitbucket_tools = begin_flag(&begin_value, "bitbucket_tools");
    let azure_tools = begin_flag(&begin_value, "azure_tools");
    let sourcehut_tools = begin_flag(&begin_value, "sourcehut_tools");
    let (mut session, action_json) = AgentSession::begin(&begin_text, &settings);
    let mut registry = MultiRegistry {
        chat: None,
        perception: None,
        actions: None,
        github: None,
        gitlab: None,
        forgejo: None,
        bitbucket: None,
        azure: None,
        sourcehut: None,
    };
    if chat_tools && settings.tools_chat_enabled {
        registry.chat = Some(ChatToolsRegistry::new(&settings));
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
    if registry.any_installed() {
        session.set_registry(Box::new(registry));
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
        "agent_max_steps": settings.agent_max_steps,
        "agent_turn_token_budget": settings.agent_turn_token_budget,
        "compaction_trigger_fraction": settings.compaction_trigger_fraction,
        "compaction_summary_max_tokens": settings.compaction_summary_max_tokens,
        "compaction_keep_recent_messages": settings.compaction_keep_recent_messages,
        "tools_chat_enabled": settings.tools_chat_enabled,
        "chat_family_token_estimate": settings.chat_family_token_estimate,
        "perception_family_token_estimate": settings.perception_family_token_estimate,
        "actions_family_token_estimate": settings.actions_family_token_estimate,
        "local_tools_grammar_enabled": settings.local_tools_grammar_enabled,
        "github_family_token_estimate": settings.github_family_token_estimate,
        "gitlab_family_token_estimate": settings.gitlab_family_token_estimate,
        "forgejo_family_token_estimate": settings.forgejo_family_token_estimate,
        "bitbucket_family_token_estimate": settings.bitbucket_family_token_estimate,
        "azuredevops_family_token_estimate": settings.azuredevops_family_token_estimate,
        "sourcehut_family_token_estimate": settings.sourcehut_family_token_estimate,
    })
    .to_string();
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
}
