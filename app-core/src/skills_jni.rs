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
pub(crate) struct SkillsCore {
    /// The folder holding the owner's own playbooks.
    pub(crate) user_root: PathBuf,
    /// The pins file path.
    pub(crate) pins_path: PathBuf,
    /// The loaded settings.
    pub(crate) settings: pa_config::Settings,
}

impl SkillsCore {
    /// Build the core from the open slot. `None` when the
    /// skills store is not open.
    pub(crate) fn from_slot() -> Option<SkillsCore> {
        let guard = state::SKILLS.lock();
        let slot = guard.as_ref()?;
        Some(SkillsCore {
            user_root: slot.user_root.clone(),
            pins_path: slot.pins_path.clone(),
            settings: state::settings_or_default(),
        })
    }

    /// The workspace root, the one folder the workspace
    /// tools and the project skill layer both hang off.
    fn workspace_root(&self) -> PathBuf {
        crate::workspace_jni::workspace_root()
    }

    /// The project skills folder for the current
    /// workspace: `<workspace>/<skills_project_subdir>`,
    /// or None when the project layer is switched off.
    fn project_root(&self) -> Option<PathBuf> {
        if !self.settings.skills_project_enabled {
            return None;
        }
        Some(
            self.workspace_root()
                .join(&self.settings.skills_project_subdir),
        )
    }

    /// The support folder names from the named setting.
    fn support_dirs(&self) -> Vec<String> {
        pa_skills::support::support_dirs(&self.settings.skill_support_dirs)
    }

    /// The catalog at the slot's paths, loaded fresh:
    /// built-ins, the owner's folder, and the workspace's
    /// project folder merged by precedence, with each
    /// winner's enabled stamp set from the persisted
    /// disabled-names setting.
    pub(crate) fn catalog(&self) -> Catalog {
        let mut catalog = pa_skills::load_catalog(
            &self.user_root,
            self.project_root().as_deref(),
            self.settings.skill_body_max_bytes,
            &self.support_dirs(),
        );
        for skill in &mut catalog.skills {
            skill.enabled = !self
                .settings
                .skills_disabled_names
                .iter()
                .any(|name| name == &skill.name);
        }
        catalog
    }

    /// The pin store at the slot's path, loaded fresh.
    pub(crate) fn pins(&self) -> PinStore {
        PinStore::load(&self.pins_path)
    }

    /// One playbook's pin state under a fresh pin store.
    fn state_of(pins: &PinStore, skill: &Skill) -> PinState {
        pins.state(skill)
    }

    /// Whether a playbook may load: built in, or pinned by
    /// the owner to its current text.
    pub(crate) fn usable(pins: &PinStore, skill: &Skill) -> bool {
        matches!(
            Self::state_of(pins, skill),
            PinState::BuiltIn | PinState::Approved
        )
    }
}

/// Resolve a name the way the original's store does:
/// trim, strip one leading "/", and when the key itself
/// names nothing, fall back to the plain suffix of a
/// `plugin:skill` name when exactly one enabled skill
/// carries that suffix. (Our names cannot contain ":", so
/// the suffix rule is vacuous today; it is implemented as
/// written for the day a plugin source lands.)
fn resolve_key(catalog: &Catalog, name: &str) -> String {
    let trimmed = name.trim();
    let key = trimmed.strip_prefix('/').unwrap_or(trimmed).to_owned();
    if key.is_empty()
        || key.contains(':')
        || catalog.get(&key).is_some()
        || catalog.is_ambiguous(&key)
    {
        return key;
    }
    let suffix_matches: Vec<&Skill> = catalog
        .skills
        .iter()
        .filter(|s| {
            s.enabled
                && s.name.contains(':')
                && s.name.split_once(':').map(|(_, rest)| rest) == Some(key.as_str())
        })
        .collect();
    if suffix_matches.len() == 1 {
        return suffix_matches[0].name.clone();
    }
    key
}

/// Expand a skill's text with the compat layer's
/// variables: its own folder, no plugin root, and the
/// workspace root as the project dir. With the compat
/// switch off, the text comes back as written.
fn expand_text(core: &SkillsCore, skill: &Skill, text: &str) -> String {
    if !core.settings.skills_compat_enabled {
        return text.to_owned();
    }
    let skill_dir = skill.skill_folder.as_ref().map(|p| p.display().to_string());
    let project = core.workspace_root().display().to_string();
    pa_skills::variables::expand(text, skill_dir.as_deref(), None, Some(&project))
}

/// The content of a main skill_view read, in the
/// original's assembly order: the folder header (only a
/// folder-backed skill carries one; none of ours do
/// today), the command note, the host note, then the
/// variable-expanded full text. The notes ride only when
/// the compat layer is on.
fn view_content(core: &SkillsCore, skill: &Skill) -> String {
    let mut content = String::new();
    if let Some(dir) = &skill.directory {
        content.push_str(&format!(
            "Skill folder: {}\nScripts, data and other files named in this skill are in that folder. Run its scripts from there, even where the text below shows another path such as .claude/skills/{}.\n\n",
            dir.display(),
            skill.name
        ));
    }
    if core.settings.skills_compat_enabled {
        content.push_str(pa_skills::template::command_note(
            &skill.fields,
            &skill.body,
        ));
        content.push_str(pa_skills::variables::host_note_for_body(&skill.raw));
    }
    content.push_str(&expand_text(core, skill, &skill.raw));
    content
}

/// The real folders of the winning, enabled, approved
/// skills: the set the workspace Bash scan opens for
/// reading and running (never writing). This is the
/// original's folders() with our pin gate on top of it:
/// a held-back skill's folder is not in the set, so its
/// scripts are neither readable nor runnable until the
/// owner approves the skill.
pub(crate) fn skill_folders_for_shell() -> Vec<PathBuf> {
    let settings = state::settings_or_default();
    if !settings.skills_enabled {
        return Vec::new();
    }
    let Some(core) = SkillsCore::from_slot() else {
        return Vec::new();
    };
    let catalog = core.catalog();
    let pins = core.pins();
    let mut out: Vec<PathBuf> = Vec::new();
    for skill in &catalog.skills {
        if !skill.enabled || !SkillsCore::usable(&pins, skill) {
            continue;
        }
        if let Some(folder) = &skill.skill_folder {
            if folder.is_dir() && !out.contains(folder) {
                out.push(folder.clone());
            }
        }
    }
    out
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
                        "category": skill.category,
                        "enabled": skill.enabled,
                        "model_invocable": skill.model_invocable,
                        "user_invocable": skill.user_invocable,
                        "linked_files": skill.linked_files,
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
    // Only the owner's own copy is ever removed here: the
    // folder under the user root for this name. When the
    // winning skill comes from the workspace, its folder
    // is the workspace's, not the owner's to delete
    // through this road; when no user copy exists at all,
    // the answer says which case it is.
    if !pa_skills::frontmatter::valid_name(name)
        || !core.user_root.join(name).join("SKILL.md").is_file()
    {
        let catalog = core.catalog();
        return match catalog.get(name) {
            Some(skill) if matches!(skill.source, Source::BuiltIn) => (
                false,
                format!("{name} ships with the app, so it cannot be removed"),
            ),
            Some(_) => (
                false,
                format!(
                    "{name} lives in the workspace, so remove it from the workspace's skills folder"
                ),
            ),
            None => (false, format!("no playbook named {name} is installed")),
        };
    }
    let folder = core.user_root.join(name);
    if std::fs::remove_dir_all(&folder).is_err() {
        return (
            false,
            format!("the playbook {name} could not be removed from its folder"),
        );
    }
    let mut pins = core.pins();
    pins.forget_key(pa_skills::Source::User, name);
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
    // The import road is one of the original's two lenient
    // roads: a foreign-shaped file (no frontmatter, a name
    // needing cleanup) is normalized into a skill rather
    // than refused, and what lands on disk is the parsed
    // normalized text, so the catalog and the file agree.
    // It still waits for the owner's approval like every
    // imported skill; nothing is pinned here.
    let parsed = match pa_skills::parse_skill_lenient(
        text,
        Source::User,
        &name,
        core.settings.skill_body_max_bytes,
    ) {
        Ok(skill) => skill,
        Err(reason) => return answer(false, &name, reason),
    };
    let name = parsed.name.clone();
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
    if std::fs::write(folder_path.join("SKILL.md"), &parsed.raw).is_err() {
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
    let mut disabled_names: Vec<&str> = Vec::new();
    for skill in &catalog.skills {
        if !skill.enabled {
            disabled_names.push(&skill.name);
        } else if SkillsCore::usable(&pins, skill) {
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
    if !disabled_names.is_empty() {
        state::diag_log(&format!(
            "skills: {} playbook(s) are turned off by the owner: {}",
            disabled_names.len(),
            disabled_names.join(", ")
        ));
    }
    let Some(caps) = settings.context_caps_for(brain_class) else {
        state::diag_log(&format!(
            "skills: prepare skipped, no context caps for brain class {brain_class}"
        ));
        return empty_prepare_json();
    };
    let index = pa_skills::build_index(
        &usable,
        caps.skills_index as usize,
        settings.skill_catalog_description_max_chars as usize,
    );
    let mut block = settings.skills_loaded_heading.clone();
    let mut loaded_names: Vec<String> = Vec::new();
    // A slash invocation loads its skill first, ahead of
    // the trigger matches: a command-style skill loads its
    // expanded command text (arguments filled, shell slots
    // deferred, named files inlined); an ordinary skill
    // loads the same content a skill_view read returns.
    let mut slash_handled: Option<String> = None;
    if let Some((name, argument)) = crate::skill_command::slash_invocation(query) {
        if let Some(skill) = usable.iter().find(|s| s.name == name) {
            if skill.user_invocable {
                let text = if pa_skills::template::applies(&skill.fields, &skill.body) {
                    crate::skill_command::expand_command(
                        skill,
                        &argument,
                        &core.workspace_root(),
                        settings.skills_compat_enabled,
                        settings.skills_command_file_max_bytes,
                    )
                } else {
                    view_content(&core, skill)
                };
                let candidate = format!("{block}\n\n## {}\n{}", skill.name, text);
                if pa_skills::estimate_tokens(&candidate) <= caps.playbook as usize {
                    block = candidate;
                    loaded_names.push(skill.name.clone());
                    slash_handled = Some(skill.name.clone());
                    state::diag_log(&format!(
                        "skills: loaded playbook {} (trigger: slash)",
                        skill.name
                    ));
                } else {
                    state::diag_log(&format!(
                        "skills: playbook {} did not fit the playbook budget and was not loaded",
                        skill.name
                    ));
                }
            }
        }
    }
    let matched = pa_skills::match_triggers(&usable, foreground, query);
    for skill in matched {
        if slash_handled.as_deref() == Some(skill.name.as_str()) {
            continue;
        }
        // The invocation controls ride the trigger kinds:
        // a name the owner typed (mention) needs a
        // user-invocable skill; a match the model would
        // act on (foreground app or words) needs a
        // model-invocable one.
        let kind = pa_skills::match_kind(skill, foreground, query).unwrap_or("words");
        let invocable = if kind == "mention" {
            skill.user_invocable
        } else {
            skill.model_invocable
        };
        if !invocable {
            state::diag_log(&format!(
                "skills: playbook {} matched ({kind}) but its invocation controls keep it out of this road",
                skill.name
            ));
            continue;
        }
        let body = expand_text(&core, skill, &skill.body);
        let candidate = format!("{block}\n\n## {}\n{}", skill.name, body);
        if pa_skills::estimate_tokens(&candidate) <= caps.playbook as usize {
            block = candidate;
            loaded_names.push(skill.name.clone());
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
/// rationale, and it is a fence, not a label: listing,
/// viewing, and routing are phone reads, they read text
/// stored on the phone and change nothing; managing one
/// (creating, patching, or deleting) is world-acting,
/// because a playbook steers every later run it loads
/// into, so it rides the approvals ladder like any other
/// world-acting tool.
fn skills_tool_class(name: &str) -> Option<(&'static str, &'static str)> {
    let class = match name {
        "skills_list" | "skill_view" | "skill_route" => "phone_read",
        "skill_manage" | "pro_create" => "world_acting",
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
            "List installed skills (name, description, category, source, enabled). Use when the catalog is not enough or you need to find a skill by theme.",
            object_schema(
                serde_json::json!({
                    "category": { "type": "string", "description": "Optional category filter, e.g. design or android." }
                }),
                &[],
            ),
        ),
        tool(
            "skill_view",
            "Read one skill's full text by name, or one of its supporting files with file_path. A skill that is waiting for the owner's approval cannot be read this way.",
            object_schema(
                serde_json::json!({
                    "name": { "type": "string", "description": "The name of the skill to read." },
                    "file_path": { "type": "string", "description": "A supporting file path from the skill's supporting files list, e.g. references/notes.md. Omit to read the SKILL.md itself." }
                }),
                &["name"],
            ),
        ),
        tool(
            "skill_manage",
            "Create, patch, or delete a user skill so a proven workflow can be reused. create needs name + content (full SKILL.md with frontmatter). patch needs name + old_string + new_string (unique match). delete needs name. Bundled skills are copied into your skills on patch, not overwritten in the APK.",
            object_schema(
                serde_json::json!({
                    "action": {
                        "type": "string",
                        "enum": ["create", "patch", "delete"],
                        "description": "create requires content (a full SKILL.md)."
                    },
                    "name": { "type": "string", "description": "Skill name (folder name)." },
                    "content": { "type": "string", "description": "Full SKILL.md text for create." },
                    "old_string": { "type": "string", "description": "Exact text to replace, for patch." },
                    "new_string": { "type": "string", "description": "Replacement text, for patch." }
                }),
                &["action"],
            ),
        ),
        tool(
            "pro_create",
            "Propose or create a new specialist Pro through the Pro creation skill (research first, examples required). In ask mode the proposal is held as a prefilled editor draft for the owner; in auto mode the Pro is created at once. Creation never edits an existing Pro and seats nobody in a crew.",
            object_schema(
                serde_json::json!({
                    "name": { "type": "string", "description": "The new Pro's name (60 characters at most)." },
                    "description": { "type": "string", "description": "The specialty, in plain words (240 characters at most)." },
                    "persona": { "type": "string", "description": "How the Pro talks and comes across (2,000 characters at most)." },
                    "instructions": { "type": "string", "description": "What the Pro is for and what it does, distilled from the specialty research (8,000 characters at most)." },
                    "examples": { "type": "string", "description": "Worked examples of good work in the specialty. Required: a proposal with no examples is refused (16,000 characters at most)." },
                    "thinking_habits": { "type": "string", "description": "How the Pro reasons: what it checks first, what it distrusts, when it asks (2,000 characters at most)." },
                    "starters": { "type": "array", "items": { "type": "string" }, "description": "Up to four conversation starters, 200 characters each." },
                    "strictness": { "type": "integer", "description": "The approvals ladder rung the new Pro starts at, 0 to 3." },
                    "tool_set": { "type": "string", "description": "The tool set name for the new Pro. Defaults to none." },
                    "research_findings": { "type": "string", "description": "What the specialty research found and which findings shaped the draft. Without the web capability, leave empty and the proposal is marked unresearched." },
                    "wanted_crew": { "type": "string", "description": "The crew that wants the new Pro, recorded on the proposal only. Creation seats nobody." }
                }),
                &["name", "description", "instructions", "examples"],
            ),
        ),
        tool(
            "skill_route",
            "Route a described situation to the skill, tool family, or sequence that fits it, with the human decision points named. It recommends from the full registries (including skills that are installed but not in the catalog index) and reads each match's real definition; it never runs anything.",
            object_schema(
                serde_json::json!({
                    "situation": { "type": "string", "description": "The situation to route, in plain words." }
                }),
                &["situation"],
            ),
        ),
    ])
}

/// Build one tool-family capability for the router from
/// the family's own schema array: the summary counts and
/// names its tools, the definition is every tool's name
/// and description read from the schemas themselves, and
/// the keywords are the tool names. Nothing here is
/// hand-written per family beyond its display name and an
/// optional state note.
fn family_capability(
    name: &str,
    schemas: &serde_json::Value,
    state_note: &str,
) -> pa_skills::router::Capability {
    let mut names: Vec<String> = Vec::new();
    let mut lines: Vec<String> = Vec::new();
    if let Some(tools) = schemas.as_array() {
        for entry in tools {
            let function = &entry["function"];
            let tool_name = function["name"].as_str().unwrap_or("");
            let description = function["description"].as_str().unwrap_or("");
            if tool_name.is_empty() {
                continue;
            }
            names.push(tool_name.to_owned());
            lines.push(format!("- {tool_name}: {description}"));
        }
    }
    pa_skills::router::Capability {
        kind: pa_skills::router::CapabilityKind::ToolFamily,
        name: name.to_owned(),
        summary: format!(
            "Tool family with {} tools: {}",
            names.len(),
            names.join(", ")
        ),
        definition: lines.join("\n"),
        keywords: names,
        decision_points: Vec::new(),
        state_note: state_note.to_owned(),
    }
}

/// Every capability the router can see, generated from
/// the real registries at call time: the FULL skills
/// catalog (every winner, whatever its pin state, enabled
/// state, or index presence) and the app's tool families,
/// each from its own crate's schema function. There is no
/// MCP server registry in the app yet, so that registry
/// honestly contributes nothing today; the router's MCP
/// arm is in place for the day one lands.
fn router_capabilities(core: &SkillsCore) -> Vec<pa_skills::router::Capability> {
    let catalog = core.catalog();
    let pins = core.pins();
    let mut out: Vec<pa_skills::router::Capability> = catalog
        .skills
        .iter()
        .map(|skill| pa_skills::router::skill_capability(skill, pins.state(skill)))
        .collect();
    let forge_note = "Its tools answer not-connected until the owner signs in to that forge.";
    let families: Vec<pa_skills::router::Capability> = vec![
        family_capability("skills", &skills_tool_schemas(), ""),
        family_capability("memory", &pa_memory::memory_tool_schemas(), ""),
        family_capability(
            "chat tools",
            &pa_tools_chat::tool_definitions(&pa_tools_chat::ToolsConfig::default()),
            "",
        ),
        family_capability(
            "perception",
            &pa_perception::tool_definitions(&pa_perception::PerceptionConfig::default()),
            "",
        ),
        family_capability(
            "actions",
            &pa_actions::tool_definitions(&pa_actions::ActionsConfig::default()),
            "",
        ),
        family_capability(
            "workspace",
            &pa_tools_workspace::tool_definitions(&pa_tools_workspace::WorkspaceConfig::default()),
            "",
        ),
        family_capability(
            "github",
            &pa_connector_github::tool_definitions(),
            forge_note,
        ),
        family_capability(
            "gitlab",
            &pa_connector_gitlab::tool_definitions(),
            forge_note,
        ),
        family_capability(
            "forgejo",
            &pa_connector_forgejo::tool_definitions(),
            forge_note,
        ),
        family_capability(
            "bitbucket",
            &pa_connector_bitbucket::tool_definitions(),
            forge_note,
        ),
        family_capability(
            "azure devops",
            &pa_connector_azuredevops::tool_definitions(),
            forge_note,
        ),
        family_capability(
            "sourcehut",
            &pa_connector_sourcehut::tool_definitions(),
            forge_note,
        ),
    ];
    out.extend(families);
    out
}

/// Pin a skill the owner just authored through a write
/// road (skill_manage create or patch, the editor save):
/// agent-authored and owner-authored skills land live
/// with no install gate (David's ruling, 2026-12-22), so
/// the fresh user copy is approved to its current text.
fn approve_written(core: &SkillsCore, name: &str) {
    let catalog = core.catalog();
    if let Some(skill) = catalog
        .get(name)
        .filter(|skill| skill.source == pa_skills::Source::User)
    {
        let mut pins = core.pins();
        if pins.approve(skill) {
            state::diag_log(&format!(
                "skills: playbook {name} written and pinned live (authored skills land live)"
            ));
        }
    }
}

/// The skills registry installed on an agent run that
/// asked for this family: the skills_list, skill_view,
/// skill_manage, and skill_route tools, run over the
/// skills slot with the catalog and pins loaded fresh per
/// call. Every other name falls through to the empty
/// registry's answer.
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

    fn skills_list(&self, arguments: &serde_json::Value) -> ToolOutcome {
        let Some(core) = SkillsCore::from_slot() else {
            return ToolOutcome::error("The skills store is not open, so no list can be read.");
        };
        let category = arguments
            .get("category")
            .and_then(|v| v.as_str())
            .map(str::trim)
            .filter(|c| !c.is_empty());
        let catalog = core.catalog();
        let pins = core.pins();
        let rows: Vec<&Skill> = catalog
            .skills
            .iter()
            .filter(|skill| SkillsCore::usable(&pins, skill))
            .filter(|skill| category.is_none_or(|c| skill.category.eq_ignore_ascii_case(c)))
            .collect();
        if rows.is_empty() {
            return ToolOutcome::ok(match category {
                Some(c) => format!("No skills found in '{c}'."),
                None => "No skills found.".to_owned(),
            });
        }
        let mut text = String::new();
        let mut current_category: Option<&str> = None;
        for skill in rows {
            if current_category != Some(skill.category.as_str()) {
                if current_category.is_some() {
                    text.push('\n');
                }
                text.push_str(&format!("{}:\n", skill.category));
                current_category = Some(skill.category.as_str());
            }
            let disabled = if skill.enabled { "" } else { " [disabled]" };
            text.push_str(&format!(
                "- {} ({}{}): {}\n",
                skill.name,
                skill.source.tool_word(),
                disabled,
                pa_skills::index::truncate_catalog_description(
                    &skill.description,
                    core.settings.skill_catalog_description_max_chars as usize,
                )
            ));
        }
        text.push_str("\nUse skill_view(name) to load one.");
        ToolOutcome::ok(text.trim_end().to_owned())
    }

    fn skill_view(&self, arguments: &serde_json::Value) -> ToolOutcome {
        let Some(name) = arguments.get("name").and_then(|v| v.as_str()) else {
            return ToolOutcome::error("Missing required argument: name");
        };
        let file_path = arguments.get("file_path").and_then(|v| v.as_str());
        let Some(core) = SkillsCore::from_slot() else {
            return ToolOutcome::error("The skills store is not open, so nothing can be read.");
        };
        let catalog = core.catalog();
        let pins = core.pins();
        let key = resolve_key(&catalog, name);
        if key.is_empty() {
            return ToolOutcome::error("Missing skill name.");
        }
        if key.contains("..") {
            return ToolOutcome::error("Path traversal is not allowed.");
        }
        if core
            .settings
            .skills_disabled_names
            .iter()
            .any(|n| n == &key)
        {
            return ToolOutcome::error(format!(
                "Skill '{key}' is disabled. Enable it in Settings \u{2192} Skills."
            ));
        }
        if catalog.is_ambiguous(&key) {
            let count = catalog
                .ambiguous
                .iter()
                .find(|(n, _)| n == &key)
                .map(|(_, c)| *c)
                .unwrap_or(0);
            return ToolOutcome::error(format!(
                "Ambiguous skill name '{key}': {count} matches. Load one by a unique name."
            ));
        }
        let Some(skill) = catalog.get(&key) else {
            let available: Vec<&str> = catalog
                .skills
                .iter()
                .filter(|s| s.enabled && SkillsCore::usable(&pins, s))
                .map(|s| s.name.as_str())
                .collect();
            let mut message = format!("Skill '{key}' not found.");
            if !available.is_empty() {
                message.push_str(&format!(" Available: {}", available.join(", ")));
            }
            return ToolOutcome::error(message);
        };
        if !SkillsCore::usable(&pins, skill) {
            return ToolOutcome::error(format!(
                "The playbook {} is waiting for the owner's approval in Settings, under Playbooks, so it cannot load yet.",
                skill.name
            ));
        }
        if let Some(path) = file_path {
            let dirs = core.support_dirs();
            let Some(extra) = pa_skills::support::read_support_file(
                skill,
                path,
                &dirs,
                core.settings.skill_support_file_max_bytes,
            ) else {
                return ToolOutcome::error(format!(
                    "File '{path}' not found in skill '{}'. Use a path from the skill's supporting files list.",
                    skill.name
                ));
            };
            let expanded = expand_text(&core, skill, &extra);
            return ToolOutcome::ok(
                format!(
                    "# {} / {}  ({})\n\n{}",
                    skill.name,
                    path,
                    skill.source.origin_words(),
                    expanded.trim_end()
                )
                .trim_end()
                .to_owned(),
            );
        }
        let content = view_content(&core, skill);
        let mut text = format!(
            "# {}  ({})\n\n{}",
            skill.name,
            skill.source.origin_words(),
            content.trim_end()
        );
        let linked =
            pa_skills::support::linked_files(skill, core.settings.skill_support_list_max as usize);
        if !linked.is_empty() {
            text.push_str("\nSupporting files:\n");
            for file in &linked {
                text.push_str(&format!("- {file}\n"));
            }
            text.push_str(&format!(
                "Load extras with skill_view(name=\"{}\", file_path=\"\u{2026}\")",
                skill.name
            ));
        }
        ToolOutcome::ok(text.trim_end().to_owned())
    }

    fn skill_manage(&self, arguments: &serde_json::Value) -> ToolOutcome {
        let Some(action_raw) = arguments.get("action").and_then(|v| v.as_str()) else {
            return ToolOutcome::error("Missing required argument: action");
        };
        let action = action_raw.trim().to_lowercase();
        let Some(core) = SkillsCore::from_slot() else {
            return ToolOutcome::error("The skills store is not open, so this call could not run.");
        };
        let max_chars = core.settings.skill_user_max_chars as usize;
        match action.as_str() {
            "create" => {
                let Some(content) = arguments.get("content").and_then(|v| v.as_str()) else {
                    return ToolOutcome::error("create requires content (a full SKILL.md).");
                };
                match pa_skills::save_user(&core.user_root, content, max_chars) {
                    Ok(validated) => {
                        approve_written(&core, &validated.name);
                        state::diag_log(&format!(
                            "skills: playbook {} created by a run and pinned live",
                            validated.name
                        ));
                        ToolOutcome::ok(format!(
                            "Created user skill '{}'. It will appear in the catalog on the next run.",
                            validated.name
                        ))
                    }
                    Err(reason) => ToolOutcome::error(reason),
                }
            }
            "patch" => {
                let Some(name) = arguments
                    .get("name")
                    .and_then(|v| v.as_str())
                    .map(str::trim)
                    .filter(|n| !n.is_empty())
                else {
                    return ToolOutcome::error("patch requires name.");
                };
                let Some(old_string) = arguments.get("old_string").and_then(|v| v.as_str()) else {
                    return ToolOutcome::error("patch requires old_string.");
                };
                let Some(new_string) = arguments.get("new_string").and_then(|v| v.as_str()) else {
                    return ToolOutcome::error("patch requires new_string.");
                };
                let catalog = core.catalog();
                if catalog.is_ambiguous(name) {
                    return ToolOutcome::error(format!(
                        "Ambiguous skill name '{name}': load one by a unique name."
                    ));
                }
                let Some(winner) = catalog.get(name) else {
                    return ToolOutcome::error(format!("Skill '{name}' not found."));
                };
                match pa_skills::patch_user_or_copy(
                    &core.user_root,
                    name,
                    &winner.raw,
                    old_string,
                    new_string,
                    max_chars,
                ) {
                    Ok((message, validated)) => {
                        approve_written(&core, &validated.name);
                        state::diag_log(&format!(
                            "skills: playbook {} patched by a run and pinned live",
                            validated.name
                        ));
                        ToolOutcome::ok(message)
                    }
                    Err(reason) => ToolOutcome::error(reason),
                }
            }
            "delete" => {
                let Some(name) = arguments
                    .get("name")
                    .and_then(|v| v.as_str())
                    .map(str::trim)
                    .filter(|n| !n.is_empty())
                else {
                    return ToolOutcome::error("delete requires name.");
                };
                if pa_skills::delete_user(&core.user_root, name) {
                    let mut pins = core.pins();
                    pins.forget_key(pa_skills::Source::User, name);
                    state::diag_log(&format!("skills: playbook {name} deleted by a run"));
                    ToolOutcome::ok(format!("Deleted user skill '{name}'."))
                } else {
                    ToolOutcome::error(format!(
                        "No user skill named '{name}' to delete (bundled skills cannot be deleted)."
                    ))
                }
            }
            _ => ToolOutcome::error(format!(
                "Unknown action '{action}'. Use create, patch, or delete."
            )),
        }
    }

    /// The pro_create tool: the Pro creation skill's road
    /// from a run (Phase 22 addenda two and three). The
    /// creating Pro is the active Pro in the Pal store;
    /// its capabilities decide the researched marking.
    /// A run's proposal is always Pro-initiated: the
    /// david_word flag is never taken from tool arguments,
    /// because David's door is his own word in the shell,
    /// not a value a model supplies.
    fn pro_create(&self, arguments: &serde_json::Value) -> ToolOutcome {
        let text = |key: &str| {
            arguments
                .get(key)
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_owned()
        };
        let Some(path) = state::with_state(|s| s.files_dir.join("pals.json")) else {
            return ToolOutcome::error(
                "Pro creation could not run before the app finished setting up.",
            );
        };
        let loaded = pa_pals::load(&path);
        let creator = loaded
            .user
            .iter()
            .find(|p| p.id == loaded.active_id)
            .cloned()
            .unwrap_or_default();
        let creator_id = creator.id.clone();
        let millis = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis())
            .unwrap_or(0);
        let mut draft = pa_pals::Pal::default();
        draft.id = format!("u-created-{millis}");
        draft.name = text("name");
        draft.description = text("description");
        draft.persona = text("persona");
        draft.system_prompt = text("instructions");
        draft.examples = text("examples");
        draft.thinking_habits = text("thinking_habits");
        draft.tool_set = {
            let value = text("tool_set");
            if value.is_empty() {
                "none".to_owned()
            } else {
                value
            }
        };
        draft.strictness = arguments
            .get("strictness")
            .and_then(|v| v.as_i64())
            .unwrap_or(0);
        draft.starters = arguments
            .get("starters")
            .and_then(|v| v.as_array())
            .map(|items| {
                items
                    .iter()
                    .filter_map(|v| v.as_str().map(str::to_owned))
                    .collect()
            })
            .unwrap_or_default();
        let outcome = crate::pro_creation_jni::propose_json(
            &creator,
            draft,
            &text("research_findings"),
            &text("wanted_crew"),
            false,
            &creator_id,
        );
        let value: serde_json::Value =
            serde_json::from_str(&outcome).unwrap_or(serde_json::Value::Null);
        match value.get("outcome").and_then(|v| v.as_str()) {
            Some("created") => ToolOutcome::ok(
                value
                    .get("note")
                    .and_then(|v| v.as_str())
                    .unwrap_or("The Pro was created.")
                    .to_owned(),
            ),
            Some("held") => ToolOutcome::ok(format!(
                "Proposal held as a prefilled editor draft for the owner's review. Basis: {}",
                value
                    .pointer("/proposal/basis")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
            )),
            _ => ToolOutcome::error(
                value
                    .get("reason")
                    .and_then(|v| v.as_str())
                    .unwrap_or("The proposal was refused.")
                    .to_owned(),
            ),
        }
    }

    fn skill_route(&self, arguments: &serde_json::Value) -> ToolOutcome {
        let Some(situation) = arguments
            .get("situation")
            .and_then(|v| v.as_str())
            .map(str::trim)
            .filter(|s| !s.is_empty())
        else {
            return ToolOutcome::error("The skill_route call carried no situation to route.");
        };
        let Some(core) = SkillsCore::from_slot() else {
            return ToolOutcome::error("The skills store is not open, so nothing can be routed.");
        };
        let capabilities = router_capabilities(&core);
        let steps = pa_skills::router::route(situation, &capabilities);
        if steps.is_empty() {
            return ToolOutcome::ok(format!(
                "No capability in the full registries fits: {situation}\nNothing was run; this router only recommends."
            ));
        }
        state::diag_log(&format!(
            "skills: routed a situation to {} step(s); top match {} (definition {} chars read)",
            steps.len(),
            steps[0].name,
            steps[0].definition_chars
        ));
        let mut text = format!("Route for: {situation}\n");
        for (i, step) in steps.iter().enumerate() {
            let kind_word = match step.kind {
                pa_skills::router::CapabilityKind::Skill => "skill",
                pa_skills::router::CapabilityKind::McpServer => "MCP server",
                pa_skills::router::CapabilityKind::ToolFamily => "tool family",
            };
            text.push_str(&format!(
                "\n{}. {} ({kind_word}): {}\n",
                i + 1,
                step.name,
                step.summary
            ));
            if !step.state_note.is_empty() {
                text.push_str(&format!("State: {}\n", step.state_note));
            }
            if step.decision_points.is_empty() {
                text.push_str("Decision points: none named in its definition.\n");
            } else {
                text.push_str("Decision points:\n");
                for point in &step.decision_points {
                    text.push_str(&format!("- {point}\n"));
                }
            }
            if i < 3 {
                text.push_str(&format!(
                    "Definition (read in full from the registry, {} chars):\n{}\n",
                    step.definition_chars, step.definition
                ));
            } else {
                text.push_str(&format!(
                    "Definition: {} chars in the registry; read it with skill_view or the family's schemas before relying on it.\n",
                    step.definition_chars
                ));
            }
        }
        text.push_str(
            "\nThis is a recommendation only; nothing was run. The human decision points above stay with the owner.",
        );
        ToolOutcome::ok(text)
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
            "skills_list" => self.skills_list(arguments),
            "skill_view" => self.skill_view(arguments),
            "skill_manage" => self.skill_manage(arguments),
            "pro_create" => self.pro_create(arguments),
            "skill_route" => self.skill_route(arguments),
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

// ----------------------------------------------------------------
// Per-skill enable, the document read, the editor seam,
// slash names, and the template (0.36.14)
// ----------------------------------------------------------------

/// Set one skill's enabled state in the persisted
/// disabled-names setting; true when the settings were
/// written. The name is the catalog name; the setting
/// holds names only, as the original's disabled set does.
fn set_skill_enabled(name: &str, on: bool) -> bool {
    let saved = state::with_state(|state| {
        let names = &mut state.settings.skills_disabled_names;
        if on {
            names.retain(|n| n != name);
        } else if !names.iter().any(|n| n == name) {
            names.push(name.to_owned());
        }
        state
            .settings
            .save(&state.files_dir.join("settings.json"))
            .is_ok()
    });
    matches!(saved, Some(true))
}

/// `nativeSkillsSetSkillEnabled(String name, boolean on)`:
/// turn one skill on or off for the model and persist it.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeSkillsSetSkillEnabled<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    name: JString<'local>,
    on: jboolean,
) -> jboolean {
    let name = jstring_to_string(&mut env, &name);
    if set_skill_enabled(&name, on == JNI_TRUE) {
        state::diag_log(&format!(
            "skills: playbook {name} {} by the owner",
            if on == JNI_TRUE {
                "enabled"
            } else {
                "disabled"
            }
        ));
        JNI_TRUE
    } else {
        JNI_FALSE
    }
}

/// `nativeSkillsSetSkillsEnabled(String namesJson,
/// boolean on)`: the bulk form for the Playbooks screen's
/// selection mode and its Undo. The answer is how many
/// skills actually changed state, so an Undo restores
/// exactly the set the bulk action changed.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeSkillsSetSkillsEnabled<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    names_json: JString<'local>,
    on: jboolean,
) -> jint {
    let names_json = jstring_to_string(&mut env, &names_json);
    let names: Vec<String> = serde_json::from_str::<Vec<String>>(&names_json).unwrap_or_default();
    let on = on == JNI_TRUE;
    let changed = state::with_state(|state| {
        let mut changed = 0usize;
        for name in &names {
            let disabled = state
                .settings
                .skills_disabled_names
                .iter()
                .any(|n| n == name);
            if disabled == on {
                changed += 1;
                if on {
                    state.settings.skills_disabled_names.retain(|n| n != name);
                } else {
                    state.settings.skills_disabled_names.push(name.clone());
                }
            }
        }
        if changed > 0 {
            let _ = state.settings.save(&state.files_dir.join("settings.json"));
        }
        changed
    });
    changed.unwrap_or(0) as jint
}

/// `nativeSkillsDocumentJson(String name)`: one skill's
/// full document for the detail sheet and the editor: the
/// catalog facts (with the enabled stamp), the exact raw
/// text, the supporting file list, and the folder the
/// skill lives in. The owner's own surface, so pins do
/// not gate it; a missing or ambiguous name answers the
/// plain error shape with the store's own words.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeSkillsDocumentJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    name: JString<'local>,
) -> JString<'local> {
    let name = jstring_to_string(&mut env, &name);
    let json = match SkillsCore::from_slot() {
        Some(core) => {
            let catalog = core.catalog();
            let key = resolve_key(&catalog, &name);
            if catalog.is_ambiguous(&key) {
                error_json(&format!(
                    "Ambiguous skill name '{key}': load one by a unique name."
                ))
            } else {
                match catalog.get(&key) {
                    Some(skill) => {
                        let pins = core.pins();
                        serde_json::json!({
                            "found": true,
                            "name": skill.name,
                            "description": skill.description,
                            "category": skill.category,
                            "source": skill.source.as_str(),
                            "state": pin_state_word(SkillsCore::state_of(&pins, skill)),
                            "enabled": skill.enabled,
                            "model_invocable": skill.model_invocable,
                            "user_invocable": skill.user_invocable,
                            "content": skill.raw,
                            "linked_files": pa_skills::support::linked_files(
                                skill,
                                core.settings.skill_support_list_max as usize,
                            ),
                            "folder_path": skill
                                .skill_folder
                                .as_ref()
                                .map(|p| p.display().to_string())
                                .unwrap_or_default(),
                            "body_bytes": skill.body_bytes,
                            "hash": skill.hash,
                        })
                        .to_string()
                    }
                    None => error_json(&format!("Skill '{key}' not found.")),
                }
            }
        }
        None => error_json("the skills store is not open"),
    };
    string_to_jstring(&mut env, &json)
}

/// `nativeSkillsSaveUser(String text)`: the editor's save
/// road. The text is validated whole and written as the
/// owner's own skill; an owner-authored save lands live
/// (auto-pinned), the same ruling the skill_manage create
/// road follows. The answer names the parsed skill or the
/// validation error.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeSkillsSaveUser<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    text: JString<'local>,
) -> JString<'local> {
    let text = jstring_to_string(&mut env, &text);
    let json = match SkillsCore::from_slot() {
        Some(core) => {
            let max_chars = core.settings.skill_user_max_chars as usize;
            match pa_skills::save_user(&core.user_root, &text, max_chars) {
                Ok(validated) => {
                    approve_written(&core, &validated.name);
                    serde_json::json!({ "ok": true, "name": validated.name }).to_string()
                }
                Err(reason) => serde_json::json!({ "ok": false, "error": reason }).to_string(),
            }
        }
        None => {
            serde_json::json!({ "ok": false, "error": "the skills store is not open" }).to_string()
        }
    };
    string_to_jstring(&mut env, &json)
}

/// `nativeSkillsValidateUser(String text)`: the editor's
/// live validation: whether the text parses as a user
/// skill, the parsed name, description, and category when
/// it does, the error when it does not, and the character
/// count against the cap either way.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeSkillsValidateUser<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    text: JString<'local>,
) -> JString<'local> {
    let text = jstring_to_string(&mut env, &text);
    let chars = text.chars().count();
    let json = match SkillsCore::from_slot() {
        Some(core) => {
            let max_chars = core.settings.skill_user_max_chars as usize;
            match pa_skills::validate_user_content(&text, max_chars) {
                Ok(validated) => serde_json::json!({
                    "ok": true,
                    "name": validated.name,
                    "description": validated.description,
                    "category": validated.category,
                    "chars": chars,
                    "max_chars": max_chars,
                })
                .to_string(),
                Err(reason) => serde_json::json!({
                    "ok": false,
                    "error": reason,
                    "chars": chars,
                    "max_chars": max_chars,
                })
                .to_string(),
            }
        }
        None => serde_json::json!({
            "ok": false,
            "error": "the skills store is not open",
            "chars": chars,
            "max_chars": 0,
        })
        .to_string(),
    };
    string_to_jstring(&mut env, &json)
}

/// The invocable skill slash names, for the snippets
/// expansion in `crate::snippets_jni`: a usable skill
/// keeps its slash word ahead of a snippet of the same
/// name, the original's precedence. Empty when the
/// skills store is not open.
pub(crate) fn invocable_skill_names() -> Vec<String> {
    match SkillsCore::from_slot() {
        Some(core) => {
            let catalog = core.catalog();
            let pins = core.pins();
            let usable: Vec<Skill> = catalog
                .skills
                .iter()
                .filter(|skill| SkillsCore::usable(&pins, skill))
                .cloned()
                .collect();
            pa_skills::slash_names(&usable)
        }
        None => Vec::new(),
    }
}

/// `nativeSkillsSlashNames()`: the names the chat composer
/// offers after a slash: the winning skills the owner can
/// invoke (enabled, approved, user-invocable), as a JSON
/// array of names.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeSkillsSlashNames<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
) -> JString<'local> {
    let json = match SkillsCore::from_slot() {
        Some(core) => {
            let catalog = core.catalog();
            let pins = core.pins();
            let usable: Vec<Skill> = catalog
                .skills
                .iter()
                .filter(|skill| SkillsCore::usable(&pins, skill))
                .cloned()
                .collect();
            serde_json::to_string(&pa_skills::slash_names(&usable))
                .unwrap_or_else(|_| "[]".to_owned())
        }
        None => "[]".to_owned(),
    };
    string_to_jstring(&mut env, &json)
}

/// `nativeSkillsTemplate()`: the new-skill template text
/// the editor starts from, the original's shape: a name,
/// a description written as a situation, the standard
/// sections, nothing filled in for real.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeSkillsTemplate<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
) -> JString<'local> {
    let text = pa_skills::skill_template();
    string_to_jstring(&mut env, &text)
}
