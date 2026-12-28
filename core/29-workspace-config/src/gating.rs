//! Per-workspace tool gating (U13): the gate a trusted
//! workspace document's tools object puts on a run.
//!
//! The original gates tools per workspace binding
//! (ChatWorkspaces and WorkspaceToolRouting in the study
//! clone): a binding carries a canEdit grant, availability
//! and route enforcement share one check, a read only
//! binding refuses write calls, and while any selected
//! workspace is read only the command and integration
//! tools are unavailable while the file tools stay.
//!
//! Ours has one workspace root today, so the binding is
//! the trusted document itself. The gate rides the
//! report `extra` map, which layer.rs populates only
//! when the document is trusted: an untrusted, changed,
//! or refused document gates nothing, exactly as it
//! layers nothing. Every key name, cap, family list, and
//! message comes from pa-config settings
//! (`workspace_gating_*`); nothing here is hard coded.
//!
//! The gate only narrows. It intersects with whatever a
//! run already has (the Pal restriction from U1 runs
//! first on the begin path) and it has no path back to
//! the approvals ladder or the BLOCKED floor in
//! core/12-approvals: those stay a floor under every
//! gate, never a ceiling a gate can lift.

use pa_config::Settings;
use serde::Serialize;
use serde_json::Value;

/// The decision one route check returns.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RouteDecision {
    /// The call may proceed to its normal checks.
    Allow,
    /// The call is refused; the text says why, in plain
    /// words the model and the user can act on.
    Refuse(String),
}

/// One parsed gate. `active` is false when the document
/// names no tools object, or names one that is not an
/// object: no gate, and a run proceeds exactly as before.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ToolGate {
    /// Whether a tools object was present and parsed.
    pub active: bool,
    /// Whether this workspace may edit. True when the
    /// object names no can edit key.
    pub can_edit: bool,
    /// The allow list as written, known and unknown ids
    /// together, or empty when the object names no allow
    /// key. An empty allow list here never means allow
    /// nothing on its own; `has_allow` carries that.
    pub allow: Vec<String>,
    /// Whether the object named an allow key at all.
    pub has_allow: bool,
    /// The deny list as written.
    pub deny: Vec<String>,
    /// Ids in allow or deny that are not known families.
    /// They do nothing and are counted for diagnostics.
    pub unknown_count: usize,
    /// Entries dropped past the named list cap.
    pub dropped_count: usize,
}

impl ToolGate {
    /// The inactive gate: no restriction at all.
    pub fn inactive() -> Self {
        Self {
            active: false,
            can_edit: true,
            allow: Vec::new(),
            has_allow: false,
            deny: Vec::new(),
            unknown_count: 0,
            dropped_count: 0,
        }
    }

    /// Parse the gate out of a trusted report extra map.
    /// `known` is the caller's known family id list (the
    /// Pal resolver's list on the begin path); ids outside
    /// it are counted as unknown and never widen anything.
    pub fn from_extra(
        extra: &serde_json::Map<String, Value>,
        settings: &Settings,
        known: &[&str],
    ) -> Self {
        if !settings.workspace_gating_enabled {
            return Self::inactive();
        }
        let Some(object) = extra
            .get(&settings.workspace_gating_tools_key)
            .and_then(Value::as_object)
        else {
            return Self::inactive();
        };
        let cap = settings.workspace_gating_max_list_entries as usize;
        let (allow, allow_dropped) =
            read_list(object.get(&settings.workspace_gating_allow_key), cap);
        let (deny, deny_dropped) = read_list(object.get(&settings.workspace_gating_deny_key), cap);
        let unknown_count = allow
            .iter()
            .chain(deny.iter())
            .filter(|id| !known.contains(&id.as_str()))
            .count();
        let can_edit = object
            .get(&settings.workspace_gating_can_edit_key)
            .and_then(Value::as_bool)
            .or_else(|| {
                object
                    .get(&settings.workspace_gating_can_edit_alias_key)
                    .and_then(Value::as_bool)
            })
            .unwrap_or(true);
        Self {
            active: true,
            can_edit,
            has_allow: object.contains_key(&settings.workspace_gating_allow_key),
            allow,
            deny,
            unknown_count,
            dropped_count: allow_dropped + deny_dropped,
        }
    }

    /// The families a run may use after this gate, out of
    /// the families it had before the gate. Order follows
    /// the incoming list. Deny wins over allow; when the
    /// workspace may not edit, the named edit families are
    /// removed here, while the workspace family stays for
    /// its read tools and is route checked per call.
    pub fn allowed_families(&self, before: &[String], settings: &Settings) -> Vec<String> {
        if !self.active {
            return before.to_vec();
        }
        before
            .iter()
            .filter(|family| {
                if self.deny.iter().any(|id| id == *family) {
                    return false;
                }
                if self.has_allow && !self.allow.iter().any(|id| id == *family) {
                    return false;
                }
                if !self.can_edit {
                    // The named edit families go first, and
                    // then every non-file family goes too:
                    // while a workspace is read only, only
                    // the file family stays available.
                    if settings
                        .workspace_gating_edit_families
                        .iter()
                        .any(|id| id == *family)
                    {
                        return false;
                    }
                    if family.as_str() != settings.workspace_gating_file_family.as_str() {
                        return false;
                    }
                }
                true
            })
            .cloned()
            .collect()
    }

    /// Whether one family survives this gate at
    /// availability time.
    pub fn family_allowed(&self, family: &str, settings: &Settings) -> bool {
        self.allowed_families(&[family.to_owned()], settings)
            .iter()
            .any(|id| id == family)
    }

    /// The route check, mirroring the original's route():
    /// a family the gate does not allow is unavailable;
    /// while the workspace may not edit, a write call is
    /// refused with the read only message and a non-file
    /// call is refused with the commands message. Read
    /// only file calls pass to their normal checks. This
    /// check never approves anything the normal checks
    /// would refuse; it only adds refusals.
    pub fn route_decision(
        &self,
        family: &str,
        is_read_only: bool,
        is_file_tool: bool,
        settings: &Settings,
    ) -> RouteDecision {
        if !self.active {
            return RouteDecision::Allow;
        }
        if !self.family_allowed(family, settings) {
            return RouteDecision::Refuse(
                settings
                    .workspace_gating_unavailable_message
                    .replace("{family}", family),
            );
        }
        if !self.can_edit && !is_file_tool {
            // Commands and integrations are unavailable
            // while the workspace is read only, read only
            // calls included, as in the original.
            return RouteDecision::Refuse(settings.workspace_gating_commands_message.clone());
        }
        if !self.can_edit && !is_read_only {
            return RouteDecision::Refuse(settings.workspace_gating_read_only_message.clone());
        }
        RouteDecision::Allow
    }
}

/// Read one allow or deny array: string entries only,
/// duplicates dropped, order kept, entries past the cap
/// counted as dropped.
fn read_list(value: Option<&Value>, cap: usize) -> (Vec<String>, usize) {
    let Some(Value::Array(entries)) = value else {
        return (Vec::new(), 0);
    };
    let mut out: Vec<String> = Vec::new();
    let mut dropped = 0usize;
    for entry in entries {
        let Some(id) = entry.as_str() else {
            continue;
        };
        if out.iter().any(|seen| seen == id) {
            continue;
        }
        if out.len() >= cap {
            dropped += 1;
            continue;
        }
        out.push(id.to_owned());
    }
    (out, dropped)
}

#[cfg(test)]
mod tests {
    use super::*;

    const KNOWN: &[&str] = &[
        "workspace",
        "chat_tools",
        "actions",
        "settings_tools",
        "github_read",
    ];

    fn extra(json: Value) -> serde_json::Map<String, Value> {
        let mut map = serde_json::Map::new();
        map.insert("tools".to_owned(), json);
        map
    }

    fn gate(json: Value) -> ToolGate {
        ToolGate::from_extra(&extra(json), &Settings::default(), KNOWN)
    }

    #[test]
    fn no_tools_object_means_no_gate() {
        let settings = Settings::default();
        let gate = ToolGate::from_extra(&serde_json::Map::new(), &settings, KNOWN);
        assert!(!gate.active);
        assert_eq!(
            gate.route_decision("workspace", false, true, &settings),
            RouteDecision::Allow
        );
    }

    #[test]
    fn a_non_object_tools_value_means_no_gate() {
        assert!(!gate(serde_json::json!("workspace")).active);
    }

    #[test]
    fn allow_intersects_and_deny_wins() {
        let settings = Settings::default();
        let gate = gate(serde_json::json!({
            "allow": ["workspace", "github_read", "chat_tools"],
            "deny": ["chat_tools"]
        }));
        let before: Vec<String> = KNOWN.iter().map(|id| id.to_string()).collect();
        assert_eq!(
            gate.allowed_families(&before, &settings),
            vec!["workspace".to_owned(), "github_read".to_owned()]
        );
    }

    #[test]
    fn an_allow_list_of_unknown_ids_allows_no_known_family() {
        let settings = Settings::default();
        let gate = gate(serde_json::json!({ "allow": ["future_family"] }));
        assert_eq!(gate.unknown_count, 1);
        let before = vec!["workspace".to_owned()];
        assert!(gate.allowed_families(&before, &settings).is_empty());
    }

    #[test]
    fn read_only_workspace_keeps_file_reads_and_refuses_writes() {
        let settings = Settings::default();
        let gate = gate(serde_json::json!({ "can_edit": false }));
        assert!(!gate.can_edit);
        // Availability: the edit families go, workspace stays.
        let before: Vec<String> = KNOWN.iter().map(|id| id.to_string()).collect();
        let allowed = gate.allowed_families(&before, &settings);
        assert!(allowed.contains(&"workspace".to_owned()));
        assert!(!allowed.contains(&"actions".to_owned()));
        assert!(!allowed.contains(&"settings_tools".to_owned()));
        assert!(!allowed.contains(&"chat_tools".to_owned()));
        assert!(!allowed.contains(&"github_read".to_owned()));
        // Route: a read only file call passes, a write file
        // call gets the read only message, a command call
        // gets the commands message.
        assert_eq!(
            gate.route_decision("workspace", true, true, &settings),
            RouteDecision::Allow
        );
        match gate.route_decision("workspace", false, true, &settings) {
            RouteDecision::Refuse(text) => {
                assert_eq!(text, settings.workspace_gating_read_only_message)
            }
            other => panic!("expected refusal, got {other:?}"),
        }
        match gate.route_decision("workspace", false, false, &settings) {
            RouteDecision::Refuse(text) => {
                assert_eq!(text, settings.workspace_gating_commands_message)
            }
            other => panic!("expected refusal, got {other:?}"),
        }
    }

    #[test]
    fn the_camel_case_can_edit_spelling_is_honored() {
        let gate = gate(serde_json::json!({ "canEdit": false }));
        assert!(gate.active);
        assert!(!gate.can_edit);
    }

    #[test]
    fn a_family_outside_the_gate_is_unavailable_at_route_time() {
        let settings = Settings::default();
        let gate = gate(serde_json::json!({ "deny": ["github_read"] }));
        match gate.route_decision("github_read", true, false, &settings) {
            RouteDecision::Refuse(text) => assert!(text.contains("github_read")),
            other => panic!("expected refusal, got {other:?}"),
        }
    }

    #[test]
    fn list_entries_past_the_cap_are_dropped_and_counted() {
        let mut settings = Settings::default();
        settings.workspace_gating_max_list_entries = 2;
        let gate = ToolGate::from_extra(
            &extra(serde_json::json!({ "allow": ["workspace", "chat_tools", "github_read"] })),
            &settings,
            KNOWN,
        );
        assert_eq!(gate.allow.len(), 2);
        assert_eq!(gate.dropped_count, 1);
    }

    #[test]
    fn the_master_switch_turns_the_gate_off() {
        let mut settings = Settings::default();
        settings.workspace_gating_enabled = false;
        let gate = ToolGate::from_extra(
            &extra(serde_json::json!({ "deny": ["workspace"] })),
            &settings,
            KNOWN,
        );
        assert!(!gate.active);
    }
}
