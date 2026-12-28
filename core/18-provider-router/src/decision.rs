//! One router decision, rendered as the JSON the shell
//! switches on.

use serde::Serialize;

/// What the shell should do next.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    /// Try the named candidate now.
    Attempt,
    /// Try the same candidate again after `delay_ms`.
    Retry,
    /// Run the on-device model for this turn.
    Local,
    /// Show the message to the user; the turn cannot be
    /// served by any door or by the local model.
    Surface,
    /// The turn failed in a way the user should see (a
    /// refusal, or a reply that stopped mid-stream).
    Fail,
    /// The turn was served; nothing more to do.
    Done,
}

impl Action {
    /// The wire word in the decision JSON.
    pub fn as_str(&self) -> &'static str {
        match self {
            Action::Attempt => "attempt",
            Action::Retry => "retry",
            Action::Local => "local",
            Action::Surface => "surface",
            Action::Fail => "fail",
            Action::Done => "done",
        }
    }
}

/// One decision, before rendering.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Decision {
    /// What the shell should do next.
    pub action: Action,
    /// Provider of the candidate involved, or "".
    pub provider_id: String,
    /// Model of the candidate involved, or "".
    pub model_id: String,
    /// Delay before a retry, in milliseconds; 0 otherwise.
    pub delay_ms: u64,
    /// Local rung only: the conversation is bigger than
    /// the on-device model's window.
    pub oversize: bool,
    /// Plain-words message for fail and surface decisions.
    pub message: String,
    /// Human-readable decision lines since the last call,
    /// each already carrying its "router: " prefix.
    pub trail: Vec<String>,
    /// Telemetry event names only.
    pub pulses: Vec<String>,
}

impl Decision {
    /// A decision with the per-call trail and pulses filled
    /// in by the session; the rest starts empty.
    pub fn new(action: Action, trail: Vec<String>, pulses: Vec<String>) -> Self {
        Self {
            action,
            provider_id: String::new(),
            model_id: String::new(),
            delay_ms: 0,
            oversize: false,
            message: String::new(),
            trail,
            pulses,
        }
    }

    /// Point the decision at one candidate.
    pub fn at(mut self, provider_id: &str, model_id: &str) -> Self {
        self.provider_id = provider_id.to_owned();
        self.model_id = model_id.to_owned();
        self
    }

    /// Render the wire JSON. Field order is the documented
    /// decision shape; the shell parses, never string-matches.
    pub fn to_json(&self) -> String {
        #[derive(Serialize)]
        #[serde(rename_all = "camelCase")]
        struct Wire<'a> {
            action: &'a str,
            provider_id: &'a str,
            model_id: &'a str,
            delay_ms: u64,
            oversize: bool,
            message: &'a str,
            trail: &'a [String],
            pulses: &'a [String],
        }
        let wire = Wire {
            action: self.action.as_str(),
            provider_id: &self.provider_id,
            model_id: &self.model_id,
            delay_ms: self.delay_ms,
            oversize: self.oversize,
            message: &self.message,
            trail: &self.trail,
            pulses: &self.pulses,
        };
        serde_json::to_string(&wire).unwrap_or_else(|_| "{}".to_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_the_documented_shape() {
        let d = Decision::new(
            Action::Attempt,
            vec!["router: trying m on P.".to_owned()],
            vec![],
        )
        .at("p1", "m");
        let v: serde_json::Value = serde_json::from_str(&d.to_json()).unwrap();
        assert_eq!(v["action"], "attempt");
        assert_eq!(v["providerId"], "p1");
        assert_eq!(v["modelId"], "m");
        assert_eq!(v["delayMs"], 0);
        assert_eq!(v["oversize"], false);
        assert_eq!(v["message"], "");
        assert_eq!(v["trail"][0], "router: trying m on P.");
        assert_eq!(v["pulses"], serde_json::json!([]));
    }

    #[test]
    fn action_wire_words() {
        assert_eq!(Action::Attempt.as_str(), "attempt");
        assert_eq!(Action::Retry.as_str(), "retry");
        assert_eq!(Action::Local.as_str(), "local");
        assert_eq!(Action::Surface.as_str(), "surface");
        assert_eq!(Action::Fail.as_str(), "fail");
        assert_eq!(Action::Done.as_str(), "done");
    }
}
