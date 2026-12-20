//! Live proof: the shipped router logic, driven against
//! the real keyless doors from this machine.
//!
//! Every test here is `#[ignore]`d: the normal suite stays
//! green offline, and these run only when a person asks for
//! them by name:
//!
//! ```text
//! cargo test -p pa-provider-router --test live_proof -- --ignored --nocapture
//! ```
//!
//! The harness plays the shell's part. For each decision
//! that names a candidate it POSTs to that door (Kilo or
//! Pollinations, both keyless), streams the reply through
//! pa-cloud-brain's `StreamSession`, classifies HTTP
//! failures with pa-cloud-brain's `classify`, and feeds the
//! outcome back into `RouterSession::report`, following
//! decisions until a terminal one. A `local` decision is
//! terminal here: the harness records "would go local" and
//! does not run an on-device model. Every decision JSON and
//! every trail line is printed, so `--nocapture` shows the
//! whole run.

use std::io::Read;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use pa_cloud_brain::{build_body_from_json, classify, StreamSession};
use pa_config::Settings;
use pa_provider_router::{BackoffMap, RouterSession};

/// The one prompt both scenarios send, verbatim.
const MESSAGES_JSON: &str = r#"[{"role":"user","content":"Say the word hello and nothing else."}]"#;

/// Output cap for one attempt, per the lane brief.
const MAX_TOKENS: u32 = 64;

/// Hard bound on decisions followed in one turn, so a door
/// that misbehaves cannot loop this harness forever.
const MAX_DECISIONS: usize = 16;

/// The door a decision's provider id POSTs to. Provider ids
/// are the shipped preset ids.
fn door_url(provider_id: &str) -> Option<&'static str> {
    match provider_id {
        "kilo" => Some("https://api.kilo.ai/api/gateway/chat/completions"),
        "pollinations" => Some("https://text.pollinations.ai/openai/chat/completions"),
        _ => None,
    }
}

/// Epoch milliseconds, the clock the router's `begin` and
/// `report` calls expect.
fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

/// What one live attempt came back with, before it is
/// rendered as outcome JSON for the router.
struct Attempt {
    ok: bool,
    code: String,
    message: String,
    got_first_token: bool,
    first_token_ms: u64,
}

impl Attempt {
    fn outcome_json(&self) -> String {
        serde_json::json!({
            "ok": self.ok,
            "code": self.code,
            "message": self.message,
            "gotFirstToken": self.got_first_token,
            "firstTokenMs": self.first_token_ms,
        })
        .to_string()
    }
}

/// One live attempt against one door: build the body with
/// the shipped request builder, POST it keyless, stream a
/// success through the shipped stream session, classify an
/// HTTP failure with the shipped classifier.
fn attempt(provider_id: &str, model_id: &str) -> Attempt {
    let Some(url) = door_url(provider_id) else {
        return Attempt {
            ok: false,
            code: "no_provider".to_owned(),
            message: format!("no door URL is mapped for provider id {provider_id}"),
            got_first_token: false,
            first_token_ms: 0,
        };
    };
    let Some(body) = build_body_from_json(MESSAGES_JSON, model_id, MAX_TOKENS) else {
        return Attempt {
            ok: false,
            code: "request_failed".to_owned(),
            message: "the shipped body builder refused the messages JSON".to_owned(),
            got_first_token: false,
            first_token_ms: 0,
        };
    };
    println!("attempt: POST {url} model={model_id}");
    println!("attempt body: {body}");

    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(20))
        .timeout(Duration::from_secs(180))
        .build();
    let started = Instant::now();
    let response = agent
        .post(url)
        .set("Content-Type", "application/json")
        .set("Accept", "text/event-stream")
        .send_string(&body);
    match response {
        Ok(resp) => {
            let status = resp.status();
            println!("attempt: HTTP {status}, streaming the reply");
            let mut reader = resp.into_reader();
            let mut session = StreamSession::new();
            let mut buf = [0u8; 8192];
            let mut pieces = 0usize;
            let mut visible = String::new();
            let mut first_token_ms = 0u64;
            let mut read_error: Option<String> = None;
            loop {
                match reader.read(&mut buf) {
                    Ok(0) => break,
                    Ok(n) => {
                        let text = session.feed(&buf[..n]);
                        if !text.is_empty() {
                            if pieces == 0 {
                                first_token_ms = started.elapsed().as_millis() as u64;
                            }
                            pieces += 1;
                            visible.push_str(&text);
                        }
                    }
                    Err(e) => {
                        read_error = Some(e.to_string());
                        break;
                    }
                }
            }
            let tail = session.finish();
            if !tail.is_empty() {
                if pieces == 0 {
                    first_token_ms = started.elapsed().as_millis() as u64;
                }
                pieces += 1;
                visible.push_str(&tail);
            }
            println!(
                "attempt: {pieces} visible piece(s), first visible at {first_token_ms} ms, usage {:?}, finish_reason {:?}",
                session.usage(),
                session.finish_reason()
            );
            println!("attempt visible text: {visible:?}");
            match read_error {
                Some(e) => Attempt {
                    ok: false,
                    code: "request_failed".to_owned(),
                    message: format!("the reply stream broke: {e}"),
                    got_first_token: pieces > 0,
                    first_token_ms,
                },
                None if pieces > 0 => Attempt {
                    ok: true,
                    code: String::new(),
                    message: String::new(),
                    got_first_token: true,
                    first_token_ms,
                },
                None => Attempt {
                    ok: false,
                    code: "request_failed".to_owned(),
                    message: "the door answered with no visible reply text".to_owned(),
                    got_first_token: false,
                    first_token_ms: 0,
                },
            }
        }
        Err(ureq::Error::Status(status, resp)) => {
            let body = resp.into_string().unwrap_or_default();
            let classified = classify(status, &body);
            println!(
                "attempt: HTTP {status}, classifier class={} code={} message={:?}",
                classified.class.as_str(),
                classified.code,
                classified.message
            );
            println!("attempt error body: {body}");
            Attempt {
                ok: false,
                code: classified.code.to_owned(),
                message: classified.message.clone(),
                got_first_token: false,
                first_token_ms: 0,
            }
        }
        Err(ureq::Error::Transport(t)) => {
            println!("attempt: transport error: {t}");
            Attempt {
                ok: false,
                code: "unreachable".to_owned(),
                message: format!("the door could not be reached: {t}"),
                got_first_token: false,
                first_token_ms: 0,
            }
        }
    }
}

/// The end of one driven turn: the terminal decision JSON,
/// plus every trail line the router wrote along the way.
struct DrivenTurn {
    final_decision: serde_json::Value,
    trail: Vec<String>,
}

/// Drive one turn from `begin` to a terminal decision,
/// printing every decision JSON and trail line as it lands.
fn drive_turn(candidates_json: &str) -> DrivenTurn {
    let settings = Settings::default();
    let (mut session, first) = RouterSession::begin(
        candidates_json,
        50,
        0,
        "",
        BackoffMap::new(),
        now_ms(),
        &settings,
    );
    let mut trail: Vec<String> = Vec::new();
    let mut decision_json = first;
    for _ in 0..MAX_DECISIONS {
        println!("decision: {decision_json}");
        let decision: serde_json::Value =
            serde_json::from_str(&decision_json).expect("decision JSON parses");
        if let Some(lines) = decision["trail"].as_array() {
            for line in lines {
                let line = line.as_str().unwrap_or_default().to_owned();
                println!("trail: {line}");
                trail.push(line);
            }
        }
        let action = decision["action"].as_str().unwrap_or_default().to_owned();
        match action.as_str() {
            "attempt" | "retry" => {
                if action == "retry" {
                    let delay = decision["delayMs"].as_u64().unwrap_or(0);
                    println!("retry: waiting {delay} ms before the same door");
                    std::thread::sleep(Duration::from_millis(delay));
                }
                let provider_id = decision["providerId"].as_str().unwrap_or_default();
                let model_id = decision["modelId"].as_str().unwrap_or_default();
                let outcome = attempt(provider_id, model_id);
                let outcome_json = outcome.outcome_json();
                println!("outcome: {outcome_json}");
                decision_json = session.report(&outcome_json, now_ms());
            }
            "local" => {
                println!("terminal: local (would go local; the harness runs no on-device model)");
                return DrivenTurn {
                    final_decision: decision,
                    trail,
                };
            }
            "done" | "surface" | "fail" => {
                println!("terminal: {action}");
                return DrivenTurn {
                    final_decision: decision,
                    trail,
                };
            }
            other => {
                println!("terminal: unknown action {other:?}; stopping the drive");
                return DrivenTurn {
                    final_decision: decision,
                    trail,
                };
            }
        }
    }
    panic!("the turn did not reach a terminal decision in {MAX_DECISIONS} decisions");
}

/// Scenario 1 candidates: Pollinations first, Kilo second.
fn pollinations_first_candidates() -> String {
    serde_json::json!([
        {
            "key": "live-pollinations",
            "providerId": "pollinations",
            "presetId": "pollinations",
            "providerName": "Pollinations (free)",
            "modelId": "openai-fast",
            "windowTokens": 0,
        },
        {
            "key": "live-kilo",
            "providerId": "kilo",
            "presetId": "kilo",
            "providerName": "Kilo (free)",
            "modelId": "kilo-auto/free",
            "windowTokens": 256000,
        },
    ])
    .to_string()
}

/// Scenario 2 candidates: Kilo first, Pollinations second.
fn kilo_first_candidates() -> String {
    serde_json::json!([
        {
            "key": "live-kilo",
            "providerId": "kilo",
            "presetId": "kilo",
            "providerName": "Kilo (free)",
            "modelId": "kilo-auto/free",
            "windowTokens": 256000,
        },
        {
            "key": "live-pollinations",
            "providerId": "pollinations",
            "presetId": "pollinations",
            "providerName": "Pollinations (free)",
            "modelId": "openai-fast",
            "windowTokens": 0,
        },
    ])
    .to_string()
}

/// Live fact, re-verified in Phase 1: Pollinations' completion
/// alias is currently refused upstream with a 400, which the
/// shipped classifier reads as a switchable failure, and Kilo
/// answers keyless. So the router must switch off Pollinations
/// and Kilo must serve the turn. If Pollinations unexpectedly
/// answers, the served-by-Kilo assert fails on purpose: the
/// refusal is upstream's, not ours, and the printed run says
/// exactly what happened instead.
#[test]
#[ignore = "live: hits the real keyless doors; run with --ignored"]
fn pollinations_first_rides_past_refusal() {
    let turn = drive_turn(&pollinations_first_candidates());
    let joined = turn.trail.join("\n");
    println!("full trail:\n{joined}");
    assert_eq!(
        turn.final_decision["action"], "done",
        "the turn must end served, final decision: {}",
        turn.final_decision
    );
    assert_eq!(
        turn.final_decision["modelId"], "kilo-auto/free",
        "Kilo must serve after the switch, final decision: {}",
        turn.final_decision
    );
    assert_eq!(
        turn.final_decision["providerId"], "kilo",
        "the serving provider must be Kilo, final decision: {}",
        turn.final_decision
    );
    assert!(
        joined.contains("Pollinations (free)"),
        "the trail must name the door that was left:\n{joined}"
    );
    assert!(
        turn.trail
            .iter()
            .any(|l| l.contains("switching to kilo-auto/free on Kilo (free)")),
        "the trail must contain a switch line naming the door switched to:\n{joined}"
    );
}

/// Kilo first on the shelf and answering keyless: the turn
/// is served by the first door, with no switch anywhere in
/// the trail.
#[test]
#[ignore = "live: hits the real keyless doors; run with --ignored"]
fn kilo_first_serves_without_switch() {
    let turn = drive_turn(&kilo_first_candidates());
    let joined = turn.trail.join("\n");
    println!("full trail:\n{joined}");
    assert_eq!(
        turn.final_decision["action"], "done",
        "the turn must end served, final decision: {}",
        turn.final_decision
    );
    assert_eq!(
        turn.final_decision["modelId"], "kilo-auto/free",
        "Kilo must serve, final decision: {}",
        turn.final_decision
    );
    assert_eq!(
        turn.final_decision["providerId"], "kilo",
        "the serving provider must be Kilo, final decision: {}",
        turn.final_decision
    );
    assert!(
        !joined.contains("switching"),
        "no switch may appear in the trail:\n{joined}"
    );
}
