//! The Pro creation JNI export (Phase 22 addenda two and
//! three): declared on the `ProCreation` Java class in the
//! shell. The logic lives in core/29-pro-creation; this
//! file is only the wire.
//!
//! `nativeProposePro(String creatorJson, String draftJson,
//! String findings, String wantedCrew, boolean davidWord)`
//! answers one outcome JSON:
//!
//! ```json
//! {"outcome": "held" | "created" | "refused",
//!  "reason": "...", "note": "...", "proposal": {...}}
//! ```
//!
//! The creator JSON is the proposing Pro (its capabilities
//! decide the researched marking, per the basis rule); the
//! draft JSON is the proposed Pro. In ask mode a held
//! outcome writes nothing and the proposal JSON is the
//! prefilled editor draft. Every note the crate returns is
//! logged through the app diag channel, whose tail rides
//! the Beacon pulse; notes carry event names and Pro names
//! only, never the draft's long text.

use std::path::PathBuf;

use jni::objects::{JClass, JString};
use jni::sys::jboolean;
use jni::JNIEnv;

use crate::json_help::{jstring_to_string, string_to_jstring};
use crate::state;

/// The Pal store file from the global state, or `None`
/// before setup has run (the same rooting as pals_jni).
fn pals_path() -> Option<PathBuf> {
    state::with_state(|s| s.files_dir.join("pals.json"))
}

fn parse_pal(text: &str) -> Option<pa_pals::Pal> {
    let value: serde_json::Value = serde_json::from_str(text).ok()?;
    pa_pals::Pal::from_json(&value)
}

/// Run one proposal through the creation module and shape
/// the outcome JSON. Shared by the JNI export and the
/// skills family's pro_create tool (skills_jni).
pub(crate) fn propose_json(
    creator: &pa_pals::Pal,
    draft: pa_pals::Pal,
    findings: &str,
    wanted_crew: &str,
    david_word: bool,
    creator_id: &str,
) -> String {
    let Some(path) = pals_path() else {
        return serde_json::json!({
            "outcome": "refused",
            "reason": "Pro creation could not run before the app finished setting up, so nothing was written.",
        })
        .to_string();
    };
    let settings = state::settings_or_default();
    if !settings.pals_enabled {
        state::diag_log("pro creation: refused, the pals_enabled switch is off");
        return serde_json::json!({
            "outcome": "refused",
            "reason": "Pros are switched off in settings, so no Pro can be created. Nothing was written.",
        })
        .to_string();
    }
    let basis = pa_pro_creation::ResearchBasis::assess(
        creator,
        findings,
        settings.pro_creation_basis_max_chars,
    );
    let proposal = pa_pro_creation::Proposal {
        pal: draft,
        basis,
        creator_id: creator_id.to_owned(),
        david_word,
        wanted_crew: wanted_crew.to_owned(),
    };
    match pa_pro_creation::create(&path, &proposal, &settings) {
        pa_pro_creation::Outcome::Held {
            proposal_json,
            notes,
        } => {
            for note in &notes {
                state::diag_log(note);
            }
            let proposal_value: serde_json::Value =
                serde_json::from_str(&proposal_json).unwrap_or(serde_json::Value::Null);
            serde_json::json!({
                "outcome": "held",
                "proposal": proposal_value,
            })
            .to_string()
        }
        pa_pro_creation::Outcome::Created { pal, note, notes } => {
            for line in &notes {
                state::diag_log(line);
            }
            serde_json::json!({
                "outcome": "created",
                "note": note,
                "pal": pal.to_json(None),
            })
            .to_string()
        }
        pa_pro_creation::Outcome::Refused { reason, notes } => {
            for note in &notes {
                state::diag_log(note);
            }
            serde_json::json!({
                "outcome": "refused",
                "reason": reason,
            })
            .to_string()
        }
    }
}

/// `ProCreation.nativeProposePro(...)`: see the module doc.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_ProCreation_nativeProposePro<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    creator_json: JString<'local>,
    draft_json: JString<'local>,
    findings: JString<'local>,
    wanted_crew: JString<'local>,
    david_word: jboolean,
) -> JString<'local> {
    let creator_text = jstring_to_string(&mut env, &creator_json);
    let draft_text = jstring_to_string(&mut env, &draft_json);
    let findings_text = jstring_to_string(&mut env, &findings);
    let crew_text = jstring_to_string(&mut env, &wanted_crew);
    let outcome = match (parse_pal(&creator_text), parse_pal(&draft_text)) {
        (Some(creator), Some(draft)) => {
            let creator_id = creator.id.clone();
            propose_json(
                &creator,
                draft,
                &findings_text,
                &crew_text,
                david_word != 0,
                &creator_id,
            )
        }
        _ => {
            state::diag_log("pro creation: refused, the creator or draft Pro could not be read");
            serde_json::json!({
                "outcome": "refused",
                "reason": "The proposing Pro or the draft could not be read, so nothing was written.",
            })
            .to_string()
        }
    };
    string_to_jstring(&mut env, &outcome)
}
