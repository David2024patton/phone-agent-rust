//! Steering messages between steps (KG19, extra 1).
//!
//! The original (agent/Steering.kt, data/SteeringMode.kt):
//! a message the user sends while a run works is queued;
//! the loop takes the queue at its next step, saves each
//! message to the chat under a `steer-` id, and shows the
//! model a wrapped copy that says the message arrived
//! mid-task. A message is either read by the running task
//! or left queued for the next turn, never both. The mode
//! picks the drain point: `auto` reads at the next step,
//! `after_task` holds every message until the task ends.
//!
//! This module is the transport-free core: a bounded
//! queue, the id and wrap rules, and the drain decision.
//! The session owns one queue and drains it into the
//! step's sent messages (see session.rs). Every value
//! comes from `pa_config::Settings`; diagnostics ride the
//! session trail and the `agent_steering_*` pulses, which
//! carry event names only, never message text.

use pa_config::Settings;
use serde_json::Value;

/// The id prefix every steering message carries, the
/// original's `Steering.ID_PREFIX`.
pub const ID_PREFIX: &str = "steer-";

/// The opening tag of the model-side wrap.
pub const WRAP_OPEN: &str = "<steering_message>";

/// When a queued steering message is read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SteeringMode {
    /// Read at the run's next step.
    Auto,
    /// Held until the whole task finishes, then it
    /// starts the next turn.
    AfterTask,
}

impl SteeringMode {
    /// Read the mode from the named setting's word; an
    /// unknown word falls back to `Auto`, the original's
    /// `fromStored` default.
    pub fn from_setting(word: &str) -> SteeringMode {
        match word {
            "after_task" => SteeringMode::AfterTask,
            _ => SteeringMode::Auto,
        }
    }

    /// The setting word for this mode.
    pub fn as_str(&self) -> &'static str {
        match self {
            SteeringMode::Auto => "auto",
            SteeringMode::AfterTask => "after_task",
        }
    }
}

/// One queued steering message: the chat text as typed,
/// under its steering id.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SteeringMessage {
    /// The message id, `steer-` plus the prompt id.
    pub id: String,
    /// The text exactly as the user typed it; the chat
    /// stores this form.
    pub text: String,
}

/// The message id for one prompt id.
pub fn message_id(prompt_id: &str) -> String {
    format!("{ID_PREFIX}{prompt_id}")
}

/// True when a stored chat message (JSON object with
/// `id` and `role`) is a steering message.
pub fn is_steering(message: &Value) -> bool {
    message.get("role").and_then(Value::as_str) == Some("user")
        && message
            .get("id")
            .and_then(Value::as_str)
            .is_some_and(|id| id.starts_with(ID_PREFIX))
}

/// The model-side form of one steering message: the
/// stored text wrapped so the model knows it arrived
/// mid-task. Already-wrapped text passes through, so
/// live delivery and a rebuilt history agree byte for
/// byte (the original's cache-prefix rule).
pub fn for_model(text: &str) -> String {
    if text.starts_with(WRAP_OPEN) {
        return text.to_owned();
    }
    format!(
        "{WRAP_OPEN}\nThe user sent this message while you were working. Take it into account from your next step on and continue the task. If it changes what they want, follow it.\n\n{text}\n</steering_message>"
    )
}

/// The bounded steering queue for one run.
#[derive(Debug, Default)]
pub struct SteeringQueue {
    queue: Vec<SteeringMessage>,
    /// Messages dropped because the queue was full.
    pub dropped: u32,
}

impl SteeringQueue {
    /// An empty queue.
    pub fn new() -> SteeringQueue {
        SteeringQueue::default()
    }

    /// Queue one message. Past the named cap the oldest
    /// message drops and `dropped` counts it, so the loss
    /// is visible instead of silent. Empty text is
    /// refused and changes nothing.
    pub fn push(&mut self, prompt_id: &str, text: &str, settings: &Settings) -> bool {
        let text = text.trim();
        if text.is_empty() || !settings.loop_steering_enabled {
            return false;
        }
        let cap = settings.loop_steering_max_queued.max(1) as usize;
        while self.queue.len() >= cap {
            self.queue.remove(0);
            self.dropped += 1;
        }
        self.queue.push(SteeringMessage {
            id: message_id(prompt_id),
            text: text.to_owned(),
        });
        true
    }

    /// How many messages wait.
    pub fn len(&self) -> usize {
        self.queue.len()
    }

    /// True when nothing waits.
    pub fn is_empty(&self) -> bool {
        self.queue.is_empty()
    }

    /// Take the whole queue for a step boundary. In
    /// `Auto` mode the caller drains at every step; in
    /// `AfterTask` mode the caller drains only when the
    /// task has ended, for the next turn. Taking empties
    /// the queue: a message is read once, never twice.
    pub fn take(&mut self) -> Vec<SteeringMessage> {
        std::mem::take(&mut self.queue)
    }

    /// The queued messages without taking them.
    pub fn peek(&self) -> &[SteeringMessage] {
        &self.queue
    }
}

/// One drained message as a stored chat message JSON
/// object (the form the chat saves and history rebuilds
/// from).
pub fn stored_message(message: &SteeringMessage) -> Value {
    serde_json::json!({
        "role": "user",
        "id": message.id,
        "content": message.text,
    })
}

/// One drained message as the model sees it in a step's
/// sent copy: the stored shape with the wrapped text.
pub fn sent_message(message: &SteeringMessage) -> Value {
    serde_json::json!({
        "role": "user",
        "id": message.id,
        "content": for_model(&message.text),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settings() -> Settings {
        Settings::default()
    }

    #[test]
    fn ids_carry_the_prefix_and_detection_reads_them() {
        assert_eq!(message_id("p1"), "steer-p1");
        assert!(is_steering(&stored_message(&SteeringMessage {
            id: "steer-p1".to_owned(),
            text: "hi".to_owned(),
        })));
        assert!(!is_steering(
            &serde_json::json!({"role":"user","content":"hi"})
        ));
    }

    #[test]
    fn wrap_is_applied_once() {
        let wrapped = for_model("turn left");
        assert!(wrapped.starts_with(WRAP_OPEN));
        assert!(wrapped.contains("turn left"));
        assert_eq!(for_model(&wrapped), wrapped);
    }

    #[test]
    fn take_reads_once_and_empties() {
        let mut q = SteeringQueue::new();
        assert!(q.push("a", "one", &settings()));
        assert!(q.push("b", "two", &settings()));
        let taken = q.take();
        assert_eq!(taken.len(), 2);
        assert!(q.is_empty());
        assert!(q.take().is_empty());
    }

    #[test]
    fn cap_drops_oldest_and_counts() {
        let mut s = settings();
        s.loop_steering_max_queued = 2;
        let mut q = SteeringQueue::new();
        q.push("a", "one", &s);
        q.push("b", "two", &s);
        q.push("c", "three", &s);
        assert_eq!(q.len(), 2);
        assert_eq!(q.dropped, 1);
        assert_eq!(q.peek()[0].text, "two");
    }

    #[test]
    fn empty_text_and_the_switch_refuse() {
        let mut q = SteeringQueue::new();
        assert!(!q.push("a", "   ", &settings()));
        let mut s = settings();
        s.loop_steering_enabled = false;
        assert!(!q.push("a", "one", &s));
        assert!(q.is_empty());
    }

    #[test]
    fn mode_words_round_trip_with_auto_default() {
        assert_eq!(
            SteeringMode::from_setting("after_task"),
            SteeringMode::AfterTask
        );
        assert_eq!(SteeringMode::from_setting("auto"), SteeringMode::Auto);
        assert_eq!(SteeringMode::from_setting("junk"), SteeringMode::Auto);
        assert_eq!(SteeringMode::AfterTask.as_str(), "after_task");
    }
}
