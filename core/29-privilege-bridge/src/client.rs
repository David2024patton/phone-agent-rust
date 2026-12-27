//! The binder client protocol: the transaction codes
//! and reply shapes the shell's binder client uses with
//! Alpha83's own privilege interface. The Java side
//! (IAlpha83Privilege) carries the same numbers; the
//! test below pins them so the two sides cannot drift
//! silently.

/// Transaction: ping. Reply: int 1.
pub const TX_PING: i32 = 1;
/// Transaction: getUid. Reply: the server uid (int).
pub const TX_GET_UID: i32 = 2;
/// Transaction: checkPermission. Request: the caller
/// package name (string). Reply: int 1 granted, 0 not.
pub const TX_CHECK_PERMISSION: i32 = 3;
/// Transaction: exec. Request: command words (string
/// array). Reply: exit code (int), then output (string).
pub const TX_EXEC: i32 = 4;
/// Transaction: input. Request: command words for the
/// input tool, run as the server. Reply: exit code.
pub const TX_INPUT: i32 = 5;

/// Parses one exec reply into exit code and capped
/// output. Output is capped at the named setting so a
/// runaway command cannot flood a caller.
pub fn parse_exec_reply(exit: i32, raw_output: &str, max_output_chars: u32) -> (i32, String) {
    let capped: String = raw_output.chars().take(max_output_chars as usize).collect();
    (exit, capped)
}

/// One privileged call's outcome, as the control path
/// reports it: which transport ran it, and whether it
/// confirmed.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct CallOutcome {
    /// Transport word from PrivilegeTransport::word.
    pub transport: String,
    /// Whether a transport was dispatched at all.
    pub dispatched: bool,
    /// Exit code when dispatched, else -1.
    pub exit: i32,
    /// Captured output, already capped.
    pub output: String,
}

impl CallOutcome {
    /// The not-dispatched outcome.
    pub fn not_dispatched() -> Self {
        Self {
            transport: "NONE".to_owned(),
            dispatched: false,
            exit: -1,
            output: String::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn transaction_codes_are_pinned() {
        assert_eq!(TX_PING, 1);
        assert_eq!(TX_GET_UID, 2);
        assert_eq!(TX_CHECK_PERMISSION, 3);
        assert_eq!(TX_EXEC, 4);
        assert_eq!(TX_INPUT, 5);
    }

    #[test]
    fn exec_output_is_capped() {
        let (exit, out) = parse_exec_reply(0, "abcdef", 3);
        assert_eq!(exit, 0);
        assert_eq!(out, "abc");
    }
}
