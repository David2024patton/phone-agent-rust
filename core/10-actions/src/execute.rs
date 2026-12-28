//! The shared flow every executor runs: the
//! switches, the watchdog, the emergency stop, the
//! guards, the foreground judge, and the verified
//! finish. One executor per gesture lives in its
//! own file; everything they have in common lives
//! here, so the fence shape cannot drift between
//! gestures.

use pa_approvals::TierBook;
use pa_perception::{mask, parse_snapshot, HostApp, Mask, Snapshot};

use crate::analysis::describe;
use crate::config::ActionsConfig;
use crate::contract::spec_for;
use crate::guard::{evaluate, GuardVerdict, Watchdog};
use crate::host::ActionHost;
use crate::tools::Outcome;
use crate::verify::compare;

/// The switched-off outcome for one tool, or None
/// when the tool may run. Mirrors the perception
/// wording: the master switch names the family, a
/// toggle names the tool by its plain title.
pub fn off_outcome(config: &ActionsConfig, name: &str) -> Option<Outcome> {
    if !config.enabled {
        return Some(Outcome::refused(
            "Hands are turned off, so this call was not run.",
        ));
    }
    if !config.enabled(name) {
        let title = spec_for(name).map(|spec| spec.title).unwrap_or(name);
        return Some(Outcome::refused(format!(
            "The {title} tool is turned off, so this call was not run."
        )));
    }
    None
}

/// Judge the foreground app through the tier book.
/// A host failure becomes an error outcome; a
/// masked verdict becomes a refused outcome, and
/// the caller acts on neither.
pub fn judge_foreground(host: &dyn ActionHost, book: &TierBook) -> Result<HostApp, Outcome> {
    let app = match host.current_app() {
        Ok(app) => app,
        Err(text) => return Err(Outcome::error(text)),
    };
    if let Mask::Masked(tier) = mask::verdict(book, &app.package) {
        return Err(Outcome::refused(format!(
            "A blocked app is in front: {}. The hands never act on a blocked app, so this call was not run.",
            mask::masked_words(tier)
        )));
    }
    Ok(app)
}

/// The preflight every executor runs first, in
/// order: the switches, a latched watchdog halt,
/// the emergency stop, and the battery and heat
/// guards. Some(outcome) means the call does not
/// run. A guard pause and the emergency stop trip
/// the watchdog, so the halt holds for the rest of
/// the run.
pub fn preflight(
    host: &dyn ActionHost,
    config: &ActionsConfig,
    watchdog: &mut Watchdog,
    hands_stopped: bool,
    name: &str,
) -> Option<Outcome> {
    if let Some(outcome) = off_outcome(config, name) {
        return Some(outcome);
    }
    if let Some(reason) = watchdog.halted() {
        return Some(Outcome::refused(reason.to_string()));
    }
    if hands_stopped {
        watchdog.trip("The hands were stopped by the emergency stop.".to_string());
        return Some(Outcome::refused(
            "The hands were stopped by the emergency stop, so this call was not run.",
        ));
    }
    // The guards are best-effort reads: a device
    // state the host cannot give skips them silently
    // rather than blocking the hands on a guess.
    if let Ok(device) = host.device() {
        if let GuardVerdict::Pause(sentence) = evaluate(&device, config) {
            watchdog.trip(sentence.clone());
            return Some(Outcome::refused(sentence));
        }
    }
    None
}

/// Take a snapshot and parse it. Host and parse
/// failures become error outcomes.
pub fn snapshot_or(host: &dyn ActionHost) -> Result<Snapshot, Outcome> {
    let raw = match host.snapshot() {
        Ok(raw) => raw,
        Err(text) => return Err(Outcome::error(text)),
    };
    parse_snapshot(&raw).map_err(Outcome::error)
}

/// The verified finish shared by the gesture
/// executors: take the after snapshot, compare it
/// with the before snapshot, note the result on
/// the watchdog, and describe what the screen did.
/// A halt the failure latched is appended to the
/// outcome, so the model knows the hands stopped.
pub fn verified_outcome(
    host: &dyn ActionHost,
    book: &TierBook,
    config: &ActionsConfig,
    watchdog: &mut Watchdog,
    before: &Snapshot,
    action_words: &str,
) -> Outcome {
    let after = match snapshot_or(host) {
        Ok(after) => after,
        Err(outcome) => return outcome,
    };
    let report = compare(before, &after, book);
    let text = describe(action_words, book, None, &report, &after);
    if report.changed {
        watchdog.note_success();
        Outcome::ok(text)
    } else {
        match watchdog.note_failure(config.watchdog_max_failed_verifications) {
            Some(halt) => Outcome::ok(format!("{text} {halt}")),
            None => Outcome::ok(text),
        }
    }
}

/// The named string argument `key`, trimmed, or
/// None when it is missing, not a string, or empty.
pub fn arg_words<'a>(args: &'a serde_json::Value, key: &str) -> Option<&'a str> {
    args.get(key)
        .and_then(serde_json::Value::as_str)
        .map(str::trim)
        .filter(|words| !words.is_empty())
}
