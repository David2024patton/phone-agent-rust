//! The Live Mode session machine.
//!
//! The original's LiveModeSession, reduced to its
//! decision core: phases, the conversation the live
//! model sees, the exchanges the transcript saves,
//! and what each event does. The shell owns the
//! microphone, the model call, and speech output; it
//! feeds events in and acts on the returned phase.
//!
//! Rules carried from the original:
//! - The microphone reopens by itself after every
//!   reply: a finished reply lands back at LISTENING
//!   (through SPEAKING when replies are spoken).
//! - Tapping the orb interrupts: speaking or thinking
//!   goes back to listening; listening pauses.
//! - Consecutive user utterances join with a blank
//!   line, so the conversation keeps alternating
//!   roles even after an interrupted turn.
//! - A failed turn rolls the conversation back to
//!   its pre-turn size and saves no reply; a stopped
//!   turn keeps the partial reply in the transcript.

use crate::transcript::LiveExchange;

/// Where a Live session stands. The original's
/// LivePhase, same five states.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum LivePhase {
    /// Resolving settings and the model.
    Starting,
    /// Microphone open, waiting for speech.
    Listening,
    /// The live model is answering.
    Thinking,
    /// The reply is being read aloud.
    Speaking,
    /// Microphone closed by the user or an error.
    Paused,
}

impl LivePhase {
    /// Parse the snake case spelling serde uses.
    pub fn parse(text: &str) -> LivePhase {
        match text {
            "listening" => LivePhase::Listening,
            "thinking" => LivePhase::Thinking,
            "speaking" => LivePhase::Speaking,
            "paused" => LivePhase::Paused,
            _ => LivePhase::Starting,
        }
    }

    /// The plain spelling the surface shows.
    pub fn label(&self) -> &'static str {
        match self {
            LivePhase::Starting => "Starting",
            LivePhase::Listening => "Listening",
            LivePhase::Thinking => "Thinking",
            LivePhase::Speaking => "Speaking",
            LivePhase::Paused => "Paused",
        }
    }
}

/// One Live session's decision state.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct LiveSession {
    /// Current phase.
    pub phase: LivePhase,
    /// The exchanges saved so far, in order.
    pub exchanges: Vec<LiveExchange>,
    /// The live model's own conversation as (role,
    /// text) pairs, role spelled "user" or
    /// "assistant".
    pub conversation: Vec<(String, String)>,
    /// What the user just said, while the reply is on
    /// its way.
    pub asking: Option<String>,
    /// The tool the live model is using right now.
    pub tool: Option<String>,
    /// The last failure's plain wording, if any.
    pub error: Option<String>,
    /// Conversation size before the current turn, for
    /// the failure rollback.
    turn_base: usize,
    /// Whether the session has been closed for good.
    closed: bool,
}

impl Default for LiveSession {
    fn default() -> Self {
        Self::new()
    }
}

impl LiveSession {
    /// A fresh session, STARTING.
    pub fn new() -> Self {
        Self {
            phase: LivePhase::Starting,
            exchanges: Vec::new(),
            conversation: Vec::new(),
            asking: None,
            tool: None,
            error: None,
            turn_base: 0,
            closed: false,
        }
    }

    /// Rebuild a session from its wire parts, for the
    /// shell's stateless step calls. The turn base is
    /// the current conversation size; a restored
    /// session has no turn in flight.
    pub fn restore(
        phase: LivePhase,
        exchanges: Vec<LiveExchange>,
        conversation: Vec<(String, String)>,
        closed: bool,
    ) -> Self {
        Self {
            phase,
            exchanges,
            turn_base: conversation.len(),
            conversation,
            asking: None,
            tool: None,
            error: None,
            closed,
        }
    }

    /// The model resolved and the context is ready:
    /// open the microphone.
    pub fn ready(&mut self) {
        if self.closed {
            return;
        }
        self.phase = LivePhase::Listening;
        self.error = None;
    }

    /// Setup failed before listening could start:
    /// park PAUSED with the plain reason.
    pub fn fail_start(&mut self, reason: &str) {
        self.phase = LivePhase::Paused;
        self.error = Some(reason.to_owned());
    }

    /// One finished utterance arrived. Joins onto a
    /// trailing user message when the last turn left
    /// no reply, the original's rule.
    pub fn utterance(&mut self, text: &str) {
        if self.closed || text.trim().is_empty() {
            return;
        }
        if let Some(last) = self.conversation.last_mut() {
            if last.0 == "user" {
                last.1 = format!("{}\n\n{}", last.1, text);
            } else {
                self.conversation.push(("user".to_owned(), text.to_owned()));
            }
        } else {
            self.conversation.push(("user".to_owned(), text.to_owned()));
        }
        // The rollback base sits AFTER the utterance
        // joins the conversation, the original's rule:
        // a failed or stopped turn drops the tool
        // rounds that followed, never the words the
        // user actually said.
        self.turn_base = self.conversation.len();
        self.asking = Some(text.to_owned());
        self.tool = None;
        self.error = None;
        self.phase = LivePhase::Thinking;
    }

    /// The live model started a tool round.
    pub fn tool_started(&mut self, name: &str) {
        self.tool = Some(name.to_owned());
    }

    /// The live model finished a tool round; the tool
    /// result joins the conversation.
    pub fn tool_finished(&mut self, result_text: &str) {
        self.tool = None;
        self.conversation
            .push(("assistant".to_owned(), result_text.to_owned()));
    }

    /// The reply arrived whole. Records the exchange,
    /// appends the reply to the conversation, and
    /// moves to SPEAKING when the reply will be read
    /// aloud, else straight back to LISTENING. An
    /// empty reply with a failure rolls the turn
    /// back and parks PAUSED with the reason.
    pub fn reply_done(&mut self, reply: &str, failure: Option<&str>, speak: bool) {
        let user = self.asking.take().unwrap_or_default();
        self.tool = None;
        if let Some(reason) = failure {
            if reply.trim().is_empty() {
                self.rollback();
                self.phase = LivePhase::Paused;
                self.error = Some(reason.to_owned());
                return;
            }
        }
        if !reply.trim().is_empty()
            && self.conversation.last().map(|(role, _)| role.as_str()) != Some("assistant")
        {
            self.conversation
                .push(("assistant".to_owned(), reply.trim().to_owned()));
        }
        self.exchanges.push(LiveExchange {
            user,
            reply: reply.trim().to_owned(),
        });
        self.error = None;
        self.phase = if speak && !reply.trim().is_empty() {
            LivePhase::Speaking
        } else {
            LivePhase::Listening
        };
    }

    /// The user stopped the turn mid-reply: keep what
    /// was said so the transcript stays honest, drop
    /// the half-finished tool round, and listen again.
    pub fn reply_stopped(&mut self, partial_reply: &str) {
        let user = self.asking.take().unwrap_or_default();
        self.tool = None;
        self.rollback();
        if !partial_reply.trim().is_empty() {
            self.conversation
                .push(("assistant".to_owned(), partial_reply.trim().to_owned()));
        }
        self.exchanges.push(LiveExchange {
            user,
            reply: partial_reply.trim().to_owned(),
        });
        self.phase = LivePhase::Listening;
    }

    /// Speech playback finished: the microphone
    /// reopens by itself.
    pub fn speech_done(&mut self) {
        if self.phase == LivePhase::Speaking {
            self.phase = LivePhase::Listening;
        }
    }

    /// Pause listening (orb tap while listening, or
    /// the app leaving the foreground).
    pub fn pause(&mut self) {
        self.asking = None;
        self.tool = None;
        self.phase = LivePhase::Paused;
    }

    /// Resume after a pause or an interrupt: back to
    /// listening with a clean slate.
    pub fn resume(&mut self) {
        if self.closed {
            return;
        }
        self.asking = None;
        self.tool = None;
        self.error = None;
        self.phase = LivePhase::Listening;
    }

    /// The orb tap: listening pauses; starting does
    /// nothing; anything else goes back to listening.
    pub fn interrupt(&mut self) {
        match self.phase {
            LivePhase::Listening => self.pause(),
            LivePhase::Starting => {}
            _ => self.resume(),
        }
    }

    /// Close for good: nothing reopens the session.
    pub fn close(&mut self) {
        self.closed = true;
        self.asking = None;
        self.tool = None;
        self.phase = LivePhase::Paused;
    }

    /// Whether the session has been closed.
    pub fn is_closed(&self) -> bool {
        self.closed
    }

    /// Drop the current turn's conversation growth,
    /// which a later request could not replay.
    fn rollback(&mut self) {
        self.conversation.truncate(self.turn_base);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn happy_path_cycles_through_the_phases() {
        let mut s = LiveSession::new();
        assert_eq!(s.phase, LivePhase::Starting);
        s.ready();
        assert_eq!(s.phase, LivePhase::Listening);
        s.utterance("plan the trip");
        assert_eq!(s.phase, LivePhase::Thinking);
        s.reply_done("Sure. When?", None, true);
        assert_eq!(s.phase, LivePhase::Speaking);
        assert_eq!(s.exchanges.len(), 1);
        s.speech_done();
        assert_eq!(s.phase, LivePhase::Listening);
    }

    #[test]
    fn unspoken_reply_goes_straight_back_to_listening() {
        let mut s = LiveSession::new();
        s.ready();
        s.utterance("hi");
        s.reply_done("hello", None, false);
        assert_eq!(s.phase, LivePhase::Listening);
    }

    #[test]
    fn failure_rolls_back_and_parks_paused() {
        let mut s = LiveSession::new();
        s.ready();
        s.utterance("first");
        s.reply_done("answer", None, false);
        s.utterance("second");
        s.reply_done("", Some("model gone"), false);
        assert_eq!(s.phase, LivePhase::Paused);
        assert_eq!(s.error.as_deref(), Some("model gone"));
        // The words stay; only the failed turn's
        // growth past them is gone.
        assert_eq!(s.conversation.len(), 3);
        assert_eq!(s.conversation.last().unwrap().1, "second");
        assert_eq!(s.exchanges.len(), 1);
    }

    #[test]
    fn consecutive_utterances_join_so_roles_alternate() {
        let mut s = LiveSession::new();
        s.ready();
        s.utterance("one");
        s.reply_stopped("");
        s.utterance("two");
        let users: Vec<&str> = s
            .conversation
            .iter()
            .filter(|(r, _)| r == "user")
            .map(|(_, t)| t.as_str())
            .collect();
        assert_eq!(users, vec!["one\n\ntwo"]);
    }

    #[test]
    fn stopped_turn_keeps_the_partial_reply() {
        let mut s = LiveSession::new();
        s.ready();
        s.utterance("question");
        s.reply_stopped("half an ans");
        assert_eq!(s.exchanges[0].reply, "half an ans");
        assert_eq!(s.phase, LivePhase::Listening);
        assert_eq!(s.conversation.last().unwrap().1, "half an ans");
    }

    #[test]
    fn orb_interrupt_and_close_behave() {
        let mut s = LiveSession::new();
        s.ready();
        s.interrupt();
        assert_eq!(s.phase, LivePhase::Paused);
        s.interrupt();
        assert_eq!(s.phase, LivePhase::Listening);
        s.close();
        assert!(s.is_closed());
        s.resume();
        assert_eq!(s.phase, LivePhase::Paused);
    }
}
