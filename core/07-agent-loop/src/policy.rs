//! The tool-ask policy: which tool calls stop and ask
//! the user before they run.
//!
//! Two paths, picked by the named settings switch
//! `approvals_enabled`:
//!
//! - On (the Phase 7 path): the call is shaped into an
//!   `AskRequest` and `pa_approvals::decide` returns the
//!   verdict: the BLOCKED floor, the app tiers, standing
//!   answers, the non-waivable list, and the permission
//!   ladder all live in core/12-approvals.
//! - Off (the interim fallback): the Phase 6 rules in
//!   `interim_ask_reason` apply verbatim, exactly as they
//!   ran before Phase 7 landed. That function is kept
//!   whole below, behavior unchanged, so the opt-out
//!   named in settings (`approvals_enabled = false`)
//!   restores the shipped Phase 6 fence.
//!
//! The interim rules, from docs/HARNESS-PLAN.md Phase 6:
//!
//! - A world-acting tool asks first, always: until the
//!   approvals stage, anything that changes the phone
//!   asks through the prompt.
//! - A sensitive tool asks first, always: location asks
//!   at every permission rung, Full access included.
//! - A network read whose arguments say it was built
//!   from context (`source` is "context") asks first,
//!   because the fetch itself is the leak: the model
//!   composing a query or a URL out of recalled memory,
//!   screen content, or connector content is not a
//!   check. A network read from the user's own words
//!   (`source` is "user_words", or no source is named)
//!   runs without asking.
//! - Every other class runs without asking.

use pa_approvals::{
    ActionClass, AllowVia, AppRef, ApprovalsConfig, AskPrompt, AskRequest, NetworkSource,
    NonWaivable, Rung, StandingAnswers, TierBook, Verdict,
};
use pa_config::Settings;
use serde_json::Value;

use crate::registry::{ToolClass, ToolInfo};

/// Why this call must ask before it runs, as a
/// plain-words sentence the prompt can show, or `None`
/// when the call may run without asking. `rung` is the
/// approval rung in force; in this phase no rung waives
/// any rule, so it is accepted and deliberately unused
/// until Phase 7 owns the ladder.
///
/// This is the Phase 6 ask function, renamed and kept
/// as the interim fallback: the session uses it only
/// when `settings.approvals_enabled` is false. It is a
/// wrapper over [`interim_ask_reason_for_tool`] for
/// callers that do not name the tool; the Sensitive
/// wording then keeps its original location sentence.
pub fn interim_ask_reason(info: &ToolInfo, rung: u32, arguments: &Value) -> Option<String> {
    interim_ask_reason_for_tool(info, "", rung, arguments)
}

/// The tool-aware form of [`interim_ask_reason`]: same
/// Phase 6 rules, except the Sensitive sentence names
/// what the tool actually touches. `screen_capture`
/// gets the screenshot sentence (Phase 8); every other
/// Sensitive tool keeps the location sentence verbatim.
pub fn interim_ask_reason_for_tool(
    info: &ToolInfo,
    tool: &str,
    rung: u32,
    arguments: &Value,
) -> Option<String> {
    let _ = rung;
    match info.class {
        ToolClass::WorldActing => Some(
            "This tool changes the phone, so it asks first: until the approvals stage, anything that changes the phone asks through the prompt."
                .to_owned(),
        ),
        ToolClass::Sensitive => Some(if tool == "screen_capture" {
            "This tool takes a screenshot, and a screenshot leaving the app asks at every permission rung, Full access included, so this call asks first before it runs."
                .to_owned()
        } else {
            "This tool touches sensitive information, and location asks at every permission rung, Full access included, so this call asks first before it runs."
                .to_owned()
        }),
        ToolClass::NetworkRead => {
            if arguments.get("source").and_then(|s| s.as_str()) == Some("context") {
                Some(
                    "The fetch or search was built from context, not the user's own words, and the fetch itself is the leak, so it asks first."
                        .to_owned(),
                )
            } else {
                None
            }
        }
        ToolClass::ReadOnly | ToolClass::DraftIntent | ToolClass::PhoneRead => None,
    }
}

/// The non-waivable marker for one call, or `None`
/// when the call is not on the non-waivable list.
/// Class Sensitive is the only class on the list, and
/// the marker is tool-aware: `screen_capture` maps to
/// the screenshot ask (Phase 8), and every other
/// Sensitive tool maps to the location ask, location
/// being the standing Sensitive case.
pub fn non_waivable_for(tool: &str, class: ToolClass) -> Option<NonWaivable> {
    match class {
        ToolClass::Sensitive => Some(match tool {
            "screen_capture" => NonWaivable::ScreenshotAsk,
            _ => NonWaivable::LocationAsk,
        }),
        _ => None,
    }
}

/// The non-waivable marker for one call, with its
/// arguments in view: the remember fence (Phase 9). A
/// `remember` call whose `derived_from` argument is not
/// the string "user_words" is a memory confirm: material
/// that did not come from the user's own typing always
/// needs the user's explicit confirm, whatever the rung.
/// The session stamps `derived_from` from its trace check
/// before this runs, so the model's own label alone never
/// earns "user_words" here. A `skill_manage` call whose
/// `action` argument is "install" is a playbook install
/// (Phase 10): installing a playbook always needs the
/// user's explicit confirm, whatever the rung. A
/// `pkg_install` call is a package install (0.36.143,
/// environment series part C): the original asks before
/// every package install at every permission mode, Full
/// access included, and the copy keeps that law, so the
/// marker is stamped by tool name alone, whatever the
/// class or the arguments. Every other call falls back
/// to [`non_waivable_for`].
pub fn non_waivable_for_call(
    tool: &str,
    class: ToolClass,
    arguments: &Value,
) -> Option<NonWaivable> {
    if tool == "remember"
        && arguments.get("derived_from").and_then(|v| v.as_str()) != Some("user_words")
    {
        return Some(NonWaivable::MemoryConfirm);
    }
    if tool == "skill_manage" && arguments.get("action").and_then(|v| v.as_str()) == Some("install")
    {
        return Some(NonWaivable::PlaybookInstall);
    }
    if tool == "pkg_install" {
        return Some(NonWaivable::PackageInstall);
    }
    non_waivable_for(tool, class)
}

/// The origin words for a remember call's `derived_from`
/// value, for the ask prompt: where the proposed memory
/// came from, in plain words.
fn memory_origin_words(derived_from: Option<&str>) -> &'static str {
    match derived_from {
        Some("tool_output") => "a tool result",
        Some("web") => "a web page",
        Some("connector") => "a connector",
        Some("screen") => "a screen summary",
        Some("playbook") => "a playbook",
        Some("subagent") => "a subagent result",
        _ => "outside your typing",
    }
}

/// The `what` line for a remember ask: the proposed text
/// and its origin, in plain words. For "user_words" the
/// line says the user typed it in this chat; for anything
/// else it says where it came from and that it always
/// needs a confirm.
fn memory_what(arguments: &Value) -> String {
    let text = arguments.get("text").and_then(|v| v.as_str()).unwrap_or("");
    let derived_from = arguments.get("derived_from").and_then(|v| v.as_str());
    if derived_from == Some("user_words") {
        format!("Save this memory: \"{text}\". You typed this in this chat.")
    } else {
        format!(
            "Save this memory: \"{text}\". This came from {}, not from your typing, so it always needs your confirm.",
            memory_origin_words(derived_from)
        )
    }
}

/// Map the loop's tool class to the approvals action
/// class, one to one. The wire words are identical on
/// both sides by contract (core/12-approvals class.rs
/// says so), so this is a rename, never a translation.
pub fn action_class(class: ToolClass) -> ActionClass {
    match class {
        ToolClass::ReadOnly => ActionClass::ReadOnly,
        ToolClass::NetworkRead => ActionClass::NetworkRead,
        ToolClass::DraftIntent => ActionClass::DraftIntent,
        ToolClass::PhoneRead => ActionClass::PhoneRead,
        ToolClass::WorldActing => ActionClass::WorldActing,
        ToolClass::Sensitive => ActionClass::Sensitive,
    }
}

/// The app package a call touches, read from its
/// arguments, or `None` when the call names no app:
///
/// - `arguments["package"]`, else `arguments["app"]`,
///   when either is a non-empty string;
/// - for the tool `open_app` only, `arguments["target"]`
///   when it is package-shaped: it contains a dot, and
///   carries no "://" and no spaces, so a URL or a label
///   never reads as a package.
pub fn app_package(tool: &str, arguments: &Value) -> Option<String> {
    for key in ["package", "app"] {
        if let Some(text) = arguments.get(key).and_then(|v| v.as_str()) {
            if !text.trim().is_empty() {
                return Some(text.to_owned());
            }
        }
    }
    if tool == "open_app" {
        if let Some(target) = arguments.get("target").and_then(|v| v.as_str()) {
            if target.contains('.') && !target.contains("://") && !target.contains(' ') {
                return Some(target.to_owned());
            }
        }
    }
    None
}

/// What the session does with one call, after the policy
/// has decided. The `approval` words here are the fixed
/// tool-event words the session records (see the session
/// module doc for the whole list).
pub enum PolicyOutcome {
    /// The call may run now. `approval` is the event word
    /// for how it was let through: "not_asked" when the
    /// rung let it run, "standing_answer" when a standing
    /// answer covered it.
    Run {
        /// The tool-event approval word.
        approval: &'static str,
    },
    /// The call may not run. `proof` is the ledger proof
    /// word ("refused" for floor and category denials,
    /// "denied" for a standing deny) and `approval` is
    /// the event word: "blocked" for floor and category,
    /// "standing_answer" for a standing deny.
    Block {
        /// Why not, in plain words, fed back to the model.
        reason: String,
        /// The ledger proof word.
        proof: &'static str,
        /// The tool-event approval word.
        approval: &'static str,
    },
    /// The user must answer first. The prompt rides
    /// along, plus the scope a standing answer would be
    /// created for if the user answers "always".
    Ask {
        /// The prompt to render.
        prompt: AskPrompt,
        /// The app package the call touches, if any.
        app_package: Option<String>,
        /// The payload fingerprint hash for this call.
        payload_hash: String,
        /// The recipient half of the fingerprint.
        recipient: String,
    },
}

/// Decide one tool call. `now_unix` is the session's
/// clock input (the last time a decision command
/// supplied, 0 until one does): the loop never reads a
/// clock itself, and standing-answer expiry is judged
/// against this value.
#[allow(clippy::too_many_arguments)]
pub fn decide_call(
    info: &ToolInfo,
    tool: &str,
    arguments: &Value,
    rung: u32,
    settings: &Settings,
    book: &TierBook,
    standing: &StandingAnswers,
    now_unix: i64,
) -> PolicyOutcome {
    let class = action_class(info.class);
    let package = app_package(tool, arguments);
    let (payload_hash, recipient) = pa_approvals::payload_fingerprint(tool, arguments);

    if !settings.approvals_enabled {
        // The interim fallback: the Phase 6 rules,
        // verbatim. An ask here offers no standing answer
        // and never auto-continues, exactly as Phase 6
        // parked calls. One card keeps the full path's
        // shape even here: the package install ask
        // (0.36.143) carries its own title and warning on
        // both roads, because the law behind it (an
        // install always asks) does not depend on which
        // road decided.
        let marker = non_waivable_for_call(tool, info.class, arguments);
        return match interim_ask_reason_for_tool(info, tool, rung, arguments) {
            Some(reason) => PolicyOutcome::Ask {
                prompt: AskPrompt {
                    title: if marker == Some(NonWaivable::PackageInstall) {
                        pa_approvals::PACKAGE_INSTALL_TITLE.to_owned()
                    } else {
                        format!("Run {tool}?")
                    },
                    what: if marker == Some(NonWaivable::PackageInstall) {
                        format!(
                            "{} {}",
                            pa_approvals::PACKAGE_INSTALL_WARNING,
                            NonWaivable::PackageInstall.label()
                        )
                    } else {
                        reason
                    },
                    app_label: match &package {
                        Some(package) => format!("App: {package}"),
                        None => "No app is involved.".to_owned(),
                    },
                    changes: class.changes_words().to_owned(),
                    rung: Rung::from_u32(rung),
                    expires_secs: settings.approval_confirm_expiry_secs,
                    may_auto_continue: false,
                    standing_offered: false,
                    non_waivable: marker,
                },
                app_package: package,
                payload_hash,
                recipient,
            },
            None => PolicyOutcome::Run {
                approval: "not_asked",
            },
        };
    }

    // AppRef.category is None from the loop: the loop
    // knows package identity only; the floor, override,
    // and known lists all key on package, and the
    // category path is exercised where a host supplies a
    // category.
    let app = package.as_ref().map(|package| AppRef {
        package: package.clone(),
        category: None,
    });
    let request = AskRequest {
        tool: tool.to_owned(),
        family: info.family.clone(),
        class,
        app,
        network_source: Some(
            if arguments.get("source").and_then(|s| s.as_str()) == Some("context") {
                NetworkSource::Context
            } else {
                NetworkSource::UserWords
            },
        ),
        // Class Sensitive maps through non_waivable_for:
        // screen_capture to the screenshot ask, every
        // other Sensitive tool to the location ask. The
        // remember fence rides the same slot through
        // non_waivable_for_call: a remember call not
        // stamped "user_words" carries MemoryConfirm.
        non_waivable: non_waivable_for_call(tool, info.class, arguments),
        payload_hash: payload_hash.clone(),
        recipient: recipient.clone(),
    };
    let config = ApprovalsConfig {
        rung: Rung::from_u32(rung),
        auto_continue: settings.approval_auto_continue,
        expiry_secs: settings.approval_confirm_expiry_secs,
    };
    match pa_approvals::decide(&config, book, standing, &request, now_unix) {
        Verdict::Allow { via } => PolicyOutcome::Run {
            approval: match via {
                AllowVia::Rung => "not_asked",
                AllowVia::StandingAnswer => "standing_answer",
                AllowVia::AutoContinue => "auto_continued",
            },
        },
        Verdict::Deny { reason, proof } => PolicyOutcome::Block {
            approval: if proof == "denied" {
                "standing_answer"
            } else {
                "blocked"
            },
            reason,
            proof,
        },
        Verdict::Ask { prompt } => {
            // A remember ask shows the proposed text and
            // its origin in its `what` line, in place of
            // the generic class wording.
            let prompt = if tool == "remember" {
                AskPrompt {
                    what: memory_what(arguments),
                    ..prompt
                }
            } else {
                prompt
            };
            PolicyOutcome::Ask {
                prompt,
                app_package: package,
                payload_hash,
                recipient,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pa_approvals::{Decision, StandingAnswer};

    fn info(class: ToolClass) -> ToolInfo {
        ToolInfo {
            family: "test".to_owned(),
            class,
        }
    }

    fn on_settings() -> Settings {
        Settings {
            approvals_enabled: true,
            ..Default::default()
        }
    }

    fn off_settings() -> Settings {
        Settings {
            approvals_enabled: false,
            ..Default::default()
        }
    }

    // -- the interim fallback, verbatim Phase 6 ----------

    #[test]
    fn world_acting_asks_at_every_rung() {
        for rung in 0..=3 {
            let reason =
                interim_ask_reason(&info(ToolClass::WorldActing), rung, &serde_json::json!({}));
            assert!(reason.is_some(), "rung {rung}");
        }
    }

    #[test]
    fn sensitive_asks_at_every_rung_including_full_access() {
        for rung in 0..=3 {
            let reason =
                interim_ask_reason(&info(ToolClass::Sensitive), rung, &serde_json::json!({}));
            let reason = reason.expect("sensitive asks");
            assert!(reason.contains("every permission rung"), "{reason}");
        }
    }

    #[test]
    fn network_read_from_context_asks_but_user_words_runs() {
        let from_context = serde_json::json!({ "url": "https://example.com", "source": "context" });
        assert!(interim_ask_reason(&info(ToolClass::NetworkRead), 3, &from_context).is_some());
        let from_user = serde_json::json!({ "url": "https://example.com", "source": "user_words" });
        assert!(interim_ask_reason(&info(ToolClass::NetworkRead), 0, &from_user).is_none());
        let no_source = serde_json::json!({ "url": "https://example.com" });
        assert!(interim_ask_reason(&info(ToolClass::NetworkRead), 0, &no_source).is_none());
    }

    #[test]
    fn plain_classes_never_ask() {
        for class in [
            ToolClass::ReadOnly,
            ToolClass::DraftIntent,
            ToolClass::PhoneRead,
        ] {
            assert!(interim_ask_reason(&info(class), 0, &serde_json::json!({})).is_none());
        }
    }

    #[test]
    fn interim_fallback_still_applies_when_approvals_are_off() {
        let book = TierBook::new();
        let standing = StandingAnswers::new();
        // World-acting asks even at Full access, because
        // the interim rules waive nothing.
        match decide_call(
            &info(ToolClass::WorldActing),
            "needs_ask",
            &serde_json::json!({}),
            3,
            &off_settings(),
            &book,
            &standing,
            0,
        ) {
            PolicyOutcome::Ask {
                prompt,
                app_package,
                ..
            } => {
                assert!(prompt.what.contains("changes the phone"), "{}", prompt.what);
                assert!(!prompt.standing_offered);
                assert!(!prompt.may_auto_continue);
                assert_eq!(app_package, None);
            }
            _ => panic!("interim world-acting must ask"),
        }
        // A plain read runs.
        assert!(matches!(
            decide_call(
                &info(ToolClass::ReadOnly),
                "calc",
                &serde_json::json!({}),
                0,
                &off_settings(),
                &book,
                &standing,
                0,
            ),
            PolicyOutcome::Run {
                approval: "not_asked"
            }
        ));
    }

    // -- the Phase 7 path ---------------------------------

    #[test]
    fn class_mapping_is_one_to_one_with_identical_wire_words() {
        for (tool_class, action) in [
            (ToolClass::ReadOnly, ActionClass::ReadOnly),
            (ToolClass::NetworkRead, ActionClass::NetworkRead),
            (ToolClass::DraftIntent, ActionClass::DraftIntent),
            (ToolClass::PhoneRead, ActionClass::PhoneRead),
            (ToolClass::WorldActing, ActionClass::WorldActing),
            (ToolClass::Sensitive, ActionClass::Sensitive),
        ] {
            assert_eq!(action_class(tool_class), action);
            assert_eq!(tool_class.as_str(), action.as_str());
        }
    }

    #[test]
    fn app_extraction_reads_package_then_app() {
        let args = serde_json::json!({ "package": "com.example.one", "app": "com.example.two" });
        assert_eq!(
            app_package("anything", &args).as_deref(),
            Some("com.example.one")
        );
        let args = serde_json::json!({ "package": "", "app": "com.example.two" });
        assert_eq!(
            app_package("anything", &args).as_deref(),
            Some("com.example.two")
        );
        let args = serde_json::json!({ "package": 42, "body": "x" });
        assert_eq!(app_package("anything", &args), None);
    }

    #[test]
    fn app_extraction_open_app_target_must_be_package_shaped() {
        let args = serde_json::json!({ "target": "com.spotify.music" });
        assert_eq!(
            app_package("open_app", &args).as_deref(),
            Some("com.spotify.music")
        );
        // A URL target is not a package.
        let args = serde_json::json!({ "target": "https://example.com/page" });
        assert_eq!(app_package("open_app", &args), None);
        // A label with spaces is not a package.
        let args = serde_json::json!({ "target": "My Favorite App" });
        assert_eq!(app_package("open_app", &args), None);
        // The target rule belongs to open_app alone.
        let args = serde_json::json!({ "target": "com.spotify.music" });
        assert_eq!(app_package("other_tool", &args), None);
    }

    #[test]
    fn sensitive_maps_to_the_location_non_waivable() {
        let book = TierBook::new();
        let standing = StandingAnswers::new();
        // Even at Full access the location ask parks, as a
        // non-waivable ask with no standing offered.
        match decide_call(
            &info(ToolClass::Sensitive),
            "locate",
            &serde_json::json!({}),
            3,
            &on_settings(),
            &book,
            &standing,
            0,
        ) {
            PolicyOutcome::Ask { prompt, .. } => {
                assert_eq!(prompt.non_waivable, Some(NonWaivable::LocationAsk));
                assert!(!prompt.standing_offered);
                assert!(!prompt.may_auto_continue);
            }
            _ => panic!("sensitive must ask at every rung"),
        }
    }

    #[test]
    fn non_waivable_for_maps_tools_to_their_ask() {
        assert_eq!(
            non_waivable_for("screen_capture", ToolClass::Sensitive),
            Some(NonWaivable::ScreenshotAsk)
        );
        assert_eq!(
            non_waivable_for("get_location", ToolClass::Sensitive),
            Some(NonWaivable::LocationAsk)
        );
        assert_eq!(
            non_waivable_for("anything_else", ToolClass::Sensitive),
            Some(NonWaivable::LocationAsk)
        );
        for class in [
            ToolClass::ReadOnly,
            ToolClass::NetworkRead,
            ToolClass::DraftIntent,
            ToolClass::PhoneRead,
            ToolClass::WorldActing,
        ] {
            assert_eq!(non_waivable_for("screen_capture", class), None);
        }
    }

    #[test]
    fn screen_capture_asks_at_every_rung_with_the_screenshot_ask() {
        let book = TierBook::new();
        let standing = StandingAnswers::new();
        // Phase 8: a screenshot leaving the app is
        // non-waivable, so it parks at every rung, Full
        // access included, with no standing offered.
        for rung in 0..=3 {
            match decide_call(
                &info(ToolClass::Sensitive),
                "screen_capture",
                &serde_json::json!({ "scope": "screen" }),
                rung,
                &on_settings(),
                &book,
                &standing,
                0,
            ) {
                PolicyOutcome::Ask { prompt, .. } => {
                    assert_eq!(
                        prompt.non_waivable,
                        Some(NonWaivable::ScreenshotAsk),
                        "rung {rung}"
                    );
                    assert!(!prompt.standing_offered, "rung {rung}");
                    assert!(!prompt.may_auto_continue, "rung {rung}");
                }
                _ => panic!("screen_capture must ask at rung {rung}"),
            }
        }
    }

    #[test]
    fn pkg_install_asks_at_every_rung_with_the_package_install_ask() {
        let book = TierBook::new();
        let standing = StandingAnswers::new();
        // 0.36.143 (environment series part C): a package
        // install is non-waivable, so it parks at every
        // rung, Full access included, with the install
        // card's own title, no standing offered, and no
        // auto-continue. The marker rides the tool name
        // alone, whatever the call's arguments say.
        for rung in 0..=3 {
            match decide_call(
                &info(ToolClass::WorldActing),
                "pkg_install",
                &serde_json::json!({ "packages": ["jq"] }),
                rung,
                &on_settings(),
                &book,
                &standing,
                0,
            ) {
                PolicyOutcome::Ask { prompt, .. } => {
                    assert_eq!(
                        prompt.non_waivable,
                        Some(NonWaivable::PackageInstall),
                        "rung {rung}"
                    );
                    assert_eq!(prompt.title, "Install Linux package?", "rung {rung}");
                    assert!(!prompt.standing_offered, "rung {rung}");
                    assert!(!prompt.may_auto_continue, "rung {rung}");
                }
                _ => panic!("pkg_install must ask at rung {rung}"),
            }
        }
        assert_eq!(
            non_waivable_for_call(
                "pkg_install",
                ToolClass::WorldActing,
                &serde_json::json!({})
            ),
            Some(NonWaivable::PackageInstall)
        );
    }

    #[test]
    fn get_location_still_maps_to_the_location_ask() {
        let book = TierBook::new();
        let standing = StandingAnswers::new();
        match decide_call(
            &info(ToolClass::Sensitive),
            "get_location",
            &serde_json::json!({}),
            3,
            &on_settings(),
            &book,
            &standing,
            0,
        ) {
            PolicyOutcome::Ask { prompt, .. } => {
                assert_eq!(prompt.non_waivable, Some(NonWaivable::LocationAsk));
                assert!(!prompt.standing_offered);
            }
            _ => panic!("get_location must ask at every rung"),
        }
    }

    #[test]
    fn interim_sensitive_wording_is_tool_aware() {
        // screen_capture gets the screenshot sentence.
        let reason = interim_ask_reason_for_tool(
            &info(ToolClass::Sensitive),
            "screen_capture",
            3,
            &serde_json::json!({}),
        )
        .expect("sensitive asks");
        assert!(reason.contains("takes a screenshot"), "{reason}");
        assert!(reason.contains("every permission rung"), "{reason}");
        // Every other Sensitive tool, and the plain
        // wrapper, keep the location sentence verbatim.
        let reason = interim_ask_reason_for_tool(
            &info(ToolClass::Sensitive),
            "get_location",
            3,
            &serde_json::json!({}),
        )
        .expect("sensitive asks");
        assert!(reason.contains("location asks"), "{reason}");
        let reason = interim_ask_reason(&info(ToolClass::Sensitive), 3, &serde_json::json!({}))
            .expect("sensitive asks");
        assert!(reason.contains("location asks"), "{reason}");
    }

    #[test]
    fn interim_screen_capture_carries_the_screenshot_ask() {
        let book = TierBook::new();
        let standing = StandingAnswers::new();
        match decide_call(
            &info(ToolClass::Sensitive),
            "screen_capture",
            &serde_json::json!({ "scope": "screen" }),
            3,
            &off_settings(),
            &book,
            &standing,
            0,
        ) {
            PolicyOutcome::Ask { prompt, .. } => {
                assert_eq!(prompt.non_waivable, Some(NonWaivable::ScreenshotAsk));
                assert!(
                    prompt.what.contains("takes a screenshot"),
                    "{}",
                    prompt.what
                );
                assert!(!prompt.standing_offered);
            }
            _ => panic!("interim screen_capture must ask"),
        }
    }

    #[test]
    fn ladder_allows_world_acting_at_full_auto_and_asks_below_it() {
        let book = TierBook::new();
        let standing = StandingAnswers::new();
        assert!(matches!(
            decide_call(
                &info(ToolClass::WorldActing),
                "needs_ask",
                &serde_json::json!({}),
                2,
                &on_settings(),
                &book,
                &standing,
                0,
            ),
            PolicyOutcome::Run {
                approval: "not_asked"
            }
        ));
        assert!(matches!(
            decide_call(
                &info(ToolClass::WorldActing),
                "needs_ask",
                &serde_json::json!({}),
                1,
                &on_settings(),
                &book,
                &standing,
                0,
            ),
            PolicyOutcome::Ask { .. }
        ));
    }

    #[test]
    fn floor_denial_blocks_with_proof_refused() {
        let book = TierBook::new();
        let standing = StandingAnswers::new();
        match decide_call(
            &info(ToolClass::WorldActing),
            "open_app",
            &serde_json::json!({ "target": "com.venmo" }),
            3,
            &on_settings(),
            &book,
            &standing,
            0,
        ) {
            PolicyOutcome::Block {
                reason,
                proof,
                approval,
            } => {
                assert_eq!(proof, "refused");
                assert_eq!(approval, "blocked");
                assert!(reason.contains("blocked floor"), "{reason}");
            }
            _ => panic!("a floor app must be blocked"),
        }
    }

    // -- the Phase 10 playbook install fence -------------

    #[test]
    fn skill_manage_install_is_a_playbook_install_and_remove_is_not() {
        let args = serde_json::json!({ "action": "install" });
        assert_eq!(
            non_waivable_for_call("skill_manage", ToolClass::WorldActing, &args),
            Some(NonWaivable::PlaybookInstall)
        );
        let args = serde_json::json!({ "action": "remove" });
        assert_eq!(
            non_waivable_for_call("skill_manage", ToolClass::WorldActing, &args),
            None
        );
    }

    // -- the Phase 9 remember fence ----------------------

    #[test]
    fn remember_fence_marks_only_non_user_words_as_memory_confirm() {
        let args = serde_json::json!({ "text": "x", "derived_from": "user_words" });
        assert_eq!(
            non_waivable_for_call("remember", ToolClass::WorldActing, &args),
            None
        );
        for derived in [
            "tool_output",
            "web",
            "connector",
            "screen",
            "playbook",
            "subagent",
            "derived",
        ] {
            let args = serde_json::json!({ "text": "x", "derived_from": derived });
            assert_eq!(
                non_waivable_for_call("remember", ToolClass::WorldActing, &args),
                Some(NonWaivable::MemoryConfirm),
                "{derived}"
            );
        }
        // No derived_from at all is not user words.
        let args = serde_json::json!({ "text": "x" });
        assert_eq!(
            non_waivable_for_call("remember", ToolClass::WorldActing, &args),
            Some(NonWaivable::MemoryConfirm)
        );
        // Other tools keep the class fallback.
        let args = serde_json::json!({ "derived_from": "tool_output" });
        assert_eq!(
            non_waivable_for_call("set_alarm", ToolClass::WorldActing, &args),
            None
        );
        assert_eq!(
            non_waivable_for_call("get_location", ToolClass::Sensitive, &args),
            Some(NonWaivable::LocationAsk)
        );
    }

    #[test]
    fn memory_confirm_ask_is_never_covered_by_a_standing_answer_or_auto_continue() {
        // A standing allow for this exact remember call,
        // plus auto-continue on in settings: the
        // MemoryConfirm ask must still park at every rung,
        // with no standing offered and no auto-continue.
        // pa-approvals judges non-waivable asks before
        // standing answers, and this proves it at the
        // loop's policy level.
        let args = serde_json::json!({ "text": "the door code is 4 4 2 1", "derived_from": "tool_output" });
        let (hash, recipient) = pa_approvals::payload_fingerprint("remember", &args);
        let mut standing = StandingAnswers::new();
        standing.add(StandingAnswer {
            id: "s-mem".to_owned(),
            app_package: None,
            tool: "remember".to_owned(),
            payload_hash: hash,
            recipient,
            decision: Decision::Allow,
            created_at_unix: 0,
            expires_at_unix: None,
        });
        let mut settings = on_settings();
        settings.approval_auto_continue = true;
        let book = TierBook::new();
        for rung in 0..=3u32 {
            match decide_call(
                &info(ToolClass::WorldActing),
                "remember",
                &args,
                rung,
                &settings,
                &book,
                &standing,
                0,
            ) {
                PolicyOutcome::Ask { prompt, .. } => {
                    assert_eq!(
                        prompt.non_waivable,
                        Some(NonWaivable::MemoryConfirm),
                        "rung {rung}"
                    );
                    assert!(!prompt.standing_offered, "rung {rung}");
                    assert!(!prompt.may_auto_continue, "rung {rung}");
                    assert!(
                        prompt.what.contains("a tool result"),
                        "rung {rung}: {}",
                        prompt.what
                    );
                    assert!(
                        prompt.what.contains("not from your typing"),
                        "rung {rung}: {}",
                        prompt.what
                    );
                }
                _ => panic!("a derived remember must ask at rung {rung}"),
            }
        }
    }

    #[test]
    fn remember_ask_what_shows_the_text_and_its_origin() {
        let book = TierBook::new();
        let standing = StandingAnswers::new();
        // User words: rung 0 asks, and the line says the
        // user typed it in this chat.
        let args =
            serde_json::json!({ "text": "I take my coffee black", "derived_from": "user_words" });
        match decide_call(
            &info(ToolClass::WorldActing),
            "remember",
            &args,
            0,
            &on_settings(),
            &book,
            &standing,
            0,
        ) {
            PolicyOutcome::Ask { prompt, .. } => {
                assert_eq!(prompt.non_waivable, None);
                assert_eq!(
                    prompt.what,
                    "Save this memory: \"I take my coffee black\". You typed this in this chat."
                );
            }
            _ => panic!("remember at rung 0 must ask"),
        }
        // User words at Full access runs without asking:
        // the fence only stops derived material.
        assert!(matches!(
            decide_call(
                &info(ToolClass::WorldActing),
                "remember",
                &args,
                3,
                &on_settings(),
                &book,
                &standing,
                0,
            ),
            PolicyOutcome::Run { .. }
        ));
        // A web origin reads in plain words.
        let args = serde_json::json!({ "text": "some claim", "derived_from": "web" });
        match decide_call(
            &info(ToolClass::WorldActing),
            "remember",
            &args,
            3,
            &on_settings(),
            &book,
            &standing,
            0,
        ) {
            PolicyOutcome::Ask { prompt, .. } => {
                assert_eq!(
                    prompt.what,
                    "Save this memory: \"some claim\". This came from a web page, not from your typing, so it always needs your confirm."
                );
            }
            _ => panic!("a web derived remember must ask at Full access"),
        }
    }

    #[test]
    fn standing_answer_lets_a_matching_call_run() {
        let book = TierBook::new();
        let args = serde_json::json!({ "time": "07:00" });
        let (hash, recipient) = pa_approvals::payload_fingerprint("set_alarm", &args);
        let mut standing = StandingAnswers::new();
        standing.add(StandingAnswer {
            id: "s1".to_owned(),
            app_package: None,
            tool: "set_alarm".to_owned(),
            payload_hash: hash,
            recipient,
            decision: Decision::Allow,
            created_at_unix: 0,
            expires_at_unix: None,
        });
        assert!(matches!(
            decide_call(
                &info(ToolClass::WorldActing),
                "set_alarm",
                &args,
                0,
                &on_settings(),
                &book,
                &standing,
                0,
            ),
            PolicyOutcome::Run {
                approval: "standing_answer"
            }
        ));
    }
}
