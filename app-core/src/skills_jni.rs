//! The skills (playbooks) `Core` JNI exports (Phase 10):
//! the native skills methods declared in
//! `app-android/src/net/itak/phoneagent/Core.java`.
//!
//! Every export is a thin wire like the ones in
//! `crate::memory_jni`: gather the arguments, call
//! pa-skills (module 13-skills, which owns the behavior),
//! and hand the result back. The logic that lives here is
//! only what this crate owns by design: the skills slot in
//! `crate::state`, the settings switches read and saved
//! through pa-config, the install ask built through
//! pa-approvals, the index and playbook block shape the
//! agent begin prep consumes, and the per-run skills tool
//! registry `agent_jni` installs beside the other family
//! registries.
//!
//! Playbook text handling, stated once for the whole file:
//! a playbook's body text appears only in the return value
//! of the prepare seam and the skill_view tool outcome
//! (whose jobs are to load the playbook into a run and to
//! let the model read it). No diagnostic line, pulse, or
//! log built here ever carries playbook body text:
//! diagnostics carry playbook names and counts only.

use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use jni::objects::{JClass, JString};
use jni::sys::{jboolean, jint, JNI_FALSE, JNI_TRUE};
use jni::JNIEnv;
use pa_agent_loop::{EmptyRegistry, ToolClass, ToolInfo, ToolOutcome, ToolRegistry};
use pa_approvals::{
    ActionClass, ApprovalsConfig, AskRequest, NonWaivable, Rung, StandingAnswers, TierBook, Verdict,
};
use pa_skills::{Catalog, PinState, PinStore, Skill, Source};

use crate::json_help::{jstring_to_string, string_to_jstring};
use crate::state;
use crate::state::SkillsState;

// ----------------------------------------------------------------
// The shared core
// ----------------------------------------------------------------

/// The current unix time in seconds, or 0 when the clock
/// cannot be read.
fn now_unix() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// The shared skills logic every export and the tool
/// registry run through: the slot's two paths plus the
/// loaded settings. The catalog and the pins are loaded
/// fresh from those paths on every call, so no answer is
/// ever built from a stale copy.
struct SkillsCore {
    /// The folder holding the owner's own playbooks.
    user_root: PathBuf,
    /// The pins file path.
    pins_path: PathBuf,
    /// The loaded settings.
    settings: pa_config::Settings,
}

impl SkillsCore {
    /// Build the core from the open slot. `None` when the
    /// skills store is not open.
    fn from_slot() -> Option<SkillsCore> {
        let guard = state::SKILLS.lock();
        let slot = guard.as_ref()?;
        Some(SkillsCore {
            user_root: slot.user_root.clone(),
            pins_path: slot.pins_path.clone(),
            settings: state::settings_or_default(),
        })
    }

    /// The catalog at the slot's paths, loaded fresh.
    fn catalog(&self) -> Catalog {
        pa_skills::load_catalog(&self.user_root, self.settings.skill_body_max_bytes)
    }

    /// The pin store at the slot's path, loaded fresh.
    fn pins(&self) -> PinStore {
        PinStore::load(&self.pins_path)
    }

    /// One playbook's pin state under a fresh pin store.
    fn state_of(pins: &PinStore, skill: &Skill) -> PinState {
        pins.state(skill)
    }

    /// Whether a playbook may load: built in, or pinned by
    /// the owner to its current text.
    fn usable(pins: &PinStore, skill: &Skill) -> bool {
        matches!(
            Self::state_of(pins, skill),
            PinState::BuiltIn | PinState::Approved
        )
    }
}

/// The wire word for one pin state, as the catalog JSON
/// and the manifest JSON name it.
fn pin_state_word(state: PinState) -> &'static str {
    match state {
        PinState::BuiltIn => "built_in",
        PinState::Approved => "approved",
        PinState::NeedsApproval => "needs_approval",
        PinState::Changed => "changed",
    }
}

/// The plain error JSON every string export answers with
/// when a call cannot run.
fn error_json(reason: &str) -> String {
    serde_json::json!({ "error": reason }).to_string()
}

/// Drop the pending install ask, if any is waiting.
fn clear_pending() {
    let mut guard = state::SKILLS.lock();
    if let Some(slot) = guard.as_mut() {
        slot.pending = None;
    }
}

// ----------------------------------------------------------------
// Store open and the master switch
// ----------------------------------------------------------------

/// `nativeSkillsOpen(String userDir, String pinsPath)`:
/// point the skills slot at the owner's playbook folder
/// and the pins file. The catalog and pins are read from
/// those paths on every later call. False when either
/// path is empty.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeSkillsOpen<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    user_dir: JString<'local>,
    pins_path: JString<'local>,
) -> jboolean {
    let user_dir = jstring_to_string(&mut env, &user_dir);
    let pins_path = jstring_to_string(&mut env, &pins_path);
    if user_dir.is_empty() || pins_path.is_empty() {
        state::diag_log("skills: open refused, a path was empty");
        return JNI_FALSE;
    }
    *state::SKILLS.lock() = Some(SkillsState {
        user_root: PathBuf::from(&user_dir),
        pins_path: PathBuf::from(&pins_path),
        pending: None,
    });
    state::diag_log(&format!("skills: open at {user_dir}"));
    JNI_TRUE
}

/// `nativeSkillsSetEnabled(boolean on)`: set the skills
/// module switch and persist the settings, through the
/// same settings save path the memory switches use; true
/// when the settings were written.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeSkillsSetEnabled(
    _env: JNIEnv,
    _class: JClass,
    on: jboolean,
) -> jboolean {
    let flag = on == JNI_TRUE;
    let saved = state::with_state(|state| {
        state.settings.skills_enabled = flag;
        state
            .settings
            .save(&state.files_dir.join("settings.json"))
            .is_ok()
    });
    match saved {
        Some(true) => {
            state::diag_log("skills: skills_enabled saved");
            JNI_TRUE
        }
        _ => {
            state::diag_log("skills: switch save failed, the settings could not be written");
            JNI_FALSE
        }
    }
}

// ----------------------------------------------------------------
// The Playbooks screen seam: catalog and manifest
// ----------------------------------------------------------------

/// `nativeSkillsCatalogJson()`: the catalog the Playbooks
/// screen renders, as one JSON object: the module switch,
/// the user folder, the installed, ready, and held-back
/// counts, one row per playbook (name, description, when,
/// source, pin state, apps, body size), and the refusals
/// (folder and reason). No playbook body text is in this
/// answer. When the store is not open the answer is the
/// plain error shape, still carrying the switch state.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeSkillsCatalogJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
) -> JString<'local> {
    let settings = state::settings_or_default();
    let json = match SkillsCore::from_slot() {
        Some(core) => {
            let catalog = core.catalog();
            let pins = core.pins();
            let mut ready = 0usize;
            let mut held_back = 0usize;
            let rows: Vec<serde_json::Value> = catalog
                .skills
                .iter()
                .map(|skill| {
                    let pin_state = SkillsCore::state_of(&pins, skill);
                    match pin_state {
                        PinState::BuiltIn | PinState::Approved => ready += 1,
                        PinState::NeedsApproval | PinState::Changed => held_back += 1,
                    }
                    serde_json::json!({
                        "name": skill.name,
                        "description": skill.description,
                        "when": skill.when,
                        "source": skill.source.as_str(),
                        "state": pin_state_word(pin_state),
                        "apps": skill.apps,
                        "body_bytes": skill.body_bytes,
                    })
                })
                .collect();
            let refusals: Vec<serde_json::Value> = catalog
                .refusals
                .iter()
                .map(|refusal| {
                    serde_json::json!({
                        "folder": refusal.folder,
                        "reason": refusal.reason,
                    })
                })
                .collect();
            serde_json::json!({
                "enabled": settings.skills_enabled,
                "user_root": core.user_root.display().to_string(),
                "installed": catalog.skills.len(),
                "ready": ready,
                "held_back": held_back,
                "skills": rows,
                "refusals": refusals,
            })
            .to_string()
        }
        None => serde_json::json!({
            "enabled": settings.skills_enabled,
            "error": "the skills store is not open",
        })
        .to_string(),
    };
    string_to_jstring(&mut env, &json)
}

/// `nativeSkillsManifestJson(String name)`: one playbook's
/// manifest, the facts the install review shows: its name,
/// source, pin state, the tools and apps it names, its
/// body size, and its content hash. The plain error shape
/// names the miss when no playbook carries that name.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeSkillsManifestJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    name: JString<'local>,
) -> JString<'local> {
    let name = jstring_to_string(&mut env, &name);
    let json = match SkillsCore::from_slot() {
        Some(core) => {
            let catalog = core.catalog();
            match catalog.get(&name) {
                Some(skill) => {
                    let pins = core.pins();
                    let manifest = pa_skills::manifest(skill);
                    serde_json::json!({
                        "name": manifest.name,
                        "source": manifest.source.as_str(),
                        "state": pin_state_word(SkillsCore::state_of(&pins, skill)),
                        "tools_named": manifest.tools_named,
                        "apps_named": manifest.apps_named,
                        "body_bytes": manifest.body_bytes,
                        "hash": manifest.hash,
                    })
                    .to_string()
                }
                None => error_json(&format!("no playbook named {name} is installed")),
            }
        }
        None => error_json("the skills store is not open"),
    };
    string_to_jstring(&mut env, &json)
}

// ----------------------------------------------------------------
// The install ask and answer
// ----------------------------------------------------------------

/// `nativeSkillsInstallAskJson(String name, int rung)`:
/// build the approval ask for installing one user
/// playbook that is waiting for approval (never pinned, or
/// changed since its pin). The ask is built through
/// pa-approvals' `decide` with the non-waivable playbook
/// install marker, so it asks at every rung and takes no
/// standing answer and no auto-continue; the prompt's
/// title, what, and changes lines are written here in
/// plain words. The answer is the session's
/// await-approval shape, and the pending ask (name,
/// payload hash, content hash) is held in the slot for
/// `nativeSkillsInstallAnswer`. Anything that is not a
/// waiting user playbook answers the plain error shape.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeSkillsInstallAskJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    name: JString<'local>,
    rung: jint,
) -> JString<'local> {
    let name = jstring_to_string(&mut env, &name);
    let json = install_ask_json(&name, rung);
    string_to_jstring(&mut env, &json)
}

/// The install ask body, split out of the JNI wire so the
/// shape stays readable.
fn install_ask_json(name: &str, rung: jint) -> String {
    let settings = state::settings_or_default();
    let Some(core) = SkillsCore::from_slot() else {
        return error_json("the skills store is not open");
    };
    let catalog = core.catalog();
    let Some(skill) = catalog.get(name) else {
        return error_json(&format!("no playbook named {name} is installed"));
    };
    let pins = core.pins();
    match SkillsCore::state_of(&pins, skill) {
        PinState::BuiltIn => {
            return error_json(&format!(
                "{name} ships with the app and is already installed"
            ));
        }
        PinState::Approved => {
            return error_json(&format!("{name} is already installed"));
        }
        PinState::NeedsApproval | PinState::Changed => {}
    }
    let manifest = pa_skills::manifest(skill);
    let tools_line = if manifest.tools_named.is_empty() {
        "none declared".to_owned()
    } else {
        manifest.tools_named.join(", ")
    };
    let apps_line = if manifest.apps_named.is_empty() {
        "none".to_owned()
    } else {
        manifest.apps_named.join(", ")
    };
    let what = format!(
        "Add the playbook \"{name}\" ({}). It names these tools: {tools_line}. It names these apps: {apps_line}. Its text is {} bytes. {}",
        skill.source.words(),
        manifest.body_bytes,
        NonWaivable::PlaybookInstall.label()
    );
    let changes = "If you allow it, this playbook's guidance loads when its job comes up. It cannot widen approvals, grant a standing answer, or lower a tier.";
    let payload_hash = pa_approvals::payload_fingerprint(
        "skill_install",
        &serde_json::json!({ "skill": name, "hash": skill.hash }),
    )
    .0;
    let config = ApprovalsConfig {
        rung: Rung::from_u32(rung as u32),
        auto_continue: settings.approval_auto_continue,
        expiry_secs: settings.approval_confirm_expiry_secs,
    };
    let request = AskRequest {
        tool: "skill_install".to_owned(),
        family: "Playbooks".to_owned(),
        class: ActionClass::Sensitive,
        app: None,
        network_source: None,
        non_waivable: Some(NonWaivable::PlaybookInstall),
        payload_hash: payload_hash.clone(),
        recipient: name.to_owned(),
    };
    let verdict = pa_approvals::decide(
        &config,
        &TierBook::new(),
        &StandingAnswers::new(),
        &request,
        now_unix(),
    );
    match verdict {
        Verdict::Ask { prompt } => {
            {
                let mut guard = state::SKILLS.lock();
                if let Some(slot) = guard.as_mut() {
                    slot.pending = Some((name.to_owned(), payload_hash, skill.hash.clone()));
                }
            }
            state::diag_log(&format!("skills: install ask built for playbook {name}"));
            serde_json::json!({
                "action": "await_tool_approval",
                "tool": "skill_install",
                "arguments": { "skill": name, "hash": skill.hash },
                "reason": format!("{what} {changes}"),
                "class": "sensitive",
                "prompt": {
                    "title": "Install this playbook?",
                    "what": what,
                    "app_label": "No app is involved.",
                    "changes": changes,
                    "may_auto_continue": prompt.may_auto_continue,
                    "standing_offered": prompt.standing_offered,
                    "non_waivable": prompt.non_waivable.map(|marker| marker.as_str()),
                },
                "rung": rung,
                "expires_secs": prompt.expires_secs,
            })
            .to_string()
        }
        Verdict::Deny { reason, .. } => error_json(&reason),
        Verdict::Allow { .. } => error_json(
            "the approvals policy let this install run without asking, so no ask was built",
        ),
    }
}

/// `nativeSkillsInstallAnswer(String name, String
/// decision)`: answer the pending install ask. Only an
/// "allow_once" decision with a pending ask for this name
/// installs, and only when the playbook's current content
/// hash still equals the hash the ask was built on: the
/// install pins the playbook to its current text through
/// the pin store. Any other answer clears the pending ask
/// and installs nothing.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeSkillsInstallAnswer<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    name: JString<'local>,
    decision: JString<'local>,
) -> JString<'local> {
    let name = jstring_to_string(&mut env, &name);
    let decision = jstring_to_string(&mut env, &decision);
    let json = install_answer_json(&name, &decision);
    string_to_jstring(&mut env, &json)
}

/// The install answer body, split out of the JNI wire.
fn install_answer_json(name: &str, decision: &str) -> String {
    let answer = |installed: bool, reason: String| {
        serde_json::json!({ "installed": installed, "reason": reason }).to_string()
    };
    let pending = {
        let guard = state::SKILLS.lock();
        guard.as_ref().and_then(|slot| slot.pending.clone())
    };
    let Some((pending_name, _payload_hash, content_hash)) = pending else {
        return answer(
            false,
            format!("no install ask is waiting for the playbook {name}, so nothing was installed"),
        );
    };
    if pending_name != name {
        return answer(
            false,
            format!("no install ask is waiting for the playbook {name}, so nothing was installed"),
        );
    }
    if decision != "allow_once" {
        clear_pending();
        return answer(false, "the install was not approved".to_owned());
    }
    let Some(core) = SkillsCore::from_slot() else {
        clear_pending();
        return answer(
            false,
            "the skills store is not open, so nothing was installed".to_owned(),
        );
    };
    let catalog = core.catalog();
    let Some(skill) = catalog.get(name) else {
        clear_pending();
        return answer(
            false,
            format!("the playbook {name} is no longer installed, so nothing was installed"),
        );
    };
    if skill.hash != content_hash {
        clear_pending();
        state::diag_log(&format!(
            "skills: playbook {name} changed after the install ask, nothing was installed"
        ));
        return answer(
            false,
            "the playbook text changed after you were asked, so nothing was installed; open it again to review the new text".to_owned(),
        );
    }
    #[allow(unused_mut)]
    let mut pins = core.pins();
    if pins.approve(skill) {
        clear_pending();
        state::diag_log(&format!(
            "skills: playbook {name} installed by the owner's answer and pinned to its current text"
        ));
        answer(
            true,
            format!("the playbook {name} is installed and pinned to its current text"),
        )
    } else {
        answer(
            false,
            format!("the pin for the playbook {name} could not be saved, so nothing was installed"),
        )
    }
}

// ----------------------------------------------------------------
// Remove and import
// ----------------------------------------------------------------

/// Remove one user playbook: delete its folder and drop
/// its pin. Shared by the remove export and the
/// skill_manage tool, so both say the same words. Built-in
/// playbooks are refused in plain words.
fn remove_user_skill(core: &SkillsCore, name: &str) -> (bool, String) {
    let catalog = core.catalog();
    let Some(skill) = catalog.get(name) else {
        return (false, format!("no playbook named {name} is installed"));
    };
    if matches!(skill.source, Source::BuiltIn) {
        return (
            false,
            format!("{name} ships with the app, so it cannot be removed"),
        );
    }
    let folder = PathBuf::from(&skill.folder);
    if folder.exists() && std::fs::remove_dir_all(&folder).is_err() {
        return (
            false,
            format!("the playbook {name} could not be removed from its folder"),
        );
    }
    #[allow(unused_mut)]
    let mut pins = core.pins();
    pins.forget(name);
    state::diag_log(&format!("skills: playbook {name} removed by the owner"));
    (true, format!("the playbook {name} was removed"))
}

/// `nativeSkillsRemoveUser(String name)`: remove one
/// playbook the owner added, folder and pin together.
/// Built-in playbooks are refused in plain words.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeSkillsRemoveUser<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    name: JString<'local>,
) -> JString<'local> {
    let name = jstring_to_string(&mut env, &name);
    let json = match SkillsCore::from_slot() {
        Some(core) => {
            let (removed, reason) = remove_user_skill(&core, &name);
            serde_json::json!({ "removed": removed, "reason": reason }).to_string()
        }
        None => serde_json::json!({
            "removed": false,
            "reason": "the skills store is not open",
        })
        .to_string(),
    };
    string_to_jstring(&mut env, &json)
}

/// `nativeSkillsImportUser(String text)`: import one
/// playbook from its full text. The text must declare its
/// name and pass pa-skills' full parse under the body size
/// setting; the name must not already be carried by any
/// installed playbook, and its folder must not already
/// exist. The text lands exactly as given in the new
/// folder's SKILL.md, waiting for the owner's approval
/// like any added playbook.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeSkillsImportUser<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    text: JString<'local>,
) -> JString<'local> {
    let text = jstring_to_string(&mut env, &text);
    let json = import_user_json(&text);
    string_to_jstring(&mut env, &json)
}

/// The import body, split out of the JNI wire.
fn import_user_json(text: &str) -> String {
    let answer = |ok: bool, name: &str, reason: String| {
        serde_json::json!({ "ok": ok, "name": name, "reason": reason }).to_string()
    };
    let Some(core) = SkillsCore::from_slot() else {
        return answer(false, "", "the skills store is not open".to_owned());
    };
    let Some(name) = pa_skills::declared_name(text) else {
        return answer(
            false,
            "",
            "the imported text does not declare a playbook name, so nothing was imported"
                .to_owned(),
        );
    };
    let folder_path = core.user_root.join(&name);
    let folder_arg = folder_path.display().to_string();
    if let Err(reason) = pa_skills::parse_skill(
        text,
        Source::User,
        &folder_arg,
        core.settings.skill_body_max_bytes,
    ) {
        return answer(false, &name, reason);
    }
    let catalog = core.catalog();
    if catalog.get(&name).is_some() {
        return answer(
            false,
            &name,
            format!("a playbook named {name} is already installed"),
        );
    }
    if folder_path.exists() {
        return answer(
            false,
            &name,
            format!("a folder for the playbook {name} already exists"),
        );
    }
    if std::fs::create_dir_all(&folder_path).is_err() {
        return answer(
            false,
            &name,
            format!("the folder for the playbook {name} could not be made"),
        );
    }
    if std::fs::write(folder_path.join("SKILL.md"), text).is_err() {
        return answer(
            false,
            &name,
            format!("the playbook {name} could not be written to its folder"),
        );
    }
    state::diag_log(&format!(
        "skills: playbook {name} imported and waiting for approval"
    ));
    answer(
        true,
        &name,
        format!("the playbook {name} was imported and is waiting for approval"),
    )
}

// ----------------------------------------------------------------
// Prepare: the index and the playbook block for one run
// ----------------------------------------------------------------

/// The empty prepare answer: no index, no block, no
/// tokens, no names.
fn empty_prepare_json() -> String {
    serde_json::json!({ "index": "", "block": "", "tokens": 0, "names": [] }).to_string()
}

/// Build the prepare answer shared by the plain seam
/// export below and the agent begin prep in
/// `crate::agent_jni`: the skills index text (under the
/// brain class's index cap), the loaded playbook block
/// (the matched usable playbooks under the playbook cap,
/// each loaded whole or not at all), its token estimate,
/// and the loaded playbook names. Held-back playbooks
/// (waiting for approval, or changed since their pin)
/// never appear in either text. The disabled shapes
/// answer empty when skills are switched off, the store
/// is not open, or the brain class has no caps row. No
/// playbook body text reaches a diag line here: the diag
/// lines carry names, trigger kinds, and counts only.
pub(crate) fn prepare_skills_json(
    foreground: Option<&str>,
    query: &str,
    brain_class: &str,
) -> String {
    let settings = state::settings_or_default();
    if !settings.skills_enabled {
        state::diag_log("skills: prepare skipped, skills_enabled is false");
        return empty_prepare_json();
    }
    let Some(core) = SkillsCore::from_slot() else {
        state::diag_log("skills: prepare skipped, the skills store is not open");
        return empty_prepare_json();
    };
    let catalog = core.catalog();
    for refusal in &catalog.refusals {
        state::diag_log(&format!(
            "skills: playbook in folder {} refused: {}",
            refusal.folder, refusal.reason
        ));
    }
    let pins = core.pins();
    let mut usable: Vec<Skill> = Vec::new();
    let mut held_back_names: Vec<&str> = Vec::new();
    for skill in &catalog.skills {
        if SkillsCore::usable(&pins, skill) {
            usable.push(skill.clone());
        } else {
            held_back_names.push(&skill.name);
        }
    }
    if !held_back_names.is_empty() {
        state::diag_log(&format!(
            "skills: {} playbook(s) are held back until the owner approves them: {}",
            held_back_names.len(),
            held_back_names.join(", ")
        ));
    }
    let Some(caps) = settings.context_caps_for(brain_class) else {
        state::diag_log(&format!(
            "skills: prepare skipped, no context caps for brain class {brain_class}"
        ));
        return empty_prepare_json();
    };
    let index = pa_skills::build_index(&usable, caps.skills_index as usize, foreground, query);
    let matched = pa_skills::match_triggers(&usable, foreground, query);
    let mut block = settings.skills_loaded_heading.clone();
    let mut loaded_names: Vec<String> = Vec::new();
    for skill in matched {
        let candidate = format!("{block}\n\n## {}\n{}", skill.name, skill.body);
        if pa_skills::estimate_tokens(&candidate) <= caps.playbook as usize {
            block = candidate;
            loaded_names.push(skill.name.clone());
            let kind = pa_skills::match_kind(skill, foreground, query).unwrap_or("words");
            state::diag_log(&format!(
                "skills: loaded playbook {} (trigger: {kind})",
                skill.name
            ));
        } else {
            state::diag_log(&format!(
                "skills: playbook {} did not fit the playbook budget and was not loaded",
                skill.name
            ));
        }
    }
    let tokens = if loaded_names.is_empty() {
        block = String::new();
        0
    } else {
        pa_skills::estimate_tokens(&block)
    };
    serde_json::json!({
        "index": index.text,
        "block": block,
        "tokens": tokens,
        "names": loaded_names,
    })
    .to_string()
}

/// `nativeSkillsPrepareJson(String foregroundPackage,
/// String query, String brainClass)`: the prepare answer
/// for one plain chat turn, as {"index","block","tokens",
/// "names"} JSON (see `prepare_skills_json`). An empty
/// foreground package means no foreground app.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeSkillsPrepareJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    foreground_package: JString<'local>,
    query: JString<'local>,
    brain_class: JString<'local>,
) -> JString<'local> {
    let foreground_package = jstring_to_string(&mut env, &foreground_package);
    let query = jstring_to_string(&mut env, &query);
    let brain_class = jstring_to_string(&mut env, &brain_class);
    let foreground = if foreground_package.is_empty() {
        None
    } else {
        Some(foreground_package.as_str())
    };
    let json = prepare_skills_json(foreground, &query, &brain_class);
    string_to_jstring(&mut env, &json)
}

// ----------------------------------------------------------------
// The per-run skills tool registry
// ----------------------------------------------------------------

/// The agent loop class for one class word from the
/// skills tool table. Copied from `crate::memory_jni` (the
/// house pattern for this tiny mapper): an unknown word
/// falls back to the safest class, read only.
fn class_from_word(word: &str) -> ToolClass {
    match word {
        "network_read" => ToolClass::NetworkRead,
        "draft_intent" => ToolClass::DraftIntent,
        "phone_read" => ToolClass::PhoneRead,
        "world_acting" => ToolClass::WorldActing,
        "sensitive" => ToolClass::Sensitive,
        _ => ToolClass::ReadOnly,
    }
}

/// The (family, class wire word) for a skills tool, or
/// `None` when the name is not a skills tool. The class
/// rationale, and it is a fence, not a label: listing and
/// viewing playbooks are phone reads, they read text
/// stored on the phone and change nothing; managing one
/// (installing or removing) is world-acting, because a
/// playbook steers every later run it loads into, so it
/// rides the approvals ladder like any other world-acting
/// tool, and an install additionally parks at the
/// non-waivable playbook install ask in the session
/// policy before the executor ever runs.
fn skills_tool_class(name: &str) -> Option<(&'static str, &'static str)> {
    let class = match name {
        "skills_list" | "skill_view" => "phone_read",
        "skill_manage" => "world_acting",
        _ => return None,
    };
    Some(("skills", class))
}

/// True when `name` is one of the skills family's tools.
pub(crate) fn is_skills_tool(name: &str) -> bool {
    skills_tool_class(name).is_some()
}

/// One tool entry in the OpenAI-style tools array shape,
/// the same shape the memory family's schemas use.
fn tool(name: &str, description: &str, parameters: serde_json::Value) -> serde_json::Value {
    serde_json::json!({
        "type": "function",
        "function": {
            "name": name,
            "description": description,
            "parameters": parameters,
        }
    })
}

/// An object schema with the given properties and required
/// names.
fn object_schema(properties: serde_json::Value, required: &[&str]) -> serde_json::Value {
    serde_json::json!({
        "type": "object",
        "properties": properties,
        "required": required,
    })
}

/// The skills family's tool schemas, as an OpenAI-style
/// tools array ready to hand to a brain.
fn skills_tool_schemas() -> serde_json::Value {
    serde_json::json!([
        tool(
            "skills_list",
            "List the playbooks that are installed and approved, one line each with what each one is for.",
            object_schema(serde_json::json!({}), &[]),
        ),
        tool(
            "skill_view",
            "Read one approved playbook's full text by name. A playbook that is waiting for the owner's approval cannot be read this way.",
            object_schema(
                serde_json::json!({
                    "name": { "type": "string", "description": "The name of the playbook to read." }
                }),
                &["name"],
            ),
        ),
        tool(
            "skill_manage",
            "Install a playbook that is waiting (pinning it to its current text), or remove a playbook the owner added. Installing always needs the owner's approval first.",
            object_schema(
                serde_json::json!({
                    "action": {
                        "type": "string",
                        "enum": ["install", "remove"],
                        "description": "What to do with the playbook."
                    },
                    "name": { "type": "string", "description": "The name of the playbook." }
                }),
                &["action", "name"],
            ),
        ),
    ])
}

/// The skills registry installed on an agent run that
/// asked for this family: the skills_list, skill_view, and
/// skill_manage tools, run over the skills slot with the
/// catalog and pins loaded fresh per call. Every other
/// name falls through to the empty registry's answer.
pub(crate) struct SkillsRegistry;

impl SkillsRegistry {
    /// The honest error outcome every skills tool answers
    /// with while its door is closed: the store is not
    /// open, or skills are switched off in settings.
    fn closed_reason(&self) -> Option<String> {
        let settings = state::settings_or_default();
        if !settings.skills_enabled {
            return Some(
                "Playbooks are switched off in settings, so this call could not run.".to_owned(),
            );
        }
        if state::SKILLS.lock().is_none() {
            return Some("The skills store is not open, so this call could not run.".to_owned());
        }
        None
    }

    fn skills_list(&self) -> ToolOutcome {
        let Some(core) = SkillsCore::from_slot() else {
            return ToolOutcome::error("The skills store is not open, so no list can be read.");
        };
        let catalog = core.catalog();
        let pins = core.pins();
        let lines: Vec<String> = catalog
            .skills
            .iter()
            .filter(|skill| SkillsCore::usable(&pins, skill))
            .map(|skill| {
                format!(
                    "{}: {} ({})",
                    skill.name,
                    skill.description,
                    skill.source.words()
                )
            })
            .collect();
        if lines.is_empty() {
            return ToolOutcome::ok("No playbooks are installed and approved.");
        }
        ToolOutcome::ok(lines.join("\n"))
    }

    fn skill_view(&self, arguments: &serde_json::Value) -> ToolOutcome {
        let Some(name) = arguments.get("name").and_then(|v| v.as_str()) else {
            return ToolOutcome::error("The skill_view call carried no name to view.");
        };
        let Some(core) = SkillsCore::from_slot() else {
            return ToolOutcome::error("The skills store is not open, so nothing can be read.");
        };
        let catalog = core.catalog();
        let pins = core.pins();
        match catalog.get(name) {
            Some(skill) if SkillsCore::usable(&pins, skill) => ToolOutcome::ok(skill.body.clone()),
            Some(_) => ToolOutcome::error(format!(
                "The playbook {name} is waiting for the owner's approval in Settings, under Playbooks, so it cannot load yet."
            )),
            None => ToolOutcome::error(format!("No playbook named {name} is installed.")),
        }
    }

    fn skill_manage(&self, arguments: &serde_json::Value) -> ToolOutcome {
        let Some(action) = arguments.get("action").and_then(|v| v.as_str()) else {
            return ToolOutcome::error("The skill_manage call carried no action.");
        };
        let Some(name) = arguments.get("name").and_then(|v| v.as_str()) else {
            return ToolOutcome::error("The skill_manage call carried no playbook name.");
        };
        let Some(core) = SkillsCore::from_slot() else {
            return ToolOutcome::error("The skills store is not open, so this call could not run.");
        };
        match action {
            "remove" => {
                let (removed, reason) = remove_user_skill(&core, name);
                if removed {
                    ToolOutcome::ok(reason)
                } else {
                    ToolOutcome::error(reason)
                }
            }
            "install" => {
                let catalog = core.catalog();
                let Some(skill) = catalog.get(name) else {
                    return ToolOutcome::error(format!("No playbook named {name} is installed."));
                };
                #[allow(unused_mut)]
                let mut pins = core.pins();
                match SkillsCore::state_of(&pins, skill) {
                    PinState::NeedsApproval | PinState::Changed => {
                        if pins.approve(skill) {
                            state::diag_log(&format!(
                                "skills: playbook {name} installed by a run and pinned to its current text"
                            ));
                            ToolOutcome::ok(format!(
                                "The playbook {name} is installed and pinned to its current text."
                            ))
                        } else {
                            ToolOutcome::error(format!(
                                "The pin for the playbook {name} could not be saved, so it was not installed."
                            ))
                        }
                    }
                    PinState::BuiltIn => ToolOutcome::ok(format!(
                        "The playbook {name} ships with the app and is already installed."
                    )),
                    PinState::Approved => {
                        ToolOutcome::ok(format!("The playbook {name} is already installed."))
                    }
                }
            }
            _ => ToolOutcome::error(format!(
                "skill_manage only knows the actions \"install\" and \"remove\", not \"{action}\"."
            )),
        }
    }
}

impl ToolRegistry for SkillsRegistry {
    fn lookup(&self, name: &str, arguments: &serde_json::Value) -> ToolOutcome {
        if !is_skills_tool(name) {
            return EmptyRegistry.lookup(name, arguments);
        }
        if let Some(reason) = self.closed_reason() {
            return ToolOutcome::error(reason);
        }
        match name {
            "skills_list" => self.skills_list(),
            "skill_view" => self.skill_view(arguments),
            "skill_manage" => self.skill_manage(arguments),
            _ => EmptyRegistry.lookup(name, arguments),
        }
    }

    fn tool_schemas(&self) -> serde_json::Value {
        skills_tool_schemas()
    }

    fn tool_info(&self, name: &str) -> Option<ToolInfo> {
        skills_tool_class(name).map(|(family, class_word)| ToolInfo {
            family: family.to_string(),
            class: class_from_word(class_word),
        })
    }
}
