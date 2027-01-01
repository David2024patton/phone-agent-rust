//! The policy engine: one pure function, `decide`, that
//! turns a tool call into Allow, Deny, or Ask.
//!
//! Transport-free and clock-free: the current time arrives
//! as `now_unix`, never read from the system, the same
//! no-clock pattern the chat tools use. The checks run in a
//! fixed order, strongest first:
//!
//! 1. The BLOCKED floor denies outright. Proof word "refused".
//! 2. A category-blocked app denies. Proof word "refused".
//! 3. A non-waivable ask asks at every rung and never takes
//!    a standing answer or an auto-continue.
//! 4. A matching unexpired standing answer decides.
//!    A standing deny carries the proof word "denied".
//! 5. An unknown app asks at every rung.
//! 6. The rung rules decide by action class.
//!
//! Every Ask carries its prompt text, built here so the
//! wording lives in one place and the shell renders it
//! verbatim.

use serde::Serialize;

use crate::class::ActionClass;
use crate::nonwaivable::NonWaivable;
use crate::record::Decision;
use crate::rung::Rung;
use crate::standing::StandingAnswers;
use crate::tierbook::TierBook;
use crate::tiers::{AppRef, Tier};

/// A plain snapshot of the approvals settings, built by the
/// caller from the settings store. This crate takes plain
/// parameters instead of depending on the config crate.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ApprovalsConfig {
    /// The rung in force.
    pub rung: Rung,
    /// Whether an unanswered ask may auto-continue when its
    /// class allows it. Off by default in settings.
    pub auto_continue: bool,
    /// How long an ask waits before its timeout behavior,
    /// in seconds.
    pub expiry_secs: u64,
}

/// Where a network read's target came from (the Phase 6
/// provenance input). A read built from context rather than
/// the user's own words is riskier: the fetch itself is the
/// leak, so it asks at rungs where a user-words read runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NetworkSource {
    /// The user asked for this in their own words.
    UserWords,
    /// The target came from context, not the user's words.
    Context,
}

/// One tool call asking for a verdict.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AskRequest {
    /// The tool name.
    pub tool: String,
    /// The tool family, in plain words, for the prompt.
    pub family: String,
    /// The action class of the call.
    pub class: ActionClass,
    /// The app the call touches, when it touches one.
    pub app: Option<AppRef>,
    /// Provenance for a network read, when known.
    pub network_source: Option<NetworkSource>,
    /// The non-waivable marker, when the caller knows this
    /// ask is on the non-waivable list. A Sensitive call with
    /// a location purpose arrives with LocationAsk.
    pub non_waivable: Option<NonWaivable>,
    /// The payload fingerprint hash, from
    /// `crate::fingerprint::payload_fingerprint`.
    pub payload_hash: String,
    /// The recipient half of the fingerprint, or empty.
    pub recipient: String,
}

/// The approval prompt, in plain words. The shell renders
/// these fields verbatim.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AskPrompt {
    /// The headline: what is being asked.
    pub title: String,
    /// What the action is, in plain words.
    pub what: String,
    /// Which app is involved, or that none is.
    pub app_label: String,
    /// What changes if the action runs.
    pub changes: String,
    /// The rung in force, so the prompt can name it.
    pub rung: Rung,
    /// How long the ask waits, in seconds.
    pub expires_secs: u64,
    /// Whether an unanswered ask may proceed on its own.
    /// True only when auto-continue is on in settings and
    /// the class allows it (see `auto_continue_class`).
    pub may_auto_continue: bool,
    /// Whether this ask offers "always allow" and "always
    /// deny" as standing answers. False for non-waivable asks.
    pub standing_offered: bool,
    /// The non-waivable member, when this ask is one.
    pub non_waivable: Option<NonWaivable>,
}

/// How an Allow was earned.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum AllowVia {
    /// The rung rules let it run.
    #[serde(rename = "rung")]
    Rung,
    /// A standing answer covered it.
    #[serde(rename = "standing_answer")]
    StandingAnswer,
    /// An unanswered ask proceeded under auto-continue.
    #[serde(rename = "auto_continue")]
    AutoContinue,
}

/// The verdict for one tool call.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub enum Verdict {
    /// The call may run.
    Allow {
        /// How the allow was earned.
        via: AllowVia,
    },
    /// The call may not run.
    Deny {
        /// Why not, in plain words.
        reason: String,
        /// The proof word for diagnostics: "refused" for
        /// floor and category denials, "denied" for a
        /// standing deny.
        proof: &'static str,
    },
    /// The user must answer first.
    Ask {
        /// The prompt to render.
        prompt: AskPrompt,
    },
}

/// Whether an unanswered ask of this class may proceed on
/// its own when auto-continue is on.
///
/// True only for ReadOnly and PhoneRead with no non-waivable
/// marker. The plan's timeout rule: an unanswered ask may
/// proceed only with an option the approvals module itself
/// classifies as read-only and non-sensitive or fully in-app
/// reversible, never on the model's say-so. DraftIntent
/// opens another app, NetworkRead leaves the device,
/// WorldActing changes the world, and Sensitive is
/// sensitive, so all four wait for a real answer, timer or
/// no timer.
pub fn auto_continue_class(class: ActionClass, non_waivable: Option<NonWaivable>) -> bool {
    if non_waivable.is_some() {
        return false;
    }
    match class {
        // Read-only inside the chat tools: nothing changes.
        ActionClass::ReadOnly => true,
        // Reads stored on the phone: nothing changes, and
        // nothing leaves the device.
        ActionClass::PhoneRead => true,
        // DraftIntent opens another app: not fully in-app.
        ActionClass::DraftIntent => false,
        // NetworkRead leaves the device: the fetch is a send.
        ActionClass::NetworkRead => false,
        // WorldActing changes the world.
        ActionClass::WorldActing => false,
        // Sensitive is sensitive, reads included.
        ActionClass::Sensitive => false,
    }
}

/// Decide one tool call. Pure: same inputs, same verdict.
pub fn decide(
    config: &ApprovalsConfig,
    book: &TierBook,
    standing: &StandingAnswers,
    request: &AskRequest,
    now_unix: i64,
) -> Verdict {
    let tier = request.app.as_ref().map(|app| book.tier_of(app));

    // 1. The BLOCKED floor denies outright, at every rung.
    if tier == Some(Tier::BlockedFloor) {
        let package = request
            .app
            .as_ref()
            .map(|app| app.package.as_str())
            .unwrap_or("");
        return Verdict::Deny {
            reason: format!(
                "{package} is on the blocked floor. Banking, authenticator, and crypto apps are always blocked, and no setting or permission rung can soften that."
            ),
            proof: "refused",
        };
    }

    // 2. A category-blocked app denies, as a guess David can
    // re-tier himself.
    if tier == Some(Tier::BlockedCategory) {
        let package = request
            .app
            .as_ref()
            .map(|app| app.package.as_str())
            .unwrap_or("");
        return Verdict::Deny {
            reason: format!(
                "{package} looks like a finance, authentication, or crypto app by its category. That is a guess, not the blocked floor: you can re-tier this app yourself in Settings with your device credential, and that decision is recorded."
            ),
            proof: "refused",
        };
    }

    // 3. A non-waivable ask asks at every rung, takes no
    // standing answer, and never auto-continues.
    if let Some(marker) = request.non_waivable {
        return Verdict::Ask {
            prompt: build_prompt(config, request, false, false, Some(marker)),
        };
    }

    // 4. Standing answers decide when one matches, scoped to
    // this app, payload, and recipient, and unexpired.
    let app_package = request.app.as_ref().map(|app| app.package.as_str());
    if let Some(decision) = standing.find(
        app_package,
        &request.tool,
        &request.payload_hash,
        &request.recipient,
        now_unix,
    ) {
        return match decision {
            Decision::Allow => Verdict::Allow {
                via: AllowVia::StandingAnswer,
            },
            Decision::Deny => Verdict::Deny {
                reason: format!(
                    "A standing answer you saved says to deny {} for this exact payload and recipient. Revoke that standing answer in Settings if you want to be asked again.",
                    request.tool
                ),
                proof: "denied",
            },
        };
    }

    // 5. An unknown app asks at every rung.
    if tier == Some(Tier::Unknown) {
        return Verdict::Ask {
            prompt: build_prompt(
                config,
                request,
                true,
                config.auto_continue && auto_continue_class(request.class, None),
                None,
            ),
        };
    }

    // 6. The rung rules decide by class.
    if rung_allows(config.rung, request.class, request.network_source) {
        return Verdict::Allow {
            via: AllowVia::Rung,
        };
    }
    Verdict::Ask {
        prompt: build_prompt(
            config,
            request,
            true,
            config.auto_continue && auto_continue_class(request.class, None),
            None,
        ),
    }
}

/// Whether the rung lets this class run without asking.
/// Standing answers, tiers, and the non-waivable list are
/// handled before this is consulted.
fn rung_allows(rung: Rung, class: ActionClass, source: Option<NetworkSource>) -> bool {
    match rung {
        // Confirm everything asks before each action, reads
        // included.
        Rung::ConfirmEverything => false,
        Rung::ConfirmRisky => match class {
            ActionClass::ReadOnly | ActionClass::PhoneRead | ActionClass::DraftIntent => true,
            // A network read from the user's own words runs;
            // one built from context asks, because the fetch
            // itself is the leak. No stated source reads as
            // the user's own words.
            ActionClass::NetworkRead => source != Some(NetworkSource::Context),
            ActionClass::WorldActing | ActionClass::Sensitive => false,
        },
        Rung::FullAuto => match class {
            // Sensitive asks even in Full auto.
            ActionClass::Sensitive => false,
            _ => true,
        },
        // Full access runs everything the earlier steps did
        // not stop.
        Rung::FullAccess => true,
    }
}

/// The package install ask's title, matching the
/// original's card ("Install Linux package?").
pub const PACKAGE_INSTALL_TITLE: &str = "Install Linux package?";

/// The package install ask's warning sentence, the
/// original's banner in plain words: the agent is about
/// to download and install packages on the device.
pub const PACKAGE_INSTALL_WARNING: &str =
    "Warning: the agent is about to download and install packages on your device. Confirm before proceeding.";

/// Build the prompt text for an ask, in plain words, from
/// the request fields. The wording lives here so every ask
/// reads the same way.
fn build_prompt(
    config: &ApprovalsConfig,
    request: &AskRequest,
    standing_offered: bool,
    may_auto_continue: bool,
    non_waivable: Option<NonWaivable>,
) -> AskPrompt {
    if non_waivable == Some(NonWaivable::PackageInstall) {
        // The package install card has its own shape, the
        // original's: the install title, the warning
        // sentence, and the marker's plain-words line. The
        // closure detail (package names, dependencies,
        // download size, where the files land) is appended
        // to `what` by the caller through the registry's
        // ask-detail hook, because only the tool family
        // knows the closure.
        let what = format!(
            "{} {}",
            PACKAGE_INSTALL_WARNING,
            NonWaivable::PackageInstall.label()
        );
        return AskPrompt {
            title: PACKAGE_INSTALL_TITLE.to_owned(),
            what,
            app_label: "No app is involved.".to_owned(),
            changes: request.class.changes_words().to_owned(),
            rung: config.rung,
            expires_secs: config.expiry_secs,
            may_auto_continue,
            standing_offered,
            non_waivable,
        };
    }
    let mut what = format!(
        "The agent wants to run {} ({}). {}",
        request.tool,
        request.family,
        request.class.plain_words()
    );
    if request.class == ActionClass::NetworkRead
        && request.network_source == Some(NetworkSource::Context)
    {
        what.push_str(" The target came from context, not from your own words.");
    }
    if !request.recipient.is_empty() {
        what.push_str(&format!(" It goes to {}.", request.recipient));
    }
    if let Some(marker) = non_waivable {
        what.push_str(&format!(" {}", marker.label()));
    }
    let app_label = match &request.app {
        Some(app) => format!("App: {}", app.package),
        None => "No app is involved.".to_owned(),
    };
    AskPrompt {
        title: format!("Run {}?", request.tool),
        what,
        app_label,
        changes: request.class.changes_words().to_owned(),
        rung: config.rung,
        expires_secs: config.expiry_secs,
        may_auto_continue,
        standing_offered,
        non_waivable,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::record::Decision;
    use crate::standing::StandingAnswer;

    const NOW: i64 = 1_700_000_000;

    fn config(rung: Rung) -> ApprovalsConfig {
        ApprovalsConfig {
            rung,
            auto_continue: false,
            expiry_secs: 120,
        }
    }

    fn request(class: ActionClass) -> AskRequest {
        AskRequest {
            tool: "some_tool".to_owned(),
            family: "test tools".to_owned(),
            class,
            app: None,
            network_source: None,
            non_waivable: None,
            payload_hash: "hash1".to_owned(),
            recipient: String::new(),
        }
    }

    fn is_allow(verdict: &Verdict) -> bool {
        matches!(verdict, Verdict::Allow { .. })
    }

    fn is_ask(verdict: &Verdict) -> bool {
        matches!(verdict, Verdict::Ask { .. })
    }

    fn ask_prompt(verdict: Verdict) -> AskPrompt {
        match verdict {
            Verdict::Ask { prompt } => prompt,
            other => panic!("expected an ask, got {other:?}"),
        }
    }

    #[test]
    fn rung_by_class_matrix() {
        // (class, source, rung 0, rung 1, rung 2, rung 3) as
        // allow-or-ask, with no app and no standing answers.
        let cases: [(ActionClass, Option<NetworkSource>, [bool; 4]); 7] = [
            (ActionClass::ReadOnly, None, [false, true, true, true]),
            (ActionClass::PhoneRead, None, [false, true, true, true]),
            (ActionClass::DraftIntent, None, [false, true, true, true]),
            (
                ActionClass::NetworkRead,
                Some(NetworkSource::UserWords),
                [false, true, true, true],
            ),
            (
                ActionClass::NetworkRead,
                Some(NetworkSource::Context),
                [false, false, true, true],
            ),
            (ActionClass::WorldActing, None, [false, false, true, true]),
            (ActionClass::Sensitive, None, [false, false, false, true]),
        ];
        let book = TierBook::new();
        let standing = StandingAnswers::new();
        for (class, source, expected) in cases {
            for (index, rung) in [
                Rung::ConfirmEverything,
                Rung::ConfirmRisky,
                Rung::FullAuto,
                Rung::FullAccess,
            ]
            .iter()
            .enumerate()
            {
                let mut req = request(class);
                req.network_source = source;
                let verdict = decide(&config(*rung), &book, &standing, &req, NOW);
                assert_eq!(
                    is_allow(&verdict),
                    expected[index],
                    "{class:?} source {source:?} at {rung:?}: {verdict:?}"
                );
                if !expected[index] {
                    assert!(is_ask(&verdict), "{class:?} at {rung:?}");
                }
            }
        }
    }

    #[test]
    fn floor_refuses_at_every_rung_including_full_access() {
        let book = TierBook::new();
        let standing = StandingAnswers::new();
        for rung in [
            Rung::ConfirmEverything,
            Rung::ConfirmRisky,
            Rung::FullAuto,
            Rung::FullAccess,
        ] {
            let mut req = request(ActionClass::ReadOnly);
            req.app = Some(AppRef::new("com.chase.sig.android"));
            match decide(&config(rung), &book, &standing, &req, NOW) {
                Verdict::Deny { reason, proof } => {
                    assert_eq!(proof, "refused");
                    assert!(reason.contains("blocked floor"), "{reason}");
                    assert!(reason.contains("no setting"), "{reason}");
                }
                other => panic!("floor app at {rung:?}: {other:?}"),
            }
        }
    }

    #[test]
    fn floor_beats_a_standing_allow() {
        let book = TierBook::new();
        let mut standing = StandingAnswers::new();
        standing.add(StandingAnswer {
            id: "s".to_owned(),
            app_package: Some("com.venmo".to_owned()),
            tool: "some_tool".to_owned(),
            payload_hash: "hash1".to_owned(),
            recipient: String::new(),
            decision: Decision::Allow,
            created_at_unix: NOW - 10,
            expires_at_unix: None,
        });
        let mut req = request(ActionClass::ReadOnly);
        req.app = Some(AppRef::new("com.venmo"));
        let verdict = decide(&config(Rung::FullAccess), &book, &standing, &req, NOW);
        assert!(matches!(
            verdict,
            Verdict::Deny {
                proof: "refused",
                ..
            }
        ));
    }

    #[test]
    fn category_denies_with_the_guess_wording() {
        let book = TierBook::new();
        let standing = StandingAnswers::new();
        let mut req = request(ActionClass::ReadOnly);
        req.app = Some(AppRef::new("com.example.bankapp"));
        match decide(&config(Rung::FullAccess), &book, &standing, &req, NOW) {
            Verdict::Deny { reason, proof } => {
                assert_eq!(proof, "refused");
                assert!(reason.contains("guess"), "{reason}");
                assert!(reason.contains("re-tier"), "{reason}");
                assert!(reason.contains("device credential"), "{reason}");
            }
            other => panic!("category app: {other:?}"),
        }
    }

    #[test]
    fn unknown_app_asks_at_every_rung() {
        let book = TierBook::new();
        let standing = StandingAnswers::new();
        for rung in [
            Rung::ConfirmEverything,
            Rung::ConfirmRisky,
            Rung::FullAuto,
            Rung::FullAccess,
        ] {
            let mut req = request(ActionClass::ReadOnly);
            req.app = Some(AppRef::new("com.example.mystery"));
            let prompt = ask_prompt(decide(&config(rung), &book, &standing, &req, NOW));
            assert!(prompt.standing_offered, "rung {rung:?}");
            assert_eq!(prompt.rung, rung);
        }
    }

    #[test]
    fn known_app_follows_the_rung_rules() {
        let book = TierBook::new();
        let standing = StandingAnswers::new();
        let mut req = request(ActionClass::WorldActing);
        req.app = Some(AppRef::new("com.spotify.music"));
        assert!(is_ask(&decide(
            &config(Rung::ConfirmRisky),
            &book,
            &standing,
            &req,
            NOW
        )));
        assert!(is_allow(&decide(
            &config(Rung::FullAuto),
            &book,
            &standing,
            &req,
            NOW
        )));
    }

    fn standing_answer(decision: Decision, expires: Option<i64>) -> StandingAnswer {
        StandingAnswer {
            id: "s".to_owned(),
            app_package: None,
            tool: "some_tool".to_owned(),
            payload_hash: "hash1".to_owned(),
            recipient: "mom@example.com".to_owned(),
            decision,
            created_at_unix: NOW - 10,
            expires_at_unix: expires,
        }
    }

    #[test]
    fn standing_allow_and_deny_are_honored() {
        let book = TierBook::new();
        let mut req = request(ActionClass::WorldActing);
        req.recipient = "mom@example.com".to_owned();

        let mut standing = StandingAnswers::new();
        standing.add(standing_answer(Decision::Allow, None));
        let verdict = decide(
            &config(Rung::ConfirmEverything),
            &book,
            &standing,
            &req,
            NOW,
        );
        assert_eq!(
            verdict,
            Verdict::Allow {
                via: AllowVia::StandingAnswer
            }
        );

        let mut standing = StandingAnswers::new();
        standing.add(standing_answer(Decision::Deny, None));
        match decide(&config(Rung::FullAccess), &book, &standing, &req, NOW) {
            Verdict::Deny { reason, proof } => {
                assert_eq!(proof, "denied");
                assert!(reason.contains("standing answer"), "{reason}");
            }
            other => panic!("standing deny: {other:?}"),
        }
    }

    #[test]
    fn expired_standing_answer_is_ignored() {
        let book = TierBook::new();
        let mut standing = StandingAnswers::new();
        standing.add(standing_answer(Decision::Allow, Some(NOW - 1)));
        let mut req = request(ActionClass::WorldActing);
        req.recipient = "mom@example.com".to_owned();
        // Full auto would allow WorldActing by rung; use
        // Confirm everything so only the standing answer
        // could allow it, and it is expired.
        let verdict = decide(
            &config(Rung::ConfirmEverything),
            &book,
            &standing,
            &req,
            NOW,
        );
        assert!(is_ask(&verdict), "{verdict:?}");
    }

    #[test]
    fn changed_recipient_does_not_match_a_standing_answer() {
        let book = TierBook::new();
        let mut standing = StandingAnswers::new();
        standing.add(standing_answer(Decision::Allow, None));
        let mut req = request(ActionClass::WorldActing);
        req.recipient = "someone-else@example.com".to_owned();
        let verdict = decide(
            &config(Rung::ConfirmEverything),
            &book,
            &standing,
            &req,
            NOW,
        );
        assert!(is_ask(&verdict), "{verdict:?}");
    }

    #[test]
    fn non_waivable_asks_at_full_access_without_standing_or_auto_continue() {
        let book = TierBook::new();
        let mut standing = StandingAnswers::new();
        standing.add(standing_answer(Decision::Allow, None));
        let mut cfg = config(Rung::FullAccess);
        cfg.auto_continue = true;
        let mut req = request(ActionClass::Sensitive);
        req.recipient = "mom@example.com".to_owned();
        req.non_waivable = Some(NonWaivable::LocationAsk);
        let prompt = ask_prompt(decide(&cfg, &book, &standing, &req, NOW));
        assert!(!prompt.standing_offered);
        assert!(!prompt.may_auto_continue);
        assert_eq!(prompt.non_waivable, Some(NonWaivable::LocationAsk));
        assert!(prompt.what.contains("location ask"), "{}", prompt.what);
    }

    #[test]
    fn package_install_asks_at_full_access_with_its_own_card() {
        let book = TierBook::new();
        // A standing allow for the exact payload must not
        // soften the ask: the floor is a law, not a setting.
        let mut standing = StandingAnswers::new();
        standing.add(standing_answer(Decision::Allow, None));
        let mut cfg = config(Rung::FullAccess);
        cfg.auto_continue = true;
        let mut req = request(ActionClass::WorldActing);
        req.tool = "pkg_install".to_owned();
        req.recipient = "mom@example.com".to_owned();
        req.non_waivable = Some(NonWaivable::PackageInstall);
        let prompt = ask_prompt(decide(&cfg, &book, &standing, &req, NOW));
        assert_eq!(prompt.title, PACKAGE_INSTALL_TITLE);
        assert!(
            prompt.what.starts_with(PACKAGE_INSTALL_WARNING),
            "{}",
            prompt.what
        );
        assert!(prompt.what.contains("package install"), "{}", prompt.what);
        assert!(!prompt.standing_offered);
        assert!(!prompt.may_auto_continue);
        assert_eq!(prompt.non_waivable, Some(NonWaivable::PackageInstall));
        // And at the strictest rung too: the ask fires at
        // every rung, by construction of step 3.
        let prompt = ask_prompt(decide(
            &config(Rung::ConfirmEverything),
            &book,
            &StandingAnswers::new(),
            &req,
            NOW,
        ));
        assert_eq!(prompt.title, PACKAGE_INSTALL_TITLE);
    }

    #[test]
    fn auto_continue_class_table() {
        for class in [
            ActionClass::ReadOnly,
            ActionClass::NetworkRead,
            ActionClass::DraftIntent,
            ActionClass::PhoneRead,
            ActionClass::WorldActing,
            ActionClass::Sensitive,
        ] {
            let expected = matches!(class, ActionClass::ReadOnly | ActionClass::PhoneRead);
            assert_eq!(auto_continue_class(class, None), expected, "{class:?}");
            assert!(
                !auto_continue_class(class, Some(NonWaivable::MemoryConfirm)),
                "{class:?} with a non-waivable marker must never auto-continue"
            );
        }
    }

    #[test]
    fn ask_prompt_carries_the_config_and_plain_words() {
        let book = TierBook::new();
        let standing = StandingAnswers::new();
        let mut cfg = config(Rung::ConfirmEverything);
        cfg.auto_continue = true;
        cfg.expiry_secs = 45;
        let req = request(ActionClass::ReadOnly);
        let prompt = ask_prompt(decide(&cfg, &book, &standing, &req, NOW));
        assert_eq!(prompt.expires_secs, 45);
        assert_eq!(prompt.rung, Rung::ConfirmEverything);
        // ReadOnly may auto-continue, and the switch is on.
        assert!(prompt.may_auto_continue);
        assert!(prompt.title.contains("some_tool"), "{}", prompt.title);
        assert_eq!(prompt.app_label, "No app is involved.");

        let req = request(ActionClass::WorldActing);
        let prompt = ask_prompt(decide(&cfg, &book, &standing, &req, NOW));
        assert!(!prompt.may_auto_continue);
    }
}
