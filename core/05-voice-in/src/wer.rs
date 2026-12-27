//! Word error rate measurement and ceiling enforcement.
//!
//! The word error rate (WER) is the transcription
//! accuracy measure for the voice path: how many word
//! edits (substitutions, deletions, insertions) turn the
//! known right words into the words the transcriber
//! produced, as a percent of the right words. It can only
//! be measured where the right words are known: a graded
//! clip, a calibration check, the gate a transcription
//! road must pass before it is trusted. Live dictation
//! has no known right words, so nothing here pretends to
//! grade it; this module grades what can be graded and
//! enforces the named ceiling
//! (`voice_wer_ceiling_percent` in 01-config) on it.
//!
//! What a breach does, in plain words: the grade flags
//! it, the flag is stated on the diag channel by the
//! caller, and the transcript is kept. A breach never
//! drops the user's words silently, or at all: the words
//! stay, marked. The road gate built on the grade is the
//! hard edge: a transcription road whose measured rate
//! breaches the ceiling is refused at the gate, in plain
//! words naming both numbers, before it is trusted with
//! dictation. Enforcement has a named opt-out
//! (`voice_wer_enforcement_enabled` in 01-config): with
//! it off, the grade still measures and reports, but a
//! breach is not flagged and the gate does not refuse.
//!
//! Every verdict is a pure function of its inputs, so the
//! whole module is testable without a door or a device.

use crate::gate::GateVerdict;

/// Telemetry event names for this module. Pulses carry
/// the event name and counts only, never transcript text
/// or reference text.
pub mod events {
    /// A transcript was graded against a reference.
    pub const WER_GRADED: &str = "voice_wer_graded";
    /// A grade breached the ceiling while enforcement
    /// was on.
    pub const WER_BREACH: &str = "voice_wer_breach";
}

/// What happens to a graded transcript.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WerAction {
    /// The grade is within the ceiling (or there was
    /// nothing to measure): the transcript is kept, no
    /// flag.
    Keep,
    /// The grade breached the ceiling with enforcement
    /// on: the transcript is kept and the breach is
    /// flagged in plain words. The words are never
    /// dropped.
    FlagAndKeep,
    /// The grade breached the ceiling but enforcement is
    /// off under its named opt-out: the rate is reported
    /// and nothing is flagged or refused.
    NotEnforced,
}

impl WerAction {
    /// The wire word for this action, carried in the
    /// grade reply JSON.
    pub fn as_str(&self) -> &'static str {
        match self {
            WerAction::Keep => "keep",
            WerAction::FlagAndKeep => "flag_and_keep",
            WerAction::NotEnforced => "not_enforced",
        }
    }
}

/// One grade: the measurement and the ceiling verdict on
/// it, with the reason in plain words.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WerVerdict {
    /// True when a rate could be measured at all (the
    /// reference carried at least one word).
    pub measured: bool,
    /// Word edits between the reference and the
    /// transcript: substitutions plus deletions plus
    /// insertions.
    pub edits: u32,
    /// Words in the reference.
    pub reference_words: u32,
    /// The measured rate in tenths of a percent (96
    /// reads as 9.6 percent). Zero when not measured.
    pub wer_tenths_percent: u32,
    /// The ceiling the grade ran against, in percent,
    /// from the named setting.
    pub ceiling_percent: u32,
    /// True when the measured rate is at or under the
    /// ceiling. An unmeasured grade reads as within, so
    /// it never flags on a rate it does not have.
    pub within_ceiling: bool,
    /// What happens to the transcript.
    pub action: WerAction,
    /// Why, in plain words. On a breach this names the
    /// measured rate and the ceiling, and says the words
    /// are kept. This text carries numbers and fixed
    /// words only, never transcript or reference text,
    /// so the caller can put it on the diag channel as
    /// it stands.
    pub reason: String,
}

/// Split text into the words a grade counts: lowercased,
/// punctuation dropped, whitespace collapsed. Numbers
/// stay as written, so "60" and "sixty" are different
/// words, the same counting the transcribe bench used.
pub fn grade_words(text: &str) -> Vec<String> {
    text.split_whitespace()
        .map(|word| {
            word.chars()
                .filter(|c| c.is_alphanumeric() || *c == '\'')
                .flat_map(char::to_lowercase)
                .collect::<String>()
        })
        .filter(|word| !word.is_empty())
        .collect()
}

/// The word edit distance between two word lists: the
/// smallest count of substitutions, deletions, and
/// insertions that turns `reference` into `hypothesis`.
/// Two rows of the standard table, no full matrix.
fn word_edit_distance(reference: &[String], hypothesis: &[String]) -> u32 {
    if reference.is_empty() {
        return hypothesis.len() as u32;
    }
    if hypothesis.is_empty() {
        return reference.len() as u32;
    }
    let mut prev: Vec<u32> = (0..=hypothesis.len() as u32).collect();
    let mut cur: Vec<u32> = vec![0; hypothesis.len() + 1];
    for (i, ref_word) in reference.iter().enumerate() {
        cur[0] = i as u32 + 1;
        for (j, hyp_word) in hypothesis.iter().enumerate() {
            let substitution = if ref_word == hyp_word { 0 } else { 1 };
            cur[j + 1] = (prev[j] + substitution)
                .min(prev[j + 1] + 1)
                .min(cur[j] + 1);
        }
        std::mem::swap(&mut prev, &mut cur);
    }
    prev[hypothesis.len()]
}

/// Format tenths of a percent as words a person reads:
/// 96 becomes "9.6 percent", 1000 becomes "100.0
/// percent".
fn rate_words(tenths: u32) -> String {
    format!("{}.{} percent", tenths / 10, tenths % 10)
}

/// Grade one transcript against its known reference and
/// enforce the ceiling on the result.
///
/// The ceiling comparison runs on tenths so a rate of
/// exactly the ceiling passes: the ceiling is the rate a
/// road must beat or match, per the setting's own words.
pub fn grade(
    reference: &str,
    hypothesis: &str,
    ceiling_percent: u32,
    enforcement_enabled: bool,
) -> WerVerdict {
    let reference_words = grade_words(reference);
    let hypothesis_words = grade_words(hypothesis);
    if reference_words.is_empty() {
        return WerVerdict {
            measured: false,
            edits: 0,
            reference_words: 0,
            wer_tenths_percent: 0,
            ceiling_percent,
            within_ceiling: true,
            action: WerAction::Keep,
            reason: "No reference words were given, so no word error rate could be measured. The transcript is kept ungraded.".to_owned(),
        };
    }
    let edits = word_edit_distance(&reference_words, &hypothesis_words);
    let ref_count = reference_words.len() as u32;
    // Tenths of a percent, rounded to the nearest tenth.
    let tenths = ((u64::from(edits) * 1000) + u64::from(ref_count) / 2) / u64::from(ref_count);
    let wer_tenths_percent = tenths as u32;
    let within_ceiling = wer_tenths_percent <= ceiling_percent * 10;
    if within_ceiling {
        return WerVerdict {
            measured: true,
            edits,
            reference_words: ref_count,
            wer_tenths_percent,
            ceiling_percent,
            within_ceiling: true,
            action: WerAction::Keep,
            reason: format!(
                "Word error rate {} is within the ceiling of {} percent. The transcript is kept.",
                rate_words(wer_tenths_percent),
                ceiling_percent
            ),
        };
    }
    if enforcement_enabled {
        WerVerdict {
            measured: true,
            edits,
            reference_words: ref_count,
            wer_tenths_percent,
            ceiling_percent,
            within_ceiling: false,
            action: WerAction::FlagAndKeep,
            reason: format!(
                "Word error rate {} is over the ceiling of {} percent. The breach is flagged and the transcript is kept; the words are not dropped.",
                rate_words(wer_tenths_percent),
                ceiling_percent
            ),
        }
    } else {
        WerVerdict {
            measured: true,
            edits,
            reference_words: ref_count,
            wer_tenths_percent,
            ceiling_percent,
            within_ceiling: false,
            action: WerAction::NotEnforced,
            reason: format!(
                "Word error rate {} is over the ceiling of {} percent, but WER enforcement is off, so the rate is reported only and the transcript is kept.",
                rate_words(wer_tenths_percent),
                ceiling_percent
            ),
        }
    }
}

/// The road gate on one grade: whether a transcription
/// road carrying this measured rate may be trusted.
///
/// This is the part-two gate the ceiling was named for.
/// A road with no measurement is refused until it is
/// measured; a measured breach is refused while
/// enforcement is on. Both refusals name the numbers
/// they rest on. Transcripts already taken are not this
/// gate's business: they are kept and flagged by the
/// grade, never dropped here.
pub fn wer_road_gate(verdict: &WerVerdict) -> GateVerdict {
    if !verdict.measured {
        return GateVerdict {
            ok: false,
            reason: "This transcription road has no word error rate measurement yet, so it cannot pass the WER gate. Grade it against a known reference first.".to_owned(),
        };
    }
    if verdict.within_ceiling {
        return GateVerdict {
            ok: true,
            reason: format!(
                "Word error rate {} is within the ceiling of {} percent. The road passes the WER gate.",
                rate_words(verdict.wer_tenths_percent),
                verdict.ceiling_percent
            ),
        };
    }
    if verdict.action == WerAction::NotEnforced {
        return GateVerdict {
            ok: true,
            reason: format!(
                "Word error rate {} is over the ceiling of {} percent, but WER enforcement is off, so the road passes the WER gate on the reported rate.",
                rate_words(verdict.wer_tenths_percent),
                verdict.ceiling_percent
            ),
        };
    }
    GateVerdict {
        ok: false,
        reason: format!(
            "Word error rate {} is over the ceiling of {} percent. This transcription road is refused at the WER gate until its measured rate comes down.",
            rate_words(verdict.wer_tenths_percent),
            verdict.ceiling_percent
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A word list of `count` distinct words, the shape
    /// of the bench clip count.
    fn word_list(count: usize) -> Vec<String> {
        (0..count).map(|i| format!("word{i}")).collect()
    }

    /// The same list with the first `wrong` words swapped
    /// for words the reference does not carry.
    fn with_substitutions(count: usize, wrong: usize) -> Vec<String> {
        let mut words = word_list(count);
        for word in words.iter_mut().take(wrong) {
            *word = format!("wrong{word}");
        }
        words
    }

    #[test]
    fn identical_text_grades_zero() {
        let v = grade("the quick brown fox", "the quick brown fox", 10, true);
        assert!(v.measured);
        assert_eq!(v.edits, 0);
        assert_eq!(v.wer_tenths_percent, 0);
        assert!(v.within_ceiling);
        assert_eq!(v.action, WerAction::Keep);
    }

    #[test]
    fn case_and_punctuation_are_not_errors() {
        let v = grade(
            "The quick, brown fox jumps!",
            "the quick brown fox jumps",
            10,
            true,
        );
        assert_eq!(v.edits, 0);
        assert_eq!(v.wer_tenths_percent, 0);
    }

    #[test]
    fn bench_base_numbers_pass_the_default_ceiling() {
        // The transcribe bench measured whisper-base.en at
        // 11 word errors in 114 words, 9.6 percent, which
        // the default ceiling of 10 percent admits.
        let reference = word_list(114).join(" ");
        let hypothesis = with_substitutions(114, 11).join(" ");
        let v = grade(&reference, &hypothesis, 10, true);
        assert_eq!(v.edits, 11);
        assert_eq!(v.reference_words, 114);
        assert_eq!(v.wer_tenths_percent, 96);
        assert!(v.within_ceiling);
        assert_eq!(v.action, WerAction::Keep);
        assert!(wer_road_gate(&v).ok);
    }

    #[test]
    fn bench_tiny_numbers_breach_the_default_ceiling() {
        // The same bench measured whisper-tiny.en at 15
        // word errors in 114 words, 13.2 percent, over
        // the default ceiling.
        let reference = word_list(114).join(" ");
        let hypothesis = with_substitutions(114, 15).join(" ");
        let v = grade(&reference, &hypothesis, 10, true);
        assert_eq!(v.edits, 15);
        assert_eq!(v.wer_tenths_percent, 132);
        assert!(!v.within_ceiling);
        assert_eq!(v.action, WerAction::FlagAndKeep);
        assert!(v.reason.contains("13.2 percent"));
        assert!(v.reason.contains("ceiling of 10 percent"));
        assert!(v.reason.contains("not dropped"));
    }

    #[test]
    fn breach_refuses_the_road_at_the_gate_naming_both_numbers() {
        let reference = word_list(114).join(" ");
        let hypothesis = with_substitutions(114, 15).join(" ");
        let gate = wer_road_gate(&grade(&reference, &hypothesis, 10, true));
        assert!(!gate.ok);
        assert!(gate.reason.contains("13.2 percent"));
        assert!(gate.reason.contains("ceiling of 10 percent"));
        assert!(gate.reason.contains("refused at the WER gate"));
    }

    #[test]
    fn a_rate_exactly_at_the_ceiling_passes() {
        let reference = word_list(10).join(" ");
        let hypothesis = with_substitutions(10, 1).join(" ");
        let v = grade(&reference, &hypothesis, 10, true);
        assert_eq!(v.wer_tenths_percent, 100);
        assert!(v.within_ceiling);
        assert!(wer_road_gate(&v).ok);
    }

    #[test]
    fn enforcement_off_reports_the_breach_without_flagging() {
        let reference = word_list(114).join(" ");
        let hypothesis = with_substitutions(114, 15).join(" ");
        let v = grade(&reference, &hypothesis, 10, false);
        assert!(!v.within_ceiling);
        assert_eq!(v.action, WerAction::NotEnforced);
        assert!(v.reason.contains("enforcement is off"));
        // The gate passes on the reported rate, and says so.
        let gate = wer_road_gate(&v);
        assert!(gate.ok);
        assert!(gate.reason.contains("enforcement is off"));
    }

    #[test]
    fn empty_reference_is_unmeasured_and_never_flags() {
        let v = grade("", "some words the user said", 10, true);
        assert!(!v.measured);
        assert!(v.within_ceiling);
        assert_eq!(v.action, WerAction::Keep);
        assert!(v.reason.contains("no word error rate could be measured"));
    }

    #[test]
    fn unmeasured_road_is_refused_until_graded() {
        let v = grade("", "anything", 10, true);
        let gate = wer_road_gate(&v);
        assert!(!gate.ok);
        assert!(gate.reason.contains("no word error rate measurement"));
    }

    #[test]
    fn empty_transcript_is_all_deletions() {
        let v = grade("four words right here", "", 10, true);
        assert_eq!(v.edits, 4);
        assert_eq!(v.wer_tenths_percent, 1000);
        assert_eq!(v.action, WerAction::FlagAndKeep);
    }

    #[test]
    fn insertions_count_as_edits() {
        let v = grade("two words", "two extra words here", 10, true);
        // The cheapest path keeps both reference words
        // and inserts the two extra ones.
        assert_eq!(v.edits, 2);
        assert_eq!(v.wer_tenths_percent, 1000);
    }

    #[test]
    fn verdict_reason_never_carries_transcript_text() {
        let v = grade(
            "a secret reference phrase",
            "a secret wrong phrase",
            10,
            true,
        );
        assert!(!v.reason.contains("secret"));
        assert!(!v.reason.contains("phrase"));
    }
}
