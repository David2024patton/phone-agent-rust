# DRIFT 0.36.107: WER ceiling enforcement (U28)

Built on the phase1-chat-apk head at 0.36.53 (0749d84).
This release closes ledger item U28.

## The ledger row

U28: voice_wer_ceiling_percent and
voice_memory_fit_min_free_mb are copied into the voice
config JSON but no Java consumer enforcing either value
was traced; they may be display-only. The row's own note
split the pair: the memory-fit floor is enforced in
Rust; the WER ceiling is display and carry only, with
nothing enforcing it.

## Study

- The original (study clone source/androidharness) has
  no word error rate measure and no ceiling enforcement
  in its sources: grep for WER and word error over its
  Kotlin tree found nothing to port. The original
  carries the value only, the same as ours did. There
  is no original breach behavior, so the breach behavior
  here follows the brief for this lane: stated in plain
  words on the diag channel, never a silent drop of the
  user's words.
- The memory-fit half was already closed in ours:
  pa-voice-in gate::device_gate refuses voice work
  under voice_memory_fit_min_free_mb and names both
  numbers. This release does not touch it.
- The voice path that exists in the tree now is the
  server road only: Whisper large-v3-turbo on David's
  server (tailnet door, public twin). The on-device
  road is refused by the device gate as not built.
- The transcribe_cpp bench (scratch/transcribe-bench/
  REPORT.md, 2026-12-23) is the measured precedent:
  whisper-base.en scored 11 word errors in 114 words
  (9.6 percent), whisper-tiny.en 15 in 114 (13.2
  percent), each graded against the known clip text.

## What shipped

- New module core/05-voice-in/src/wer.rs, one job: word
  error rate measurement and ceiling enforcement.
  grade_words normalizes (lowercase, punctuation
  dropped, whitespace collapsed); the edit count is a
  word-level Levenshtein distance (substitutions,
  deletions, insertions). grade(reference, hypothesis,
  ceiling, enforcement) returns a WerVerdict: measured
  flag, edits, reference words, the rate in tenths of a
  percent, the ceiling, within-ceiling, an action, and
  a plain-words reason that carries numbers and fixed
  words only, never transcript or reference text, so it
  can go on the diag channel as it stands.
- Breach behavior: action flag_and_keep. The breach is
  flagged on the diag channel by the grade wire and in
  the verdict reason, and the transcript is kept. The
  words are never dropped, silently or otherwise.
- The road gate, wer_road_gate, in the existing
  GateVerdict shape: a road with no measurement is
  refused until graded; a measured breach is refused
  naming both numbers; a rate at or under the ceiling
  passes. This is the part-two gate the ceiling setting
  was named for.
- Named setting in core/01-config:
  voice_wer_enforcement_enabled (true), the opt-out.
  With it off, the grade still measures and reports,
  the action reads not_enforced, and the road gate
  passes on the reported rate. The ceiling setting's
  doc comment now names the enforcement that reads it;
  the ceiling value itself is unchanged (10 percent).
- Wire: nativeVoiceWerGradeJson(reference, transcript)
  in app-core/src/voice_jni.rs, declared in Core.java.
  It reads the live settings, grades, and on a breach
  writes the diag line (event name voice_wer_breach
  plus the numbers-only reason); a measured pass writes
  voice_wer_graded. The reply JSON carries the
  measurement, the action, the reason, and the road
  gate verdict. The voice config JSON gains
  werEnforcementEnabled, and Java VoiceConfig carries
  it beside werCeilingPercent.
- Java consumer: VoiceWer.java. Its grade method calls
  the wire and parses the verdict into a typed object
  (isBreach, roadGateOk, the plain-words reasons). A
  failed grade call returns an unmeasured verdict whose
  reason says the grade could not run, never a fake
  zero rate.
- Beacon event names live in the wer module
  (voice_wer_graded, voice_wer_breach): names and
  counts only, never content, matching the standing
  telemetry shape of the other modules. The diag lines
  the wire writes carry those names with the
  numbers-only reason.
- Tests in wer.rs include the bench pair at the bench
  counts: 11 edits in 114 words grades 9.6 percent and
  passes the default ceiling; 15 in 114 grades 13.2
  percent, breaches, flags and keeps, and refuses the
  road at the gate. Plus: identical text grades zero,
  case and punctuation are not errors, a rate exactly
  at the ceiling passes, enforcement off reports
  without flagging, an empty reference is unmeasured
  and never flags, an unmeasured road is refused, an
  empty transcript is all deletions, insertions count,
  and the verdict reason never carries transcript text.

## Honest gaps and deliberate differences

- Live dictation is not graded, by design and by
  mathematics: WER needs the right words, and a live
  dictation has none. Enforcement applies where a
  reference exists: graded clips, calibration checks,
  and the road gate. Nothing in this release claims a
  live WER number.
- No calibration screen ships in this release. The
  grade is reachable through the native wire and the
  VoiceWer consumer; a settings surface that speaks a
  known phrase and grades the door's answer against it
  is a follow-on, not built here.
- The on-device road itself is still not built (the
  device gate still refuses it as Phase 13 part two).
  The WER road gate now exists for it to pass when it
  lands; this release does not change that refusal.
- The retry question: the brief asked whether a breach
  should retry, flag, or fall back. With no original
  behavior to copy, this release flags and keeps, and
  refuses at the road gate. It does not retry a
  transcription automatically (a second pass at the
  same audio through the same door would grade the
  same way and would delay the user's words), and it
  does not fall back to a second road (only one road
  exists in the tree). Both are recorded here as
  deliberate, not as oversights.

## Gates

Server gates on ubuntu-server are the gate of record
(tree at /mnt/alphaflux-data/lulu/build-0.36.107-tree,
git archive of the build commit, sha256 of wer.rs and
settings.rs verified equal to the local copies; logs in
gates-0.36.107-logs): cargo test --workspace exit 0,
1,732 passed, 0 failed, 112 suites, with all 12 wer
tests green; cargo clippy --workspace --all-targets
exit 0, with no clippy line naming any file this
release touched; cargo fmt --all -- --check exit 0;
full-tree javac exit 0, 397 classes, 8 warnings (the
pre-existing count). A local gate run on this VM was
also launched and died on a disk quota write error
after its test compile, so it is not a gate of record;
the local fmt quick check before it showed no diffs.

## Proof state

PHONE-PROOF: no emulator proof was attempted. The
server sat at load average about 95 to 190 through the
gate window under the campaign load, and no harness107
AVD clone exists on it; per the lane discipline the
proof is recorded here instead of blocking. The grade
and the gate are proven by the Rust tests at the bench
counts and the full gates above. What only David's
phone can settle, at his end test:

1. Install the landed APK, open Settings, Voice and
   speech, and confirm the voice config still loads
   (the config JSON gained one field; VoiceConfig
   carries it).
2. Dictate one message through the server door and
   confirm dictation behaves exactly as before: this
   release grades nothing live, so dictation must be
   unchanged.
3. The breach path itself (a graded clip over the
   ceiling producing the diag flag and the road gate
   refusal) is exercised by the Rust tests; there is
   no phone surface for it yet, per the calibration
   gap above.

## Ledger

U28 flipped to CLOSED (0.36.107). Open count on this
branch: 54 (55 on the base, this release closes one).
